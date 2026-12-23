//! Secrets Manager クライアント操作の抽象化トレイト

use anyhow::Result;
use async_trait::async_trait;
use std::collections::HashMap;

/// Secrets Manager シークレット情報
#[derive(Debug, Clone)]
pub struct SecretInfo {
    pub name: String,
    pub arn: String,
    pub description: Option<String>,
    pub kms_key_id: Option<String>,
    pub rotation_enabled: bool,
    pub rotation_lambda_arn: Option<String>,
    pub last_rotated_date: Option<String>,
    pub tags: HashMap<String, String>,
}

/// Secrets Manager クライアント操作を抽象化するトレイト
#[async_trait]
pub trait SecretsManagerClientOps: Send + Sync {
    /// シークレット一覧を取得
    async fn list_secrets(&self) -> Result<Vec<SecretInfo>>;
}

#[cfg(test)]
pub mod mock {
    use super::*;
    use mockall::mock;

    mock! {
        pub SecretsManagerClient {}

        #[async_trait]
        impl SecretsManagerClientOps for SecretsManagerClient {
            async fn list_secrets(&self) -> Result<Vec<SecretInfo>>;
        }
    }
}
