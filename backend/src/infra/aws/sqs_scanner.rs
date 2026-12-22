//! AWS SQSスキャナー

use anyhow::Result;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tracing::{debug, info};

use crate::infra::aws::sqs_client_trait::SqsClientOps;
use crate::models::ScanConfig;

/// AWS SQSスキャナー
pub struct AwsSqsScanner<C: SqsClientOps> {
    config: ScanConfig,
    sqs_client: Arc<C>,
}

impl<C: SqsClientOps> AwsSqsScanner<C> {
    pub fn new(config: ScanConfig, client: Arc<C>) -> Self {
        Self {
            config,
            sqs_client: client,
        }
    }

    #[cfg(test)]
    pub fn new_with_client(config: ScanConfig, client: C) -> Self {
        Self {
            config,
            sqs_client: Arc::new(client),
        }
    }

    /// SQSリソースをスキャンし結果をresultsに追加
    pub async fn scan_into(
        &self,
        results: &mut serde_json::Map<String, Value>,
        progress_callback: &(dyn Fn(u32, String) + Send + Sync),
        completed_targets: &AtomicUsize,
        total_targets: usize,
    ) -> Result<()> {
        let scan_targets = &self.config.scan_targets;

        // SQS Queues
        if scan_targets.get("sqs_queues").copied().unwrap_or(false) {
            debug!("SQS Queuesのスキャンを開始");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                "SQS Queuesのスキャン中...".to_string(),
            );
            let queues = self.scan_queues().await?;
            let count = queues.len();
            results.insert("sqs_queues".to_string(), Value::Array(queues));
            completed_targets.fetch_add(1, Ordering::Relaxed);
            debug!(count, "SQS Queuesのスキャン完了");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                format!("SQS Queuesのスキャン完了: {}件", count),
            );
        } else {
            results.insert("sqs_queues".to_string(), Value::Array(Vec::new()));
        }

        Ok(())
    }

    async fn scan_queues(&self) -> Result<Vec<Value>> {
        let queue_urls = self.sqs_client.list_queue_urls().await?;
        let mut queues = Vec::new();

        for queue_url in &queue_urls {
            if let Ok(queue_info) = self.sqs_client.get_queue_attributes(queue_url).await {
                if !self.apply_name_filter(&queue_info.queue_name) {
                    continue;
                }

                let mut queue_json = json!({
                    "queue_url": queue_info.queue_url,
                    "queue_arn": queue_info.queue_arn,
                    "queue_name": queue_info.queue_name,
                });

                if let Some(vt) = &queue_info.visibility_timeout {
                    queue_json["visibility_timeout"] = json!(vt);
                }
                if let Some(mrp) = &queue_info.message_retention_period {
                    queue_json["message_retention_period"] = json!(mrp);
                }
                if queue_info.fifo_queue {
                    queue_json["fifo_queue"] = json!(true);
                }
                if let Some(dlq_arn) = &queue_info.dead_letter_target_arn {
                    queue_json["dead_letter_target_arn"] = json!(dlq_arn);
                }
                if let Some(kms_key) = &queue_info.kms_master_key_id {
                    queue_json["kms_master_key_id"] = json!(kms_key);
                }
                if !queue_info.tags.is_empty() {
                    queue_json["tags"] = json!(queue_info.tags);
                }

                queues.push(queue_json);
            }
        }

        info!(count = queues.len(), "SQSキュースキャン完了");
        Ok(queues)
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
    use crate::infra::aws::sqs_client_trait::mock::MockSqsClient;
    use crate::infra::aws::sqs_client_trait::SqsQueueInfo;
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
    async fn test_scan_queues() {
        let mut mock = MockSqsClient::new();
        mock.expect_list_queue_urls().returning(|| {
            Ok(vec![
                "https://sqs.ap-northeast-1.amazonaws.com/123456789012/my-queue".to_string(),
            ])
        });
        mock.expect_get_queue_attributes().returning(|_| {
            Ok(SqsQueueInfo {
                queue_url: "https://sqs.ap-northeast-1.amazonaws.com/123456789012/my-queue"
                    .to_string(),
                queue_arn: "arn:aws:sqs:ap-northeast-1:123456789012:my-queue".to_string(),
                queue_name: "my-queue".to_string(),
                visibility_timeout: Some("30".to_string()),
                message_retention_period: Some("345600".to_string()),
                fifo_queue: false,
                dead_letter_target_arn: None,
                kms_master_key_id: None,
                tags: HashMap::new(),
            })
        });

        let config = make_test_config(vec!["sqs_queues"]);
        let scanner = AwsSqsScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let queues = results.get("sqs_queues").unwrap().as_array().unwrap();
        assert_eq!(queues.len(), 1);
        assert_eq!(queues[0]["queue_name"], "my-queue");
        assert_eq!(queues[0]["visibility_timeout"], "30");
    }

    #[tokio::test]
    async fn test_disabled_targets_return_empty() {
        let mock = MockSqsClient::new();
        let config = make_test_config(vec![]);
        let scanner = AwsSqsScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        assert!(results
            .get("sqs_queues")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
    }

    #[tokio::test]
    async fn test_name_prefix_filter() {
        let mut mock = MockSqsClient::new();
        mock.expect_list_queue_urls().returning(|| {
            Ok(vec![
                "https://sqs.ap-northeast-1.amazonaws.com/123456789012/prod-queue".to_string(),
                "https://sqs.ap-northeast-1.amazonaws.com/123456789012/dev-queue".to_string(),
            ])
        });
        mock.expect_get_queue_attributes()
            .withf(|url| url.contains("prod-queue"))
            .returning(|_| {
                Ok(SqsQueueInfo {
                    queue_url: "https://sqs.ap-northeast-1.amazonaws.com/123456789012/prod-queue"
                        .to_string(),
                    queue_arn: "arn:aws:sqs:ap-northeast-1:123456789012:prod-queue".to_string(),
                    queue_name: "prod-queue".to_string(),
                    visibility_timeout: Some("30".to_string()),
                    message_retention_period: Some("345600".to_string()),
                    fifo_queue: false,
                    dead_letter_target_arn: None,
                    kms_master_key_id: None,
                    tags: HashMap::new(),
                })
            });
        mock.expect_get_queue_attributes()
            .withf(|url| url.contains("dev-queue"))
            .returning(|_| {
                Ok(SqsQueueInfo {
                    queue_url: "https://sqs.ap-northeast-1.amazonaws.com/123456789012/dev-queue"
                        .to_string(),
                    queue_arn: "arn:aws:sqs:ap-northeast-1:123456789012:dev-queue".to_string(),
                    queue_name: "dev-queue".to_string(),
                    visibility_timeout: Some("30".to_string()),
                    message_retention_period: Some("345600".to_string()),
                    fifo_queue: false,
                    dead_letter_target_arn: None,
                    kms_master_key_id: None,
                    tags: HashMap::new(),
                })
            });

        let mut config = make_test_config(vec!["sqs_queues"]);
        config
            .filters
            .insert("name_prefix".to_string(), "prod".to_string());
        let scanner = AwsSqsScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let queues = results.get("sqs_queues").unwrap().as_array().unwrap();
        assert_eq!(queues.len(), 1);
        assert_eq!(queues[0]["queue_name"], "prod-queue");
    }
}
