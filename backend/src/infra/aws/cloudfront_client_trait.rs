//! CloudFrontクライアント操作の抽象化トレイト

use anyhow::Result;
use async_trait::async_trait;
use std::collections::HashMap;

/// CloudFrontディストリビューション情報
#[derive(Debug, Clone)]
pub struct DistributionInfo {
    pub id: String,
    pub arn: String,
    pub domain_name: String,
    pub status: String,
    pub comment: String,
    pub enabled: bool,
    pub default_root_object: String,
    pub price_class: String,
    pub web_acl_id: String,
    pub origins: Vec<OriginInfo>,
    pub aliases: Vec<String>,
    pub tags: HashMap<String, String>,
}

/// CloudFrontオリジン情報
#[derive(Debug, Clone)]
pub struct OriginInfo {
    pub id: String,
    pub domain_name: String,
    pub origin_path: String,
}

/// CloudFrontクライアント操作を抽象化するトレイト
#[async_trait]
pub trait CloudFrontClientOps: Send + Sync {
    /// CloudFrontディストリビューション一覧を取得
    async fn list_distributions(&self) -> Result<Vec<DistributionInfo>>;
}

#[cfg(test)]
pub mod mock {
    use super::*;
    use mockall::mock;

    mock! {
        pub CloudFrontClient {}

        #[async_trait]
        impl CloudFrontClientOps for CloudFrontClient {
            async fn list_distributions(&self) -> Result<Vec<DistributionInfo>>;
        }
    }
}
