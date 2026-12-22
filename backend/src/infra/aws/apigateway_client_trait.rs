//! API Gatewayクライアント操作の抽象化トレイト

use anyhow::Result;
use async_trait::async_trait;
use std::collections::HashMap;

/// REST API情報
#[derive(Debug, Clone)]
pub struct RestApiInfo {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub endpoint_types: Vec<String>,
    pub tags: HashMap<String, String>,
}

/// HTTP API情報
#[derive(Debug, Clone)]
pub struct HttpApiInfo {
    pub api_id: String,
    pub name: String,
    pub description: Option<String>,
    pub protocol_type: String,
    pub api_endpoint: Option<String>,
    pub tags: HashMap<String, String>,
}

/// API Gatewayクライアント操作を抽象化するトレイト
#[async_trait]
pub trait ApiGatewayClientOps: Send + Sync {
    /// REST API一覧を取得
    async fn list_rest_apis(&self) -> Result<Vec<RestApiInfo>>;

    /// HTTP API一覧を取得
    async fn list_http_apis(&self) -> Result<Vec<HttpApiInfo>>;
}

#[cfg(test)]
pub mod mock {
    use super::*;
    use mockall::mock;

    mock! {
        pub ApiGatewayClient {}

        #[async_trait]
        impl ApiGatewayClientOps for ApiGatewayClient {
            async fn list_rest_apis(&self) -> Result<Vec<RestApiInfo>>;
            async fn list_http_apis(&self) -> Result<Vec<HttpApiInfo>>;
        }
    }
}
