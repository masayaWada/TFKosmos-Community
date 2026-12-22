#![allow(dead_code)]
use serde::{Deserialize, Serialize};

use super::aws_iam::Tag;

/// KMSキー
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KmsKey {
    pub key_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_arn: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_state: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_usage: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_manager: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub customer_master_key_spec: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Tag>>,
}

/// KMSエイリアス
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KmsAlias {
    pub alias_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alias_arn: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_key_id: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_kms_key_serde_roundtrip() {
        let key = KmsKey {
            key_id: "1234abcd-12ab-34cd-56ef-1234567890ab".to_string(),
            key_arn: Some(
                "arn:aws:kms:ap-northeast-1:123456789012:key/1234abcd-12ab-34cd-56ef-1234567890ab"
                    .to_string(),
            ),
            description: Some("My KMS key".to_string()),
            key_state: Some("Enabled".to_string()),
            key_usage: Some("ENCRYPT_DECRYPT".to_string()),
            origin: Some("AWS_KMS".to_string()),
            key_manager: Some("CUSTOMER".to_string()),
            customer_master_key_spec: Some("SYMMETRIC_DEFAULT".to_string()),
            tags: Some(vec![Tag {
                key: "Environment".to_string(),
                value: "Production".to_string(),
            }]),
        };

        let json = serde_json::to_string(&key).unwrap();
        let deserialized: KmsKey = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.key_id, "1234abcd-12ab-34cd-56ef-1234567890ab");
        assert_eq!(deserialized.key_state, Some("Enabled".to_string()));
    }

    #[test]
    fn test_kms_key_minimal_serde() {
        let key = KmsKey {
            key_id: "minimal-key".to_string(),
            key_arn: None,
            description: None,
            key_state: None,
            key_usage: None,
            origin: None,
            key_manager: None,
            customer_master_key_spec: None,
            tags: None,
        };

        let json = serde_json::to_string(&key).unwrap();
        assert!(!json.contains("key_arn"));
        let deserialized: KmsKey = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.key_id, "minimal-key");
    }

    #[test]
    fn test_kms_alias_serde_roundtrip() {
        let alias = KmsAlias {
            alias_name: "alias/my-key".to_string(),
            alias_arn: Some("arn:aws:kms:ap-northeast-1:123456789012:alias/my-key".to_string()),
            target_key_id: Some("1234abcd-12ab-34cd-56ef-1234567890ab".to_string()),
        };

        let json = serde_json::to_string(&alias).unwrap();
        let deserialized: KmsAlias = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.alias_name, "alias/my-key");
        assert_eq!(
            deserialized.target_key_id,
            Some("1234abcd-12ab-34cd-56ef-1234567890ab".to_string())
        );
    }
}
