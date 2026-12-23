#![allow(dead_code)]
use serde::{Deserialize, Serialize};

use super::aws_iam::Tag;

/// WAFv2 Web ACL
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WafWebAcl {
    pub id: String,
    pub name: String,
    pub arn: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub scope: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capacity: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rules: Option<Vec<serde_json::Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Tag>>,
}

/// WAFv2 Rule Group
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WafRuleGroup {
    pub id: String,
    pub name: String,
    pub arn: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub scope: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capacity: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Tag>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_waf_web_acl_serde_roundtrip() {
        let acl = WafWebAcl {
            id: "web-acl-id-123".to_string(),
            name: "my-web-acl".to_string(),
            arn: "arn:aws:wafv2:us-east-1:123456789012:regional/webacl/my-web-acl/abc123"
                .to_string(),
            description: Some("Test Web ACL".to_string()),
            scope: "REGIONAL".to_string(),
            capacity: Some(100),
            rules: Some(vec![serde_json::json!({"name": "rule1"})]),
            tags: Some(vec![Tag {
                key: "Environment".to_string(),
                value: "Production".to_string(),
            }]),
        };

        let json = serde_json::to_string(&acl).unwrap();
        let deserialized: WafWebAcl = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.id, acl.id);
        assert_eq!(deserialized.name, "my-web-acl");
        assert_eq!(deserialized.scope, "REGIONAL");
        assert_eq!(deserialized.capacity, Some(100));
    }

    #[test]
    fn test_waf_web_acl_minimal_serde() {
        let acl = WafWebAcl {
            id: "web-acl-id-456".to_string(),
            name: "minimal-acl".to_string(),
            arn: "arn:aws:wafv2:us-east-1:123456789012:regional/webacl/minimal-acl/def456"
                .to_string(),
            description: None,
            scope: "CLOUDFRONT".to_string(),
            capacity: None,
            rules: None,
            tags: None,
        };

        let json = serde_json::to_string(&acl).unwrap();
        assert!(!json.contains("description"));
        assert!(!json.contains("capacity"));
        assert!(!json.contains("rules"));
        assert!(!json.contains("tags"));
        let deserialized: WafWebAcl = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.name, "minimal-acl");
        assert_eq!(deserialized.scope, "CLOUDFRONT");
    }

    #[test]
    fn test_waf_rule_group_serde_roundtrip() {
        let rg = WafRuleGroup {
            id: "rule-group-id-789".to_string(),
            name: "my-rule-group".to_string(),
            arn: "arn:aws:wafv2:us-east-1:123456789012:regional/rulegroup/my-rule-group/ghi789"
                .to_string(),
            description: Some("Test Rule Group".to_string()),
            scope: "REGIONAL".to_string(),
            capacity: Some(50),
            tags: Some(vec![Tag {
                key: "Team".to_string(),
                value: "Security".to_string(),
            }]),
        };

        let json = serde_json::to_string(&rg).unwrap();
        let deserialized: WafRuleGroup = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.id, rg.id);
        assert_eq!(deserialized.name, "my-rule-group");
        assert_eq!(deserialized.capacity, Some(50));
    }

    #[test]
    fn test_waf_rule_group_minimal_serde() {
        let rg = WafRuleGroup {
            id: "rule-group-id-min".to_string(),
            name: "minimal-rg".to_string(),
            arn: "arn:aws:wafv2:us-east-1:123456789012:global/rulegroup/minimal-rg/xyz".to_string(),
            description: None,
            scope: "CLOUDFRONT".to_string(),
            capacity: None,
            tags: None,
        };

        let json = serde_json::to_string(&rg).unwrap();
        assert!(!json.contains("description"));
        assert!(!json.contains("capacity"));
        assert!(!json.contains("tags"));
        let deserialized: WafRuleGroup = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.name, "minimal-rg");
    }
}
