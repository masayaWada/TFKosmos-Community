#![allow(dead_code)]
use serde::{Deserialize, Serialize};

use super::aws_iam::Tag;

/// SQSキュー
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SqsQueue {
    pub queue_url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub queue_arn: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub queue_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visibility_timeout: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message_retention_period: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fifo_queue: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dead_letter_target_arn: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kms_master_key_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Tag>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sqs_queue_serde_roundtrip() {
        let queue = SqsQueue {
            queue_url: "https://sqs.ap-northeast-1.amazonaws.com/123456789012/my-queue".to_string(),
            queue_arn: Some("arn:aws:sqs:ap-northeast-1:123456789012:my-queue".to_string()),
            queue_name: Some("my-queue".to_string()),
            visibility_timeout: Some("30".to_string()),
            message_retention_period: Some("345600".to_string()),
            fifo_queue: Some(false),
            dead_letter_target_arn: Some(
                "arn:aws:sqs:ap-northeast-1:123456789012:my-queue-dlq".to_string(),
            ),
            kms_master_key_id: Some("alias/aws/sqs".to_string()),
            tags: Some(vec![Tag {
                key: "Environment".to_string(),
                value: "Production".to_string(),
            }]),
        };

        let json = serde_json::to_string(&queue).unwrap();
        let deserialized: SqsQueue = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.queue_url, queue.queue_url);
        assert_eq!(deserialized.queue_name, Some("my-queue".to_string()));
        assert_eq!(deserialized.fifo_queue, Some(false));
    }

    #[test]
    fn test_sqs_queue_minimal_serde() {
        let queue = SqsQueue {
            queue_url: "https://sqs.ap-northeast-1.amazonaws.com/123456789012/simple-queue"
                .to_string(),
            queue_arn: None,
            queue_name: None,
            visibility_timeout: None,
            message_retention_period: None,
            fifo_queue: None,
            dead_letter_target_arn: None,
            kms_master_key_id: None,
            tags: None,
        };

        let json = serde_json::to_string(&queue).unwrap();
        assert!(!json.contains("queue_arn"));
        assert!(!json.contains("queue_name"));
        assert!(!json.contains("fifo_queue"));
        let deserialized: SqsQueue = serde_json::from_str(&json).unwrap();
        assert_eq!(
            deserialized.queue_url,
            "https://sqs.ap-northeast-1.amazonaws.com/123456789012/simple-queue"
        );
    }

    #[test]
    fn test_sqs_fifo_queue_serde_roundtrip() {
        let queue = SqsQueue {
            queue_url: "https://sqs.ap-northeast-1.amazonaws.com/123456789012/my-queue.fifo"
                .to_string(),
            queue_arn: Some("arn:aws:sqs:ap-northeast-1:123456789012:my-queue.fifo".to_string()),
            queue_name: Some("my-queue.fifo".to_string()),
            visibility_timeout: Some("30".to_string()),
            message_retention_period: Some("345600".to_string()),
            fifo_queue: Some(true),
            dead_letter_target_arn: None,
            kms_master_key_id: None,
            tags: None,
        };

        let json = serde_json::to_string(&queue).unwrap();
        let deserialized: SqsQueue = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.fifo_queue, Some(true));
        assert_eq!(deserialized.queue_name, Some("my-queue.fifo".to_string()));
    }
}
