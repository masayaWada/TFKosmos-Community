//! ECSクライアント操作の抽象化トレイト

use anyhow::Result;
use async_trait::async_trait;
use std::collections::HashMap;

/// ECSクラスター情報
#[derive(Debug, Clone)]
pub struct EcsClusterInfo {
    pub cluster_name: String,
    pub cluster_arn: String,
    pub status: Option<String>,
    pub capacity_providers: Vec<String>,
    pub settings: Vec<(String, String)>,
    pub tags: HashMap<String, String>,
}

/// ECSサービス情報
#[derive(Debug, Clone)]
pub struct EcsServiceInfo {
    pub service_name: String,
    pub service_arn: String,
    pub cluster_arn: String,
    pub task_definition: Option<String>,
    pub desired_count: i32,
    pub launch_type: Option<String>,
    pub scheduling_strategy: Option<String>,
    pub tags: HashMap<String, String>,
}

/// ECSタスク定義情報
#[derive(Debug, Clone)]
pub struct EcsTaskDefinitionInfo {
    pub family: String,
    pub task_definition_arn: String,
    pub revision: i32,
    pub cpu: Option<String>,
    pub memory: Option<String>,
    pub network_mode: Option<String>,
    pub requires_compatibilities: Vec<String>,
    pub execution_role_arn: Option<String>,
    pub task_role_arn: Option<String>,
    pub container_definitions_json: Option<String>,
    pub tags: HashMap<String, String>,
}

/// ECSクライアント操作を抽象化するトレイト
#[async_trait]
pub trait EcsClientOps: Send + Sync {
    /// ECSクラスターARN一覧を取得
    async fn list_cluster_arns(&self) -> Result<Vec<String>>;

    /// クラスターの詳細情報を取得
    async fn describe_clusters(&self, cluster_arns: &[String]) -> Result<Vec<EcsClusterInfo>>;

    /// クラスター内のサービスARN一覧を取得
    async fn list_service_arns(&self, cluster_arn: &str) -> Result<Vec<String>>;

    /// サービスの詳細情報を取得
    async fn describe_services(
        &self,
        cluster_arn: &str,
        service_arns: &[String],
    ) -> Result<Vec<EcsServiceInfo>>;

    /// タスク定義ファミリー一覧を取得
    async fn list_task_definition_families(&self) -> Result<Vec<String>>;

    /// タスク定義の詳細情報を取得（最新リビジョン）
    async fn describe_task_definition(&self, family: &str) -> Result<EcsTaskDefinitionInfo>;
}

#[cfg(test)]
pub mod mock {
    use super::*;
    use mockall::mock;

    mock! {
        pub EcsClient {}

        #[async_trait]
        impl EcsClientOps for EcsClient {
            async fn list_cluster_arns(&self) -> Result<Vec<String>>;
            async fn describe_clusters(&self, cluster_arns: &[String]) -> Result<Vec<EcsClusterInfo>>;
            async fn list_service_arns(&self, cluster_arn: &str) -> Result<Vec<String>>;
            async fn describe_services(&self, cluster_arn: &str, service_arns: &[String]) -> Result<Vec<EcsServiceInfo>>;
            async fn list_task_definition_families(&self) -> Result<Vec<String>>;
            async fn describe_task_definition(&self, family: &str) -> Result<EcsTaskDefinitionInfo>;
        }
    }
}
