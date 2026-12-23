//! EKSクライアント操作の抽象化トレイト

use anyhow::Result;
use async_trait::async_trait;
use std::collections::HashMap;

/// EKSクラスター情報
#[derive(Debug, Clone)]
pub struct EksClusterInfo {
    pub name: String,
    pub arn: String,
    pub status: Option<String>,
    pub version: Option<String>,
    pub role_arn: Option<String>,
    pub endpoint: Option<String>,
    pub certificate_authority: Option<String>,
    pub subnet_ids: Vec<String>,
    pub security_group_ids: Vec<String>,
    pub endpoint_public_access: Option<bool>,
    pub endpoint_private_access: Option<bool>,
    pub tags: HashMap<String, String>,
}

/// EKSノードグループ情報
#[derive(Debug, Clone)]
pub struct EksNodeGroupInfo {
    pub node_group_name: String,
    pub node_group_arn: String,
    pub cluster_name: String,
    pub status: Option<String>,
    pub instance_types: Vec<String>,
    pub min_size: Option<i32>,
    pub max_size: Option<i32>,
    pub desired_size: Option<i32>,
    pub ami_type: Option<String>,
    pub disk_size: Option<i32>,
    pub tags: HashMap<String, String>,
}

/// EKSクライアント操作を抽象化するトレイト
#[async_trait]
pub trait EksClientOps: Send + Sync {
    /// EKSクラスター名一覧を取得
    async fn list_clusters(&self) -> Result<Vec<String>>;

    /// クラスターの詳細情報を取得
    async fn describe_cluster(&self, name: &str) -> Result<EksClusterInfo>;

    /// クラスター内のノードグループ名一覧を取得
    async fn list_nodegroups(&self, cluster_name: &str) -> Result<Vec<String>>;

    /// ノードグループの詳細情報を取得
    async fn describe_nodegroup(
        &self,
        cluster_name: &str,
        nodegroup_name: &str,
    ) -> Result<EksNodeGroupInfo>;
}

#[cfg(test)]
pub mod mock {
    use super::*;
    use mockall::mock;

    mock! {
        pub EksClient {}

        #[async_trait]
        impl EksClientOps for EksClient {
            async fn list_clusters(&self) -> Result<Vec<String>>;
            async fn describe_cluster(&self, name: &str) -> Result<EksClusterInfo>;
            async fn list_nodegroups(&self, cluster_name: &str) -> Result<Vec<String>>;
            async fn describe_nodegroup(&self, cluster_name: &str, nodegroup_name: &str) -> Result<EksNodeGroupInfo>;
        }
    }
}
