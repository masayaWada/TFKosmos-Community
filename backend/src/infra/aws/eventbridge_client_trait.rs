//! EventBridgeクライアント操作の抽象化トレイト

use anyhow::Result;
use async_trait::async_trait;
use std::collections::HashMap;

/// EventBridgeルール情報
#[derive(Debug, Clone)]
pub struct RuleInfo {
    pub name: String,
    pub arn: String,
    pub event_bus_name: Option<String>,
    pub state: Option<String>,
    pub schedule_expression: Option<String>,
    pub event_pattern: Option<String>,
    pub description: Option<String>,
    pub tags: HashMap<String, String>,
}

/// EventBridgeターゲット情報
#[derive(Debug, Clone)]
pub struct TargetInfo {
    pub rule_name: String,
    pub target_id: String,
    pub arn: String,
    pub input: Option<String>,
    pub input_path: Option<String>,
    pub role_arn: Option<String>,
}

/// EventBridgeクライアント操作を抽象化するトレイト
#[async_trait]
pub trait EventBridgeClientOps: Send + Sync {
    /// EventBridgeルール一覧を取得
    async fn list_rules(&self) -> Result<Vec<RuleInfo>>;

    /// 指定ルールのターゲット一覧を取得
    async fn list_targets_by_rule(&self, rule_name: &str) -> Result<Vec<TargetInfo>>;
}

#[cfg(test)]
pub mod mock {
    use super::*;
    use mockall::mock;

    mock! {
        pub EventBridgeClient {}

        #[async_trait]
        impl EventBridgeClientOps for EventBridgeClient {
            async fn list_rules(&self) -> Result<Vec<RuleInfo>>;
            async fn list_targets_by_rule(&self, rule_name: &str) -> Result<Vec<TargetInfo>>;
        }
    }
}
