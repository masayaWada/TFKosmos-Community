//! AWS API Gatewayスキャナー

use anyhow::Result;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tracing::{debug, info};

use crate::infra::aws::apigateway_client_trait::ApiGatewayClientOps;
use crate::models::ScanConfig;

/// AWS API Gatewayスキャナー
pub struct AwsApiGatewayScanner<C: ApiGatewayClientOps> {
    config: ScanConfig,
    client: Arc<C>,
}

impl<C: ApiGatewayClientOps> AwsApiGatewayScanner<C> {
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

    /// API Gatewayリソースをスキャンし結果をresultsに追加
    pub async fn scan_into(
        &self,
        results: &mut serde_json::Map<String, Value>,
        progress_callback: &(dyn Fn(u32, String) + Send + Sync),
        completed_targets: &AtomicUsize,
        total_targets: usize,
    ) -> Result<()> {
        let scan_targets = &self.config.scan_targets;

        // REST APIs
        if scan_targets.get("rest_apis").copied().unwrap_or(false) {
            debug!("REST APIsのスキャンを開始");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                "REST APIsのスキャン中...".to_string(),
            );
            let apis = self.scan_rest_apis().await?;
            let count = apis.len();
            results.insert("rest_apis".to_string(), Value::Array(apis));
            completed_targets.fetch_add(1, Ordering::Relaxed);
            debug!(count, "REST APIsのスキャン完了");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                format!("REST APIsのスキャン完了: {}件", count),
            );
        } else {
            results.insert("rest_apis".to_string(), Value::Array(Vec::new()));
        }

        // HTTP APIs
        if scan_targets.get("http_apis").copied().unwrap_or(false) {
            debug!("HTTP APIsのスキャンを開始");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                "HTTP APIsのスキャン中...".to_string(),
            );
            let apis = self.scan_http_apis().await?;
            let count = apis.len();
            results.insert("http_apis".to_string(), Value::Array(apis));
            completed_targets.fetch_add(1, Ordering::Relaxed);
            debug!(count, "HTTP APIsのスキャン完了");
            progress_callback(
                (completed_targets.load(Ordering::Relaxed) * 100 / total_targets) as u32,
                format!("HTTP APIsのスキャン完了: {}件", count),
            );
        } else {
            results.insert("http_apis".to_string(), Value::Array(Vec::new()));
        }

        Ok(())
    }

    async fn scan_rest_apis(&self) -> Result<Vec<Value>> {
        let rest_apis = self.client.list_rest_apis().await?;
        let mut apis = Vec::new();

        for api in &rest_apis {
            if !self.apply_name_filter(&api.name) {
                continue;
            }

            let mut api_json = json!({
                "id": api.id,
                "name": api.name,
            });

            if let Some(desc) = &api.description {
                api_json["description"] = json!(desc);
            }
            if !api.endpoint_types.is_empty() {
                api_json["endpoint_configuration"] = json!({
                    "types": api.endpoint_types,
                });
            }
            if !api.tags.is_empty() {
                api_json["tags"] = json!(api.tags);
            }

            apis.push(api_json);
        }

        info!(count = apis.len(), "REST APIスキャン完了");
        Ok(apis)
    }

    async fn scan_http_apis(&self) -> Result<Vec<Value>> {
        let http_apis = self.client.list_http_apis().await?;
        let mut apis = Vec::new();

        for api in &http_apis {
            if !self.apply_name_filter(&api.name) {
                continue;
            }

            let mut api_json = json!({
                "api_id": api.api_id,
                "name": api.name,
                "protocol_type": api.protocol_type,
            });

            if let Some(desc) = &api.description {
                api_json["description"] = json!(desc);
            }
            if let Some(endpoint) = &api.api_endpoint {
                api_json["api_endpoint"] = json!(endpoint);
            }
            if !api.tags.is_empty() {
                api_json["tags"] = json!(api.tags);
            }

            apis.push(api_json);
        }

        info!(count = apis.len(), "HTTP APIスキャン完了");
        Ok(apis)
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
    use crate::infra::aws::apigateway_client_trait::mock::MockApiGatewayClient;
    use crate::infra::aws::apigateway_client_trait::{HttpApiInfo, RestApiInfo};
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
    async fn test_scan_rest_apis() {
        let mut mock = MockApiGatewayClient::new();
        mock.expect_list_rest_apis().returning(|| {
            Ok(vec![RestApiInfo {
                id: "abc123".to_string(),
                name: "my-rest-api".to_string(),
                description: Some("Test API".to_string()),
                endpoint_types: vec!["REGIONAL".to_string()],
                tags: HashMap::from([("Env".to_string(), "prod".to_string())]),
            }])
        });
        mock.expect_list_http_apis().returning(|| Ok(vec![]));

        let config = make_test_config(vec!["rest_apis"]);
        let scanner = AwsApiGatewayScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let apis = results.get("rest_apis").unwrap().as_array().unwrap();
        assert_eq!(apis.len(), 1);
        assert_eq!(apis[0]["id"], "abc123");
        assert_eq!(apis[0]["name"], "my-rest-api");
        assert_eq!(apis[0]["description"], "Test API");
        assert!(apis[0]["endpoint_configuration"]["types"]
            .as_array()
            .unwrap()
            .contains(&json!("REGIONAL")));
    }

    #[tokio::test]
    async fn test_scan_http_apis() {
        let mut mock = MockApiGatewayClient::new();
        mock.expect_list_rest_apis().returning(|| Ok(vec![]));
        mock.expect_list_http_apis().returning(|| {
            Ok(vec![HttpApiInfo {
                api_id: "api-xyz".to_string(),
                name: "my-http-api".to_string(),
                description: Some("HTTP API test".to_string()),
                protocol_type: "HTTP".to_string(),
                api_endpoint: Some(
                    "https://api-xyz.execute-api.ap-northeast-1.amazonaws.com".to_string(),
                ),
                tags: HashMap::new(),
            }])
        });

        let config = make_test_config(vec!["http_apis"]);
        let scanner = AwsApiGatewayScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let apis = results.get("http_apis").unwrap().as_array().unwrap();
        assert_eq!(apis.len(), 1);
        assert_eq!(apis[0]["api_id"], "api-xyz");
        assert_eq!(apis[0]["name"], "my-http-api");
        assert_eq!(apis[0]["protocol_type"], "HTTP");
    }

    #[tokio::test]
    async fn test_disabled_targets_return_empty() {
        let mock = MockApiGatewayClient::new();
        let config = make_test_config(vec![]);
        let scanner = AwsApiGatewayScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        assert!(results
            .get("rest_apis")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
        assert!(results
            .get("http_apis")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
    }

    #[tokio::test]
    async fn test_name_prefix_filter() {
        let mut mock = MockApiGatewayClient::new();
        mock.expect_list_rest_apis().returning(|| {
            Ok(vec![
                RestApiInfo {
                    id: "id1".to_string(),
                    name: "prod-api".to_string(),
                    description: None,
                    endpoint_types: vec![],
                    tags: HashMap::new(),
                },
                RestApiInfo {
                    id: "id2".to_string(),
                    name: "dev-api".to_string(),
                    description: None,
                    endpoint_types: vec![],
                    tags: HashMap::new(),
                },
            ])
        });
        mock.expect_list_http_apis().returning(|| Ok(vec![]));

        let mut config = make_test_config(vec!["rest_apis"]);
        config
            .filters
            .insert("name_prefix".to_string(), "prod".to_string());
        let scanner = AwsApiGatewayScanner::new_with_client(config, mock);
        let mut results = serde_json::Map::new();
        let completed = AtomicUsize::new(0);

        scanner
            .scan_into(&mut results, &|_, _| {}, &completed, 1)
            .await
            .unwrap();

        let apis = results.get("rest_apis").unwrap().as_array().unwrap();
        assert_eq!(apis.len(), 1);
        assert_eq!(apis[0]["name"], "prod-api");
    }
}
