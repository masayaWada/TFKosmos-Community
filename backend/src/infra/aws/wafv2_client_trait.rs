//! WAFv2クライアント操作の抽象化トレイト

use anyhow::Result;
use async_trait::async_trait;
use std::collections::HashMap;

/// WAFv2 Web ACL情報
#[derive(Debug, Clone)]
pub struct WebAclInfo {
    pub id: String,
    pub name: String,
    pub arn: String,
    pub description: Option<String>,
    pub scope: String,
    pub capacity: Option<i64>,
    pub rules: Vec<serde_json::Value>,
    pub tags: HashMap<String, String>,
}

/// WAFv2 Rule Group情報
#[derive(Debug, Clone)]
pub struct RuleGroupInfo {
    pub id: String,
    pub name: String,
    pub arn: String,
    pub description: Option<String>,
    pub scope: String,
    pub capacity: Option<i64>,
    pub tags: HashMap<String, String>,
}

/// WAFv2クライアント操作を抽象化するトレイト
#[async_trait]
pub trait WafV2ClientOps: Send + Sync {
    /// 指定スコープのWeb ACL一覧を取得
    async fn list_web_acls(&self, scope: &str) -> Result<Vec<WebAclInfo>>;

    /// 指定スコープのRule Group一覧を取得
    async fn list_rule_groups(&self, scope: &str) -> Result<Vec<RuleGroupInfo>>;
}

#[cfg(test)]
pub mod mock {
    use super::*;
    use mockall::mock;

    mock! {
        pub WafV2Client {}

        #[async_trait]
        impl WafV2ClientOps for WafV2Client {
            async fn list_web_acls(&self, scope: &str) -> Result<Vec<WebAclInfo>>;
            async fn list_rule_groups(&self, scope: &str) -> Result<Vec<RuleGroupInfo>>;
        }
    }
}
