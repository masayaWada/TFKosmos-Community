#![allow(dead_code)]
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use crate::infra::terraform::cli_config::TerraformCliConfig;

/// Terraform 互換ツールの種類
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TerraformProduct {
    Terraform,
    OpenTofu,
    Unknown,
}

impl TerraformProduct {
    /// `import {}` ブロック対応の最小バージョン
    pub fn min_import_block_version(&self) -> Option<semver::Version> {
        match self {
            TerraformProduct::Terraform => Some(semver::Version::new(1, 5, 0)),
            TerraformProduct::OpenTofu => Some(semver::Version::new(1, 6, 0)),
            TerraformProduct::Unknown => None,
        }
    }

    /// 推奨される最小サポートバージョン
    pub fn recommended_min_version(&self) -> Option<semver::Version> {
        match self {
            TerraformProduct::Terraform => Some(semver::Version::new(1, 5, 0)),
            TerraformProduct::OpenTofu => Some(semver::Version::new(1, 6, 0)),
            TerraformProduct::Unknown => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TerraformVersion {
    /// 検出されたバージョン文字列（例: "1.7.2"）。検出不能なら空
    pub version: String,
    /// バイナリが利用可能かどうか
    pub available: bool,
    /// 検出されたプロダクト種別
    #[serde(default = "default_unknown_product")]
    pub product: TerraformProduct,
    /// 推奨バージョン以上かどうか
    #[serde(default)]
    pub is_supported: bool,
    /// `import {}` ブロックが利用可能か
    #[serde(default)]
    pub supports_import_block: bool,
    /// 解決されたコマンド名（例: "terraform", "tofu"）
    #[serde(default)]
    pub binary: String,
}

fn default_unknown_product() -> TerraformProduct {
    TerraformProduct::Unknown
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationResult {
    pub valid: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormatResult {
    pub formatted: bool,
    pub diff: Option<String>,
    pub files_changed: Vec<String>,
}

/// Terraform / OpenTofu CLI ラッパー
///
/// `TerraformCliConfig` を保持し、`terraform` と `tofu` の切替に対応する。
#[derive(Clone)]
pub struct TerraformCli {
    config: Arc<TerraformCliConfig>,
}

impl Default for TerraformCli {
    fn default() -> Self {
        Self::new(Arc::new(TerraformCliConfig::default()))
    }
}

impl TerraformCli {
    /// 設定を指定して構築
    pub fn new(config: Arc<TerraformCliConfig>) -> Self {
        Self { config }
    }

    /// 設定を取得
    pub fn config(&self) -> &TerraformCliConfig {
        &self.config
    }

    fn command(&self) -> Command {
        Command::new(self.config.resolve_command())
    }

    /// バージョン情報を取得（プロダクト判定 + サポート判定込み）
    pub fn version(&self) -> Result<TerraformVersion> {
        let binary = self.config.resolve_command();
        let output = self.command().arg("version").arg("-json").output();

        match output {
            Ok(out) if out.status.success() => {
                let stdout = String::from_utf8_lossy(&out.stdout);
                let parsed: Option<serde_json::Value> = serde_json::from_str(&stdout).ok();

                let version_str = parsed
                    .as_ref()
                    .and_then(|v| v.get("terraform_version"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();

                // プロダクト判定: バイナリ名と JSON 内の "product" / "outdated" 等のヒントから推定
                // Terraform は "terraform_version" のみ、OpenTofu は同じキーだが「tofu」CLI 経由
                let product = detect_product(&self.config, parsed.as_ref(), &stdout);

                let (is_supported, supports_import_block) = evaluate_support(&version_str, product);

                Ok(TerraformVersion {
                    version: version_str,
                    available: true,
                    product,
                    is_supported,
                    supports_import_block,
                    binary,
                })
            }
            _ => Ok(TerraformVersion {
                version: String::new(),
                available: false,
                product: TerraformProduct::Unknown,
                is_supported: false,
                supports_import_block: false,
                binary,
            }),
        }
    }

    /// `terraform init` を実行
    pub fn init(&self, working_dir: &Path) -> Result<()> {
        let output = self
            .command()
            .current_dir(working_dir)
            .arg("init")
            .arg("-backend=false")
            .arg("-input=false")
            .output()?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow::anyhow!(
                "{} init failed: {}",
                self.config.binary_name,
                stderr
            ));
        }

        Ok(())
    }

    /// `terraform validate` を実行
    pub fn validate(&self, working_dir: &Path) -> Result<ValidationResult> {
        let output = self
            .command()
            .current_dir(working_dir)
            .arg("validate")
            .arg("-json")
            .output()?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        let result: serde_json::Value =
            serde_json::from_str(&stdout).unwrap_or_else(|_| serde_json::json!({"valid": false}));

        let valid = result
            .get("valid")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let mut errors = Vec::new();
        let mut warnings = Vec::new();

        if let Some(diagnostics) = result.get("diagnostics").and_then(|d| d.as_array()) {
            for diag in diagnostics {
                let severity = diag.get("severity").and_then(|s| s.as_str()).unwrap_or("");
                let summary = diag.get("summary").and_then(|s| s.as_str()).unwrap_or("");
                let detail = diag.get("detail").and_then(|s| s.as_str()).unwrap_or("");

                let message = if detail.is_empty() {
                    summary.to_string()
                } else {
                    format!("{}: {}", summary, detail)
                };

                match severity {
                    "error" => errors.push(message),
                    "warning" => warnings.push(message),
                    _ => {}
                }
            }
        }

        Ok(ValidationResult {
            valid,
            errors,
            warnings,
        })
    }

    /// `terraform fmt -check` を実行
    pub fn fmt_check(&self, working_dir: &Path) -> Result<FormatResult> {
        let output = self
            .command()
            .current_dir(working_dir)
            .arg("fmt")
            .arg("-check")
            .arg("-diff")
            .arg("-recursive")
            .output()?;

        let formatted = output.status.success();
        let diff = if !formatted {
            Some(String::from_utf8_lossy(&output.stdout).to_string())
        } else {
            None
        };

        // 変更が必要なファイルをリストアップ
        let files_changed: Vec<String> = if !formatted {
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .filter(|line| line.starts_with("---") || line.starts_with("+++"))
                .filter_map(|line| line.split_whitespace().nth(1).map(|s| s.to_string()))
                .collect()
        } else {
            vec![]
        };

        Ok(FormatResult {
            formatted,
            diff,
            files_changed,
        })
    }

    /// `terraform fmt` を実行（自動修正）
    pub fn fmt(&self, working_dir: &Path) -> Result<Vec<String>> {
        let output = self
            .command()
            .current_dir(working_dir)
            .arg("fmt")
            .arg("-recursive")
            .output()?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow::anyhow!(
                "{} fmt failed: {}",
                self.config.binary_name,
                stderr
            ));
        }

        let files_formatted: Vec<String> = String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect();

        Ok(files_formatted)
    }
}

/// バージョン文字列とプロダクト種別から `(is_supported, supports_import_block)` を判定する純粋関数
///
/// テスト容易性のため `version()` から切り出している。実バイナリ呼出を要せず、
/// 文字列パース失敗時には `(false, false)` を返す。
pub(crate) fn evaluate_support(version_str: &str, product: TerraformProduct) -> (bool, bool) {
    let parsed = semver::Version::parse(version_str).ok();
    let is_supported = match (&parsed, product.recommended_min_version()) {
        (Some(v), Some(min)) => v >= &min,
        _ => false,
    };
    let supports_import_block = match (&parsed, product.min_import_block_version()) {
        (Some(v), Some(min)) => v >= &min,
        _ => false,
    };
    (is_supported, supports_import_block)
}

/// プロダクト種別を推定する
fn detect_product(
    config: &TerraformCliConfig,
    json: Option<&serde_json::Value>,
    raw_stdout: &str,
) -> TerraformProduct {
    // 1. バイナリ名がヒントになる
    if config.is_opentofu() {
        return TerraformProduct::OpenTofu;
    }

    // 2. JSON 出力に OpenTofu 固有のキーがあるか確認
    if let Some(value) = json {
        // OpenTofu は "product"/"product_name" 等のキーを持つ場合がある
        if let Some(product) = value.get("product").and_then(|v| v.as_str()) {
            let lower = product.to_ascii_lowercase();
            if lower.contains("opentofu") || lower.contains("tofu") {
                return TerraformProduct::OpenTofu;
            }
            if lower.contains("terraform") {
                return TerraformProduct::Terraform;
            }
        }
        if let Some(name) = value.get("product_name").and_then(|v| v.as_str()) {
            let lower = name.to_ascii_lowercase();
            if lower.contains("opentofu") || lower.contains("tofu") {
                return TerraformProduct::OpenTofu;
            }
            if lower.contains("terraform") {
                return TerraformProduct::Terraform;
            }
        }
    }

    // 3. 生出力に OpenTofu の文字列が含まれているか
    let lower = raw_stdout.to_ascii_lowercase();
    if lower.contains("opentofu") {
        return TerraformProduct::OpenTofu;
    }

    // 4. デフォルト: Terraform とみなす
    TerraformProduct::Terraform
}

/// テスト用: `terraform` が PATH にあり実行可能か
#[cfg(test)]
pub(crate) fn terraform_cli_available() -> bool {
    Command::new("terraform")
        .args(["version", "-json"])
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::Write;
    use tempfile::TempDir;

    fn default_cli() -> TerraformCli {
        TerraformCli::default()
    }

    #[test]
    fn detect_product_from_binary_name() {
        let cfg = TerraformCliConfig::with_binary_name("tofu");
        assert_eq!(detect_product(&cfg, None, ""), TerraformProduct::OpenTofu);
    }

    #[test]
    fn detect_product_from_raw_stdout() {
        let cfg = TerraformCliConfig::default();
        let raw = "OpenTofu v1.7.2";
        assert_eq!(detect_product(&cfg, None, raw), TerraformProduct::OpenTofu);
    }

    #[test]
    fn detect_product_defaults_to_terraform() {
        let cfg = TerraformCliConfig::default();
        assert_eq!(
            detect_product(&cfg, None, "terraform v1.7.2"),
            TerraformProduct::Terraform
        );
    }

    #[test]
    fn product_min_versions() {
        assert_eq!(
            TerraformProduct::Terraform.recommended_min_version(),
            Some(semver::Version::new(1, 5, 0))
        );
        assert_eq!(
            TerraformProduct::OpenTofu.recommended_min_version(),
            Some(semver::Version::new(1, 6, 0))
        );
        assert!(TerraformProduct::Unknown
            .recommended_min_version()
            .is_none());
    }

    #[test]
    fn product_min_import_block_versions() {
        assert_eq!(
            TerraformProduct::Terraform.min_import_block_version(),
            Some(semver::Version::new(1, 5, 0))
        );
        assert_eq!(
            TerraformProduct::OpenTofu.min_import_block_version(),
            Some(semver::Version::new(1, 6, 0))
        );
        assert!(TerraformProduct::Unknown
            .min_import_block_version()
            .is_none());
    }

    #[test]
    fn detect_product_from_json_product_key_opentofu() {
        let cfg = TerraformCliConfig::default();
        let json = serde_json::json!({"product": "OpenTofu"});
        assert_eq!(
            detect_product(&cfg, Some(&json), ""),
            TerraformProduct::OpenTofu
        );
    }

    #[test]
    fn detect_product_from_json_product_key_terraform() {
        let cfg = TerraformCliConfig::default();
        let json = serde_json::json!({"product": "Terraform"});
        assert_eq!(
            detect_product(&cfg, Some(&json), ""),
            TerraformProduct::Terraform
        );
    }

    #[test]
    fn detect_product_from_product_name_field() {
        let cfg = TerraformCliConfig::default();
        let json = serde_json::json!({"product_name": "OpenTofu CLI"});
        assert_eq!(
            detect_product(&cfg, Some(&json), ""),
            TerraformProduct::OpenTofu
        );
    }

    #[test]
    fn detect_product_binary_overrides_json() {
        // バイナリ名が tofu なら、JSON 内容に関係なく OpenTofu と判定
        let cfg = TerraformCliConfig::with_binary_name("tofu");
        let json = serde_json::json!({"product": "Terraform"});
        assert_eq!(
            detect_product(&cfg, Some(&json), ""),
            TerraformProduct::OpenTofu
        );
    }

    #[test]
    fn evaluate_support_terraform_at_min_version() {
        // Terraform 1.5.0 ちょうどはサポート対象 (>=1.5.0)
        let (supported, import_block) = evaluate_support("1.5.0", TerraformProduct::Terraform);
        assert!(supported);
        assert!(import_block);
    }

    #[test]
    fn evaluate_support_terraform_below_min_version() {
        let (supported, import_block) = evaluate_support("1.4.99", TerraformProduct::Terraform);
        assert!(!supported);
        assert!(!import_block);
    }

    #[test]
    fn evaluate_support_terraform_well_above_min() {
        let (supported, import_block) = evaluate_support("1.7.2", TerraformProduct::Terraform);
        assert!(supported);
        assert!(import_block);
    }

    #[test]
    fn evaluate_support_opentofu_at_min_version() {
        // OpenTofu 1.6.0 はサポート対象、import block も対応
        let (supported, import_block) = evaluate_support("1.6.0", TerraformProduct::OpenTofu);
        assert!(supported);
        assert!(import_block);
    }

    #[test]
    fn evaluate_support_opentofu_below_min_version() {
        // OpenTofu 1.5.0 は推奨未満（min は 1.6.0）
        let (supported, import_block) = evaluate_support("1.5.0", TerraformProduct::OpenTofu);
        assert!(!supported);
        assert!(!import_block);
    }

    #[test]
    fn evaluate_support_unknown_product_never_supported() {
        // Unknown 製品は常に false
        let (supported, import_block) = evaluate_support("9.9.9", TerraformProduct::Unknown);
        assert!(!supported);
        assert!(!import_block);
    }

    #[test]
    fn evaluate_support_invalid_version_string() {
        // semver パース失敗 → (false, false)
        let (supported, import_block) = evaluate_support("invalid", TerraformProduct::Terraform);
        assert!(!supported);
        assert!(!import_block);
    }

    #[test]
    fn evaluate_support_empty_version_string() {
        let (supported, import_block) = evaluate_support("", TerraformProduct::Terraform);
        assert!(!supported);
        assert!(!import_block);
    }

    #[test]
    fn test_terraform_version() {
        if !terraform_cli_available() {
            eprintln!("terraform CLI not available, skipping test_terraform_version");
            return;
        }
        let cli = default_cli();
        let result = cli.version();
        assert!(result.is_ok());
        let version_info = result.unwrap();
        assert!(version_info.available);
        assert!(!version_info.version.is_empty());
        assert_eq!(version_info.binary, "terraform");
        println!(
            "Terraform version: {} (product: {:?})",
            version_info.version, version_info.product
        );
    }

    #[test]
    fn test_terraform_init_with_valid_config() {
        if !terraform_cli_available() {
            eprintln!(
                "terraform CLI not available, skipping test_terraform_init_with_valid_config"
            );
            return;
        }
        let temp_dir = TempDir::new().unwrap();
        let temp_path = temp_dir.path();

        let config = r#"
terraform {
  required_version = ">= 1.0"
}
"#;
        let mut file = fs::File::create(temp_path.join("main.tf")).unwrap();
        file.write_all(config.as_bytes()).unwrap();

        let cli = default_cli();
        let result = cli.init(temp_path);
        assert!(result.is_ok());
    }

    #[test]
    fn test_terraform_validate_valid_config() {
        if !terraform_cli_available() {
            eprintln!("terraform CLI not available, skipping test_terraform_validate_valid_config");
            return;
        }
        let temp_dir = TempDir::new().unwrap();
        let temp_path = temp_dir.path();

        let config = r#"
terraform {
  required_version = ">= 1.0"
}

resource "null_resource" "test" {
  triggers = {
    always_run = timestamp()
  }
}
"#;
        let mut file = fs::File::create(temp_path.join("main.tf")).unwrap();
        file.write_all(config.as_bytes()).unwrap();

        let cli = default_cli();
        cli.init(temp_path).unwrap();

        let result = cli.validate(temp_path);
        assert!(result.is_ok());
        let validation_result = result.unwrap();
        assert!(validation_result.valid);
        assert_eq!(validation_result.errors.len(), 0);
    }

    #[test]
    fn test_terraform_validate_invalid_config() {
        if !terraform_cli_available() {
            eprintln!(
                "terraform CLI not available, skipping test_terraform_validate_invalid_config"
            );
            return;
        }
        let temp_dir = TempDir::new().unwrap();
        let temp_path = temp_dir.path();

        let config = r#"
resource "null_resource" "test" {
  invalid_block {
    # This is intentionally invalid
  }
"#;
        let mut file = fs::File::create(temp_path.join("main.tf")).unwrap();
        file.write_all(config.as_bytes()).unwrap();

        let cli = default_cli();
        let _ = cli.init(temp_path);

        let result = cli.validate(temp_path);
        assert!(result.is_ok());
        let validation_result = result.unwrap();
        assert!(!validation_result.valid);
        assert!(!validation_result.errors.is_empty());
    }

    #[test]
    fn test_terraform_fmt_check_formatted() {
        if !terraform_cli_available() {
            eprintln!("terraform CLI not available, skipping test_terraform_fmt_check_formatted");
            return;
        }
        let temp_dir = TempDir::new().unwrap();
        let temp_path = temp_dir.path();

        let config = r#"resource "null_resource" "test" {
  triggers = {
    always_run = timestamp()
  }
}
"#;
        let mut file = fs::File::create(temp_path.join("main.tf")).unwrap();
        file.write_all(config.as_bytes()).unwrap();

        let cli = default_cli();
        let result = cli.fmt_check(temp_path);
        assert!(result.is_ok());
        let format_result = result.unwrap();
        assert!(format_result.formatted);
        assert!(format_result.diff.is_none());
        assert_eq!(format_result.files_changed.len(), 0);
    }

    #[test]
    fn test_terraform_fmt_check_unformatted() {
        if !terraform_cli_available() {
            eprintln!("terraform CLI not available, skipping test_terraform_fmt_check_unformatted");
            return;
        }
        let temp_dir = TempDir::new().unwrap();
        let temp_path = temp_dir.path();

        let config = r#"resource "null_resource" "test" {
triggers = {
always_run = timestamp()
}
}
"#;
        let mut file = fs::File::create(temp_path.join("main.tf")).unwrap();
        file.write_all(config.as_bytes()).unwrap();

        let cli = default_cli();
        let result = cli.fmt_check(temp_path);
        assert!(result.is_ok());
        let format_result = result.unwrap();
        assert!(!format_result.formatted);
        assert!(format_result.diff.is_some());
    }

    #[test]
    fn test_terraform_fmt_auto_format() {
        if !terraform_cli_available() {
            eprintln!("terraform CLI not available, skipping test_terraform_fmt_auto_format");
            return;
        }
        let temp_dir = TempDir::new().unwrap();
        let temp_path = temp_dir.path();

        let config = r#"resource "null_resource" "test" {
triggers = {
always_run = timestamp()
}
}
"#;
        let mut file = fs::File::create(temp_path.join("main.tf")).unwrap();
        file.write_all(config.as_bytes()).unwrap();

        let cli = default_cli();
        let result = cli.fmt(temp_path);
        assert!(result.is_ok());
        let files_formatted = result.unwrap();
        assert_eq!(files_formatted.len(), 1);
        assert!(files_formatted[0].contains("main.tf"));

        let check_result = cli.fmt_check(temp_path);
        assert!(check_result.is_ok());
        let format_result = check_result.unwrap();
        assert!(format_result.formatted);
    }
}
