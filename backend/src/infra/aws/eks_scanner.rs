//! AWS EKSスキャナー

use anyhow::Result;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tracing::{debug, info};

use crate::infra::aws::eks_client_trait::EksClientOps;
use crate::models::ScanConfig;

/// AWS EKSスキャナー
pub struct AwsEksScanner<C: EksClientOps> {
    config: ScanConfig,
    eks_client: Arc<C>,
}

impl<C: EksClientOps> AwsEksScanner<C> {
    /// 本番用・テスト用共通：クライアントを指定してスキャナーを作成
    pub fn new(config: ScanConfig, client: Arc<C>) -> Self {
        Self {
            config,
            eks_client: client,
        }
    }

    /// テスト用：モッククライアントを使用してスキャナーを作成
    #[cfg(test)]
    pub fn new_with_client(config: ScanConfig, client: C) -> Self {
        Self {
            config,
            eks_client: Arc::new(client),
        }
    }

    /// EKSリソースをスキャンし結果をresultsに追加
    pub async fn scan_into(
        &self,
        results: &mut serde_json::Map<String, Value>,
        progress_callback: &(dyn Fn(u32, String) + Send + Sync),
        completed_targets: &AtomicUsize,
        total_targets: usize,
    ) -> Result<()> {
        let scan_targets = &self.config.scan_targets;

        // EKS Clusters
        if scan_targets.get("eks_clusters").copied().unwrap_or(false) {
            debug!("EKS Clustersのスキャンを開始");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                "EKS Clustersのスキャン中...".to_string(),
            );
            let clusters = self.scan_clusters().await?;
            let count = clusters.len();
            results.insert("eks_clusters".to_string(), Value::Array(clusters));
            completed_targets.fetch_add(1, Ordering::Relaxed);
            debug!(count, "EKS Clustersのスキャン完了");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                format!("EKS Clustersのスキャン完了: {}件", count),
            );
        } else {
            results.insert("eks_clusters".to_string(), Value::Array(Vec::new()));
        }

        // EKS Node Groups
        if scan_targets
            .get("eks_node_groups")
            .copied()
            .unwrap_or(false)
        {
            debug!("EKS Node Groupsのスキャンを開始");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                "EKS Node Groupsのスキャン中...".to_string(),
            );
            let node_groups = self.scan_node_groups().await?;
            let count = node_groups.len();
            results.insert("eks_node_groups".to_string(), Value::Array(node_groups));
            completed_targets.fetch_add(1, Ordering::Relaxed);
            debug!(count, "EKS Node Groupsのスキャン完了");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                format!("EKS Node Groupsのスキャン完了: {}件", count),
            );
        } else {
            results.insert("eks_node_groups".to_string(), Value::Array(Vec::new()));
        }

        Ok(())
    }

    /// EKSクラスターをスキャン
    async fn scan_clusters(&self) -> Result<Vec<Value>> {
        let cluster_names = self.eks_client.list_clusters().await?;
        let mut clusters = Vec::new();

        for name in cluster_names {
            if !self.apply_name_filter(&name) {
                continue;
            }

            match self.eks_client.describe_cluster(&name).await {
                Ok(cluster_info) => {
                    let mut cluster_json = json!({
                        "name": cluster_info.name,
                        "arn": cluster_info.arn,
                    });

                    if let Some(status) = &cluster_info.status {
                        cluster_json["status"] = json!(status);
                    }
                    if let Some(version) = &cluster_info.version {
                        cluster_json["version"] = json!(version);
                    }
                    if let Some(role_arn) = &cluster_info.role_arn {
                        cluster_json["role_arn"] = json!(role_arn);
                    }
                    if let Some(endpoint) = &cluster_info.endpoint {
                        cluster_json["endpoint"] = json!(endpoint);
                    }
                    if let Some(ca) = &cluster_info.certificate_authority {
                        cluster_json["certificate_authority"] = json!(ca);
                    }

                    if !cluster_info.subnet_ids.is_empty()
                        || !cluster_info.security_group_ids.is_empty()
                    {
                        let mut vpc_config = json!({});
                        if !cluster_info.subnet_ids.is_empty() {
                            vpc_config["subnet_ids"] = json!(cluster_info.subnet_ids);
                        }
                        if !cluster_info.security_group_ids.is_empty() {
                            vpc_config["security_group_ids"] =
                                json!(cluster_info.security_group_ids);
                        }
                        if let Some(pub_access) = cluster_info.endpoint_public_access {
                            vpc_config["endpoint_public_access"] = json!(pub_access);
                        }
                        if let Some(priv_access) = cluster_info.endpoint_private_access {
                            vpc_config["endpoint_private_access"] = json!(priv_access);
                        }
                        cluster_json["vpc_config"] = vpc_config;
                    }

                    if !cluster_info.tags.is_empty() {
                        cluster_json["tags"] = json!(cluster_info.tags);
                    }

                    clusters.push(cluster_json);
                }
                Err(e) => {
                    debug!(cluster = %name, error = %e, "クラスター詳細の取得に失敗、スキップ");
                }
            }
        }

        info!(count = clusters.len(), "EKSクラスタースキャン完了");
        Ok(clusters)
    }

    /// EKSノードグループをスキャン
    async fn scan_node_groups(&self) -> Result<Vec<Value>> {
        let cluster_names = self.eks_client.list_clusters().await?;
        let mut node_groups = Vec::new();

        for cluster_name in cluster_names {
            if !self.apply_name_filter(&cluster_name) {
                continue;
            }

            let ng_names = match self.eks_client.list_nodegroups(&cluster_name).await {
                Ok(names) => names,
                Err(e) => {
                    debug!(
                        cluster = %cluster_name,
                        error = %e,
                        "ノードグループ一覧の取得に失敗、スキップ"
                    );
                    continue;
                }
            };

            for ng_name in ng_names {
                match self
                    .eks_client
                    .describe_nodegroup(&cluster_name, &ng_name)
                    .await
                {
                    Ok(ng_info) => {
                        let mut ng_json = json!({
                            "node_group_name": ng_info.node_group_name,
                            "node_group_arn": ng_info.node_group_arn,
                            "cluster_name": ng_info.cluster_name,
                        });

                        if let Some(status) = &ng_info.status {
                            ng_json["status"] = json!(status);
                        }
                        if !ng_info.instance_types.is_empty() {
                            ng_json["instance_types"] = json!(ng_info.instance_types);
                        }

                        if ng_info.min_size.is_some()
                            || ng_info.max_size.is_some()
                            || ng_info.desired_size.is_some()
                        {
                            let mut scaling = json!({});
                            if let Some(min) = ng_info.min_size {
                                scaling["min_size"] = json!(min);
                            }
                            if let Some(max) = ng_info.max_size {
                                scaling["max_size"] = json!(max);
                            }
                            if let Some(desired) = ng_info.desired_size {
                                scaling["desired_size"] = json!(desired);
                            }
                            ng_json["scaling_config"] = scaling;
                        }

                        if let Some(ami_type) = &ng_info.ami_type {
                            ng_json["ami_type"] = json!(ami_type);
                        }
                        if let Some(disk_size) = ng_info.disk_size {
                            ng_json["disk_size"] = json!(disk_size);
                        }
                        if !ng_info.tags.is_empty() {
                            ng_json["tags"] = json!(ng_info.tags);
                        }

                        node_groups.push(ng_json);
                    }
                    Err(e) => {
                        debug!(
                            cluster = %cluster_name,
                            node_group = %ng_name,
                            error = %e,
                            "ノードグループ詳細の取得に失敗、スキップ"
                        );
                    }
                }
            }
        }

        info!(count = node_groups.len(), "EKSノードグループスキャン完了");
        Ok(node_groups)
    }

    fn apply_name_filter(&self, name: &str) -> bool {
        if let Some(prefix) = self.config.filters.get("name_prefix") {
            name.starts_with(prefix)
        } else {
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infra::aws::eks_client_trait::mock::MockEksClient;
    use crate::infra::aws::eks_client_trait::{EksClusterInfo, EksNodeGroupInfo};
    use std::collections::HashMap;

    fn make_test_config(targets: Vec<&str>) -> ScanConfig {
        let mut scan_targets = HashMap::new();
        for t in targets {
            scan_targets.insert(t.to_string(), true);
        }
        ScanConfig {
            provider: "aws".to_string(),
            account_id: None,
            profile: None,
            assume_role_arn: None,
            assume_role_session_name: None,
            subscription_id: None,
            tenant_id: None,
            auth_method: None,
            service_principal_config: None,
            scope_type: None,
            scope_value: None,
            scan_targets,
            filters: HashMap::new(),
            include_tags: true,
            multi_account: None,
        }
    }

    #[tokio::test]
    async fn test_scan_clusters() {
        let mut mock = MockEksClient::new();
        mock.expect_list_clusters()
            .returning(|| Ok(vec!["test-cluster".to_string()]));
        mock.expect_describe_cluster().returning(|_| {
            Ok(EksClusterInfo {
                name: "test-cluster".to_string(),
                arn: "arn:aws:eks:ap-northeast-1:123456789012:cluster/test-cluster".to_string(),
                status: Some("ACTIVE".to_string()),
                version: Some("1.29".to_string()),
                role_arn: Some("arn:aws:iam::123456789012:role/eks-role".to_string()),
                endpoint: Some("https://abc.eks.amazonaws.com".to_string()),
                certificate_authority: Some("LS0tLS1C".to_string()),
                subnet_ids: vec!["subnet-abc".to_string()],
                security_group_ids: vec!["sg-123".to_string()],
                endpoint_public_access: Some(true),
                endpoint_private_access: Some(false),
                tags: HashMap::from([("Env".to_string(), "prod".to_string())]),
            })
        });

        let config = make_test_config(vec!["eks_clusters"]);
        let scanner = AwsEksScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let clusters = results.get("eks_clusters").unwrap().as_array().unwrap();
        assert_eq!(clusters.len(), 1);
        assert_eq!(clusters[0]["name"], "test-cluster");
        assert_eq!(clusters[0]["version"], "1.29");
        assert!(clusters[0]["vpc_config"]["subnet_ids"].is_array());
    }

    #[tokio::test]
    async fn test_scan_node_groups() {
        let mut mock = MockEksClient::new();
        mock.expect_list_clusters()
            .returning(|| Ok(vec!["test-cluster".to_string()]));
        mock.expect_list_nodegroups()
            .returning(|_| Ok(vec!["test-ng".to_string()]));
        mock.expect_describe_nodegroup().returning(|_, _| {
            Ok(EksNodeGroupInfo {
                node_group_name: "test-ng".to_string(),
                node_group_arn:
                    "arn:aws:eks:ap-northeast-1:123456789012:nodegroup/test-cluster/test-ng/abc"
                        .to_string(),
                cluster_name: "test-cluster".to_string(),
                status: Some("ACTIVE".to_string()),
                instance_types: vec!["t3.medium".to_string()],
                min_size: Some(1),
                max_size: Some(3),
                desired_size: Some(2),
                ami_type: Some("AL2_x86_64".to_string()),
                disk_size: Some(20),
                tags: HashMap::new(),
            })
        });

        let config = make_test_config(vec!["eks_node_groups"]);
        let scanner = AwsEksScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let ngs = results.get("eks_node_groups").unwrap().as_array().unwrap();
        assert_eq!(ngs.len(), 1);
        assert_eq!(ngs[0]["node_group_name"], "test-ng");
        assert_eq!(ngs[0]["cluster_name"], "test-cluster");
        assert_eq!(ngs[0]["scaling_config"]["desired_size"], 2);
    }

    #[tokio::test]
    async fn test_name_prefix_filter() {
        let mut mock = MockEksClient::new();
        mock.expect_list_clusters()
            .returning(|| Ok(vec!["prod-cluster".to_string(), "dev-cluster".to_string()]));
        mock.expect_describe_cluster().returning(|name| {
            Ok(EksClusterInfo {
                name: name.to_string(),
                arn: format!("arn:aws:eks:ap-northeast-1:123456789012:cluster/{}", name),
                status: Some("ACTIVE".to_string()),
                version: Some("1.29".to_string()),
                role_arn: None,
                endpoint: None,
                certificate_authority: None,
                subnet_ids: Vec::new(),
                security_group_ids: Vec::new(),
                endpoint_public_access: None,
                endpoint_private_access: None,
                tags: HashMap::new(),
            })
        });

        let mut config = make_test_config(vec!["eks_clusters"]);
        config
            .filters
            .insert("name_prefix".to_string(), "prod".to_string());
        let scanner = AwsEksScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let clusters = results.get("eks_clusters").unwrap().as_array().unwrap();
        assert_eq!(clusters.len(), 1);
        assert_eq!(clusters[0]["name"], "prod-cluster");
    }

    #[tokio::test]
    async fn test_empty_targets_produce_empty_arrays() {
        let mock = MockEksClient::new();
        let config = make_test_config(vec![]);
        let scanner = AwsEksScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        assert!(results
            .get("eks_clusters")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
        assert!(results
            .get("eks_node_groups")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
    }
}
