//! AWS SDK KMSクライアントの本番実装

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use aws_sdk_kms::Client as KmsClient;
use std::collections::HashMap;

use super::kms_client_trait::{KmsAliasInfo, KmsClientOps, KmsKeyDetail, KmsKeyInfo};

/// AWS SDK KMSクライアントをラップした本番実装
pub struct RealKmsClient {
    client: KmsClient,
}

impl RealKmsClient {
    pub fn new(client: KmsClient) -> Self {
        Self { client }
    }
}

#[async_trait]
impl KmsClientOps for RealKmsClient {
    async fn list_keys(&self) -> Result<Vec<KmsKeyInfo>> {
        let mut keys = Vec::new();
        let mut marker: Option<String> = None;

        loop {
            let mut req = self.client.list_keys();
            if let Some(m) = &marker {
                req = req.marker(m);
            }
            let output = req
                .send()
                .await
                .map_err(|e| anyhow!("Failed to list KMS keys: {}", e))?;

            for key in output.keys() {
                keys.push(KmsKeyInfo {
                    key_id: key.key_id().unwrap_or_default().to_string(),
                    key_arn: key.key_arn().unwrap_or_default().to_string(),
                });
            }

            if output.truncated() {
                marker = output.next_marker().map(|s| s.to_string());
                if marker.is_none() {
                    break;
                }
            } else {
                break;
            }
        }

        Ok(keys)
    }

    async fn describe_key(&self, key_id: &str) -> Result<KmsKeyDetail> {
        let output = self
            .client
            .describe_key()
            .key_id(key_id)
            .send()
            .await
            .map_err(|e| anyhow!("Failed to describe KMS key {}: {}", key_id, e))?;

        let metadata = output
            .key_metadata()
            .ok_or_else(|| anyhow!("No key metadata returned for {}", key_id))?;

        // Get tags for this key
        let tags = match self.client.list_resource_tags().key_id(key_id).send().await {
            Ok(tag_output) => tag_output
                .tags()
                .iter()
                .map(|t| (t.tag_key().to_string(), t.tag_value().to_string()))
                .collect(),
            Err(_) => HashMap::new(),
        };

        Ok(KmsKeyDetail {
            key_id: metadata.key_id().to_string(),
            key_arn: metadata.arn().unwrap_or_default().to_string(),
            description: metadata.description().map(|s| s.to_string()),
            key_state: metadata.key_state().map(|s| s.as_str().to_string()),
            key_usage: metadata.key_usage().map(|s| s.as_str().to_string()),
            origin: metadata.origin().map(|s| s.as_str().to_string()),
            key_manager: metadata.key_manager().map(|s| s.as_str().to_string()),
            customer_master_key_spec: metadata.key_spec().map(|s| s.as_str().to_string()),
            tags,
        })
    }

    async fn list_aliases(&self) -> Result<Vec<KmsAliasInfo>> {
        let mut aliases = Vec::new();
        let mut marker: Option<String> = None;

        loop {
            let mut req = self.client.list_aliases();
            if let Some(m) = &marker {
                req = req.marker(m);
            }
            let output = req
                .send()
                .await
                .map_err(|e| anyhow!("Failed to list KMS aliases: {}", e))?;

            for alias in output.aliases() {
                aliases.push(KmsAliasInfo {
                    alias_name: alias.alias_name().unwrap_or_default().to_string(),
                    alias_arn: alias.alias_arn().unwrap_or_default().to_string(),
                    target_key_id: alias.target_key_id().map(|s| s.to_string()),
                });
            }

            if output.truncated() {
                marker = output.next_marker().map(|s| s.to_string());
                if marker.is_none() {
                    break;
                }
            } else {
                break;
            }
        }

        Ok(aliases)
    }
}
