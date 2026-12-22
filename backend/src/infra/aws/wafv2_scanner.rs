//! AWS WAFv2スキャナー

use anyhow::Result;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tracing::{debug, info};

use crate::infra::aws::wafv2_client_trait::WafV2ClientOps;
use crate::models::ScanConfig;

/// AWS WAFv2スキャナー
pub struct AwsWafV2Scanner<C: WafV2ClientOps> {
    config: ScanConfig,
    wafv2_client: Arc<C>,
}

impl<C: WafV2ClientOps> AwsWafV2Scanner<C> {
    pub fn new(config: ScanConfig, client: Arc<C>) -> Self {
        Self {
            config,
            wafv2_client: client,
        }
    }

    #[cfg(test)]
    pub fn new_with_client(config: ScanConfig, client: C) -> Self {
        Self {
            config,
            wafv2_client: Arc::new(client),
        }
    }

    /// WAFv2リソースをスキャンし結果をresultsに追加
    pub async fn scan_into(
        &self,
        results: &mut serde_json::Map<String, Value>,
        progress_callback: &(dyn Fn(u32, String) + Send + Sync),
        completed_targets: &AtomicUsize,
        total_targets: usize,
    ) -> Result<()> {
        let scan_targets = &self.config.scan_targets;

        // WAF Web ACLs
        if scan_targets.get("waf_web_acls").copied().unwrap_or(false) {
            debug!("WAFv2 Web ACLsのスキャンを開始");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                "WAFv2 Web ACLsのスキャン中...".to_string(),
            );
            let acls = self.scan_web_acls().await?;
            let count = acls.len();
            results.insert("waf_web_acls".to_string(), Value::Array(acls));
            completed_targets.fetch_add(1, Ordering::Relaxed);
            debug!(count, "WAFv2 Web ACLsのスキャン完了");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                format!("WAFv2 Web ACLsのスキャン完了: {}件", count),
            );
        } else {
            results.insert("waf_web_acls".to_string(), Value::Array(Vec::new()));
        }

        // WAF Rule Groups
        if scan_targets
            .get("waf_rule_groups")
            .copied()
            .unwrap_or(false)
        {
            debug!("WAFv2 Rule Groupsのスキャンを開始");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                "WAFv2 Rule Groupsのスキャン中...".to_string(),
            );
            let groups = self.scan_rule_groups().await?;
            let count = groups.len();
            results.insert("waf_rule_groups".to_string(), Value::Array(groups));
            completed_targets.fetch_add(1, Ordering::Relaxed);
            debug!(count, "WAFv2 Rule Groupsのスキャン完了");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                format!("WAFv2 Rule Groupsのスキャン完了: {}件", count),
            );
        } else {
            results.insert("waf_rule_groups".to_string(), Value::Array(Vec::new()));
        }

        Ok(())
    }

    /// Web ACLをスキャン（REGIONAL + CLOUDFRONT両方のスコープ）
    async fn scan_web_acls(&self) -> Result<Vec<Value>> {
        let mut acls = Vec::new();

        for scope in &["REGIONAL", "CLOUDFRONT"] {
            let scope_acls = self.wafv2_client.list_web_acls(scope).await?;

            for acl_info in &scope_acls {
                if !self.apply_name_filter(&acl_info.name) {
                    continue;
                }

                let mut acl_json = json!({
                    "id": acl_info.id,
                    "name": acl_info.name,
                    "arn": acl_info.arn,
                    "scope": acl_info.scope,
                });

                if let Some(desc) = &acl_info.description {
                    acl_json["description"] = json!(desc);
                }
                if let Some(cap) = acl_info.capacity {
                    acl_json["capacity"] = json!(cap);
                }
                if !acl_info.rules.is_empty() {
                    acl_json["rules"] = json!(acl_info.rules);
                }
                if !acl_info.tags.is_empty() {
                    acl_json["tags"] = json!(acl_info.tags);
                }

                acls.push(acl_json);
            }
        }

        info!(count = acls.len(), "WAFv2 Web ACLスキャン完了");
        Ok(acls)
    }

    /// Rule Groupをスキャン（REGIONAL + CLOUDFRONT両方のスコープ）
    async fn scan_rule_groups(&self) -> Result<Vec<Value>> {
        let mut groups = Vec::new();

        for scope in &["REGIONAL", "CLOUDFRONT"] {
            let scope_groups = self.wafv2_client.list_rule_groups(scope).await?;

            for group_info in &scope_groups {
                if !self.apply_name_filter(&group_info.name) {
                    continue;
                }

                let mut group_json = json!({
                    "id": group_info.id,
                    "name": group_info.name,
                    "arn": group_info.arn,
                    "scope": group_info.scope,
                });

                if let Some(desc) = &group_info.description {
                    group_json["description"] = json!(desc);
                }
                if let Some(cap) = group_info.capacity {
                    group_json["capacity"] = json!(cap);
                }
                if !group_info.tags.is_empty() {
                    group_json["tags"] = json!(group_info.tags);
                }

                groups.push(group_json);
            }
        }

        info!(count = groups.len(), "WAFv2 Rule Groupスキャン完了");
        Ok(groups)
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
    use crate::infra::aws::wafv2_client_trait::mock::MockWafV2Client;
    use crate::infra::aws::wafv2_client_trait::{RuleGroupInfo, WebAclInfo};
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
    async fn test_scan_web_acls() {
        let mut mock = MockWafV2Client::new();
        mock.expect_list_web_acls()
            .withf(|scope| scope == "REGIONAL")
            .returning(|_| {
                Ok(vec![WebAclInfo {
                    id: "acl-id-1".to_string(),
                    name: "my-regional-acl".to_string(),
                    arn: "arn:aws:wafv2:us-east-1:123456789012:regional/webacl/my-regional-acl/abc"
                        .to_string(),
                    description: Some("Regional ACL".to_string()),
                    scope: "REGIONAL".to_string(),
                    capacity: Some(100),
                    rules: vec![serde_json::json!({"name": "rule1"})],
                    tags: HashMap::new(),
                }])
            });
        mock.expect_list_web_acls()
            .withf(|scope| scope == "CLOUDFRONT")
            .returning(|_| {
                Ok(vec![WebAclInfo {
                    id: "acl-id-2".to_string(),
                    name: "my-cloudfront-acl".to_string(),
                    arn: "arn:aws:wafv2:us-east-1:123456789012:global/webacl/my-cloudfront-acl/def"
                        .to_string(),
                    description: None,
                    scope: "CLOUDFRONT".to_string(),
                    capacity: Some(200),
                    rules: vec![],
                    tags: HashMap::new(),
                }])
            });

        let config = make_test_config(vec!["waf_web_acls"]);
        let scanner = AwsWafV2Scanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let acls = results.get("waf_web_acls").unwrap().as_array().unwrap();
        assert_eq!(acls.len(), 2);
        assert_eq!(acls[0]["name"], "my-regional-acl");
        assert_eq!(acls[0]["scope"], "REGIONAL");
        assert_eq!(acls[1]["name"], "my-cloudfront-acl");
        assert_eq!(acls[1]["scope"], "CLOUDFRONT");
    }

    #[tokio::test]
    async fn test_scan_rule_groups() {
        let mut mock = MockWafV2Client::new();
        mock.expect_list_rule_groups()
            .withf(|scope| scope == "REGIONAL")
            .returning(|_| {
                Ok(vec![RuleGroupInfo {
                    id: "rg-id-1".to_string(),
                    name: "my-rule-group".to_string(),
                    arn:
                        "arn:aws:wafv2:us-east-1:123456789012:regional/rulegroup/my-rule-group/xyz"
                            .to_string(),
                    description: Some("Test rule group".to_string()),
                    scope: "REGIONAL".to_string(),
                    capacity: Some(50),
                    tags: HashMap::new(),
                }])
            });
        mock.expect_list_rule_groups()
            .withf(|scope| scope == "CLOUDFRONT")
            .returning(|_| Ok(vec![]));

        let config = make_test_config(vec!["waf_rule_groups"]);
        let scanner = AwsWafV2Scanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let groups = results.get("waf_rule_groups").unwrap().as_array().unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0]["name"], "my-rule-group");
        assert_eq!(groups[0]["capacity"], 50);
    }

    #[tokio::test]
    async fn test_disabled_targets_return_empty() {
        let mock = MockWafV2Client::new();
        let config = make_test_config(vec![]);
        let scanner = AwsWafV2Scanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        assert!(results
            .get("waf_web_acls")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
        assert!(results
            .get("waf_rule_groups")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
    }

    #[tokio::test]
    async fn test_name_prefix_filter() {
        let mut mock = MockWafV2Client::new();
        mock.expect_list_web_acls()
            .withf(|scope| scope == "REGIONAL")
            .returning(|_| {
                Ok(vec![
                    WebAclInfo {
                        id: "acl-1".to_string(),
                        name: "prod-acl".to_string(),
                        arn: "arn:aws:wafv2:us-east-1:123:regional/webacl/prod-acl/a".to_string(),
                        description: None,
                        scope: "REGIONAL".to_string(),
                        capacity: None,
                        rules: vec![],
                        tags: HashMap::new(),
                    },
                    WebAclInfo {
                        id: "acl-2".to_string(),
                        name: "dev-acl".to_string(),
                        arn: "arn:aws:wafv2:us-east-1:123:regional/webacl/dev-acl/b".to_string(),
                        description: None,
                        scope: "REGIONAL".to_string(),
                        capacity: None,
                        rules: vec![],
                        tags: HashMap::new(),
                    },
                ])
            });
        mock.expect_list_web_acls()
            .withf(|scope| scope == "CLOUDFRONT")
            .returning(|_| Ok(vec![]));

        let mut config = make_test_config(vec!["waf_web_acls"]);
        config
            .filters
            .insert("name_prefix".to_string(), "prod".to_string());
        let scanner = AwsWafV2Scanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let acls = results.get("waf_web_acls").unwrap().as_array().unwrap();
        assert_eq!(acls.len(), 1);
        assert_eq!(acls[0]["name"], "prod-acl");
    }
}
