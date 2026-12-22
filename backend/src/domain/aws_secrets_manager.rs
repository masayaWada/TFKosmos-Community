#![allow(dead_code)]
use serde::{Deserialize, Serialize};

use super::aws_iam::Tag;

/// AWS Secrets Manager シークレット
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Secret {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arn: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kms_key_id: Option<String>,
    #[serde(default)]
    pub rotation_enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation_lambda_arn: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_rotated_date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Tag>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_secret_serde_roundtrip() {
        let secret = Secret {
            name: "prod/database/password".to_string(),
            arn: Some(
                "arn:aws:secretsmanager:ap-northeast-1:123456789012:secret:prod/database/password-AbCdEf"
                    .to_string(),
            ),
            description: Some("Production database password".to_string()),
            kms_key_id: Some("arn:aws:kms:ap-northeast-1:123456789012:key/12345678-1234-1234-1234-123456789012".to_string()),
            rotation_enabled: true,
            rotation_lambda_arn: Some(
                "arn:aws:lambda:ap-northeast-1:123456789012:function:secret-rotator".to_string(),
            ),
            last_rotated_date: Some("2025-06-15T00:00:00Z".to_string()),
            tags: Some(vec![Tag {
                key: "Environment".to_string(),
                value: "Production".to_string(),
            }]),
        };

        let json = serde_json::to_string(&secret).unwrap();
        let deserialized: Secret = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.name, "prod/database/password");
        assert!(deserialized.rotation_enabled);
        assert_eq!(
            deserialized.description,
            Some("Production database password".to_string())
        );
    }

    #[test]
    fn test_secret_minimal_serde() {
        let secret = Secret {
            name: "simple-secret".to_string(),
            arn: None,
            description: None,
            kms_key_id: None,
            rotation_enabled: false,
            rotation_lambda_arn: None,
            last_rotated_date: None,
            tags: None,
        };

        let json = serde_json::to_string(&secret).unwrap();
        assert!(!json.contains("arn"));
        assert!(!json.contains("description"));
        assert!(!json.contains("kms_key_id"));
        let deserialized: Secret = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.name, "simple-secret");
        assert!(!deserialized.rotation_enabled);
    }
}
