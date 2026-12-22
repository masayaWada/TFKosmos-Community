//! AWS SDK ECSクライアントの本番実装

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use aws_sdk_ecs::Client as EcsClient;
use std::collections::HashMap;

use super::ecs_client_trait::{
    EcsClientOps, EcsClusterInfo, EcsServiceInfo, EcsTaskDefinitionInfo,
};

/// AWS SDK ECSクライアントをラップした本番実装
pub struct RealEcsClient {
    client: EcsClient,
}

impl RealEcsClient {
    pub fn new(client: EcsClient) -> Self {
        Self { client }
    }
}

#[async_trait]
impl EcsClientOps for RealEcsClient {
    async fn list_cluster_arns(&self) -> Result<Vec<String>> {
        let mut arns = Vec::new();
        let mut next_token: Option<String> = None;

        loop {
            let mut req = self.client.list_clusters();
            if let Some(token) = &next_token {
                req = req.next_token(token);
            }
            let output = req
                .send()
                .await
                .map_err(|e| anyhow!("Failed to list ECS clusters: {}", e))?;

            arns.extend(output.cluster_arns().iter().map(|s| s.to_string()));

            next_token = output.next_token().map(|s| s.to_string());
            if next_token.is_none() {
                break;
            }
        }

        Ok(arns)
    }

    async fn describe_clusters(&self, cluster_arns: &[String]) -> Result<Vec<EcsClusterInfo>> {
        if cluster_arns.is_empty() {
            return Ok(Vec::new());
        }

        let output = self
            .client
            .describe_clusters()
            .set_clusters(Some(cluster_arns.to_vec()))
            .include(aws_sdk_ecs::types::ClusterField::Tags)
            .include(aws_sdk_ecs::types::ClusterField::Settings)
            .send()
            .await
            .map_err(|e| anyhow!("Failed to describe ECS clusters: {}", e))?;

        let clusters = output
            .clusters()
            .iter()
            .map(|c| {
                let tags: HashMap<String, String> = c
                    .tags()
                    .iter()
                    .filter_map(|t| Some((t.key()?.to_string(), t.value()?.to_string())))
                    .collect();

                let settings: Vec<(String, String)> = c
                    .settings()
                    .iter()
                    .filter_map(|s| Some((s.name()?.as_str().to_string(), s.value()?.to_string())))
                    .collect();

                EcsClusterInfo {
                    cluster_name: c.cluster_name().unwrap_or_default().to_string(),
                    cluster_arn: c.cluster_arn().unwrap_or_default().to_string(),
                    status: c.status().map(|s| s.to_string()),
                    capacity_providers: c
                        .capacity_providers()
                        .iter()
                        .map(|s| s.to_string())
                        .collect(),
                    settings,
                    tags,
                }
            })
            .collect();

        Ok(clusters)
    }

    async fn list_service_arns(&self, cluster_arn: &str) -> Result<Vec<String>> {
        let mut arns = Vec::new();
        let mut next_token: Option<String> = None;

        loop {
            let mut req = self.client.list_services().cluster(cluster_arn);
            if let Some(token) = &next_token {
                req = req.next_token(token);
            }
            let output = req
                .send()
                .await
                .map_err(|e| anyhow!("Failed to list ECS services: {}", e))?;

            arns.extend(output.service_arns().iter().map(|s| s.to_string()));

            next_token = output.next_token().map(|s| s.to_string());
            if next_token.is_none() {
                break;
            }
        }

        Ok(arns)
    }

    async fn describe_services(
        &self,
        cluster_arn: &str,
        service_arns: &[String],
    ) -> Result<Vec<EcsServiceInfo>> {
        if service_arns.is_empty() {
            return Ok(Vec::new());
        }

        // describe_services accepts max 10 services at a time
        let mut all_services = Vec::new();
        for chunk in service_arns.chunks(10) {
            let output = self
                .client
                .describe_services()
                .cluster(cluster_arn)
                .set_services(Some(chunk.to_vec()))
                .include(aws_sdk_ecs::types::ServiceField::Tags)
                .send()
                .await
                .map_err(|e| anyhow!("Failed to describe ECS services: {}", e))?;

            for s in output.services() {
                let tags: HashMap<String, String> = s
                    .tags()
                    .iter()
                    .filter_map(|t| Some((t.key()?.to_string(), t.value()?.to_string())))
                    .collect();

                all_services.push(EcsServiceInfo {
                    service_name: s.service_name().unwrap_or_default().to_string(),
                    service_arn: s.service_arn().unwrap_or_default().to_string(),
                    cluster_arn: s.cluster_arn().unwrap_or_default().to_string(),
                    task_definition: s.task_definition().map(|s| s.to_string()),
                    desired_count: s.desired_count(),
                    launch_type: s.launch_type().map(|l| l.as_str().to_string()),
                    scheduling_strategy: s.scheduling_strategy().map(|s| s.as_str().to_string()),
                    tags,
                });
            }
        }

        Ok(all_services)
    }

    async fn list_task_definition_families(&self) -> Result<Vec<String>> {
        let mut families = Vec::new();
        let mut next_token: Option<String> = None;

        loop {
            let mut req = self
                .client
                .list_task_definition_families()
                .status(aws_sdk_ecs::types::TaskDefinitionFamilyStatus::Active);
            if let Some(token) = &next_token {
                req = req.next_token(token);
            }
            let output = req
                .send()
                .await
                .map_err(|e| anyhow!("Failed to list task definition families: {}", e))?;

            families.extend(output.families().iter().map(|s| s.to_string()));

            next_token = output.next_token().map(|s| s.to_string());
            if next_token.is_none() {
                break;
            }
        }

        Ok(families)
    }

    async fn describe_task_definition(&self, family: &str) -> Result<EcsTaskDefinitionInfo> {
        let output = self
            .client
            .describe_task_definition()
            .task_definition(family)
            .include(aws_sdk_ecs::types::TaskDefinitionField::Tags)
            .send()
            .await
            .map_err(|e| anyhow!("Failed to describe task definition {}: {}", family, e))?;

        let td = output
            .task_definition()
            .ok_or_else(|| anyhow!("No task definition returned for {}", family))?;

        let tags: HashMap<String, String> = output
            .tags()
            .iter()
            .filter_map(|t| Some((t.key()?.to_string(), t.value()?.to_string())))
            .collect();

        let container_defs_json = if !td.container_definitions().is_empty() {
            // ContainerDefinition doesn't implement Serialize, so we extract key fields manually
            let defs: Vec<serde_json::Value> = td
                .container_definitions()
                .iter()
                .map(|cd| {
                    let mut obj = serde_json::json!({});
                    if let Some(name) = cd.name() {
                        obj["name"] = serde_json::json!(name);
                    }
                    if let Some(image) = cd.image() {
                        obj["image"] = serde_json::json!(image);
                    }
                    let cpu = cd.cpu();
                    if cpu != 0 {
                        obj["cpu"] = serde_json::json!(cpu);
                    }
                    let memory = cd.memory();
                    if let Some(mem) = memory {
                        obj["memory"] = serde_json::json!(mem);
                    }
                    let memory_reservation = cd.memory_reservation();
                    if let Some(mr) = memory_reservation {
                        obj["memoryReservation"] = serde_json::json!(mr);
                    }
                    if cd.essential() == Some(false) {
                        obj["essential"] = serde_json::json!(false);
                    }
                    let port_mappings: Vec<serde_json::Value> = cd
                        .port_mappings()
                        .iter()
                        .map(|pm| {
                            let mut pm_obj = serde_json::json!({});
                            if let Some(cp) = pm.container_port() {
                                pm_obj["containerPort"] = serde_json::json!(cp);
                            }
                            if let Some(hp) = pm.host_port() {
                                pm_obj["hostPort"] = serde_json::json!(hp);
                            }
                            if let Some(proto) = pm.protocol() {
                                pm_obj["protocol"] = serde_json::json!(proto.as_str());
                            }
                            pm_obj
                        })
                        .collect();
                    if !port_mappings.is_empty() {
                        obj["portMappings"] = serde_json::json!(port_mappings);
                    }
                    obj
                })
                .collect();
            serde_json::to_string(&defs).ok()
        } else {
            None
        };

        Ok(EcsTaskDefinitionInfo {
            family: td.family().unwrap_or_default().to_string(),
            task_definition_arn: td.task_definition_arn().unwrap_or_default().to_string(),
            revision: td.revision(),
            cpu: td.cpu().map(|s| s.to_string()),
            memory: td.memory().map(|s| s.to_string()),
            network_mode: td.network_mode().map(|n| n.as_str().to_string()),
            requires_compatibilities: td
                .requires_compatibilities()
                .iter()
                .map(|c| c.as_str().to_string())
                .collect(),
            execution_role_arn: td.execution_role_arn().map(|s| s.to_string()),
            task_role_arn: td.task_role_arn().map(|s| s.to_string()),
            container_definitions_json: container_defs_json,
            tags,
        })
    }
}
