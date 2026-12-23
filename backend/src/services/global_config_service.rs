#![allow(dead_code)]
//! グローバル設定（per-machine）の永続化サービス
//!
//! `~/.tfkosmos/config.json` にユーザー設定を保存・読み込みする。
//! 現状は Terraform / OpenTofu バイナリ設定のみだが、将来的に
//! 他の per-machine 設定もここに集約する想定。

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::infra::terraform::cli_config::TerraformCliConfig;

/// グローバル設定（per-machine, persistent）
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GlobalConfig {
    #[serde(default)]
    pub terraform: TerraformCliConfig,
}

/// `~/.tfkosmos/config.json` を管理するサービス
pub struct GlobalConfigService {
    storage_path: PathBuf,
    cache: Arc<RwLock<GlobalConfig>>,
}

impl GlobalConfigService {
    /// デフォルトの保存先（`~/.tfkosmos/config.json`）で構築
    pub fn with_default_path() -> Result<Self> {
        let dir = dirs::home_dir()
            .map(|h| h.join(".tfkosmos"))
            .ok_or_else(|| anyhow::anyhow!("ホームディレクトリが解決できません"))?;
        Ok(Self::with_path(dir.join("config.json")))
    }

    /// 任意の保存先で構築
    pub fn with_path(storage_path: PathBuf) -> Self {
        Self {
            storage_path,
            cache: Arc::new(RwLock::new(GlobalConfig::default())),
        }
    }

    /// 保存先パスを取得
    pub fn storage_path(&self) -> &PathBuf {
        &self.storage_path
    }

    /// ファイルから読み込み、キャッシュを更新する
    pub async fn load(&self) -> Result<GlobalConfig> {
        let config = if self.storage_path.exists() {
            let content = fs::read_to_string(&self.storage_path).with_context(|| {
                format!("グローバル設定の読み込みに失敗: {:?}", self.storage_path)
            })?;
            serde_json::from_str::<GlobalConfig>(&content).with_context(|| {
                format!(
                    "グローバル設定 JSON のパースに失敗: {:?}",
                    self.storage_path
                )
            })?
        } else {
            GlobalConfig::default()
        };
        *self.cache.write().await = config.clone();
        Ok(config)
    }

    /// 現在のキャッシュ済みグローバル設定を取得する
    pub async fn current(&self) -> GlobalConfig {
        self.cache.read().await.clone()
    }

    /// 設定を更新してファイルに保存する
    pub async fn save(&self, config: GlobalConfig) -> Result<GlobalConfig> {
        if let Some(parent) = self.storage_path.parent() {
            if !parent.exists() {
                fs::create_dir_all(parent)
                    .with_context(|| format!("ディレクトリ作成に失敗: {:?}", parent))?;
            }
        }

        let json =
            serde_json::to_string_pretty(&config).context("グローバル設定のシリアライズに失敗")?;
        fs::write(&self.storage_path, json)
            .with_context(|| format!("グローバル設定の書き込みに失敗: {:?}", self.storage_path))?;

        *self.cache.write().await = config.clone();
        tracing::info!(path = ?self.storage_path, "グローバル設定を保存しました");
        Ok(config)
    }

    /// Terraform CLI 設定のみを取得
    pub async fn terraform_cli_config(&self) -> TerraformCliConfig {
        self.cache.read().await.terraform.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn fixture() -> (TempDir, GlobalConfigService) {
        let dir = TempDir::new().unwrap();
        let service = GlobalConfigService::with_path(dir.path().join("config.json"));
        (dir, service)
    }

    #[tokio::test]
    async fn load_returns_default_when_missing() {
        let (_dir, service) = fixture();
        let cfg = service.load().await.unwrap();
        assert_eq!(cfg.terraform.binary_name, "terraform");
    }

    #[tokio::test]
    async fn save_then_load_round_trip() {
        let (_dir, service) = fixture();
        let mut cfg = GlobalConfig::default();
        cfg.terraform.binary_name = "tofu".into();

        service.save(cfg.clone()).await.unwrap();

        // 同じ保存先で別インスタンスを作って読み込み
        let other = GlobalConfigService::with_path(service.storage_path().clone());
        let loaded = other.load().await.unwrap();
        assert_eq!(loaded.terraform.binary_name, "tofu");
    }

    #[tokio::test]
    async fn cache_updated_after_save() {
        let (_dir, service) = fixture();
        let mut cfg = GlobalConfig::default();
        cfg.terraform.binary_name = "tofu".into();
        service.save(cfg).await.unwrap();

        let current = service.current().await;
        assert_eq!(current.terraform.binary_name, "tofu");
    }
}
