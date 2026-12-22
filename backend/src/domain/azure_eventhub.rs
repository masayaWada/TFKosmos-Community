#![allow(dead_code)]
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Azure Event Hub Namespace
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AzureEventHubNamespace {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource_group: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sku: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capacity: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<HashMap<String, String>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_azure_eventhub_namespace_serde_roundtrip() {
        let ns = AzureEventHubNamespace {
            id:
                "/subscriptions/123/resourceGroups/rg/providers/Microsoft.EventHub/namespaces/ehns1"
                    .to_string(),
            name: "ehns1".to_string(),
            resource_group: Some("rg".to_string()),
            location: Some("japaneast".to_string()),
            sku: Some("Standard".to_string()),
            capacity: Some(1),
            tags: Some(HashMap::from([("env".to_string(), "prod".to_string())])),
        };

        let json = serde_json::to_string(&ns).unwrap();
        let deserialized: AzureEventHubNamespace = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.name, "ehns1");
        assert_eq!(deserialized.sku, Some("Standard".to_string()));
    }
}
