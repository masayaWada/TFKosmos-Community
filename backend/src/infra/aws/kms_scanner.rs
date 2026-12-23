//! AWS KMSスキャナー

use anyhow::Result;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tracing::{debug, info};

use crate::infra::aws::kms_client_trait::KmsClientOps;
use crate::models::ScanConfig;

/// AWS KMSスキャナー
pub struct AwsKmsScanner<C: KmsClientOps> {
    config: ScanConfig,
    kms_client: Arc<C>,
}

impl<C: KmsClientOps> AwsKmsScanner<C> {
    pub fn new(config: ScanConfig, client: Arc<C>) -> Self {
        Self {
            config,
            kms_client: client,
        }
    }

    #[cfg(test)]
    pub fn new_with_client(config: ScanConfig, client: C) -> Self {
        Self {
            config,
            kms_client: Arc::new(client),
        }
    }

    /// KMSリソースをスキャンし結果をresultsに追加
    pub async fn scan_into(
        &self,
        results: &mut serde_json::Map<String, Value>,
        progress_callback: &(dyn Fn(u32, String) + Send + Sync),
        completed_targets: &AtomicUsize,
        total_targets: usize,
    ) -> Result<()> {
        let scan_targets = &self.config.scan_targets;

        // KMS Keys
        if scan_targets.get("kms_keys").copied().unwrap_or(false) {
            debug!("KMS Keysのスキャンを開始");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                "KMS Keysのスキャン中...".to_string(),
            );
            let keys = self.scan_keys().await?;
            let count = keys.len();
            results.insert("kms_keys".to_string(), Value::Array(keys));
            completed_targets.fetch_add(1, Ordering::Relaxed);
            debug!(count, "KMS Keysのスキャン完了");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                format!("KMS Keysのスキャン完了: {}件", count),
            );
        } else {
            results.insert("kms_keys".to_string(), Value::Array(Vec::new()));
        }

        // KMS Aliases
        if scan_targets.get("kms_aliases").copied().unwrap_or(false) {
            debug!("KMS Aliasesのスキャンを開始");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                "KMS Aliasesのスキャン中...".to_string(),
            );
            let aliases = self.scan_aliases().await?;
            let count = aliases.len();
            results.insert("kms_aliases".to_string(), Value::Array(aliases));
            completed_targets.fetch_add(1, Ordering::Relaxed);
            debug!(count, "KMS Aliasesのスキャン完了");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                format!("KMS Aliasesのスキャン完了: {}件", count),
            );
        } else {
            results.insert("kms_aliases".to_string(), Value::Array(Vec::new()));
        }

        Ok(())
    }

    async fn scan_keys(&self) -> Result<Vec<Value>> {
        let key_list = self.kms_client.list_keys().await?;
        let mut keys = Vec::new();

        for key_info in &key_list {
            let detail = self.kms_client.describe_key(&key_info.key_id).await?;

            // Skip AWS-managed keys (key_manager == "AWS")
            if detail.key_manager.as_deref() == Some("AWS") {
                continue;
            }

            if !self.apply_name_filter(&detail.key_id) {
                continue;
            }

            let mut key_json = json!({
                "key_id": detail.key_id,
                "key_arn": detail.key_arn,
            });

            if let Some(desc) = &detail.description {
                key_json["description"] = json!(desc);
            }
            if let Some(state) = &detail.key_state {
                key_json["key_state"] = json!(state);
            }
            if let Some(usage) = &detail.key_usage {
                key_json["key_usage"] = json!(usage);
            }
            if let Some(origin) = &detail.origin {
                key_json["origin"] = json!(origin);
            }
            if let Some(manager) = &detail.key_manager {
                key_json["key_manager"] = json!(manager);
            }
            if let Some(spec) = &detail.customer_master_key_spec {
                key_json["customer_master_key_spec"] = json!(spec);
            }
            if !detail.tags.is_empty() {
                key_json["tags"] = json!(detail.tags);
            }

            keys.push(key_json);
        }

        info!(count = keys.len(), "KMSキースキャン完了");
        Ok(keys)
    }

    async fn scan_aliases(&self) -> Result<Vec<Value>> {
        let alias_list = self.kms_client.list_aliases().await?;
        let mut aliases = Vec::new();

        for alias_info in &alias_list {
            // Skip AWS-managed aliases (alias/aws/*)
            if alias_info.alias_name.starts_with("alias/aws/") {
                continue;
            }

            if !self.apply_name_filter(&alias_info.alias_name) {
                continue;
            }

            let mut alias_json = json!({
                "alias_name": alias_info.alias_name,
                "alias_arn": alias_info.alias_arn,
            });

            if let Some(key_id) = &alias_info.target_key_id {
                alias_json["target_key_id"] = json!(key_id);
            }

            aliases.push(alias_json);
        }

        info!(count = aliases.len(), "KMSエイリアススキャン完了");
        Ok(aliases)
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
    use crate::infra::aws::kms_client_trait::mock::MockKmsClient;
    use crate::infra::aws::kms_client_trait::{KmsAliasInfo, KmsKeyDetail, KmsKeyInfo};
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
    async fn test_scan_keys() {
        let mut mock = MockKmsClient::new();
        mock.expect_list_keys().returning(|| {
            Ok(vec![KmsKeyInfo {
                key_id: "1234abcd-12ab-34cd-56ef-1234567890ab".to_string(),
                key_arn: "arn:aws:kms:ap-northeast-1:123456789012:key/1234abcd-12ab-34cd-56ef-1234567890ab".to_string(),
            }])
        });
        mock.expect_describe_key().returning(|_| {
            Ok(KmsKeyDetail {
                key_id: "1234abcd-12ab-34cd-56ef-1234567890ab".to_string(),
                key_arn: "arn:aws:kms:ap-northeast-1:123456789012:key/1234abcd-12ab-34cd-56ef-1234567890ab".to_string(),
                description: Some("My test key".to_string()),
                key_state: Some("Enabled".to_string()),
                key_usage: Some("ENCRYPT_DECRYPT".to_string()),
                origin: Some("AWS_KMS".to_string()),
                key_manager: Some("CUSTOMER".to_string()),
                customer_master_key_spec: Some("SYMMETRIC_DEFAULT".to_string()),
                tags: HashMap::new(),
            })
        });

        let config = make_test_config(vec!["kms_keys"]);
        let scanner = AwsKmsScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let keys = results.get("kms_keys").unwrap().as_array().unwrap();
        assert_eq!(keys.len(), 1);
        assert_eq!(keys[0]["key_id"], "1234abcd-12ab-34cd-56ef-1234567890ab");
        assert_eq!(keys[0]["key_state"], "Enabled");
    }

    #[tokio::test]
    async fn test_scan_keys_skips_aws_managed() {
        let mut mock = MockKmsClient::new();
        mock.expect_list_keys().returning(|| {
            Ok(vec![
                KmsKeyInfo {
                    key_id: "aws-managed-key".to_string(),
                    key_arn: "arn:aws:kms:ap-northeast-1:123456789012:key/aws-managed-key"
                        .to_string(),
                },
                KmsKeyInfo {
                    key_id: "customer-key".to_string(),
                    key_arn: "arn:aws:kms:ap-northeast-1:123456789012:key/customer-key".to_string(),
                },
            ])
        });
        mock.expect_describe_key().returning(|key_id| {
            let manager = if key_id == "aws-managed-key" {
                "AWS"
            } else {
                "CUSTOMER"
            };
            Ok(KmsKeyDetail {
                key_id: key_id.to_string(),
                key_arn: format!("arn:aws:kms:ap-northeast-1:123456789012:key/{}", key_id),
                description: None,
                key_state: Some("Enabled".to_string()),
                key_usage: Some("ENCRYPT_DECRYPT".to_string()),
                origin: Some("AWS_KMS".to_string()),
                key_manager: Some(manager.to_string()),
                customer_master_key_spec: Some("SYMMETRIC_DEFAULT".to_string()),
                tags: HashMap::new(),
            })
        });

        let config = make_test_config(vec!["kms_keys"]);
        let scanner = AwsKmsScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let keys = results.get("kms_keys").unwrap().as_array().unwrap();
        assert_eq!(keys.len(), 1);
        assert_eq!(keys[0]["key_id"], "customer-key");
    }

    #[tokio::test]
    async fn test_scan_aliases() {
        let mut mock = MockKmsClient::new();
        mock.expect_list_aliases().returning(|| {
            Ok(vec![
                KmsAliasInfo {
                    alias_name: "alias/aws/s3".to_string(),
                    alias_arn: "arn:aws:kms:ap-northeast-1:123456789012:alias/aws/s3".to_string(),
                    target_key_id: Some("aws-key-1".to_string()),
                },
                KmsAliasInfo {
                    alias_name: "alias/my-key".to_string(),
                    alias_arn: "arn:aws:kms:ap-northeast-1:123456789012:alias/my-key".to_string(),
                    target_key_id: Some("1234abcd".to_string()),
                },
            ])
        });

        let config = make_test_config(vec!["kms_aliases"]);
        let scanner = AwsKmsScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let aliases = results.get("kms_aliases").unwrap().as_array().unwrap();
        assert_eq!(aliases.len(), 1);
        assert_eq!(aliases[0]["alias_name"], "alias/my-key");
        assert_eq!(aliases[0]["target_key_id"], "1234abcd");
    }

    #[tokio::test]
    async fn test_disabled_targets_return_empty() {
        let mock = MockKmsClient::new();
        let config = make_test_config(vec![]);
        let scanner = AwsKmsScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        assert!(results
            .get("kms_keys")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
        assert!(results
            .get("kms_aliases")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
    }

    #[tokio::test]
    async fn test_name_prefix_filter() {
        let mut mock = MockKmsClient::new();
        mock.expect_list_aliases().returning(|| {
            Ok(vec![
                KmsAliasInfo {
                    alias_name: "alias/prod-key".to_string(),
                    alias_arn: "arn:aws:kms:ap-northeast-1:123456789012:alias/prod-key".to_string(),
                    target_key_id: Some("key-1".to_string()),
                },
                KmsAliasInfo {
                    alias_name: "alias/dev-key".to_string(),
                    alias_arn: "arn:aws:kms:ap-northeast-1:123456789012:alias/dev-key".to_string(),
                    target_key_id: Some("key-2".to_string()),
                },
            ])
        });

        let mut config = make_test_config(vec!["kms_aliases"]);
        config
            .filters
            .insert("name_prefix".to_string(), "alias/prod".to_string());
        let scanner = AwsKmsScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let aliases = results.get("kms_aliases").unwrap().as_array().unwrap();
        assert_eq!(aliases.len(), 1);
        assert_eq!(aliases[0]["alias_name"], "alias/prod-key");
    }
}
