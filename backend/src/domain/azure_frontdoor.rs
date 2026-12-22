#![allow(dead_code)]
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Azure Front Door プロファイル
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AzureFrontDoorProfile {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource_group: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sku_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<HashMap<String, String>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_azure_frontdoor_profile_serde_roundtrip() {
        let profile = AzureFrontDoorProfile {
            id: "/subscriptions/123/resourceGroups/rg/providers/Microsoft.Cdn/profiles/fd1"
                .to_string(),
            name: "fd1".to_string(),
            resource_group: Some("rg".to_string()),
            location: Some("global".to_string()),
            sku_name: Some("Standard_AzureFrontDoor".to_string()),
            tags: Some(HashMap::from([("env".to_string(), "prod".to_string())])),
        };

        let json = serde_json::to_string(&profile).unwrap();
        let deserialized: AzureFrontDoorProfile = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.name, "fd1");
        assert_eq!(
            deserialized.sku_name,
            Some("Standard_AzureFrontDoor".to_string())
        );
    }
}
