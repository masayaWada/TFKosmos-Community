#![allow(dead_code)]
use serde::{Deserialize, Serialize};

use super::aws_iam::Tag;

/// API Gateway REST API
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestApi {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endpoint_configuration: Option<EndpointConfiguration>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Tag>>,
}

/// REST API エンドポイント設定
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EndpointConfiguration {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub types: Option<Vec<String>>,
}

/// API Gateway v2 HTTP API
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HttpApi {
    pub api_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub protocol_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_endpoint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Tag>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rest_api_serde_roundtrip() {
        let api = RestApi {
            id: "abc123def".to_string(),
            name: Some("my-rest-api".to_string()),
            description: Some("A test REST API".to_string()),
            endpoint_configuration: Some(EndpointConfiguration {
                types: Some(vec!["REGIONAL".to_string()]),
            }),
            tags: Some(vec![Tag {
                key: "Environment".to_string(),
                value: "Production".to_string(),
            }]),
        };

        let json = serde_json::to_string(&api).unwrap();
        let deserialized: RestApi = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.id, "abc123def");
        assert_eq!(deserialized.name, Some("my-rest-api".to_string()));
        assert_eq!(
            deserialized.description,
            Some("A test REST API".to_string())
        );
        assert!(deserialized.endpoint_configuration.is_some());
        let ep = deserialized.endpoint_configuration.unwrap();
        assert_eq!(ep.types, Some(vec!["REGIONAL".to_string()]));
    }

    #[test]
    fn test_rest_api_minimal_serde() {
        let api = RestApi {
            id: "xyz789".to_string(),
            name: None,
            description: None,
            endpoint_configuration: None,
            tags: None,
        };

        let json = serde_json::to_string(&api).unwrap();
        assert!(!json.contains("name"));
        assert!(!json.contains("description"));
        assert!(!json.contains("endpoint_configuration"));
        assert!(!json.contains("tags"));
        let deserialized: RestApi = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.id, "xyz789");
    }

    #[test]
    fn test_http_api_serde_roundtrip() {
        let api = HttpApi {
            api_id: "api-12345".to_string(),
            name: Some("my-http-api".to_string()),
            description: Some("A test HTTP API".to_string()),
            protocol_type: Some("HTTP".to_string()),
            api_endpoint: Some(
                "https://api-12345.execute-api.ap-northeast-1.amazonaws.com".to_string(),
            ),
            tags: Some(vec![Tag {
                key: "Team".to_string(),
                value: "Backend".to_string(),
            }]),
        };

        let json = serde_json::to_string(&api).unwrap();
        let deserialized: HttpApi = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.api_id, "api-12345");
        assert_eq!(deserialized.name, Some("my-http-api".to_string()));
        assert_eq!(deserialized.protocol_type, Some("HTTP".to_string()));
        assert!(deserialized.api_endpoint.is_some());
    }

    #[test]
    fn test_http_api_minimal_serde() {
        let api = HttpApi {
            api_id: "api-99999".to_string(),
            name: None,
            description: None,
            protocol_type: None,
            api_endpoint: None,
            tags: None,
        };

        let json = serde_json::to_string(&api).unwrap();
        assert!(!json.contains("name"));
        assert!(!json.contains("protocol_type"));
        assert!(!json.contains("api_endpoint"));
        let deserialized: HttpApi = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.api_id, "api-99999");
    }
}
