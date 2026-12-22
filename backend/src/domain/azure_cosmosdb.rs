#![allow(dead_code)]
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Azure Cosmos DB アカウント
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AzureCosmosDbAccount {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource_group: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub database_account_offer_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub consistency_policy: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enable_automatic_failover: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<HashMap<String, String>>,
}

/// Azure Cosmos DB SQL データベース
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AzureCosmosDbSqlDatabase {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource_group: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account_name: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_azure_cosmosdb_account_serde_roundtrip() {
        let account = AzureCosmosDbAccount {
            id: "/subscriptions/123/resourceGroups/rg/providers/Microsoft.DocumentDB/databaseAccounts/cosmos1".to_string(),
            name: "cosmos1".to_string(),
            resource_group: Some("rg".to_string()),
            location: Some("japaneast".to_string()),
            kind: Some("GlobalDocumentDB".to_string()),
            database_account_offer_type: Some("Standard".to_string()),
            consistency_policy: Some("Session".to_string()),
            enable_automatic_failover: Some(true),
            tags: Some(HashMap::from([("env".to_string(), "prod".to_string())])),
        };

        let json = serde_json::to_string(&account).unwrap();
        let deserialized: AzureCosmosDbAccount = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.name, "cosmos1");
    }

    #[test]
    fn test_azure_cosmosdb_database_serde_roundtrip() {
        let db = AzureCosmosDbSqlDatabase {
            id: "/subscriptions/123/resourceGroups/rg/providers/Microsoft.DocumentDB/databaseAccounts/cosmos1/sqlDatabases/db1".to_string(),
            name: "db1".to_string(),
            resource_group: Some("rg".to_string()),
            account_name: Some("cosmos1".to_string()),
        };

        let json = serde_json::to_string(&db).unwrap();
        let deserialized: AzureCosmosDbSqlDatabase = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.name, "db1");
        assert_eq!(deserialized.account_name, Some("cosmos1".to_string()));
    }
}
