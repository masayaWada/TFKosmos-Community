//! AWS EventBridgeスキャナー

use anyhow::Result;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tracing::{debug, info};

use crate::infra::aws::eventbridge_client_trait::EventBridgeClientOps;
use crate::models::ScanConfig;

/// AWS EventBridgeスキャナー
pub struct AwsEventBridgeScanner<C: EventBridgeClientOps> {
    config: ScanConfig,
    client: Arc<C>,
}

impl<C: EventBridgeClientOps> AwsEventBridgeScanner<C> {
    pub fn new(config: ScanConfig, client: Arc<C>) -> Self {
        Self { config, client }
    }

    #[cfg(test)]
    pub fn new_with_client(config: ScanConfig, client: C) -> Self {
        Self {
            config,
            client: Arc::new(client),
        }
    }

    /// EventBridgeリソースをスキャンし結果をresultsに追加
    pub async fn scan_into(
        &self,
        results: &mut serde_json::Map<String, Value>,
        progress_callback: &(dyn Fn(u32, String) + Send + Sync),
        completed_targets: &AtomicUsize,
        total_targets: usize,
    ) -> Result<()> {
        let scan_targets = &self.config.scan_targets;

        // EventBridge Rules
        if scan_targets
            .get("eventbridge_rules")
            .copied()
            .unwrap_or(false)
        {
            debug!("EventBridge Rulesのスキャンを開始");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                "EventBridge Rulesのスキャン中...".to_string(),
            );
            let rules = self.scan_rules().await?;
            let count = rules.len();
            results.insert("eventbridge_rules".to_string(), Value::Array(rules));
            completed_targets.fetch_add(1, Ordering::Relaxed);
            debug!(count, "EventBridge Rulesのスキャン完了");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                format!("EventBridge Rulesのスキャン完了: {}件", count),
            );
        } else {
            results.insert("eventbridge_rules".to_string(), Value::Array(Vec::new()));
        }

        // EventBridge Targets
        if scan_targets
            .get("eventbridge_targets")
            .copied()
            .unwrap_or(false)
        {
            debug!("EventBridge Targetsのスキャンを開始");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                "EventBridge Targetsのスキャン中...".to_string(),
            );
            let targets = self.scan_targets().await?;
            let count = targets.len();
            results.insert("eventbridge_targets".to_string(), Value::Array(targets));
            completed_targets.fetch_add(1, Ordering::Relaxed);
            debug!(count, "EventBridge Targetsのスキャン完了");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                format!("EventBridge Targetsのスキャン完了: {}件", count),
            );
        } else {
            results.insert("eventbridge_targets".to_string(), Value::Array(Vec::new()));
        }

        Ok(())
    }

    async fn scan_rules(&self) -> Result<Vec<Value>> {
        let rules_info = self.client.list_rules().await?;
        let mut rules = Vec::new();

        for rule in rules_info {
            if !self.apply_name_filter(&rule.name) {
                continue;
            }

            let mut rule_json = json!({
                "name": rule.name,
                "arn": rule.arn,
            });

            if let Some(event_bus_name) = &rule.event_bus_name {
                rule_json["event_bus_name"] = json!(event_bus_name);
            }
            if let Some(state) = &rule.state {
                rule_json["state"] = json!(state);
            }
            if let Some(schedule) = &rule.schedule_expression {
                rule_json["schedule_expression"] = json!(schedule);
            }
            if let Some(pattern) = &rule.event_pattern {
                rule_json["event_pattern"] = json!(pattern);
            }
            if let Some(desc) = &rule.description {
                rule_json["description"] = json!(desc);
            }
            if !rule.tags.is_empty() {
                rule_json["tags"] = json!(rule.tags);
            }

            rules.push(rule_json);
        }

        info!(count = rules.len(), "EventBridgeルールスキャン完了");
        Ok(rules)
    }

    async fn scan_targets(&self) -> Result<Vec<Value>> {
        // First list all rules to get targets for each
        let rules_info = self.client.list_rules().await?;
        let mut all_targets = Vec::new();

        for rule in &rules_info {
            if !self.apply_name_filter(&rule.name) {
                continue;
            }

            let targets_info = self.client.list_targets_by_rule(&rule.name).await?;
            for target in targets_info {
                let mut target_json = json!({
                    "rule_name": target.rule_name,
                    "target_id": target.target_id,
                    "arn": target.arn,
                });

                if let Some(input) = &target.input {
                    target_json["input"] = json!(input);
                }
                if let Some(input_path) = &target.input_path {
                    target_json["input_path"] = json!(input_path);
                }
                if let Some(role_arn) = &target.role_arn {
                    target_json["role_arn"] = json!(role_arn);
                }

                all_targets.push(target_json);
            }
        }

        info!(
            count = all_targets.len(),
            "EventBridgeターゲットスキャン完了"
        );
        Ok(all_targets)
    }

    fn apply_name_filter(&self, name: &str) -> bool {
        if let Some(prefix) = self.config.filters.get("name_prefix") {
            name.starts_with(prefix)
        } else {
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infra::aws::eventbridge_client_trait::mock::MockEventBridgeClient;
    use crate::infra::aws::eventbridge_client_trait::{RuleInfo, TargetInfo};
    use std::collections::HashMap;

    fn make_test_config(targets: Vec<&str>) -> ScanConfig {
        let mut scan_targets = HashMap::new();
        for t in targets {
            scan_targets.insert(t.to_string(), true);
        }
        ScanConfig {
            provider: "aws".to_string(),
            account_id: None,
            profile: None,
            assume_role_arn: None,
            assume_role_session_name: None,
            subscription_id: None,
            tenant_id: None,
            auth_method: None,
            service_principal_config: None,
            scope_type: None,
            scope_value: None,
            scan_targets,
            filters: HashMap::new(),
            include_tags: true,
            multi_account: None,
        }
    }

    #[tokio::test]
    async fn test_scan_rules() {
        let mut mock = MockEventBridgeClient::new();
        mock.expect_list_rules().returning(|| {
            Ok(vec![RuleInfo {
                name: "my-rule".to_string(),
                arn: "arn:aws:events:ap-northeast-1:123456789012:rule/my-rule".to_string(),
                event_bus_name: Some("default".to_string()),
                state: Some("ENABLED".to_string()),
                schedule_expression: Some("rate(5 minutes)".to_string()),
                event_pattern: None,
                description: Some("Test rule".to_string()),
                tags: HashMap::new(),
            }])
        });

        let config = make_test_config(vec!["eventbridge_rules"]);
        let scanner = AwsEventBridgeScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let rules = results
            .get("eventbridge_rules")
            .unwrap()
            .as_array()
            .unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0]["name"], "my-rule");
        assert_eq!(rules[0]["state"], "ENABLED");
        assert_eq!(rules[0]["schedule_expression"], "rate(5 minutes)");
    }

    #[tokio::test]
    async fn test_scan_targets() {
        let mut mock = MockEventBridgeClient::new();
        mock.expect_list_rules().returning(|| {
            Ok(vec![RuleInfo {
                name: "my-rule".to_string(),
                arn: "arn:aws:events:ap-northeast-1:123456789012:rule/my-rule".to_string(),
                event_bus_name: Some("default".to_string()),
                state: Some("ENABLED".to_string()),
                schedule_expression: None,
                event_pattern: None,
                description: None,
                tags: HashMap::new(),
            }])
        });
        mock.expect_list_targets_by_rule().returning(|_| {
            Ok(vec![TargetInfo {
                rule_name: "my-rule".to_string(),
                target_id: "target-1".to_string(),
                arn: "arn:aws:lambda:ap-northeast-1:123456789012:function:my-func".to_string(),
                input: None,
                input_path: None,
                role_arn: Some("arn:aws:iam::123456789012:role/events-role".to_string()),
            }])
        });

        let config = make_test_config(vec!["eventbridge_targets"]);
        let scanner = AwsEventBridgeScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let targets = results
            .get("eventbridge_targets")
            .unwrap()
            .as_array()
            .unwrap();
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0]["rule_name"], "my-rule");
        assert_eq!(targets[0]["target_id"], "target-1");
        assert_eq!(
            targets[0]["role_arn"],
            "arn:aws:iam::123456789012:role/events-role"
        );
    }

    #[tokio::test]
    async fn test_disabled_targets_return_empty() {
        let mock = MockEventBridgeClient::new();
        let config = make_test_config(vec![]);
        let scanner = AwsEventBridgeScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        assert!(results
            .get("eventbridge_rules")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
        assert!(results
            .get("eventbridge_targets")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
    }

    #[tokio::test]
    async fn test_name_prefix_filter() {
        let mut mock = MockEventBridgeClient::new();
        mock.expect_list_rules().returning(|| {
            Ok(vec![
                RuleInfo {
                    name: "prod-rule".to_string(),
                    arn: "arn:aws:events:ap-northeast-1:123456789012:rule/prod-rule".to_string(),
                    event_bus_name: None,
                    state: Some("ENABLED".to_string()),
                    schedule_expression: None,
                    event_pattern: None,
                    description: None,
                    tags: HashMap::new(),
                },
                RuleInfo {
                    name: "dev-rule".to_string(),
                    arn: "arn:aws:events:ap-northeast-1:123456789012:rule/dev-rule".to_string(),
                    event_bus_name: None,
                    state: Some("ENABLED".to_string()),
                    schedule_expression: None,
                    event_pattern: None,
                    description: None,
                    tags: HashMap::new(),
                },
            ])
        });

        let mut config = make_test_config(vec!["eventbridge_rules"]);
        config
            .filters
            .insert("name_prefix".to_string(), "prod".to_string());
        let scanner = AwsEventBridgeScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let rules = results
            .get("eventbridge_rules")
            .unwrap()
            .as_array()
            .unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0]["name"], "prod-rule");
    }
}
