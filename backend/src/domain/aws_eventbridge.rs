#![allow(dead_code)]
use serde::{Deserialize, Serialize};

use super::aws_iam::Tag;

/// EventBridgeルール
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventBridgeRule {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arn: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event_bus_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schedule_expression: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event_pattern: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Tag>>,
}

/// EventBridgeターゲット
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventBridgeTarget {
    pub rule_name: String,
    pub target_id: String,
    pub arn: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role_arn: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_eventbridge_rule_serde_roundtrip() {
        let rule = EventBridgeRule {
            name: "my-rule".to_string(),
            arn: Some("arn:aws:events:ap-northeast-1:123456789012:rule/my-rule".to_string()),
            event_bus_name: Some("default".to_string()),
            state: Some("ENABLED".to_string()),
            schedule_expression: Some("rate(5 minutes)".to_string()),
            event_pattern: None,
            description: Some("Test rule".to_string()),
            tags: Some(vec![Tag {
                key: "Environment".to_string(),
                value: "Production".to_string(),
            }]),
        };

        let json = serde_json::to_string(&rule).unwrap();
        let deserialized: EventBridgeRule = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.name, "my-rule");
        assert_eq!(deserialized.state, Some("ENABLED".to_string()));
        assert_eq!(
            deserialized.schedule_expression,
            Some("rate(5 minutes)".to_string())
        );
    }

    #[test]
    fn test_eventbridge_rule_minimal_serde() {
        let rule = EventBridgeRule {
            name: "simple-rule".to_string(),
            arn: None,
            event_bus_name: None,
            state: None,
            schedule_expression: None,
            event_pattern: None,
            description: None,
            tags: None,
        };

        let json = serde_json::to_string(&rule).unwrap();
        assert!(!json.contains("arn"));
        assert!(!json.contains("event_bus_name"));
        let deserialized: EventBridgeRule = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.name, "simple-rule");
    }

    #[test]
    fn test_eventbridge_target_serde_roundtrip() {
        let target = EventBridgeTarget {
            rule_name: "my-rule".to_string(),
            target_id: "target-1".to_string(),
            arn: "arn:aws:lambda:ap-northeast-1:123456789012:function:my-func".to_string(),
            input: Some(r#"{"key": "value"}"#.to_string()),
            input_path: None,
            role_arn: Some("arn:aws:iam::123456789012:role/events-role".to_string()),
        };

        let json = serde_json::to_string(&target).unwrap();
        let deserialized: EventBridgeTarget = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.rule_name, "my-rule");
        assert_eq!(deserialized.target_id, "target-1");
        assert_eq!(deserialized.input, Some(r#"{"key": "value"}"#.to_string()));
    }

    #[test]
    fn test_eventbridge_target_minimal_serde() {
        let target = EventBridgeTarget {
            rule_name: "rule".to_string(),
            target_id: "t1".to_string(),
            arn: "arn:aws:sqs:us-east-1:123456789012:my-queue".to_string(),
            input: None,
            input_path: None,
            role_arn: None,
        };

        let json = serde_json::to_string(&target).unwrap();
        assert!(!json.contains("input_path"));
        assert!(!json.contains("role_arn"));
        let deserialized: EventBridgeTarget = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.rule_name, "rule");
    }
}
