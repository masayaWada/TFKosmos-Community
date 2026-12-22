#![allow(dead_code)]
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Azure Application Gateway
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AzureApplicationGateway {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource_group: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sku_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sku_tier: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sku_capacity: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<HashMap<String, String>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_azure_appgateway_serde_roundtrip() {
        let appgw = AzureApplicationGateway {
            id: "/subscriptions/123/resourceGroups/rg/providers/Microsoft.Network/applicationGateways/appgw1".to_string(),
            name: "appgw1".to_string(),
            resource_group: Some("rg".to_string()),
            location: Some("japaneast".to_string()),
            sku_name: Some("Standard_v2".to_string()),
            sku_tier: Some("Standard_v2".to_string()),
            sku_capacity: Some(2),
            tags: Some(HashMap::from([("env".to_string(), "prod".to_string())])),
        };

        let json = serde_json::to_string(&appgw).unwrap();
        let deserialized: AzureApplicationGateway = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.name, "appgw1");
        assert_eq!(deserialized.sku_name, Some("Standard_v2".to_string()));
    }
}
