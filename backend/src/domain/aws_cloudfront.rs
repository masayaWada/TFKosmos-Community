#![allow(dead_code)]
use serde::{Deserialize, Serialize};

use super::aws_iam::Tag;

/// CloudFront ディストリビューションのオリジン
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudFrontOrigin {
    pub id: String,
    pub domain_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin_path: Option<String>,
}

/// CloudFront ディストリビューション
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudFrontDistribution {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arn: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_root_object: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price_class: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub web_acl_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origins: Option<Vec<CloudFrontOrigin>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aliases: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Tag>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cloudfront_distribution_serde_roundtrip() {
        let distribution = CloudFrontDistribution {
            id: "E1234567890ABC".to_string(),
            arn: Some("arn:aws:cloudfront::123456789012:distribution/E1234567890ABC".to_string()),
            domain_name: Some("d1234567890abc.cloudfront.net".to_string()),
            status: Some("Deployed".to_string()),
            comment: Some("My distribution".to_string()),
            enabled: Some(true),
            default_root_object: Some("index.html".to_string()),
            price_class: Some("PriceClass_100".to_string()),
            web_acl_id: Some("arn:aws:wafv2::123456789012:global/webacl/my-acl/abc123".to_string()),
            origins: Some(vec![CloudFrontOrigin {
                id: "my-s3-origin".to_string(),
                domain_name: "my-bucket.s3.amazonaws.com".to_string(),
                origin_path: Some("/assets".to_string()),
            }]),
            aliases: Some(vec!["www.example.com".to_string()]),
            tags: Some(vec![Tag {
                key: "Environment".to_string(),
                value: "Production".to_string(),
            }]),
        };

        let json = serde_json::to_string(&distribution).unwrap();
        let deserialized: CloudFrontDistribution = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.id, "E1234567890ABC");
        assert_eq!(
            deserialized.domain_name,
            Some("d1234567890abc.cloudfront.net".to_string())
        );
        assert_eq!(deserialized.enabled, Some(true));
        assert_eq!(deserialized.origins.as_ref().unwrap().len(), 1);
        assert_eq!(deserialized.aliases.as_ref().unwrap().len(), 1);
    }

    #[test]
    fn test_cloudfront_distribution_minimal_serde() {
        let distribution = CloudFrontDistribution {
            id: "E9876543210XYZ".to_string(),
            arn: None,
            domain_name: None,
            status: None,
            comment: None,
            enabled: None,
            default_root_object: None,
            price_class: None,
            web_acl_id: None,
            origins: None,
            aliases: None,
            tags: None,
        };

        let json = serde_json::to_string(&distribution).unwrap();
        assert!(!json.contains("arn"));
        assert!(!json.contains("domain_name"));
        assert!(!json.contains("origins"));
        let deserialized: CloudFrontDistribution = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.id, "E9876543210XYZ");
    }

    #[test]
    fn test_cloudfront_origin_serde_roundtrip() {
        let origin = CloudFrontOrigin {
            id: "my-origin".to_string(),
            domain_name: "my-bucket.s3.amazonaws.com".to_string(),
            origin_path: Some("/static".to_string()),
        };

        let json = serde_json::to_string(&origin).unwrap();
        let deserialized: CloudFrontOrigin = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.id, "my-origin");
        assert_eq!(deserialized.domain_name, "my-bucket.s3.amazonaws.com");
        assert_eq!(deserialized.origin_path, Some("/static".to_string()));
    }
}
