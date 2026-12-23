#![allow(dead_code)]
use serde::{Deserialize, Serialize};

use super::aws_iam::Tag;

/// EKS VPC設定
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EksVpcConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subnet_ids: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub security_group_ids: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endpoint_public_access: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endpoint_private_access: Option<bool>,
}

/// EKSクラスター
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EksCluster {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arn: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role_arn: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub certificate_authority: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vpc_config: Option<EksVpcConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Tag>>,
}

/// EKSノードグループスケーリング設定
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EksScalingConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_size: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_size: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desired_size: Option<i32>,
}

/// EKSノードグループ
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EksNodeGroup {
    pub node_group_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node_group_arn: Option<String>,
    pub cluster_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instance_types: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scaling_config: Option<EksScalingConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ami_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disk_size: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Tag>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_eks_cluster_serde_roundtrip() {
        let cluster = EksCluster {
            name: "my-cluster".to_string(),
            arn: Some("arn:aws:eks:ap-northeast-1:123456789012:cluster/my-cluster".to_string()),
            status: Some("ACTIVE".to_string()),
            version: Some("1.29".to_string()),
            role_arn: Some("arn:aws:iam::123456789012:role/eks-role".to_string()),
            endpoint: Some("https://ABCDEF.gr7.ap-northeast-1.eks.amazonaws.com".to_string()),
            certificate_authority: Some("LS0tLS1CRUdJTi...".to_string()),
            vpc_config: Some(EksVpcConfig {
                subnet_ids: Some(vec!["subnet-abc".to_string(), "subnet-def".to_string()]),
                security_group_ids: Some(vec!["sg-123".to_string()]),
                endpoint_public_access: Some(true),
                endpoint_private_access: Some(false),
            }),
            tags: Some(vec![Tag {
                key: "Environment".to_string(),
                value: "Production".to_string(),
            }]),
        };

        let json = serde_json::to_string(&cluster).unwrap();
        let deserialized: EksCluster = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.name, "my-cluster");
        assert_eq!(deserialized.version, Some("1.29".to_string()));
        assert!(deserialized.vpc_config.is_some());
    }

    #[test]
    fn test_eks_cluster_minimal_serde() {
        let cluster = EksCluster {
            name: "minimal-cluster".to_string(),
            arn: None,
            status: None,
            version: None,
            role_arn: None,
            endpoint: None,
            certificate_authority: None,
            vpc_config: None,
            tags: None,
        };

        let json = serde_json::to_string(&cluster).unwrap();
        assert!(!json.contains("arn"));
        assert!(!json.contains("vpc_config"));
        let deserialized: EksCluster = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.name, "minimal-cluster");
    }

    #[test]
    fn test_eks_node_group_serde_roundtrip() {
        let node_group = EksNodeGroup {
            node_group_name: "my-node-group".to_string(),
            node_group_arn: Some(
                "arn:aws:eks:ap-northeast-1:123456789012:nodegroup/my-cluster/my-node-group/abc"
                    .to_string(),
            ),
            cluster_name: "my-cluster".to_string(),
            status: Some("ACTIVE".to_string()),
            instance_types: Some(vec!["t3.medium".to_string(), "t3.large".to_string()]),
            scaling_config: Some(EksScalingConfig {
                min_size: Some(1),
                max_size: Some(5),
                desired_size: Some(2),
            }),
            ami_type: Some("AL2_x86_64".to_string()),
            disk_size: Some(20),
            tags: Some(vec![Tag {
                key: "Environment".to_string(),
                value: "Production".to_string(),
            }]),
        };

        let json = serde_json::to_string(&node_group).unwrap();
        let deserialized: EksNodeGroup = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.node_group_name, "my-node-group");
        assert_eq!(deserialized.cluster_name, "my-cluster");
        assert!(deserialized.scaling_config.is_some());
        let sc = deserialized.scaling_config.unwrap();
        assert_eq!(sc.desired_size, Some(2));
    }

    #[test]
    fn test_eks_node_group_minimal_serde() {
        let node_group = EksNodeGroup {
            node_group_name: "minimal-ng".to_string(),
            node_group_arn: None,
            cluster_name: "my-cluster".to_string(),
            status: None,
            instance_types: None,
            scaling_config: None,
            ami_type: None,
            disk_size: None,
            tags: None,
        };

        let json = serde_json::to_string(&node_group).unwrap();
        assert!(!json.contains("scaling_config"));
        let deserialized: EksNodeGroup = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.node_group_name, "minimal-ng");
    }
}
