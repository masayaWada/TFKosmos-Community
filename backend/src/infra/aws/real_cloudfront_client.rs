//! AWS SDK CloudFrontクライアントの本番実装

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use aws_sdk_cloudfront::Client as CloudFrontSdkClient;
use std::collections::HashMap;

use super::cloudfront_client_trait::{CloudFrontClientOps, DistributionInfo, OriginInfo};

/// AWS SDK CloudFrontクライアントをラップした本番実装
pub struct RealCloudFrontClient {
    client: CloudFrontSdkClient,
}

impl RealCloudFrontClient {
    pub fn new(client: CloudFrontSdkClient) -> Self {
        Self { client }
    }
}

#[async_trait]
impl CloudFrontClientOps for RealCloudFrontClient {
    async fn list_distributions(&self) -> Result<Vec<DistributionInfo>> {
        let mut distributions = Vec::new();
        let mut marker: Option<String> = None;

        loop {
            let mut req = self.client.list_distributions();
            if let Some(m) = &marker {
                req = req.marker(m);
            }
            let output = req
                .send()
                .await
                .map_err(|e| anyhow!("Failed to list CloudFront distributions: {}", e))?;

            if let Some(list) = output.distribution_list() {
                for item in list.items() {
                    let id = item.id().to_string();
                    let arn = item.arn().to_string();
                    let domain_name = item.domain_name().to_string();
                    let status = item.status().to_string();
                    let comment = item.comment().to_string();
                    let enabled = item.enabled();
                    // DistributionSummary does not have default_root_object
                    let default_root_object = String::new();
                    let price_class = item.price_class().as_str().to_string();
                    let web_acl_id = item.web_acl_id().to_string();

                    // Extract origins
                    let origins: Vec<OriginInfo> = if let Some(origin_set) = item.origins() {
                        origin_set
                            .items()
                            .iter()
                            .map(|o: &aws_sdk_cloudfront::types::Origin| OriginInfo {
                                id: o.id().to_string(),
                                domain_name: o.domain_name().to_string(),
                                origin_path: o.origin_path().unwrap_or_default().to_string(),
                            })
                            .collect()
                    } else {
                        Vec::new()
                    };

                    // Extract aliases
                    let aliases: Vec<String> = item
                        .aliases()
                        .map(|a| a.items().iter().map(|s| s.to_string()).collect())
                        .unwrap_or_default();

                    // Fetch tags for this distribution
                    let tags = self.get_distribution_tags(&arn).await.unwrap_or_default();

                    distributions.push(DistributionInfo {
                        id,
                        arn,
                        domain_name,
                        status,
                        comment,
                        enabled,
                        default_root_object,
                        price_class,
                        web_acl_id,
                        origins,
                        aliases,
                        tags,
                    });
                }

                if list.is_truncated() {
                    marker = list.next_marker().map(|s| s.to_string());
                    if marker.is_none() {
                        break;
                    }
                } else {
                    break;
                }
            } else {
                break;
            }
        }

        Ok(distributions)
    }
}

impl RealCloudFrontClient {
    async fn get_distribution_tags(&self, arn: &str) -> Result<HashMap<String, String>> {
        let output = self
            .client
            .list_tags_for_resource()
            .resource(arn)
            .send()
            .await
            .map_err(|e| anyhow!("Failed to get CloudFront tags for {}: {}", arn, e))?;

        let mut tags = HashMap::new();
        if let Some(tag_set) = output.tags() {
            for tag in tag_set.items() {
                let key = tag.key().to_string();
                let value = tag.value().unwrap_or_default().to_string();
                tags.insert(key, value);
            }
        }

        Ok(tags)
    }
}
