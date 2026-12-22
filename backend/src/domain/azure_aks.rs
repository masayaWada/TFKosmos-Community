#![allow(dead_code)]
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Azure AKS マネージドクラスター
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AzureAksCluster {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource_group: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kubernetes_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dns_prefix: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node_resource_group: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_pool_profiles: Option<Vec<AzureAksAgentPool>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<HashMap<String, String>>,
}

/// AKS エージェントプール
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AzureAksAgentPool {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vm_size: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub os_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_azure_aks_cluster_serde_roundtrip() {
        let cluster = AzureAksCluster {
            id: "/subscriptions/123/resourceGroups/rg/providers/Microsoft.ContainerService/managedClusters/aks1".to_string(),
            name: "aks1".to_string(),
            resource_group: Some("rg".to_string()),
            location: Some("japaneast".to_string()),
            kubernetes_version: Some("1.28.0".to_string()),
            dns_prefix: Some("aks1-dns".to_string()),
            node_resource_group: Some("MC_rg_aks1_japaneast".to_string()),
            agent_pool_profiles: Some(vec![AzureAksAgentPool {
                name: Some("default".to_string()),
                count: Some(3),
                vm_size: Some("Standard_DS2_v2".to_string()),
                os_type: Some("Linux".to_string()),
                mode: Some("System".to_string()),
            }]),
            tags: Some(HashMap::from([("env".to_string(), "prod".to_string())])),
        };

        let json = serde_json::to_string(&cluster).unwrap();
        let deserialized: AzureAksCluster = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.name, "aks1");
        assert_eq!(deserialized.kubernetes_version, Some("1.28.0".to_string()));
    }
}
