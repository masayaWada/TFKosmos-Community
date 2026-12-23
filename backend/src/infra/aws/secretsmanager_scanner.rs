//! AWS Secrets Manager スキャナー

use anyhow::Result;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tracing::{debug, info};

use crate::infra::aws::secretsmanager_client_trait::SecretsManagerClientOps;
use crate::models::ScanConfig;

/// AWS Secrets Manager スキャナー
pub struct AwsSecretsManagerScanner<C: SecretsManagerClientOps> {
    config: ScanConfig,
    client: Arc<C>,
}

impl<C: SecretsManagerClientOps> AwsSecretsManagerScanner<C> {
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

    /// Secrets Manager リソースをスキャンし結果をresultsに追加
    pub async fn scan_into(
        &self,
        results: &mut serde_json::Map<String, Value>,
        progress_callback: &(dyn Fn(u32, String) + Send + Sync),
        completed_targets: &AtomicUsize,
        total_targets: usize,
    ) -> Result<()> {
        let scan_targets = &self.config.scan_targets;

        if scan_targets.get("secrets").copied().unwrap_or(false) {
            debug!("Secrets Managerのスキャンを���始");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                "Secrets Managerのスキャン中...".to_string(),
            );
            let secrets = self.scan_secrets().await?;
            let count = secrets.len();
            results.insert("secrets".to_string(), Value::Array(secrets));
            completed_targets.fetch_add(1, Ordering::Relaxed);
            debug!(count, "Secrets Managerのスキャン完了");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                format!("Secrets Managerのスキャン完了: {}件", count),
            );
        } else {
            results.insert("secrets".to_string(), Value::Array(Vec::new()));
        }

        Ok(())
    }

    async fn scan_secrets(&self) -> Result<Vec<Value>> {
        let secrets_info = self.client.list_secrets().await?;
        let mut secrets = Vec::new();

        for secret in secrets_info {
            if !self.apply_name_filter(&secret.name) {
                continue;
            }

            let mut secret_json = json!({
                "name": secret.name,
                "arn": secret.arn,
                "rotation_enabled": secret.rotation_enabled,
            });

            if let Some(desc) = &secret.description {
                secret_json["description"] = json!(desc);
            }
            if let Some(kms_key) = &secret.kms_key_id {
                secret_json["kms_key_id"] = json!(kms_key);
            }
            if let Some(rotation_arn) = &secret.rotation_lambda_arn {
                secret_json["rotation_lambda_arn"] = json!(rotation_arn);
            }
            if let Some(last_rotated) = &secret.last_rotated_date {
                secret_json["last_rotated_date"] = json!(last_rotated);
            }
            if !secret.tags.is_empty() {
                secret_json["tags"] = json!(secret.tags);
            }

            secrets.push(secret_json);
        }

        info!(count = secrets.len(), "Secrets Managerスキャン完��");
        Ok(secrets)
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
    use crate::infra::aws::secretsmanager_client_trait::mock::MockSecretsManagerClient;
    use crate::infra::aws::secretsmanager_client_trait::SecretInfo;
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
    async fn test_scan_secrets() {
        let mut mock = MockSecretsManagerClient::new();
        mock.expect_list_secrets().returning(|| {
            Ok(vec![SecretInfo {
                name: "prod/database/password".to_string(),
                arn: "arn:aws:secretsmanager:ap-northeast-1:123456789012:secret:prod/database/password-AbCdEf".to_string(),
                description: Some("Production database password".to_string()),
                kms_key_id: Some("arn:aws:kms:ap-northeast-1:123456789012:key/12345678".to_string()),
                rotation_enabled: true,
                rotation_lambda_arn: Some("arn:aws:lambda:ap-northeast-1:123456789012:function:rotator".to_string()),
                last_rotated_date: Some("2025-06-15T00:00:00Z".to_string()),
                tags: HashMap::new(),
            }])
        });

        let config = make_test_config(vec!["secrets"]);
        let scanner = AwsSecretsManagerScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let secrets = results.get("secrets").unwrap().as_array().unwrap();
        assert_eq!(secrets.len(), 1);
        assert_eq!(secrets[0]["name"], "prod/database/password");
        assert_eq!(secrets[0]["rotation_enabled"], true);
        assert_eq!(secrets[0]["description"], "Production database password");
    }

    #[tokio::test]
    async fn test_disabled_targets_return_empty() {
        let mock = MockSecretsManagerClient::new();
        let config = make_test_config(vec![]);
        let scanner = AwsSecretsManagerScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        assert!(results
            .get("secrets")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
    }

    #[tokio::test]
    async fn test_name_prefix_filter() {
        let mut mock = MockSecretsManagerClient::new();
        mock.expect_list_secrets().returning(|| {
            Ok(vec![
                SecretInfo {
                    name: "prod/database/password".to_string(),
                    arn: "arn:aws:secretsmanager:ap-northeast-1:123456789012:secret:prod/database/password-AbCdEf".to_string(),
                    description: None,
                    kms_key_id: None,
                    rotation_enabled: false,
                    rotation_lambda_arn: None,
                    last_rotated_date: None,
                    tags: HashMap::new(),
                },
                SecretInfo {
                    name: "dev/database/password".to_string(),
                    arn: "arn:aws:secretsmanager:ap-northeast-1:123456789012:secret:dev/database/password-GhIjKl".to_string(),
                    description: None,
                    kms_key_id: None,
                    rotation_enabled: false,
                    rotation_lambda_arn: None,
                    last_rotated_date: None,
                    tags: HashMap::new(),
                },
            ])
        });

        let mut config = make_test_config(vec!["secrets"]);
        config
            .filters
            .insert("name_prefix".to_string(), "prod".to_string());
        let scanner = AwsSecretsManagerScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let secrets = results.get("secrets").unwrap().as_array().unwrap();
        assert_eq!(secrets.len(), 1);
        assert_eq!(secrets[0]["name"], "prod/database/password");
    }
}
