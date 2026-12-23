//! AWS SDK EKSクライアントの本番実装

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use aws_sdk_eks::Client as EksSdkClient;
use std::collections::HashMap;

use super::eks_client_trait::{EksClientOps, EksClusterInfo, EksNodeGroupInfo};

/// AWS SDK EKSクライアントをラップした本番実装
pub struct RealEksClient {
    client: EksSdkClient,
}

impl RealEksClient {
    pub fn new(client: EksSdkClient) -> Self {
        Self { client }
    }
}

#[async_trait]
impl EksClientOps for RealEksClient {
    async fn list_clusters(&self) -> Result<Vec<String>> {
        let mut names = Vec::new();
        let mut next_token: Option<String> = None;

        loop {
            let mut req = self.client.list_clusters();
            if let Some(token) = &next_token {
                req = req.next_token(token);
            }
            let output = req
                .send()
                .await
                .map_err(|e| anyhow!("Failed to list EKS clusters: {}", e))?;

            names.extend(output.clusters().iter().map(|s| s.to_string()));

            next_token = output.next_token().map(|s| s.to_string());
            if next_token.is_none() {
                break;
            }
        }

        Ok(names)
    }

    async fn describe_cluster(&self, name: &str) -> Result<EksClusterInfo> {
        let output = self
            .client
            .describe_cluster()
            .name(name)
            .send()
            .await
            .map_err(|e| anyhow!("Failed to describe EKS cluster {}: {}", name, e))?;

        let cluster = output
            .cluster()
            .ok_or_else(|| anyhow!("No cluster returned for {}", name))?;

        let tags: HashMap<String, String> = match cluster.tags() {
            Some(t) => t.clone(),
            None => HashMap::new(),
        };

        let vpc_config = cluster.resources_vpc_config();
        let subnet_ids = vpc_config
            .map(|v| v.subnet_ids().iter().map(|s| s.to_string()).collect())
            .unwrap_or_default();
        let security_group_ids = vpc_config
            .map(|v| {
                v.security_group_ids()
                    .iter()
                    .map(|s| s.to_string())
                    .collect()
            })
            .unwrap_or_default();
        let endpoint_public_access = vpc_config.map(|v| v.endpoint_public_access());
        let endpoint_private_access = vpc_config.map(|v| v.endpoint_private_access());

        let certificate_authority = cluster
            .certificate_authority()
            .and_then(|ca| ca.data())
            .map(|s| s.to_string());

        Ok(EksClusterInfo {
            name: cluster.name().unwrap_or_default().to_string(),
            arn: cluster.arn().unwrap_or_default().to_string(),
            status: cluster.status().map(|s| s.as_str().to_string()),
            version: cluster.version().map(|s| s.to_string()),
            role_arn: cluster.role_arn().map(|s| s.to_string()),
            endpoint: cluster.endpoint().map(|s| s.to_string()),
            certificate_authority,
            subnet_ids,
            security_group_ids,
            endpoint_public_access,
            endpoint_private_access,
            tags,
        })
    }

    async fn list_nodegroups(&self, cluster_name: &str) -> Result<Vec<String>> {
        let mut names = Vec::new();
        let mut next_token: Option<String> = None;

        loop {
            let mut req = self.client.list_nodegroups().cluster_name(cluster_name);
            if let Some(token) = &next_token {
                req = req.next_token(token);
            }
            let output = req.send().await.map_err(|e| {
                anyhow!("Failed to list EKS nodegroups for {}: {}", cluster_name, e)
            })?;

            names.extend(output.nodegroups().iter().map(|s| s.to_string()));

            next_token = output.next_token().map(|s| s.to_string());
            if next_token.is_none() {
                break;
            }
        }

        Ok(names)
    }

    async fn describe_nodegroup(
        &self,
        cluster_name: &str,
        nodegroup_name: &str,
    ) -> Result<EksNodeGroupInfo> {
        let output = self
            .client
            .describe_nodegroup()
            .cluster_name(cluster_name)
            .nodegroup_name(nodegroup_name)
            .send()
            .await
            .map_err(|e| {
                anyhow!(
                    "Failed to describe EKS nodegroup {}/{}: {}",
                    cluster_name,
                    nodegroup_name,
                    e
                )
            })?;

        let ng = output.nodegroup().ok_or_else(|| {
            anyhow!(
                "No nodegroup returned for {}/{}",
                cluster_name,
                nodegroup_name
            )
        })?;

        let tags: HashMap<String, String> = match ng.tags() {
            Some(t) => t.clone(),
            None => HashMap::new(),
        };

        let scaling = ng.scaling_config();
        let min_size = scaling.and_then(|s| s.min_size());
        let max_size = scaling.and_then(|s| s.max_size());
        let desired_size = scaling.and_then(|s| s.desired_size());

        Ok(EksNodeGroupInfo {
            node_group_name: ng.nodegroup_name().unwrap_or_default().to_string(),
            node_group_arn: ng.nodegroup_arn().unwrap_or_default().to_string(),
            cluster_name: ng.cluster_name().unwrap_or_default().to_string(),
            status: ng.status().map(|s| s.as_str().to_string()),
            instance_types: ng.instance_types().iter().map(|s| s.to_string()).collect(),
            min_size,
            max_size,
            desired_size,
            ami_type: ng.ami_type().map(|a| a.as_str().to_string()),
            disk_size: ng.disk_size(),
            tags,
        })
    }
}
