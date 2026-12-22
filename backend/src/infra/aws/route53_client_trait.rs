//! Route53クライアント操作の抽象化トレイト

use anyhow::Result;
use async_trait::async_trait;
use std::collections::HashMap;

/// Route53ホステッドゾーン情報
#[derive(Debug, Clone)]
pub struct HostedZoneInfo {
    pub zone_id: String,
    pub name: String,
    pub comment: Option<String>,
    pub private_zone: bool,
    pub record_count: i64,
    pub tags: HashMap<String, String>,
}

/// Route53レコード情報
#[derive(Debug, Clone)]
pub struct RecordInfo {
    pub name: String,
    pub record_type: String,
    pub ttl: Option<i64>,
    pub records: Vec<String>,
    pub alias_target: Option<AliasTargetInfo>,
}

/// エイリアスターゲット情報
#[derive(Debug, Clone)]
pub struct AliasTargetInfo {
    pub hosted_zone_id: String,
    pub dns_name: String,
    pub evaluate_target_health: bool,
}

/// Route53クライアント操作を抽象化するトレイト
#[async_trait]
pub trait Route53ClientOps: Send + Sync {
    /// ホステッドゾーン一覧を取得
    async fn list_hosted_zones(&self) -> Result<Vec<HostedZoneInfo>>;

    /// 指定ゾーンのリソースレコード一覧を取得
    async fn list_resource_records(&self, zone_id: &str) -> Result<Vec<RecordInfo>>;
}

#[cfg(test)]
pub mod mock {
    use super::*;
    use mockall::mock;

    mock! {
        pub Route53Client {}

        #[async_trait]
        impl Route53ClientOps for Route53Client {
            async fn list_hosted_zones(&self) -> Result<Vec<HostedZoneInfo>>;
            async fn list_resource_records(&self, zone_id: &str) -> Result<Vec<RecordInfo>>;
        }
    }
}
