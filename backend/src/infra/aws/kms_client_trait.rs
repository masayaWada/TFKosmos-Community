//! KMSクライアント操作の抽象化トレイト

use anyhow::Result;
use async_trait::async_trait;
use std::collections::HashMap;

/// KMSキー情報（list_keys の結果）
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct KmsKeyInfo {
    pub key_id: String,
    pub key_arn: String,
}

/// KMSキー詳細情報（describe_key の結果）
#[derive(Debug, Clone)]
pub struct KmsKeyDetail {
    pub key_id: String,
    pub key_arn: String,
    pub description: Option<String>,
    pub key_state: Option<String>,
    pub key_usage: Option<String>,
    pub origin: Option<String>,
    pub key_manager: Option<String>,
    pub customer_master_key_spec: Option<String>,
    pub tags: HashMap<String, String>,
}

/// KMSエイリアス情報
#[derive(Debug, Clone)]
pub struct KmsAliasInfo {
    pub alias_name: String,
    pub alias_arn: String,
    pub target_key_id: Option<String>,
}

/// KMSクライアント操作を抽象化するトレイト
#[async_trait]
pub trait KmsClientOps: Send + Sync {
    /// KMSキー一覧を取得
    async fn list_keys(&self) -> Result<Vec<KmsKeyInfo>>;

    /// キーの詳細情報を取得
    async fn describe_key(&self, key_id: &str) -> Result<KmsKeyDetail>;

    /// KMSエイリアス一覧を取得
    async fn list_aliases(&self) -> Result<Vec<KmsAliasInfo>>;
}

#[cfg(test)]
pub mod mock {
    use super::*;
    use mockall::mock;

    mock! {
        pub KmsClient {}

        #[async_trait]
        impl KmsClientOps for KmsClient {
            async fn list_keys(&self) -> Result<Vec<KmsKeyInfo>>;
            async fn describe_key(&self, key_id: &str) -> Result<KmsKeyDetail>;
            async fn list_aliases(&self) -> Result<Vec<KmsAliasInfo>>;
        }
    }
}
