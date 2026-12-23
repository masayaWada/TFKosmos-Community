//! AWS SDK SQSクライアントの本番実装

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use aws_sdk_sqs::Client as SqsClient;
use std::collections::HashMap;

use super::sqs_client_trait::{SqsClientOps, SqsQueueInfo};

/// AWS SDK SQSクライアントをラップした本番実装
pub struct RealSqsClient {
    client: SqsClient,
}

impl RealSqsClient {
    pub fn new(client: SqsClient) -> Self {
        Self { client }
    }
}

#[async_trait]
impl SqsClientOps for RealSqsClient {
    async fn list_queue_urls(&self) -> Result<Vec<String>> {
        let mut urls = Vec::new();
        let mut next_token: Option<String> = None;

        loop {
            let mut req = self.client.list_queues();
            if let Some(token) = &next_token {
                req = req.next_token(token);
            }
            let output = req
                .send()
                .await
                .map_err(|e| anyhow!("Failed to list SQS queues: {}", e))?;

            urls.extend(output.queue_urls().iter().map(|s| s.to_string()));

            next_token = output.next_token().map(|s| s.to_string());
            if next_token.is_none() {
                break;
            }
        }

        Ok(urls)
    }

    async fn get_queue_attributes(&self, queue_url: &str) -> Result<SqsQueueInfo> {
        use aws_sdk_sqs::types::QueueAttributeName;

        let output = self
            .client
            .get_queue_attributes()
            .queue_url(queue_url)
            .attribute_names(QueueAttributeName::All)
            .send()
            .await
            .map_err(|e| {
                anyhow!(
                    "Failed to get SQS queue attributes for {}: {}",
                    queue_url,
                    e
                )
            })?;

        let attrs = output.attributes().cloned().unwrap_or_default();

        let queue_arn = attrs
            .get(&QueueAttributeName::QueueArn)
            .cloned()
            .unwrap_or_default();

        // Extract queue name from URL (last segment)
        let queue_name = queue_url.rsplit('/').next().unwrap_or("").to_string();

        let visibility_timeout = attrs.get(&QueueAttributeName::VisibilityTimeout).cloned();

        let message_retention_period = attrs
            .get(&QueueAttributeName::MessageRetentionPeriod)
            .cloned();

        let fifo_queue = attrs
            .get(&QueueAttributeName::FifoQueue)
            .map(|v| v == "true")
            .unwrap_or(false);

        let dead_letter_target_arn =
            attrs
                .get(&QueueAttributeName::RedrivePolicy)
                .and_then(|policy| {
                    serde_json::from_str::<serde_json::Value>(policy)
                        .ok()
                        .and_then(|v| {
                            v.get("deadLetterTargetArn")
                                .and_then(|a| a.as_str())
                                .map(|s| s.to_string())
                        })
                });

        let kms_master_key_id = attrs.get(&QueueAttributeName::KmsMasterKeyId).cloned();

        // Get tags separately
        let tags_output = self
            .client
            .list_queue_tags()
            .queue_url(queue_url)
            .send()
            .await;

        let tags = match tags_output {
            Ok(output) => output.tags().cloned().unwrap_or_default(),
            Err(_) => HashMap::new(),
        };

        Ok(SqsQueueInfo {
            queue_url: queue_url.to_string(),
            queue_arn,
            queue_name,
            visibility_timeout,
            message_retention_period,
            fifo_queue,
            dead_letter_target_arn,
            kms_master_key_id,
            tags,
        })
    }
}
