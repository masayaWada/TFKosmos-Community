//! AWS ECSスキャナー

use anyhow::Result;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tracing::{debug, info};

use crate::infra::aws::ecs_client_trait::EcsClientOps;
use crate::models::ScanConfig;

/// AWS ECSスキャナー
pub struct AwsEcsScanner<C: EcsClientOps> {
    config: ScanConfig,
    ecs_client: Arc<C>,
}

impl<C: EcsClientOps> AwsEcsScanner<C> {
    pub fn new(config: ScanConfig, client: Arc<C>) -> Self {
        Self {
            config,
            ecs_client: client,
        }
    }

    #[cfg(test)]
    pub fn new_with_client(config: ScanConfig, client: C) -> Self {
        Self {
            config,
            ecs_client: Arc::new(client),
        }
    }

    /// ECSリソースをスキャンし結果をresultsに追加
    pub async fn scan_into(
        &self,
        results: &mut serde_json::Map<String, Value>,
        progress_callback: &(dyn Fn(u32, String) + Send + Sync),
        completed_targets: &AtomicUsize,
        total_targets: usize,
    ) -> Result<()> {
        let scan_targets = &self.config.scan_targets;

        // ECS Clusters
        if scan_targets.get("ecs_clusters").copied().unwrap_or(false) {
            debug!("ECS Clustersのスキャンを開始");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                "ECS Clustersのスキャン中...".to_string(),
            );
            let clusters = self.scan_clusters().await?;
            let count = clusters.len();
            results.insert("ecs_clusters".to_string(), Value::Array(clusters));
            completed_targets.fetch_add(1, Ordering::Relaxed);
            debug!(count, "ECS Clustersのスキャン完了");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                format!("ECS Clustersのスキャン完了: {}件", count),
            );
        } else {
            results.insert("ecs_clusters".to_string(), Value::Array(Vec::new()));
        }

        // ECS Services
        if scan_targets.get("ecs_services").copied().unwrap_or(false) {
            debug!("ECS Servicesのスキャンを開始");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                "ECS Servicesのスキャン中...".to_string(),
            );
            let services = self.scan_services().await?;
            let count = services.len();
            results.insert("ecs_services".to_string(), Value::Array(services));
            completed_targets.fetch_add(1, Ordering::Relaxed);
            debug!(count, "ECS Servicesのスキャン完了");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                format!("ECS Servicesのスキャン完了: {}件", count),
            );
        } else {
            results.insert("ecs_services".to_string(), Value::Array(Vec::new()));
        }

        // ECS Task Definitions
        if scan_targets
            .get("ecs_task_definitions")
            .copied()
            .unwrap_or(false)
        {
            debug!("ECS Task Definitionsのスキャンを開始");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                "ECS Task Definitionsのスキャン中...".to_string(),
            );
            let task_defs = self.scan_task_definitions().await?;
            let count = task_defs.len();
            results.insert("ecs_task_definitions".to_string(), Value::Array(task_defs));
            completed_targets.fetch_add(1, Ordering::Relaxed);
            debug!(count, "ECS Task Definitionsのスキャン完了");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                format!("ECS Task Definitionsのスキャン完了: {}件", count),
            );
        } else {
            results.insert("ecs_task_definitions".to_string(), Value::Array(Vec::new()));
        }

        Ok(())
    }

    async fn scan_clusters(&self) -> Result<Vec<Value>> {
        let cluster_arns = self.ecs_client.list_cluster_arns().await?;
        if cluster_arns.is_empty() {
            return Ok(Vec::new());
        }

        let clusters_info = self.ecs_client.describe_clusters(&cluster_arns).await?;
        let mut clusters = Vec::new();

        for cluster in clusters_info {
            if !self.apply_name_filter(&cluster.cluster_name) {
                continue;
            }

            let mut cluster_json = json!({
                "cluster_name": cluster.cluster_name,
                "cluster_arn": cluster.cluster_arn,
            });

            if let Some(status) = &cluster.status {
                cluster_json["status"] = json!(status);
            }
            if !cluster.capacity_providers.is_empty() {
                cluster_json["capacity_providers"] = json!(cluster.capacity_providers);
            }
            if !cluster.settings.is_empty() {
                let settings: Vec<Value> = cluster
                    .settings
                    .iter()
                    .map(|(k, v)| json!({"name": k, "value": v}))
                    .collect();
                cluster_json["settings"] = json!(settings);
            }
            if !cluster.tags.is_empty() {
                cluster_json["tags"] = json!(cluster.tags);
            }

            clusters.push(cluster_json);
        }

        info!(count = clusters.len(), "ECSクラスタースキャン完了");
        Ok(clusters)
    }

    async fn scan_services(&self) -> Result<Vec<Value>> {
        let cluster_arns = self.ecs_client.list_cluster_arns().await?;
        let mut all_services = Vec::new();

        for cluster_arn in &cluster_arns {
            let service_arns = self.ecs_client.list_service_arns(cluster_arn).await?;
            if service_arns.is_empty() {
                continue;
            }

            let services_info = self
                .ecs_client
                .describe_services(cluster_arn, &service_arns)
                .await?;

            for service in services_info {
                if !self.apply_name_filter(&service.service_name) {
                    continue;
                }

                let mut service_json = json!({
                    "service_name": service.service_name,
                    "service_arn": service.service_arn,
                    "cluster_arn": service.cluster_arn,
                    "desired_count": service.desired_count,
                });

                if let Some(td) = &service.task_definition {
                    service_json["task_definition"] = json!(td);
                }
                if let Some(lt) = &service.launch_type {
                    service_json["launch_type"] = json!(lt);
                }
                if let Some(ss) = &service.scheduling_strategy {
                    service_json["scheduling_strategy"] = json!(ss);
                }
                if !service.tags.is_empty() {
                    service_json["tags"] = json!(service.tags);
                }

                all_services.push(service_json);
            }
        }

        info!(count = all_services.len(), "ECSサービススキャン完了");
        Ok(all_services)
    }

    async fn scan_task_definitions(&self) -> Result<Vec<Value>> {
        let families = self.ecs_client.list_task_definition_families().await?;
        let mut task_defs = Vec::new();

        for family in &families {
            if !self.apply_name_filter(family) {
                continue;
            }

            if let Ok(td_info) = self.ecs_client.describe_task_definition(family).await {
                let mut td_json = json!({
                    "family": td_info.family,
                    "task_definition_arn": td_info.task_definition_arn,
                    "revision": td_info.revision,
                });

                if let Some(cpu) = &td_info.cpu {
                    td_json["cpu"] = json!(cpu);
                }
                if let Some(memory) = &td_info.memory {
                    td_json["memory"] = json!(memory);
                }
                if let Some(network_mode) = &td_info.network_mode {
                    td_json["network_mode"] = json!(network_mode);
                }
                if !td_info.requires_compatibilities.is_empty() {
                    td_json["requires_compatibilities"] = json!(td_info.requires_compatibilities);
                }
                if let Some(arn) = &td_info.execution_role_arn {
                    td_json["execution_role_arn"] = json!(arn);
                }
                if let Some(arn) = &td_info.task_role_arn {
                    td_json["task_role_arn"] = json!(arn);
                }
                if let Some(cd_json) = &td_info.container_definitions_json {
                    if let Ok(cd_value) = serde_json::from_str::<Value>(cd_json) {
                        td_json["container_definitions"] = cd_value;
                    }
                }
                if !td_info.tags.is_empty() {
                    td_json["tags"] = json!(td_info.tags);
                }

                task_defs.push(td_json);
            }
        }

        info!(count = task_defs.len(), "ECSタスク定義スキャン完了");
        Ok(task_defs)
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
    use crate::infra::aws::ecs_client_trait::mock::MockEcsClient;
    use crate::infra::aws::ecs_client_trait::{
        EcsClusterInfo, EcsServiceInfo, EcsTaskDefinitionInfo,
    };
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
        let mut mock = MockEcsClient::new();
        mock.expect_list_cluster_arns().returning(|| {
            Ok(vec![
                "arn:aws:ecs:ap-northeast-1:123456789012:cluster/test-cluster".to_string(),
            ])
        });
        mock.expect_describe_clusters().returning(|_| {
            Ok(vec![EcsClusterInfo {
                cluster_name: "test-cluster".to_string(),
                cluster_arn: "arn:aws:ecs:ap-northeast-1:123456789012:cluster/test-cluster"
                    .to_string(),
                status: Some("ACTIVE".to_string()),
                capacity_providers: vec!["FARGATE".to_string()],
                settings: vec![],
                tags: HashMap::new(),
            }])
        });

        let config = make_test_config(vec!["ecs_clusters"]);
        let scanner = AwsEcsScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let clusters = results.get("ecs_clusters").unwrap().as_array().unwrap();
        assert_eq!(clusters.len(), 1);
        assert_eq!(clusters[0]["cluster_name"], "test-cluster");
        assert_eq!(clusters[0]["status"], "ACTIVE");
    }

    #[tokio::test]
    async fn test_scan_services() {
        let mut mock = MockEcsClient::new();
        mock.expect_list_cluster_arns().returning(|| {
            Ok(vec![
                "arn:aws:ecs:ap-northeast-1:123456789012:cluster/test-cluster".to_string(),
            ])
        });
        mock.expect_list_service_arns().returning(|_| {
            Ok(vec![
                "arn:aws:ecs:ap-northeast-1:123456789012:service/test-cluster/my-service"
                    .to_string(),
            ])
        });
        mock.expect_describe_services().returning(|_, _| {
            Ok(vec![EcsServiceInfo {
                service_name: "my-service".to_string(),
                service_arn:
                    "arn:aws:ecs:ap-northeast-1:123456789012:service/test-cluster/my-service"
                        .to_string(),
                cluster_arn: "arn:aws:ecs:ap-northeast-1:123456789012:cluster/test-cluster"
                    .to_string(),
                task_definition: Some("my-task:1".to_string()),
                desired_count: 2,
                launch_type: Some("FARGATE".to_string()),
                scheduling_strategy: Some("REPLICA".to_string()),
                tags: HashMap::new(),
            }])
        });

        let config = make_test_config(vec!["ecs_services"]);
        let scanner = AwsEcsScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let services = results.get("ecs_services").unwrap().as_array().unwrap();
        assert_eq!(services.len(), 1);
        assert_eq!(services[0]["service_name"], "my-service");
        assert_eq!(services[0]["desired_count"], 2);
    }

    #[tokio::test]
    async fn test_scan_task_definitions() {
        let mut mock = MockEcsClient::new();
        mock.expect_list_task_definition_families()
            .returning(|| Ok(vec!["my-task".to_string()]));
        mock.expect_describe_task_definition().returning(|_| {
            Ok(EcsTaskDefinitionInfo {
                family: "my-task".to_string(),
                task_definition_arn:
                    "arn:aws:ecs:ap-northeast-1:123456789012:task-definition/my-task:1".to_string(),
                revision: 1,
                cpu: Some("256".to_string()),
                memory: Some("512".to_string()),
                network_mode: Some("awsvpc".to_string()),
                requires_compatibilities: vec!["FARGATE".to_string()],
                execution_role_arn: Some(
                    "arn:aws:iam::123456789012:role/ecsTaskExecutionRole".to_string(),
                ),
                task_role_arn: None,
                container_definitions_json: Some(
                    r#"[{"name":"app","image":"nginx:latest"}]"#.to_string(),
                ),
                tags: HashMap::new(),
            })
        });

        let config = make_test_config(vec!["ecs_task_definitions"]);
        let scanner = AwsEcsScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let task_defs = results
            .get("ecs_task_definitions")
            .unwrap()
            .as_array()
            .unwrap();
        assert_eq!(task_defs.len(), 1);
        assert_eq!(task_defs[0]["family"], "my-task");
        assert_eq!(task_defs[0]["cpu"], "256");
    }

    #[tokio::test]
    async fn test_disabled_targets_return_empty() {
        let mock = MockEcsClient::new();
        let config = make_test_config(vec![]);
        let scanner = AwsEcsScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        assert!(results
            .get("ecs_clusters")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
        assert!(results
            .get("ecs_services")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
        assert!(results
            .get("ecs_task_definitions")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
    }

    #[tokio::test]
    async fn test_name_prefix_filter() {
        let mut mock = MockEcsClient::new();
        mock.expect_list_cluster_arns().returning(|| {
            Ok(vec![
                "arn:aws:ecs:ap-northeast-1:123456789012:cluster/prod-cluster".to_string(),
                "arn:aws:ecs:ap-northeast-1:123456789012:cluster/dev-cluster".to_string(),
            ])
        });
        mock.expect_describe_clusters().returning(|_| {
            Ok(vec![
                EcsClusterInfo {
                    cluster_name: "prod-cluster".to_string(),
                    cluster_arn: "arn:aws:ecs:ap-northeast-1:123456789012:cluster/prod-cluster"
                        .to_string(),
                    status: Some("ACTIVE".to_string()),
                    capacity_providers: vec![],
                    settings: vec![],
                    tags: HashMap::new(),
                },
                EcsClusterInfo {
                    cluster_name: "dev-cluster".to_string(),
                    cluster_arn: "arn:aws:ecs:ap-northeast-1:123456789012:cluster/dev-cluster"
                        .to_string(),
                    status: Some("ACTIVE".to_string()),
                    capacity_providers: vec![],
                    settings: vec![],
                    tags: HashMap::new(),
                },
            ])
        });

        let mut config = make_test_config(vec!["ecs_clusters"]);
        config
            .filters
            .insert("name_prefix".to_string(), "prod".to_string());
        let scanner = AwsEcsScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let clusters = results.get("ecs_clusters").unwrap().as_array().unwrap();
        assert_eq!(clusters.len(), 1);
        assert_eq!(clusters[0]["cluster_name"], "prod-cluster");
    }
}
