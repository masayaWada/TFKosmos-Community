#![allow(dead_code)]
use axum::{
    extract::{Path, State},
    response::Json,
    routing::{get, post},
    Router,
};
#[cfg(feature = "gui-server")]
use serde::Deserialize;
#[cfg(feature = "gui-server")]
use serde::Serialize;
use serde_json::Value;
use std::sync::Arc;

use crate::api::error::ApiError;
#[cfg(feature = "gui-server")]
use crate::infra::terraform::state_backend::{create_backend, StateBackendConfig};
use crate::models::drift::DriftDetectionRequest;
use crate::services::drift_service::DriftService;
#[cfg(feature = "gui-server")]
use crate::services::reconcile_service;

/// ドリフト検出 API ルーター
pub fn router(service: Arc<DriftService>) -> Router {
    #[allow(unused_mut)]
    let mut r = Router::new()
        .route("/detect", post(detect_drift))
        .route("/{drift_id}", get(get_drift_report));

    #[cfg(feature = "gui-server")]
    {
        r = r.merge(
            Router::new()
                .route("/state-backend/test", post(test_state_backend))
                .route("/reconcile/{drift_id}", post(reconcile_drift)),
        );
    }

    r.with_state(service)
}

/// POST /api/drift/detect
///
/// Terraform state とスキャン結果を比較してドリフトを検出する。
/// `state_content` でファイル内容を直接渡すか、`state_backend` でリモート取得元を指定する。
async fn detect_drift(
    State(service): State<Arc<DriftService>>,
    Json(request): Json<DriftDetectionRequest>,
) -> Result<Json<Value>, ApiError> {
    if request.scan_id.is_empty() {
        return Err(ApiError::Validation("scan_idは必須です".to_string()));
    }

    // リモート State 取得またはファイル内容を使用
    let state_content = {
        #[cfg(feature = "gui-server")]
        {
            if let Some(ref backend_config) = request.state_backend {
                let config: StateBackendConfig = serde_json::from_value(backend_config.clone())
                    .map_err(|e| {
                        ApiError::Validation(format!("state_backendの形式が不正です: {}", e))
                    })?;
                let backend = create_backend(&config);
                backend
                    .fetch_state()
                    .await
                    .map_err(|e| ApiError::ExternalService {
                        service: "StateBackend".to_string(),
                        message: format!("リモートState取得に失敗しました: {}", e),
                    })?
            } else if !request.state_content.is_empty() {
                request.state_content.clone()
            } else {
                return Err(ApiError::Validation(
                    "state_contentまたはstate_backendのいずれかが必須です".to_string(),
                ));
            }
        }
        #[cfg(not(feature = "gui-server"))]
        {
            if request.state_content.is_empty() {
                return Err(ApiError::Validation("state_contentは必須です".to_string()));
            }
            request.state_content.clone()
        }
    };

    match service.detect_drift(&request.scan_id, &state_content).await {
        Ok(report) => Ok(Json(serde_json::to_value(report).unwrap())),
        Err(e) => {
            let msg = e.to_string();
            if msg.contains("見つかりません") {
                Err(ApiError::NotFound(msg))
            } else if msg.contains("パース") || msg.contains("バージョン") {
                Err(ApiError::Validation(msg))
            } else {
                Err(ApiError::Internal(msg))
            }
        }
    }
}

/// State バックエンド接続テストのリクエスト
#[cfg(feature = "gui-server")]
#[derive(Debug, Deserialize)]
struct TestBackendRequest {
    #[serde(flatten)]
    config: StateBackendConfig,
}

/// State バックエンド接続テストのレスポンス
#[cfg(feature = "gui-server")]
#[derive(Debug, Serialize)]
struct TestBackendResponse {
    connected: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

/// POST /api/drift/state-backend/test
///
/// State バックエンドへの接続テストを行う
#[cfg(feature = "gui-server")]
async fn test_state_backend(
    Json(request): Json<TestBackendRequest>,
) -> Result<Json<TestBackendResponse>, ApiError> {
    let backend = create_backend(&request.config);

    match backend.test_connection().await {
        Ok(connected) => Ok(Json(TestBackendResponse {
            connected,
            error: if connected {
                None
            } else {
                Some("接続先が見つかりません".to_string())
            },
        })),
        Err(e) => Ok(Json(TestBackendResponse {
            connected: false,
            error: Some(e.to_string()),
        })),
    }
}

/// POST /api/drift/:drift_id/reconcile
///
/// ドリフト検出結果から修正コードを生成する
#[cfg(feature = "gui-server")]
async fn reconcile_drift(
    State(service): State<Arc<DriftService>>,
    Path(drift_id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let report = service.get_report(&drift_id).await.ok_or_else(|| {
        ApiError::NotFound(format!("ドリフトレポート {} が見つかりません", drift_id))
    })?;

    let result = reconcile_service::generate_reconcile(&report);
    Ok(Json(serde_json::to_value(result).unwrap()))
}

/// GET /api/drift/:drift_id
///
/// 保存済みのドリフトレポートを取得する
async fn get_drift_report(
    State(service): State<Arc<DriftService>>,
    Path(drift_id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    match service.get_report(&drift_id).await {
        Some(report) => Ok(Json(serde_json::to_value(report).unwrap())),
        None => Err(ApiError::NotFound(format!(
            "ドリフトレポート {} が見つかりません",
            drift_id
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::scan_service::{MockScannerFactory, ScanService};
    use axum_test::TestServer;
    use serde_json::json;
    use std::sync::Arc;
    use tower::ServiceBuilder;
    use tower_http::cors::CorsLayer;

    fn make_state_json(resources: serde_json::Value) -> String {
        json!({
            "version": 4,
            "terraform_version": "1.5.0",
            "serial": 1,
            "lineage": "test",
            "resources": resources
        })
        .to_string()
    }

    fn create_test_scan_service() -> Arc<ScanService> {
        let mut mock = MockScannerFactory::new();
        mock.expect_run_scan()
            .returning(|_, _| Ok(json!({ "provider": "aws", "users": [] })));
        Arc::new(ScanService::new(Arc::new(mock)))
    }

    fn test_scan_config() -> crate::models::ScanConfig {
        crate::models::ScanConfig {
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
            scan_targets: std::collections::HashMap::new(),
            filters: std::collections::HashMap::new(),
            include_tags: true,
            multi_account: None,
        }
    }

    fn create_test_app(drift_service: Arc<DriftService>) -> TestServer {
        let app = axum::Router::new()
            .nest("/api/drift", router(drift_service))
            .layer(ServiceBuilder::new().layer(CorsLayer::permissive()));
        TestServer::new(app.into_make_service())
    }

    #[tokio::test]
    async fn test_detect_drift_empty_scan_id() {
        let scan_service = create_test_scan_service();
        let drift_service = Arc::new(DriftService::new(scan_service));
        let server = create_test_app(drift_service);

        let response = server
            .post("/api/drift/detect")
            .json(&json!({
                "scan_id": "",
                "state_content": make_state_json(json!([]))
            }))
            .await;

        assert_eq!(response.status_code().as_u16(), 400);
    }

    #[tokio::test]
    async fn test_detect_drift_empty_state_content_and_no_backend() {
        let scan_service = create_test_scan_service();
        let drift_service = Arc::new(DriftService::new(scan_service));
        let server = create_test_app(drift_service);

        let response = server
            .post("/api/drift/detect")
            .json(&json!({
                "scan_id": "some-scan-id",
                "state_content": ""
            }))
            .await;

        assert_eq!(response.status_code().as_u16(), 400);
    }

    #[tokio::test]
    async fn test_detect_drift_scan_not_found() {
        let scan_service = create_test_scan_service();
        let drift_service = Arc::new(DriftService::new(scan_service));
        let server = create_test_app(drift_service);

        let response = server
            .post("/api/drift/detect")
            .json(&json!({
                "scan_id": "unknown-scan-id",
                "state_content": make_state_json(json!([]))
            }))
            .await;

        assert_eq!(response.status_code().as_u16(), 404);
    }

    #[tokio::test]
    async fn test_detect_drift_success() {
        let scan_service = create_test_scan_service();
        scan_service
            .insert_test_scan_data(
                "drift-scan-1".to_string(),
                test_scan_config(),
                json!({ "buckets": [] }),
            )
            .await;

        let drift_service = Arc::new(DriftService::new(scan_service));
        let server = create_test_app(drift_service);

        let response = server
            .post("/api/drift/detect")
            .json(&json!({
                "scan_id": "drift-scan-1",
                "state_content": make_state_json(json!([]))
            }))
            .await;

        assert_eq!(response.status_code().as_u16(), 200);
        let body: Value = response.json();
        assert!(body["drift_id"].is_string());
    }

    #[cfg(feature = "gui-server")]
    #[tokio::test]
    async fn test_detect_drift_with_local_state_backend() {
        let scan_service = create_test_scan_service();
        scan_service
            .insert_test_scan_data(
                "drift-scan-local".to_string(),
                test_scan_config(),
                json!({ "buckets": [] }),
            )
            .await;

        // ローカルファイルでテスト
        let mut tmp = tempfile::NamedTempFile::new().unwrap();
        use std::io::Write;
        write!(tmp, "{}", make_state_json(json!([]))).unwrap();

        let drift_service = Arc::new(DriftService::new(scan_service));
        let server = create_test_app(drift_service);

        let response = server
            .post("/api/drift/detect")
            .json(&json!({
                "scan_id": "drift-scan-local",
                "state_backend": {
                    "type": "local",
                    "path": tmp.path().to_str().unwrap()
                }
            }))
            .await;

        assert_eq!(response.status_code().as_u16(), 200);
        let body: Value = response.json();
        assert!(body["drift_id"].is_string());
    }

    #[tokio::test]
    async fn test_detect_drift_invalid_state_backend() {
        let scan_service = create_test_scan_service();
        let drift_service = Arc::new(DriftService::new(scan_service));
        let server = create_test_app(drift_service);

        let response = server
            .post("/api/drift/detect")
            .json(&json!({
                "scan_id": "some-scan",
                "state_backend": { "type": "invalid_type" }
            }))
            .await;

        assert_eq!(response.status_code().as_u16(), 400);
    }

    #[tokio::test]
    async fn test_get_drift_report_not_found() {
        let scan_service = create_test_scan_service();
        let drift_service = Arc::new(DriftService::new(scan_service));
        let server = create_test_app(drift_service);

        let response = server.get("/api/drift/nonexistent-drift-id").await;

        assert_eq!(response.status_code().as_u16(), 404);
    }

    #[tokio::test]
    async fn test_reconcile_drift_not_found() {
        let scan_service = create_test_scan_service();
        let drift_service = Arc::new(DriftService::new(scan_service));
        let server = create_test_app(drift_service);

        let response = server.post("/api/drift/reconcile/nonexistent-id").await;

        assert_eq!(response.status_code().as_u16(), 404);
    }

    #[cfg(feature = "gui-server")]
    #[tokio::test]
    async fn test_reconcile_drift_success() {
        let scan_service = create_test_scan_service();
        scan_service
            .insert_test_scan_data(
                "drift-recon-1".to_string(),
                test_scan_config(),
                json!({
                    "buckets": [
                        { "name": "new-bucket" }
                    ]
                }),
            )
            .await;

        let drift_service = Arc::new(DriftService::new(scan_service));
        let server = create_test_app(drift_service.clone());

        // まずドリフト検出を行う
        let detect_resp = server
            .post("/api/drift/detect")
            .json(&json!({
                "scan_id": "drift-recon-1",
                "state_content": make_state_json(json!([]))
            }))
            .await;

        assert_eq!(detect_resp.status_code().as_u16(), 200);
        let detect_body: Value = detect_resp.json();
        let drift_id = detect_body["drift_id"].as_str().unwrap();

        // リコンサイルを実行
        let reconcile_resp = server
            .post(&format!("/api/drift/reconcile/{}", drift_id))
            .await;

        assert_eq!(reconcile_resp.status_code().as_u16(), 200);
        let recon_body: Value = reconcile_resp.json();
        assert_eq!(recon_body["drift_id"].as_str().unwrap(), drift_id);
        assert!(recon_body["terraform_code"].is_array());
        assert!(recon_body["state_commands"].is_array());
        assert!(recon_body["state_mv_commands"].is_array());
        assert!(recon_body["summary"].is_object());
    }

    #[cfg(feature = "gui-server")]
    #[tokio::test]
    async fn test_reconcile_route_exists() {
        let scan_service = create_test_scan_service();
        let drift_service = Arc::new(DriftService::new(scan_service));
        let server = create_test_app(drift_service);

        // Route should exist - handler returns 404 with JSON body (drift not found)
        let resp = server.post("/api/drift/reconcile/anything").await;
        assert_eq!(resp.status_code().as_u16(), 404);
        let body = resp.text();
        assert!(
            !body.is_empty(),
            "Route should exist - handler returns JSON error"
        );
    }

    #[cfg(feature = "gui-server")]
    #[tokio::test]
    async fn test_state_backend_connection_test_local() {
        let scan_service = create_test_scan_service();
        let drift_service = Arc::new(DriftService::new(scan_service));
        let server = create_test_app(drift_service);

        // 存在するファイルでテスト
        let tmp = tempfile::NamedTempFile::new().unwrap();
        let response = server
            .post("/api/drift/state-backend/test")
            .json(&json!({
                "type": "local",
                "path": tmp.path().to_str().unwrap()
            }))
            .await;

        assert_eq!(response.status_code().as_u16(), 200);
        let body: Value = response.json();
        assert_eq!(body["connected"], true);
    }

    #[cfg(feature = "gui-server")]
    #[tokio::test]
    async fn test_state_backend_connection_test_missing_file() {
        let scan_service = create_test_scan_service();
        let drift_service = Arc::new(DriftService::new(scan_service));
        let server = create_test_app(drift_service);

        let response = server
            .post("/api/drift/state-backend/test")
            .json(&json!({
                "type": "local",
                "path": "/nonexistent/path/state.tfstate"
            }))
            .await;

        assert_eq!(response.status_code().as_u16(), 200);
        let body: Value = response.json();
        assert_eq!(body["connected"], false);
    }

    #[tokio::test]
    async fn test_backward_compatibility_no_state_backend_field() {
        let scan_service = create_test_scan_service();
        scan_service
            .insert_test_scan_data(
                "drift-compat".to_string(),
                test_scan_config(),
                json!({ "buckets": [] }),
            )
            .await;

        let drift_service = Arc::new(DriftService::new(scan_service));
        let server = create_test_app(drift_service);

        // state_backend フィールドなしでリクエスト（後方互換性）
        let response = server
            .post("/api/drift/detect")
            .json(&json!({
                "scan_id": "drift-compat",
                "state_content": make_state_json(json!([]))
            }))
            .await;

        assert_eq!(response.status_code().as_u16(), 200);
    }
}
