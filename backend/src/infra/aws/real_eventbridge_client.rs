//! AWS SDK EventBridgeクライアントの本番実装

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use aws_sdk_eventbridge::Client as EventBridgeClient;
use std::collections::HashMap;

use super::eventbridge_client_trait::{EventBridgeClientOps, RuleInfo, TargetInfo};

/// AWS SDK EventBridgeクライアントをラップした本番実装
pub struct RealEventBridgeClient {
    client: EventBridgeClient,
}

impl RealEventBridgeClient {
    pub fn new(client: EventBridgeClient) -> Self {
        Self { client }
    }
}

#[async_trait]
impl EventBridgeClientOps for RealEventBridgeClient {
    async fn list_rules(&self) -> Result<Vec<RuleInfo>> {
        let mut rules = Vec::new();
        let mut next_token: Option<String> = None;

        loop {
            let mut req = self.client.list_rules();
            if let Some(token) = &next_token {
                req = req.next_token(token);
            }
            let output = req
                .send()
                .await
                .map_err(|e| anyhow!("Failed to list EventBridge rules: {}", e))?;

            for rule in output.rules() {
                let name = rule.name().unwrap_or_default().to_string();

                // Fetch tags for each rule
                let tags = if let Some(arn) = rule.arn() {
                    match self
                        .client
                        .list_tags_for_resource()
                        .resource_arn(arn)
                        .send()
                        .await
                    {
                        Ok(tag_output) => tag_output
                            .tags()
                            .iter()
                            .map(|t| (t.key().to_string(), t.value().to_string()))
                            .collect(),
                        Err(_) => HashMap::new(),
                    }
                } else {
                    HashMap::new()
                };

                rules.push(RuleInfo {
                    name,
                    arn: rule.arn().unwrap_or_default().to_string(),
                    event_bus_name: rule.event_bus_name().map(|s| s.to_string()),
                    state: rule.state().map(|s| s.as_str().to_string()),
                    schedule_expression: rule.schedule_expression().map(|s| s.to_string()),
                    event_pattern: rule.event_pattern().map(|s| s.to_string()),
                    description: rule.description().map(|s| s.to_string()),
                    tags,
                });
            }

            next_token = output.next_token().map(|s| s.to_string());
            if next_token.is_none() {
                break;
            }
        }

        Ok(rules)
    }

    async fn list_targets_by_rule(&self, rule_name: &str) -> Result<Vec<TargetInfo>> {
        let mut targets = Vec::new();
        let mut next_token: Option<String> = None;

        loop {
            let mut req = self.client.list_targets_by_rule().rule(rule_name);
            if let Some(token) = &next_token {
                req = req.next_token(token);
            }
            let output = req
                .send()
                .await
                .map_err(|e| anyhow!("Failed to list targets for rule {}: {}", rule_name, e))?;

            for target in output.targets() {
                targets.push(TargetInfo {
                    rule_name: rule_name.to_string(),
                    target_id: target.id().to_string(),
                    arn: target.arn().to_string(),
                    input: target.input().map(|s| s.to_string()),
                    input_path: target.input_path().map(|s| s.to_string()),
                    role_arn: target.role_arn().map(|s| s.to_string()),
                });
            }

            next_token = output.next_token().map(|s| s.to_string());
            if next_token.is_none() {
                break;
            }
        }

        Ok(targets)
    }
}
