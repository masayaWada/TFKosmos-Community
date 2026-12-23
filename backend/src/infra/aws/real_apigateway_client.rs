//! AWS SDK API Gatewayクライアントの本番実装

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use aws_sdk_apigateway::Client as ApiGatewayClient;
use aws_sdk_apigatewayv2::Client as ApiGatewayV2Client;
use std::collections::HashMap;

use super::apigateway_client_trait::{ApiGatewayClientOps, HttpApiInfo, RestApiInfo};

/// AWS SDK API Gatewayクライアントをラップした本番実装
/// REST API (v1) と HTTP API (v2) の両方をサポート
pub struct RealApiGatewayClient {
    rest_client: ApiGatewayClient,
    http_client: ApiGatewayV2Client,
}

impl RealApiGatewayClient {
    pub fn new(rest_client: ApiGatewayClient, http_client: ApiGatewayV2Client) -> Self {
        Self {
            rest_client,
            http_client,
        }
    }
}

#[async_trait]
impl ApiGatewayClientOps for RealApiGatewayClient {
    async fn list_rest_apis(&self) -> Result<Vec<RestApiInfo>> {
        let mut apis = Vec::new();
        let mut position: Option<String> = None;

        loop {
            let mut req = self.rest_client.get_rest_apis().limit(500);
            if let Some(pos) = &position {
                req = req.position(pos);
            }
            let output = req
                .send()
                .await
                .map_err(|e| anyhow!("Failed to list REST APIs: {}", e))?;

            for item in output.items() {
                let id = item.id().unwrap_or("").to_string();
                let name = item.name().unwrap_or("").to_string();
                let description = item.description().map(|s| s.to_string());

                let endpoint_types = item
                    .endpoint_configuration()
                    .map(|ec| {
                        ec.types()
                            .iter()
                            .map(|t| t.as_str().to_string())
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();

                let tags = item
                    .tags()
                    .map(|t| {
                        t.iter()
                            .map(|(k, v)| (k.clone(), v.clone()))
                            .collect::<HashMap<_, _>>()
                    })
                    .unwrap_or_default();

                apis.push(RestApiInfo {
                    id,
                    name,
                    description,
                    endpoint_types,
                    tags,
                });
            }

            position = output.position().map(|s| s.to_string());
            if position.is_none() {
                break;
            }
        }

        Ok(apis)
    }

    async fn list_http_apis(&self) -> Result<Vec<HttpApiInfo>> {
        let mut apis = Vec::new();
        let mut next_token: Option<String> = None;

        loop {
            let mut req = self.http_client.get_apis().max_results("500");
            if let Some(token) = &next_token {
                req = req.next_token(token);
            }
            let output = req
                .send()
                .await
                .map_err(|e| anyhow!("Failed to list HTTP APIs: {}", e))?;

            for item in output.items() {
                let api_id = item.api_id().unwrap_or("").to_string();
                let name = item.name().unwrap_or("").to_string();
                let description = item.description().map(|s| s.to_string());
                let protocol_type = item
                    .protocol_type()
                    .map(|pt| pt.as_str().to_string())
                    .unwrap_or_default();
                let api_endpoint = item.api_endpoint().map(|s| s.to_string());

                let tags = item
                    .tags()
                    .map(|t| {
                        t.iter()
                            .map(|(k, v)| (k.clone(), v.clone()))
                            .collect::<HashMap<_, _>>()
                    })
                    .unwrap_or_default();

                apis.push(HttpApiInfo {
                    api_id,
                    name,
                    description,
                    protocol_type,
                    api_endpoint,
                    tags,
                });
            }

            next_token = output.next_token().map(|s| s.to_string());
            if next_token.is_none() {
                break;
            }
        }

        Ok(apis)
    }
}
