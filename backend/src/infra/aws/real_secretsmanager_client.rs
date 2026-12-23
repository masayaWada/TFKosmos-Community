//! AWS SDK Secrets Manager クライアントの本番実装

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use aws_sdk_secretsmanager::Client as SecretsManagerClient;
use std::collections::HashMap;

use super::secretsmanager_client_trait::{SecretInfo, SecretsManagerClientOps};

/// AWS SDK Secrets Manager クライアントをラップした本番実装
pub struct RealSecretsManagerClient {
    client: SecretsManagerClient,
}

impl RealSecretsManagerClient {
    pub fn new(client: SecretsManagerClient) -> Self {
        Self { client }
    }
}

#[async_trait]
impl SecretsManagerClientOps for RealSecretsManagerClient {
    async fn list_secrets(&self) -> Result<Vec<SecretInfo>> {
        let mut secrets = Vec::new();
        let mut next_token: Option<String> = None;

        loop {
            let mut req = self.client.list_secrets();
            if let Some(token) = &next_token {
                req = req.next_token(token);
            }
            let output = req
                .send()
                .await
                .map_err(|e| anyhow!("Failed to list secrets: {}", e))?;

            for s in output.secret_list() {
                let tags: HashMap<String, String> = s
                    .tags()
                    .iter()
                    .filter_map(|t| Some((t.key()?.to_string(), t.value()?.to_string())))
                    .collect();

                secrets.push(SecretInfo {
                    name: s.name().unwrap_or_default().to_string(),
                    arn: s.arn().unwrap_or_default().to_string(),
                    description: s.description().map(|d| d.to_string()),
                    kms_key_id: s.kms_key_id().map(|k| k.to_string()),
                    rotation_enabled: s.rotation_enabled().unwrap_or(false),
                    rotation_lambda_arn: s.rotation_lambda_arn().map(|r| r.to_string()),
                    last_rotated_date: s.last_rotated_date().map(|d| d.to_string()),
                    tags,
                });
            }

            next_token = output.next_token().map(|s| s.to_string());
            if next_token.is_none() {
                break;
            }
        }

        Ok(secrets)
    }
}
