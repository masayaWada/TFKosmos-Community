#![allow(dead_code)]
use serde::{Deserialize, Serialize};

use super::aws_iam::Tag;

/// ECSクラスター
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EcsCluster {
    pub cluster_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cluster_arn: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capacity_providers: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub settings: Option<Vec<EcsClusterSetting>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Tag>>,
}

/// ECSクラスター設定
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EcsClusterSetting {
    pub name: String,
    pub value: String,
}

/// ECSサービス
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EcsService {
    pub service_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service_arn: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cluster_arn: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task_definition: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desired_count: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub launch_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scheduling_strategy: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Tag>>,
}

/// ECSタスク定義
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EcsTaskDefinition {
    pub family: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task_definition_arn: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpu: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub network_mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requires_compatibilities: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub execution_role_arn: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task_role_arn: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub container_definitions: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Tag>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ecs_cluster_serde_roundtrip() {
        let cluster = EcsCluster {
            cluster_name: "my-cluster".to_string(),
            cluster_arn: Some(
                "arn:aws:ecs:ap-northeast-1:123456789012:cluster/my-cluster".to_string(),
            ),
            status: Some("ACTIVE".to_string()),
            capacity_providers: Some(vec!["FARGATE".to_string()]),
            settings: Some(vec![EcsClusterSetting {
                name: "containerInsights".to_string(),
                value: "enabled".to_string(),
            }]),
            tags: Some(vec![Tag {
                key: "Environment".to_string(),
                value: "Production".to_string(),
            }]),
        };

        let json = serde_json::to_string(&cluster).unwrap();
        let deserialized: EcsCluster = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.cluster_name, "my-cluster");
        assert_eq!(deserialized.status, Some("ACTIVE".to_string()));
    }

    #[test]
    fn test_ecs_cluster_minimal_serde() {
        let cluster = EcsCluster {
            cluster_name: "simple-cluster".to_string(),
            cluster_arn: None,
            status: None,
            capacity_providers: None,
            settings: None,
            tags: None,
        };

        let json = serde_json::to_string(&cluster).unwrap();
        assert!(!json.contains("cluster_arn"));
        let deserialized: EcsCluster = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.cluster_name, "simple-cluster");
    }

    #[test]
    fn test_ecs_service_serde_roundtrip() {
        let service = EcsService {
            service_name: "my-service".to_string(),
            service_arn: Some(
                "arn:aws:ecs:ap-northeast-1:123456789012:service/my-cluster/my-service".to_string(),
            ),
            cluster_arn: Some(
                "arn:aws:ecs:ap-northeast-1:123456789012:cluster/my-cluster".to_string(),
            ),
            task_definition: Some("my-task:1".to_string()),
            desired_count: Some(2),
            launch_type: Some("FARGATE".to_string()),
            scheduling_strategy: Some("REPLICA".to_string()),
            tags: None,
        };

        let json = serde_json::to_string(&service).unwrap();
        let deserialized: EcsService = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.service_name, "my-service");
        assert_eq!(deserialized.desired_count, Some(2));
    }

    #[test]
    fn test_ecs_task_definition_serde_roundtrip() {
        let task_def = EcsTaskDefinition {
            family: "my-task".to_string(),
            task_definition_arn: Some(
                "arn:aws:ecs:ap-northeast-1:123456789012:task-definition/my-task:1".to_string(),
            ),
            revision: Some(1),
            cpu: Some("256".to_string()),
            memory: Some("512".to_string()),
            network_mode: Some("awsvpc".to_string()),
            requires_compatibilities: Some(vec!["FARGATE".to_string()]),
            execution_role_arn: Some(
                "arn:aws:iam::123456789012:role/ecsTaskExecutionRole".to_string(),
            ),
            task_role_arn: None,
            container_definitions: Some(serde_json::json!([{
                "name": "app",
                "image": "nginx:latest",
                "portMappings": [{"containerPort": 80}]
            }])),
            tags: None,
        };

        let json = serde_json::to_string(&task_def).unwrap();
        let deserialized: EcsTaskDefinition = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.family, "my-task");
        assert_eq!(deserialized.cpu, Some("256".to_string()));
    }
}
