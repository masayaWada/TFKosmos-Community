//! AWS SDK Route53クライアントの本番実装

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use aws_sdk_route53::Client as Route53Client;
use std::collections::HashMap;

use super::route53_client_trait::{AliasTargetInfo, HostedZoneInfo, RecordInfo, Route53ClientOps};

/// AWS SDK Route53クライアントをラップした本番実装
pub struct RealRoute53Client {
    client: Route53Client,
}

impl RealRoute53Client {
    pub fn new(client: Route53Client) -> Self {
        Self { client }
    }
}

#[async_trait]
impl Route53ClientOps for RealRoute53Client {
    async fn list_hosted_zones(&self) -> Result<Vec<HostedZoneInfo>> {
        let mut zones = Vec::new();
        let mut marker: Option<String> = None;

        loop {
            let mut req = self.client.list_hosted_zones();
            if let Some(m) = &marker {
                req = req.marker(m);
            }
            let output = req
                .send()
                .await
                .map_err(|e| anyhow!("Failed to list Route53 hosted zones: {}", e))?;

            for hz in output.hosted_zones() {
                let zone_id = hz.id().trim_start_matches("/hostedzone/").to_string();
                let name = hz.name().to_string();
                let comment = hz.config().and_then(|c| c.comment().map(|s| s.to_string()));
                let private_zone = hz.config().map(|c| c.private_zone()).unwrap_or(false);
                let record_count = hz.resource_record_set_count().unwrap_or(0);

                // Fetch tags for this zone
                let tags = self.get_zone_tags(&zone_id).await.unwrap_or_default();

                zones.push(HostedZoneInfo {
                    zone_id,
                    name,
                    comment,
                    private_zone,
                    record_count,
                    tags,
                });
            }

            if output.is_truncated() {
                marker = output.next_marker().map(|s| s.to_string());
                if marker.is_none() {
                    break;
                }
            } else {
                break;
            }
        }

        Ok(zones)
    }

    async fn list_resource_records(&self, zone_id: &str) -> Result<Vec<RecordInfo>> {
        let mut records = Vec::new();
        let mut start_record_name: Option<String> = None;
        let mut start_record_type: Option<aws_sdk_route53::types::RrType> = None;

        loop {
            let mut req = self
                .client
                .list_resource_record_sets()
                .hosted_zone_id(zone_id);
            if let Some(name) = &start_record_name {
                req = req.start_record_name(name);
            }
            if let Some(rtype) = &start_record_type {
                req = req.start_record_type(rtype.clone());
            }
            let output = req.send().await.map_err(|e| {
                anyhow!("Failed to list Route53 records for zone {}: {}", zone_id, e)
            })?;

            for rrs in output.resource_record_sets() {
                let record_type = rrs.r#type().as_str().to_string();
                let name = rrs.name().to_string();
                let ttl = rrs.ttl();

                let record_values: Vec<String> = rrs
                    .resource_records()
                    .iter()
                    .map(|r| r.value().to_string())
                    .collect();

                let alias = rrs.alias_target().map(|a| AliasTargetInfo {
                    hosted_zone_id: a.hosted_zone_id().to_string(),
                    dns_name: a.dns_name().to_string(),
                    evaluate_target_health: a.evaluate_target_health(),
                });

                records.push(RecordInfo {
                    name,
                    record_type,
                    ttl,
                    records: record_values,
                    alias_target: alias,
                });
            }

            if output.is_truncated() {
                start_record_name = output.next_record_name().map(|s| s.to_string());
                start_record_type = output.next_record_type().cloned();
                if start_record_name.is_none() {
                    break;
                }
            } else {
                break;
            }
        }

        Ok(records)
    }
}

impl RealRoute53Client {
    async fn get_zone_tags(&self, zone_id: &str) -> Result<HashMap<String, String>> {
        let output = self
            .client
            .list_tags_for_resource()
            .resource_type(aws_sdk_route53::types::TagResourceType::Hostedzone)
            .resource_id(zone_id)
            .send()
            .await
            .map_err(|e| anyhow!("Failed to get tags for zone {}: {}", zone_id, e))?;

        let tags: HashMap<String, String> = output
            .resource_tag_set()
            .map(|ts| {
                ts.tags()
                    .iter()
                    .filter_map(|t| {
                        Some((
                            t.key()?.to_string(),
                            t.value().unwrap_or_default().to_string(),
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();

        Ok(tags)
    }
}
