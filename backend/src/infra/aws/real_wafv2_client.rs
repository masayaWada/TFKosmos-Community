//! AWS SDK WAFv2クライアントの本番実装

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use aws_sdk_wafv2::Client as WafV2Client;
use std::collections::HashMap;

use super::wafv2_client_trait::{RuleGroupInfo, WafV2ClientOps, WebAclInfo};

/// AWS SDK WAFv2クライアントをラップした本番実装
pub struct RealWafV2Client {
    client: WafV2Client,
}

impl RealWafV2Client {
    pub fn new(client: WafV2Client) -> Self {
        Self { client }
    }

    fn parse_scope(scope: &str) -> Result<aws_sdk_wafv2::types::Scope> {
        match scope {
            "REGIONAL" => Ok(aws_sdk_wafv2::types::Scope::Regional),
            "CLOUDFRONT" => Ok(aws_sdk_wafv2::types::Scope::Cloudfront),
            _ => Err(anyhow!("Invalid WAFv2 scope: {}", scope)),
        }
    }
}

#[async_trait]
impl WafV2ClientOps for RealWafV2Client {
    async fn list_web_acls(&self, scope: &str) -> Result<Vec<WebAclInfo>> {
        let sdk_scope = Self::parse_scope(scope)?;
        let mut acls = Vec::new();
        let mut next_marker: Option<String> = None;

        loop {
            let mut req = self.client.list_web_acls().scope(sdk_scope.clone());
            if let Some(marker) = &next_marker {
                req = req.next_marker(marker);
            }

            let output = req
                .send()
                .await
                .map_err(|e| anyhow!("Failed to list WAFv2 Web ACLs (scope={}): {}", scope, e))?;

            for summary in output.web_acls() {
                let id = summary.id().unwrap_or_default().to_string();
                let name = summary.name().unwrap_or_default().to_string();
                let arn = summary.arn().unwrap_or_default().to_string();
                let description = summary.description().map(|s| s.to_string());

                // Get detailed info for capacity and rules
                let detail = self
                    .client
                    .get_web_acl()
                    .name(&name)
                    .scope(sdk_scope.clone())
                    .id(&id)
                    .send()
                    .await;

                let (capacity, rules) = match detail {
                    Ok(resp) => {
                        let web_acl = resp.web_acl();
                        let cap = web_acl.map(|a| a.capacity());
                        let rule_list: Vec<serde_json::Value> = web_acl
                            .map(|a| {
                                a.rules()
                                    .iter()
                                    .map(|r| serde_json::json!({"name": r.name()}))
                                    .collect()
                            })
                            .unwrap_or_default();
                        (cap, rule_list)
                    }
                    Err(_) => (None, Vec::new()),
                };

                // Get tags
                let tags_output = self
                    .client
                    .list_tags_for_resource()
                    .resource_arn(&arn)
                    .send()
                    .await;

                let tags = match tags_output {
                    Ok(output) => output
                        .tag_info_for_resource()
                        .map(|info| {
                            info.tag_list()
                                .iter()
                                .map(|t| {
                                    let key = t.key().to_string();
                                    let value = t.value().to_string();
                                    (key, value)
                                })
                                .collect::<HashMap<String, String>>()
                        })
                        .unwrap_or_default(),
                    Err(_) => HashMap::new(),
                };

                acls.push(WebAclInfo {
                    id,
                    name,
                    arn,
                    description,
                    scope: scope.to_string(),
                    capacity,
                    rules,
                    tags,
                });
            }

            next_marker = output.next_marker().map(|s| s.to_string());
            if next_marker.is_none() {
                break;
            }
        }

        Ok(acls)
    }

    async fn list_rule_groups(&self, scope: &str) -> Result<Vec<RuleGroupInfo>> {
        let sdk_scope = Self::parse_scope(scope)?;
        let mut groups = Vec::new();
        let mut next_marker: Option<String> = None;

        loop {
            let mut req = self.client.list_rule_groups().scope(sdk_scope.clone());
            if let Some(marker) = &next_marker {
                req = req.next_marker(marker);
            }

            let output = req.send().await.map_err(|e| {
                anyhow!("Failed to list WAFv2 Rule Groups (scope={}): {}", scope, e)
            })?;

            for summary in output.rule_groups() {
                let id = summary.id().unwrap_or_default().to_string();
                let name = summary.name().unwrap_or_default().to_string();
                let arn = summary.arn().unwrap_or_default().to_string();
                let description = summary.description().map(|s| s.to_string());

                // Get detailed info for capacity
                let detail = self
                    .client
                    .get_rule_group()
                    .name(&name)
                    .scope(sdk_scope.clone())
                    .id(&id)
                    .send()
                    .await;

                let capacity = match detail {
                    Ok(resp) => resp.rule_group().map(|rg| rg.capacity()),
                    Err(_) => None,
                };

                // Get tags
                let tags_output = self
                    .client
                    .list_tags_for_resource()
                    .resource_arn(&arn)
                    .send()
                    .await;

                let tags = match tags_output {
                    Ok(output) => output
                        .tag_info_for_resource()
                        .map(|info| {
                            info.tag_list()
                                .iter()
                                .map(|t| {
                                    let key = t.key().to_string();
                                    let value = t.value().to_string();
                                    (key, value)
                                })
                                .collect::<HashMap<String, String>>()
                        })
                        .unwrap_or_default(),
                    Err(_) => HashMap::new(),
                };

                groups.push(RuleGroupInfo {
                    id,
                    name,
                    arn,
                    description,
                    scope: scope.to_string(),
                    capacity,
                    tags,
                });
            }

            next_marker = output.next_marker().map(|s| s.to_string());
            if next_marker.is_none() {
                break;
            }
        }

        Ok(groups)
    }
}
