#![allow(dead_code)]
use serde::{Deserialize, Serialize};

use super::aws_iam::Tag;

/// Route53ホステッドゾーン
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Route53HostedZone {
    pub zone_id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    pub private_zone: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub record_count: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Tag>>,
}

/// Route53レコードのエイリアスターゲット
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Route53AliasTarget {
    pub hosted_zone_id: String,
    pub dns_name: String,
    pub evaluate_target_health: bool,
}

/// Route53レコード
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Route53Record {
    pub zone_id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub type_: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ttl: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub records: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alias_target: Option<Route53AliasTarget>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hosted_zone_serde_roundtrip() {
        let zone = Route53HostedZone {
            zone_id: "Z1234567890".to_string(),
            name: "example.com.".to_string(),
            comment: Some("My hosted zone".to_string()),
            private_zone: false,
            record_count: Some(5),
            tags: Some(vec![Tag {
                key: "Environment".to_string(),
                value: "Production".to_string(),
            }]),
        };

        let json = serde_json::to_string(&zone).unwrap();
        let deserialized: Route53HostedZone = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.zone_id, "Z1234567890");
        assert_eq!(deserialized.name, "example.com.");
        assert!(!deserialized.private_zone);
        assert_eq!(deserialized.record_count, Some(5));
    }

    #[test]
    fn test_hosted_zone_minimal_serde() {
        let zone = Route53HostedZone {
            zone_id: "Z0000000001".to_string(),
            name: "minimal.com.".to_string(),
            comment: None,
            private_zone: true,
            record_count: None,
            tags: None,
        };

        let json = serde_json::to_string(&zone).unwrap();
        assert!(!json.contains("comment"));
        assert!(!json.contains("tags"));
        let deserialized: Route53HostedZone = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.zone_id, "Z0000000001");
        assert!(deserialized.private_zone);
    }

    #[test]
    fn test_record_serde_roundtrip() {
        let record = Route53Record {
            zone_id: "Z1234567890".to_string(),
            name: "www.example.com.".to_string(),
            type_: "A".to_string(),
            ttl: Some(300),
            records: Some(vec!["1.2.3.4".to_string(), "5.6.7.8".to_string()]),
            alias_target: None,
        };

        let json = serde_json::to_string(&record).unwrap();
        let deserialized: Route53Record = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.name, "www.example.com.");
        assert_eq!(deserialized.type_, "A");
        assert_eq!(deserialized.ttl, Some(300));
        assert_eq!(deserialized.records.as_ref().unwrap().len(), 2);
    }

    #[test]
    fn test_record_alias_serde_roundtrip() {
        let record = Route53Record {
            zone_id: "Z1234567890".to_string(),
            name: "alias.example.com.".to_string(),
            type_: "A".to_string(),
            ttl: None,
            records: None,
            alias_target: Some(Route53AliasTarget {
                hosted_zone_id: "Z9876543210".to_string(),
                dns_name: "my-lb-1234.us-east-1.elb.amazonaws.com.".to_string(),
                evaluate_target_health: true,
            }),
        };

        let json = serde_json::to_string(&record).unwrap();
        let deserialized: Route53Record = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.name, "alias.example.com.");
        assert!(deserialized.alias_target.is_some());
        let alias = deserialized.alias_target.unwrap();
        assert_eq!(alias.hosted_zone_id, "Z9876543210");
        assert!(alias.evaluate_target_health);
    }
}
