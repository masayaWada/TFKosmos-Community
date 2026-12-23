#![allow(dead_code)]
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Azure Key Vault
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AzureKeyVault {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource_group: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tenant_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sku_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub soft_delete_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub purge_protection_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<HashMap<String, String>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_azure_keyvault_serde_roundtrip() {
        let vault = AzureKeyVault {
            id: "/subscriptions/123/resourceGroups/rg/providers/Microsoft.KeyVault/vaults/kv1"
                .to_string(),
            name: "kv1".to_string(),
            resource_group: Some("rg".to_string()),
            location: Some("japaneast".to_string()),
            tenant_id: Some("tenant-123".to_string()),
            sku_name: Some("standard".to_string()),
            soft_delete_enabled: Some(true),
            purge_protection_enabled: Some(false),
            tags: Some(HashMap::from([("env".to_string(), "prod".to_string())])),
        };

        let json = serde_json::to_string(&vault).unwrap();
        let deserialized: AzureKeyVault = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.name, "kv1");
        assert_eq!(deserialized.sku_name, Some("standard".to_string()));
    }
}
