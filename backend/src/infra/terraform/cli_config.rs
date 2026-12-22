//! Terraform / OpenTofu CLI バイナリ設定の抽象化
//!
//! Terraform BSL 1.1 リスク対策として、バイナリ名を切り替え可能にするための
//! 設定構造体。デフォルトは `terraform`、自動検出時は `terraform` → `tofu` の
//! 順で PATH を検索する。
//!
//! 設定の優先度（呼び出し側で構築する想定）:
//! 1. CLI フラグ (`--terraform-binary`)
//! 2. 環境変数 (`TFKOSMOS_TERRAFORM_BINARY`)
//! 3. グローバル設定ファイル (`~/.tfkosmos/config.json`)
//! 4. PATH 自動検出（terraform → tofu）
//! 5. デフォルト `"terraform"`

#![allow(dead_code)]

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// 環境変数名: バイナリ指定
pub const ENV_TERRAFORM_BINARY: &str = "TFKOSMOS_TERRAFORM_BINARY";

/// デフォルトのバイナリ名
pub const DEFAULT_BINARY: &str = "terraform";

/// 自動検出時の探索順
const DETECTION_CANDIDATES: &[&str] = &["terraform", "tofu"];

/// Terraform / OpenTofu CLI のバイナリ設定
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TerraformCliConfig {
    /// バイナリ名（PATH 解決される。例: "terraform", "tofu"）
    pub binary_name: String,

    /// バイナリへの絶対パス（指定時はこちらが優先）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binary_path: Option<PathBuf>,
}

impl Default for TerraformCliConfig {
    fn default() -> Self {
        Self {
            binary_name: DEFAULT_BINARY.to_string(),
            binary_path: None,
        }
    }
}

impl TerraformCliConfig {
    /// 明示的なバイナリ名を指定して構築
    pub fn with_binary_name(name: impl Into<String>) -> Self {
        Self {
            binary_name: name.into(),
            binary_path: None,
        }
    }

    /// 環境変数 `TFKOSMOS_TERRAFORM_BINARY` から構築
    /// 未設定 / 空文字なら `None`
    pub fn from_env() -> Option<Self> {
        std::env::var(ENV_TERRAFORM_BINARY)
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(|value| {
                let trimmed = value.trim().to_string();
                let path = PathBuf::from(&trimmed);
                if path.is_absolute() {
                    Self {
                        binary_name: path
                            .file_name()
                            .and_then(|f| f.to_str())
                            .unwrap_or(DEFAULT_BINARY)
                            .to_string(),
                        binary_path: Some(path),
                    }
                } else {
                    Self {
                        binary_name: trimmed,
                        binary_path: None,
                    }
                }
            })
    }

    /// `terraform` → `tofu` の順で PATH 検索し、見つかった最初を採用。
    /// どちらも無い場合はデフォルト（`terraform`）にフォールバック。
    pub fn auto_detect() -> Self {
        for candidate in DETECTION_CANDIDATES {
            if which::which(candidate).is_ok() {
                return Self::with_binary_name(*candidate);
            }
        }
        Self::default()
    }

    /// 実行に使用するコマンド文字列を解決する。
    /// `binary_path` が指定されていればそちらを優先する。
    pub fn resolve_command(&self) -> String {
        if let Some(path) = &self.binary_path {
            path.to_string_lossy().to_string()
        } else {
            self.binary_name.clone()
        }
    }

    /// 設定が PATH 上で実行可能か検証する（実行はしない）
    pub fn validate(&self) -> Result<()> {
        if self.binary_name.trim().is_empty() {
            return Err(anyhow!("binary_name は空にできません"));
        }

        if let Some(path) = &self.binary_path {
            if !path.exists() {
                return Err(anyhow!(
                    "指定された binary_path が存在しません: {}",
                    path.display()
                ));
            }
            return Ok(());
        }

        which::which(&self.binary_name)
            .map_err(|e| anyhow!("PATH 上に '{}' が見つかりません: {}", self.binary_name, e))?;

        Ok(())
    }

    /// バイナリ名から OpenTofu を使用しているか推定
    pub fn is_opentofu(&self) -> bool {
        self.binary_name.eq_ignore_ascii_case("tofu")
            || self
                .binary_path
                .as_ref()
                .and_then(|p| p.file_name())
                .and_then(|f| f.to_str())
                .map(|n| n.eq_ignore_ascii_case("tofu"))
                .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// 環境変数を変更するテストを直列化するためのロック
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn default_uses_terraform() {
        let cfg = TerraformCliConfig::default();
        assert_eq!(cfg.binary_name, "terraform");
        assert!(cfg.binary_path.is_none());
        assert_eq!(cfg.resolve_command(), "terraform");
        assert!(!cfg.is_opentofu());
    }

    #[test]
    fn with_binary_name_sets_name() {
        let cfg = TerraformCliConfig::with_binary_name("tofu");
        assert_eq!(cfg.binary_name, "tofu");
        assert_eq!(cfg.resolve_command(), "tofu");
        assert!(cfg.is_opentofu());
    }

    #[test]
    fn binary_path_overrides_name_in_resolve() {
        let cfg = TerraformCliConfig {
            binary_name: "terraform".to_string(),
            binary_path: Some(PathBuf::from("/opt/tools/tofu")),
        };
        assert_eq!(cfg.resolve_command(), "/opt/tools/tofu");
        assert!(cfg.is_opentofu());
    }

    #[test]
    fn from_env_returns_none_when_unset() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::remove_var(ENV_TERRAFORM_BINARY);
        assert!(TerraformCliConfig::from_env().is_none());
    }

    #[test]
    fn from_env_with_relative_name() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var(ENV_TERRAFORM_BINARY, "tofu");
        let cfg = TerraformCliConfig::from_env().expect("env should produce config");
        assert_eq!(cfg.binary_name, "tofu");
        assert!(cfg.binary_path.is_none());
        std::env::remove_var(ENV_TERRAFORM_BINARY);
    }

    #[test]
    fn from_env_with_absolute_path() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let path = if cfg!(windows) {
            "C:\\opt\\tofu.exe"
        } else {
            "/opt/tofu"
        };
        std::env::set_var(ENV_TERRAFORM_BINARY, path);
        let cfg = TerraformCliConfig::from_env().expect("env should produce config");
        assert!(cfg.binary_path.is_some());
        assert_eq!(cfg.resolve_command(), path);
        std::env::remove_var(ENV_TERRAFORM_BINARY);
    }

    #[test]
    fn from_env_ignores_blank() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var(ENV_TERRAFORM_BINARY, "   ");
        assert!(TerraformCliConfig::from_env().is_none());
        std::env::remove_var(ENV_TERRAFORM_BINARY);
    }

    #[test]
    fn validate_rejects_empty_name() {
        let cfg = TerraformCliConfig {
            binary_name: String::new(),
            binary_path: None,
        };
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn validate_rejects_missing_path() {
        let cfg = TerraformCliConfig {
            binary_name: "terraform".to_string(),
            binary_path: Some(PathBuf::from("/definitely/not/here/tofu")),
        };
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn auto_detect_falls_back_to_default_when_path_empty() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let original_path = std::env::var_os("PATH");
        std::env::set_var("PATH", "");
        let cfg = TerraformCliConfig::auto_detect();
        assert_eq!(cfg.binary_name, DEFAULT_BINARY);
        assert!(cfg.binary_path.is_none());
        match original_path {
            Some(value) => std::env::set_var("PATH", value),
            None => std::env::remove_var("PATH"),
        }
    }

    #[test]
    fn auto_detect_returns_known_candidate_or_default() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let cfg = TerraformCliConfig::auto_detect();
        // 検出順 (terraform → tofu) のいずれか、または検出失敗時はデフォルト
        assert!(
            cfg.binary_name == "terraform" || cfg.binary_name == "tofu",
            "auto_detect returned unexpected binary_name: {}",
            cfg.binary_name
        );
    }

    #[test]
    fn is_opentofu_with_uppercase_path() {
        // 大文字 ASCII のファイル名 ("TOFU") は eq_ignore_ascii_case で "tofu" に一致
        let cfg = TerraformCliConfig {
            binary_name: "terraform".to_string(),
            binary_path: Some(PathBuf::from("/opt/TOFU")),
        };
        assert!(cfg.is_opentofu());
    }

    #[test]
    fn is_opentofu_returns_false_when_dir_contains_tofu_but_filename_differs() {
        // "tofu" がディレクトリ名にあっても、ファイル名が異なれば false
        let cfg = TerraformCliConfig {
            binary_name: "terraform".to_string(),
            binary_path: Some(PathBuf::from("/opt/tofu_tools/terraform")),
        };
        assert!(!cfg.is_opentofu());
    }

    #[test]
    fn serde_round_trip_terraform_default() {
        let cfg = TerraformCliConfig::default();
        let json = serde_json::to_string(&cfg).expect("serialize");
        // binary_path: None は skip_serializing_if で省略される
        assert!(!json.contains("binary_path"));
        assert!(json.contains("\"binary_name\":\"terraform\""));

        let parsed: TerraformCliConfig = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed.binary_name, "terraform");
        assert!(parsed.binary_path.is_none());
    }

    #[test]
    fn serde_round_trip_with_binary_path() {
        let cfg = TerraformCliConfig {
            binary_name: "tofu".to_string(),
            binary_path: Some(PathBuf::from("/opt/tofu")),
        };
        let json = serde_json::to_string(&cfg).expect("serialize");
        assert!(json.contains("binary_path"));
        let parsed: TerraformCliConfig = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed.binary_name, "tofu");
        assert_eq!(parsed.binary_path, Some(PathBuf::from("/opt/tofu")));
        assert!(parsed.is_opentofu());
    }

    #[test]
    fn serde_deserialize_without_binary_path_field() {
        // 旧フォーマット（binary_path フィールドなし）からの読み込み互換性
        let json = r#"{"binary_name":"tofu"}"#;
        let parsed: TerraformCliConfig = serde_json::from_str(json).expect("deserialize");
        assert_eq!(parsed.binary_name, "tofu");
        assert!(parsed.binary_path.is_none());
    }

    #[test]
    fn from_env_trims_surrounding_whitespace() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var(ENV_TERRAFORM_BINARY, "  tofu  ");
        let cfg = TerraformCliConfig::from_env().expect("env should produce config");
        assert_eq!(cfg.binary_name, "tofu");
        assert!(cfg.binary_path.is_none());
        std::env::remove_var(ENV_TERRAFORM_BINARY);
    }

    #[test]
    #[cfg(unix)]
    fn validate_passes_with_existing_binary_path() {
        // /bin/sh は通常 unix 系では存在する
        let cfg = TerraformCliConfig {
            binary_name: "sh".to_string(),
            binary_path: Some(PathBuf::from("/bin/sh")),
        };
        assert!(cfg.validate().is_ok());
    }
}
