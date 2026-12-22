//! AWS CloudFrontスキャナー

use anyhow::Result;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tracing::{debug, info};

use crate::infra::aws::cloudfront_client_trait::CloudFrontClientOps;
use crate::models::ScanConfig;

/// AWS CloudFrontスキャナー
pub struct AwsCloudFrontScanner<C: CloudFrontClientOps> {
    config: ScanConfig,
    client: Arc<C>,
}

impl<C: CloudFrontClientOps> AwsCloudFrontScanner<C> {
    pub fn new(config: ScanConfig, client: Arc<C>) -> Self {
        Self { config, client }
    }

    #[cfg(test)]
    pub fn new_with_client(config: ScanConfig, client: C) -> Self {
        Self {
            config,
            client: Arc::new(client),
        }
    }

    /// CloudFrontリソースをスキャンし結果をresultsに追加
    pub async fn scan_into(
        &self,
        results: &mut serde_json::Map<String, Value>,
        progress_callback: &(dyn Fn(u32, String) + Send + Sync),
        completed_targets: &AtomicUsize,
        total_targets: usize,
    ) -> Result<()> {
        let scan_targets = &self.config.scan_targets;

        // CloudFront Distributions
        if scan_targets
            .get("cloudfront_distributions")
            .copied()
            .unwrap_or(false)
        {
            debug!("CloudFront Distributionsのスキャンを開始");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                "CloudFront Distributionsのスキャン中...".to_string(),
            );
            let distributions = self.scan_distributions().await?;
            let count = distributions.len();
            results.insert(
                "cloudfront_distributions".to_string(),
                Value::Array(distributions),
            );
            completed_targets.fetch_add(1, Ordering::Relaxed);
            debug!(count, "CloudFront Distributionsのスキャン完了");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                format!("CloudFront Distributionsのスキャン完了: {}件", count),
            );
        } else {
            results.insert(
                "cloudfront_distributions".to_string(),
                Value::Array(Vec::new()),
            );
        }

        Ok(())
    }

    async fn scan_distributions(&self) -> Result<Vec<Value>> {
        let dist_list = self.client.list_distributions().await?;
        let mut distributions = Vec::new();

        for dist in &dist_list {
            if !self.apply_name_filter(&dist.comment) {
                continue;
            }

            let origins: Vec<Value> = dist
                .origins
                .iter()
                .map(|o| {
                    let mut origin = json!({
                        "id": o.id,
                        "domain_name": o.domain_name,
                    });
                    if !o.origin_path.is_empty() {
                        origin["origin_path"] = json!(o.origin_path);
                    }
                    origin
                })
                .collect();

            let mut dist_json = json!({
                "id": dist.id,
                "arn": dist.arn,
                "domain_name": dist.domain_name,
                "status": dist.status,
                "enabled": dist.enabled,
            });

            if !dist.comment.is_empty() {
                dist_json["comment"] = json!(dist.comment);
            }
            if !dist.default_root_object.is_empty() {
                dist_json["default_root_object"] = json!(dist.default_root_object);
            }
            if !dist.price_class.is_empty() {
                dist_json["price_class"] = json!(dist.price_class);
            }
            if !dist.web_acl_id.is_empty() {
                dist_json["web_acl_id"] = json!(dist.web_acl_id);
            }
            if !origins.is_empty() {
                dist_json["origins"] = json!(origins);
            }
            if !dist.aliases.is_empty() {
                dist_json["aliases"] = json!(dist.aliases);
            }
            if !dist.tags.is_empty() {
                dist_json["tags"] = json!(dist.tags);
            }

            distributions.push(dist_json);
        }

        info!(
            count = distributions.len(),
            "CloudFrontディストリビューションスキャン完了"
        );
        Ok(distributions)
    }

    fn apply_name_filter(&self, comment: &str) -> bool {
        if let Some(prefix) = self.config.filters.get("name_prefix") {
            comment.starts_with(prefix)
        } else {
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infra::aws::cloudfront_client_trait::mock::MockCloudFrontClient;
    use crate::infra::aws::cloudfront_client_trait::{DistributionInfo, OriginInfo};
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

    fn make_sample_distribution() -> DistributionInfo {
        DistributionInfo {
            id: "E1234567890ABC".to_string(),
            arn: "arn:aws:cloudfront::123456789012:distribution/E1234567890ABC".to_string(),
            domain_name: "d1234567890abc.cloudfront.net".to_string(),
            status: "Deployed".to_string(),
            comment: "My test distribution".to_string(),
            enabled: true,
            default_root_object: "index.html".to_string(),
            price_class: "PriceClass_100".to_string(),
            web_acl_id: "".to_string(),
            origins: vec![OriginInfo {
                id: "my-s3-origin".to_string(),
                domain_name: "my-bucket.s3.amazonaws.com".to_string(),
                origin_path: "/assets".to_string(),
            }],
            aliases: vec!["www.example.com".to_string()],
            tags: HashMap::from([("Environment".to_string(), "Production".to_string())]),
        }
    }

    #[tokio::test]
    async fn test_scan_distributions() {
        let mut mock = MockCloudFrontClient::new();
        mock.expect_list_distributions()
            .returning(|| Ok(vec![make_sample_distribution()]));

        let config = make_test_config(vec!["cloudfront_distributions"]);
        let scanner = AwsCloudFrontScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let dists = results
            .get("cloudfront_distributions")
            .unwrap()
            .as_array()
            .unwrap();
        assert_eq!(dists.len(), 1);
        assert_eq!(dists[0]["id"], "E1234567890ABC");
        assert_eq!(dists[0]["domain_name"], "d1234567890abc.cloudfront.net");
        assert_eq!(dists[0]["enabled"], true);
        assert_eq!(dists[0]["origins"][0]["id"], "my-s3-origin");
        assert_eq!(dists[0]["aliases"][0], "www.example.com");
    }

    #[tokio::test]
    async fn test_disabled_targets_return_empty() {
        let mock = MockCloudFrontClient::new();
        let config = make_test_config(vec![]);
        let scanner = AwsCloudFrontScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        assert!(results
            .get("cloudfront_distributions")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
    }

    #[tokio::test]
    async fn test_name_prefix_filter() {
        let mut mock = MockCloudFrontClient::new();
        let mut dist1 = make_sample_distribution();
        dist1.comment = "prod-cdn".to_string();
        let mut dist2 = make_sample_distribution();
        dist2.id = "E9876543210XYZ".to_string();
        dist2.comment = "dev-cdn".to_string();
        mock.expect_list_distributions()
            .returning(move || Ok(vec![dist1.clone(), dist2.clone()]));

        let mut config = make_test_config(vec!["cloudfront_distributions"]);
        config
            .filters
            .insert("name_prefix".to_string(), "prod".to_string());
        let scanner = AwsCloudFrontScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let dists = results
            .get("cloudfront_distributions")
            .unwrap()
            .as_array()
            .unwrap();
        assert_eq!(dists.len(), 1);
        assert_eq!(dists[0]["id"], "E1234567890ABC");
    }
}
