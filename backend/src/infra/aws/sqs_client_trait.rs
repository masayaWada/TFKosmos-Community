//! SQSクライアント操作の抽象化トレイト

use anyhow::Result;
use async_trait::async_trait;
use std::collections::HashMap;

/// SQSキュー情報
#[derive(Debug, Clone)]
pub struct SqsQueueInfo {
    pub queue_url: String,
    pub queue_arn: String,
    pub queue_name: String,
    pub visibility_timeout: Option<String>,
    pub message_retention_period: Option<String>,
    pub fifo_queue: bool,
    pub dead_letter_target_arn: Option<String>,
    pub kms_master_key_id: Option<String>,
    pub tags: HashMap<String, String>,
}

/// SQSクライアント操作を抽象化するトレイト
#[async_trait]
pub trait SqsClientOps: Send + Sync {
    /// SQSキューURL一覧を取得
    async fn list_queue_urls(&self) -> Result<Vec<String>>;

    /// キューの属性情報を取得
    async fn get_queue_attributes(&self, queue_url: &str) -> Result<SqsQueueInfo>;
}

#[cfg(test)]
pub mod mock {
    use super::*;
    use mockall::mock;

    mock! {
        pub SqsClient {}

        #[async_trait]
        impl SqsClientOps for SqsClient {
            async fn list_queue_urls(&self) -> Result<Vec<String>>;
            async fn get_queue_attributes(&self, queue_url: &str) -> Result<SqsQueueInfo>;
        }
    }
}
