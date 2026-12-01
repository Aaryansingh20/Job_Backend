mod config;
mod error;
mod llm;
mod models;
mod security;

use std::{net::SocketAddr, sync::Arc, time::Duration};

use axum::{
    extract::{DefaultBodyLimit, State},
    http::{header, HeaderValue, Method},
    routing::{get, post},
    Json, Router,
};
use reqwest::Client;
use serde::Serialize;
use tokio::time::timeout;
use tower_http::cors::CorsLayer;

use crate::{
    config::AppConfig,
    error::AppError,
    llm::generate_tailored_output,
    models::{ProviderInfo, TailorRequest, TailorResponse},
    security::validate_and_sanitize,
};

struct AppState {
    config: AppConfig,
    http_client: Client,
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok" })
}

async fn get_providers(State(state): State<Arc<AppState>>) -> Json<Vec<ProviderInfo>> {
    Json(state.config.list_providers())
}

async fn chat_handler(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<TailorRequest>,
) -> Result<Json<TailorResponse>, AppError> {
    let sanitized = validate_and_sanitize(payload)?;

    let provider_cfg = state
        .config
        .get_provider(sanitized.provider)
        .ok_or_else(|| {
            AppError::BadRequest(format!(
                "Selected provider '{:?}' is not configured on the server.",
                sanitized.provider
            ))
        })?;

    let req_timeout = Duration::from_secs(state.config.request_timeout_secs);
    let result = timeout(
        req_timeout,
        generate_tailored_output(&state.http_client, provider_cfg, &sanitized),
    )
    .await
    .map_err(|_| AppError::Timeout)??;

    Ok(Json(result))
}

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt::init();

    let config = AppConfig::from_env().expect("Failed to load server configuration");

    let http_client = Client::builder()
        .timeout(Duration::from_secs(config.request_timeout_secs))
        .build()
        .expect("Failed to initialize HTTP client");

    let allowed_origin = HeaderValue::from_str(&config.allowed_origin)
        .expect("ALLOWED_ORIGIN must be a valid HTTP header value");

    let cors = CorsLayer::new()
        .allow_origin(allowed_origin)
        .allow_methods([Method::GET, Method::POST])
        .allow_headers([header::CONTENT_TYPE]);

    let addr: SocketAddr = format!("{}:{}", config.host, config.port)
        .parse()
        .expect("Invalid HOST:PORT combination");

    let state = Arc::new(AppState {
        config,
        http_client,
    });

    let app = Router::new()
        .route("/health", get(health))
        .route("/api/providers", get(get_providers))
        .route("/api/chat", post(chat_handler))
        // Cap request payload size at 100 KB to prevent memory/DoS abuse
        .layer(DefaultBodyLimit::max(100 * 1024))
        .layer(cors)
        .with_state(state);

    tracing::info!("Backend listening on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind TCP listener");

    axum::serve(listener, app)
        .await
        .expect("Server exited with error");
}