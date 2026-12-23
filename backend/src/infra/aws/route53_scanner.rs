//! AWS Route53スキャナー

use anyhow::Result;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tracing::{debug, info};

use crate::infra::aws::route53_client_trait::Route53ClientOps;
use crate::models::ScanConfig;

/// AWS Route53スキャナー
pub struct AwsRoute53Scanner<C: Route53ClientOps> {
    config: ScanConfig,
    route53_client: Arc<C>,
}

impl<C: Route53ClientOps> AwsRoute53Scanner<C> {
    pub fn new(config: ScanConfig, client: Arc<C>) -> Self {
        Self {
            config,
            route53_client: client,
        }
    }

    #[cfg(test)]
    pub fn new_with_client(config: ScanConfig, client: C) -> Self {
        Self {
            config,
            route53_client: Arc::new(client),
        }
    }

    /// Route53リソースをスキャンし結果をresultsに追加
    pub async fn scan_into(
        &self,
        results: &mut serde_json::Map<String, Value>,
        progress_callback: &(dyn Fn(u32, String) + Send + Sync),
        completed_targets: &AtomicUsize,
        total_targets: usize,
    ) -> Result<()> {
        let scan_targets = &self.config.scan_targets;

        // Hosted Zones
        if scan_targets.get("hosted_zones").copied().unwrap_or(false) {
            debug!("Route53 Hosted Zonesのスキャンを開始");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                "Route53 Hosted Zonesのスキャン中...".to_string(),
            );
            let zones = self.scan_hosted_zones().await?;
            let count = zones.len();
            results.insert("hosted_zones".to_string(), Value::Array(zones));
            completed_targets.fetch_add(1, Ordering::Relaxed);
            debug!(count, "Route53 Hosted Zonesのスキャン完了");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                format!("Route53 Hosted Zonesのスキャン完了: {}件", count),
            );
        } else {
            results.insert("hosted_zones".to_string(), Value::Array(Vec::new()));
        }

        // Route53 Records
        if scan_targets
            .get("route53_records")
            .copied()
            .unwrap_or(false)
        {
            debug!("Route53 Recordsのスキャンを開始");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                "Route53 Recordsのスキャン中...".to_string(),
            );
            let records = self.scan_records().await?;
            let count = records.len();
            results.insert("route53_records".to_string(), Value::Array(records));
            completed_targets.fetch_add(1, Ordering::Relaxed);
            debug!(count, "Route53 Recordsのスキャン完了");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                format!("Route53 Recordsのスキャン完了: {}件", count),
            );
        } else {
            results.insert("route53_records".to_string(), Value::Array(Vec::new()));
        }

        Ok(())
    }

    async fn scan_hosted_zones(&self) -> Result<Vec<Value>> {
        let zones_info = self.route53_client.list_hosted_zones().await?;
        let mut zones = Vec::new();

        for zone in zones_info {
            if !self.apply_name_filter(&zone.name) {
                continue;
            }

            let mut zone_json = json!({
                "zone_id": zone.zone_id,
                "name": zone.name,
                "private_zone": zone.private_zone,
                "record_count": zone.record_count,
            });

            if let Some(comment) = &zone.comment {
                zone_json["comment"] = json!(comment);
            }
            if self.config.include_tags && !zone.tags.is_empty() {
                zone_json["tags"] = json!(zone.tags);
            }

            zones.push(zone_json);
        }

        info!(count = zones.len(), "Route53ホステッドゾーンスキャン完了");
        Ok(zones)
    }

    async fn scan_records(&self) -> Result<Vec<Value>> {
        // First get all hosted zones to iterate their records
        let zones_info = self.route53_client.list_hosted_zones().await?;
        let mut all_records = Vec::new();

        for zone in &zones_info {
            let records_info = self
                .route53_client
                .list_resource_records(&zone.zone_id)
                .await?;

            for record in records_info {
                if !self.apply_name_filter(&record.name) {
                    continue;
                }

                let mut record_json = json!({
                    "zone_id": zone.zone_id,
                    "name": record.name,
                    "type": record.record_type,
                });

                if let Some(ttl) = record.ttl {
                    record_json["ttl"] = json!(ttl);
                }
                if !record.records.is_empty() {
                    record_json["records"] = json!(record.records);
                }
                if let Some(alias) = &record.alias_target {
                    record_json["alias_target"] = json!({
                        "hosted_zone_id": alias.hosted_zone_id,
                        "dns_name": alias.dns_name,
                        "evaluate_target_health": alias.evaluate_target_health,
                    });
                }

                all_records.push(record_json);
            }
        }

        info!(count = all_records.len(), "Route53レコードスキャン完了");
        Ok(all_records)
    }

    fn apply_name_filter(&self, name: &str) -> bool {
        if let Some(prefix) = self.config.filters.get("name_prefix") {
            name.starts_with(prefix)
        } else {
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infra::aws::route53_client_trait::mock::MockRoute53Client;
    use crate::infra::aws::route53_client_trait::{AliasTargetInfo, HostedZoneInfo, RecordInfo};
    use std::collections::HashMap;

    fn make_test_config(targets: Vec<&str>) -> ScanConfig {
        let mut scan_targets = HashMap::new();
        for t in targets {
            scan_targets.insert(t.to_string(), true);
        }
        ScanConfig {
            provider: "aws".to_string(),
            account_id: None,
            profile: None,
            assume_role_arn: None,
            assume_role_session_name: None,
            subscription_id: None,
            tenant_id: None,
            auth_method: None,
            service_principal_config: None,
            scope_type: None,
            scope_value: None,
            scan_targets,
            filters: HashMap::new(),
            include_tags: true,
            multi_account: None,
        }
    }

    #[tokio::test]
    async fn test_scan_hosted_zones() {
        let mut mock = MockRoute53Client::new();
        mock.expect_list_hosted_zones().returning(|| {
            Ok(vec![HostedZoneInfo {
                zone_id: "Z1234567890".to_string(),
                name: "example.com.".to_string(),
                comment: Some("My zone".to_string()),
                private_zone: false,
                record_count: 5,
                tags: HashMap::from([("Environment".to_string(), "Production".to_string())]),
            }])
        });

        let config = make_test_config(vec!["hosted_zones"]);
        let scanner = AwsRoute53Scanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let zones = results.get("hosted_zones").unwrap().as_array().unwrap();
        assert_eq!(zones.len(), 1);
        assert_eq!(zones[0]["zone_id"], "Z1234567890");
        assert_eq!(zones[0]["name"], "example.com.");
        assert_eq!(zones[0]["private_zone"], false);
        assert_eq!(zones[0]["comment"], "My zone");
    }

    #[tokio::test]
    async fn test_scan_records() {
        let mut mock = MockRoute53Client::new();
        mock.expect_list_hosted_zones().returning(|| {
            Ok(vec![HostedZoneInfo {
                zone_id: "Z1234567890".to_string(),
                name: "example.com.".to_string(),
                comment: None,
                private_zone: false,
                record_count: 2,
                tags: HashMap::new(),
            }])
        });
        mock.expect_list_resource_records().returning(|_| {
            Ok(vec![
                RecordInfo {
                    name: "www.example.com.".to_string(),
                    record_type: "A".to_string(),
                    ttl: Some(300),
                    records: vec!["1.2.3.4".to_string()],
                    alias_target: None,
                },
                RecordInfo {
                    name: "alias.example.com.".to_string(),
                    record_type: "A".to_string(),
                    ttl: None,
                    records: vec![],
                    alias_target: Some(AliasTargetInfo {
                        hosted_zone_id: "Z9876543210".to_string(),
                        dns_name: "my-lb.us-east-1.elb.amazonaws.com.".to_string(),
                        evaluate_target_health: true,
                    }),
                },
            ])
        });

        let config = make_test_config(vec!["route53_records"]);
        let scanner = AwsRoute53Scanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let records = results.get("route53_records").unwrap().as_array().unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0]["name"], "www.example.com.");
        assert_eq!(records[0]["type"], "A");
        assert_eq!(records[0]["ttl"], 300);
        assert!(records[1]["alias_target"].is_object());
    }

    #[tokio::test]
    async fn test_disabled_targets_return_empty() {
        let mock = MockRoute53Client::new();
        let config = make_test_config(vec![]);
        let scanner = AwsRoute53Scanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        assert!(results
            .get("hosted_zones")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
        assert!(results
            .get("route53_records")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
    }

    #[tokio::test]
    async fn test_name_prefix_filter() {
        let mut mock = MockRoute53Client::new();
        mock.expect_list_hosted_zones().returning(|| {
            Ok(vec![
                HostedZoneInfo {
                    zone_id: "Z001".to_string(),
                    name: "prod.example.com.".to_string(),
                    comment: None,
                    private_zone: false,
                    record_count: 1,
                    tags: HashMap::new(),
                },
                HostedZoneInfo {
                    zone_id: "Z002".to_string(),
                    name: "dev.example.com.".to_string(),
                    comment: None,
                    private_zone: false,
                    record_count: 1,
                    tags: HashMap::new(),
                },
            ])
        });

        let mut config = make_test_config(vec!["hosted_zones"]);
        config
            .filters
            .insert("name_prefix".to_string(), "prod".to_string());
        let scanner = AwsRoute53Scanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let zones = results.get("hosted_zones").unwrap().as_array().unwrap();
        assert_eq!(zones.len(), 1);
        assert_eq!(zones[0]["name"], "prod.example.com.");
    }
}
