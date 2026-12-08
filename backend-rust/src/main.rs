mod handlers;
mod models;
mod services;
mod utils;

use axum::{Router, routing::get};
use dotenvy::dotenv;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::RwLock;
use tower_http::cors::{Any, CorsLayer};

use handlers::*;
use models::{AppState, NetworkMetrics, SystemMetrics};
use services::system_monitor;
use tokio_util::sync::CancellationToken;
use tower_governor::errors::GovernorError;
use tower_governor::key_extractor::KeyExtractor;
use tower_http::trace::{DefaultMakeSpan, DefaultOnRequest, DefaultOnResponse, TraceLayer};
use tracing::Level;

const RATE_LIMIT_CLEANUP_INTERVAL: Duration = Duration::from_secs(60);

/// Extracts the real client IP on direct Cloud Run (`*.run.app`), where Google Front End
/// appends the connecting client IP as the rightmost `X-Forwarded-For` entry.
/// Ignores client-spoofable `X-Real-Ip` and `Forwarded` headers and falls back to the
/// peer socket address when `X-Forwarded-For` is absent or ends with a non-IP value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RightmostXffKeyExtractor;

impl RightmostXffKeyExtractor {
    fn extract_from_headers(headers: &axum::http::HeaderMap) -> Option<IpAddr> {
        let rightmost = headers
            .get_all("x-forwarded-for")
            .iter()
            .rev()
            .filter_map(|hv| hv.to_str().ok())
            .flat_map(|s| s.rsplit(','))
            .map(str::trim)
            .find(|s| !s.is_empty())?;

        rightmost.parse::<IpAddr>().ok()
    }
}

impl KeyExtractor for RightmostXffKeyExtractor {
    type Key = IpAddr;

    fn extract<T>(&self, req: &axum::http::Request<T>) -> Result<Self::Key, GovernorError> {
        Self::extract_from_headers(req.headers())
            .or_else(|| {
                req.extensions()
                    .get::<axum::extract::ConnectInfo<SocketAddr>>()
                    .map(|addr| addr.ip())
            })
            .or_else(|| req.extensions().get::<SocketAddr>().map(SocketAddr::ip))
            .ok_or(GovernorError::UnableToExtractKey)
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenv().ok(); // Load .env file

    // Initialize tracing subscriber to emit JSON logs
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .json()
        .init();

    // 1. Initialize thread-safe shared state for hardware and network telemetry
    let metrics_state = AppState {
        metrics: Arc::new(RwLock::new(SystemMetrics::default())),
        history: Arc::new(RwLock::new(std::collections::VecDeque::new())),
        network_metrics: Arc::new(RwLock::new(NetworkMetrics::default())),
        network_history: Arc::new(RwLock::new(std::collections::VecDeque::new())),
        network_probed_at: Arc::new(tokio::sync::Mutex::new(None)),
        spotify_cache: Arc::new(RwLock::new(None)),
        spotify_token: Arc::new(RwLock::new(None)),
        spotify_fresh: Arc::new(RwLock::new(None)),
    };

    // 2. Spawn the background task that samples host telemetry. Network
    // latency is probed on demand by its handler instead (see network_monitor).
    let cancel_token = CancellationToken::new();
    let sys_handle =
        system_monitor::start_system_monitor(metrics_state.clone(), cancel_token.clone());

    let (app, rate_limit_handle) = build_app(metrics_state, cancel_token.clone());

    let listener = TcpListener::bind("0.0.0.0:8080").await?;
    tracing::info!("🚀 Rust Engine live on http://localhost:8080");

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal(cancel_token.clone()))
    .await?;

    let _ = tokio::join!(sys_handle, rate_limit_handle);

    Ok(())
}

fn build_app(
    state: AppState,
    cancel_token: CancellationToken,
) -> (Router, tokio::task::JoinHandle<()>) {
    let (router, handle, _) = build_app_with_rate_limit(
        state,
        Duration::from_secs(1),
        60,
        cancel_token,
        RATE_LIMIT_CLEANUP_INTERVAL,
    );
    (router, handle)
}

fn build_app_with_rate_limit(
    state: AppState,
    replenish_period: Duration,
    burst_size: u32,
    cancel_token: CancellationToken,
    cleanup_interval: Duration,
) -> (Router, tokio::task::JoinHandle<()>, impl Fn() -> usize) {
    let allowed_origin_str = std::env::var("CORS_ALLOWED_ORIGIN").unwrap_or_else(|_| {
        if utils::is_local_runtime() {
            "http://localhost:5173".to_string()
        } else {
            "https://mattdev0.tech".to_string()
        }
    });

    let allowed_origins: Vec<axum::http::HeaderValue> = allowed_origin_str
        .split(',')
        .map(|s| s.trim().parse().expect("Invalid CORS origin"))
        .collect();

    let cors = CorsLayer::new()
        .allow_origin(allowed_origins)
        .allow_methods(Any)
        .allow_headers(Any);

    let trace_layer = TraceLayer::new_for_http()
        .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
        .on_request(DefaultOnRequest::new().level(Level::INFO))
        .on_response(DefaultOnResponse::new().level(Level::INFO));

    // Rate limiter: 60 requests per minute per IP, applied ONLY to /api/* routes.
    // The rate-limit layer is applied only to the /api/* sub-router, so /health and
    // /healthz are never rate-limited.
    let mut builder = tower_governor::governor::GovernorConfigBuilder::default()
        .key_extractor(RightmostXffKeyExtractor);
    builder.period(replenish_period);
    builder.burst_size(burst_size);
    let governor_conf = Arc::new(builder.finish().expect("Failed to create governor config"));
    let cleanup_limiter = governor_conf.limiter().clone();
    let tracked_limiter = governor_conf.limiter().clone();

    let cleanup_handle = tokio::spawn(async move {
        let mut interval = tokio::time::interval_at(
            tokio::time::Instant::now() + cleanup_interval,
            cleanup_interval,
        );
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

        loop {
            tokio::select! {
                _ = cancel_token.cancelled() => break,
                _ = interval.tick() => {
                    cleanup_limiter.retain_recent();
                    cleanup_limiter.shrink_to_fit();
                }
            }
        }
    });

    let rate_limit_layer = tower_governor::GovernorLayer::new(governor_conf);

    // API routes — rate-limited
    let api_routes = Router::new()
        .route("/api/status", get(get_system_status))
        .route("/api/status/history", get(get_system_history))
        .route("/api/status/network", get(get_network_status))
        .route("/api/status/network/history", get(get_network_history))
        .route("/api/spotify", get(get_spotify))
        .layer(rate_limit_layer);

    // Health routes — NOT rate-limited.
    // External requests to /healthz through the Cloud Run URL are intercepted
    // by the GFE, so /health is the externally reachable health endpoint, and
    // /healthz stays for the Kubernetes probes in infrastructure/k8s/rust-api.yaml.
    let router = Router::new()
        .route("/health", get(get_health))
        .route("/healthz", get(get_health))
        .merge(api_routes)
        .layer(cors)
        .layer(trace_layer)
        .with_state(state);

    (router, cleanup_handle, move || tracked_limiter.len())
}

async fn shutdown_signal(cancel_token: CancellationToken) {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }

    tracing::info!("Graceful shutdown initiated...");
    cancel_token.cancel();
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use std::collections::VecDeque;
    use tower::ServiceExt;

    fn test_state() -> AppState {
        AppState {
            metrics: Arc::new(RwLock::new(SystemMetrics::default())),
            history: Arc::new(RwLock::new(VecDeque::new())),
            network_metrics: Arc::new(RwLock::new(NetworkMetrics::default())),
            network_history: Arc::new(RwLock::new(VecDeque::new())),
            network_probed_at: Arc::new(tokio::sync::Mutex::new(None)),
            spotify_cache: Arc::new(RwLock::new(None)),
            spotify_token: Arc::new(RwLock::new(None)),
            spotify_fresh: Arc::new(RwLock::new(None)),
        }
    }

    fn build_test_app() -> (Router, CancellationToken, tokio::task::JoinHandle<()>) {
        let cancel_token = CancellationToken::new();
        let (app, handle) = build_app(test_state(), cancel_token.clone());
        (app, cancel_token, handle)
    }

    #[tokio::test]
    async fn health_and_healthz_return_ok_and_match() {
        let (app, cancel_token, handle) = build_test_app();

        let req_health = Request::builder()
            .uri("/health")
            .body(Body::empty())
            .unwrap();
        let res_health = app.clone().oneshot(req_health).await.unwrap();
        assert_eq!(res_health.status(), StatusCode::OK);
        let body_health = axum::body::to_bytes(res_health.into_body(), usize::MAX)
            .await
            .unwrap();

        let req_healthz = Request::builder()
            .uri("/healthz")
            .body(Body::empty())
            .unwrap();
        let res_healthz = app.oneshot(req_healthz).await.unwrap();
        assert_eq!(res_healthz.status(), StatusCode::OK);
        let body_healthz = axum::body::to_bytes(res_healthz.into_body(), usize::MAX)
            .await
            .unwrap();

        assert_eq!(body_health, body_healthz);
        let json: serde_json::Value = serde_json::from_slice(&body_health).unwrap();
        assert_eq!(json, serde_json::json!({ "status": "ok" }));

        cancel_token.cancel();
        handle.await.unwrap();
    }

    #[tokio::test]
    async fn health_route_is_not_rate_limited() {
        let (app, cancel_token, handle) = build_test_app();

        for _ in 0..100 {
            let req = Request::builder()
                .uri("/health")
                .body(Body::empty())
                .unwrap();
            let res = app.clone().oneshot(req).await.unwrap();
            assert_eq!(res.status(), StatusCode::OK);
        }

        cancel_token.cancel();
        handle.await.unwrap();
    }

    #[test]
    fn key_extractor_uses_rightmost_xff_and_ignores_spoofed_headers() {
        let extractor = RightmostXffKeyExtractor;

        // Spoofed leftmost XFF entry is ignored in favor of GFE-appended rightmost IP.
        let req = Request::builder()
            .uri("/api/status")
            .header("x-forwarded-for", "1.2.3.4, 5.6.7.8, 198.51.100.42")
            .header("x-real-ip", "9.9.9.9")
            .header("forwarded", "for=8.8.8.8")
            .body(())
            .unwrap();
        assert_eq!(
            extractor.extract(&req).unwrap(),
            "198.51.100.42".parse::<IpAddr>().unwrap()
        );

        // Multiple X-Forwarded-For headers use the rightmost value of the last header.
        let req_multi = Request::builder()
            .uri("/api/status")
            .header("x-forwarded-for", "1.2.3.4")
            .header("x-forwarded-for", "198.51.100.42")
            .body(())
            .unwrap();
        assert_eq!(
            extractor.extract(&req_multi).unwrap(),
            "198.51.100.42".parse::<IpAddr>().unwrap()
        );

        // X-Real-Ip and Forwarded alone are not trusted; falls back to ConnectInfo peer IP.
        let mut req_peer = Request::builder()
            .uri("/api/status")
            .header("x-real-ip", "9.9.9.9")
            .header("forwarded", "for=8.8.8.8")
            .body(())
            .unwrap();
        req_peer
            .extensions_mut()
            .insert(axum::extract::ConnectInfo(
                "10.0.0.5:43210".parse::<SocketAddr>().unwrap(),
            ));
        assert_eq!(
            extractor.extract(&req_peer).unwrap(),
            "10.0.0.5".parse::<IpAddr>().unwrap()
        );

        // Invalid trailing XFF entry falls back to ConnectInfo rather than reading earlier entries.
        let mut req_invalid = Request::builder()
            .uri("/api/status")
            .header("x-forwarded-for", "1.2.3.4, not-an-ip")
            .body(())
            .unwrap();
        req_invalid
            .extensions_mut()
            .insert(axum::extract::ConnectInfo(
                "10.0.0.6:43210".parse::<SocketAddr>().unwrap(),
            ));
        assert_eq!(
            extractor.extract(&req_invalid).unwrap(),
            "10.0.0.6".parse::<IpAddr>().unwrap()
        );
    }

    #[tokio::test]
    async fn api_rate_limiter_blocks_spoofed_xff_rotation() {
        let (app, cancel_token, handle) = build_test_app();

        for i in 0..60 {
            let req = Request::builder()
                .uri("/api/status")
                .header("x-forwarded-for", format!("203.0.113.{i}, 198.51.100.42"))
                .body(Body::empty())
                .unwrap();
            let res = app.clone().oneshot(req).await.unwrap();
            assert_eq!(res.status(), StatusCode::OK, "request {i} should pass");
        }

        let blocked_req = Request::builder()
            .uri("/api/status")
            .header("x-forwarded-for", "203.0.113.200, 198.51.100.42")
            .body(Body::empty())
            .unwrap();
        let blocked_res = app.oneshot(blocked_req).await.unwrap();
        assert_eq!(blocked_res.status(), StatusCode::TOO_MANY_REQUESTS);

        cancel_token.cancel();
        handle.await.unwrap();
    }

    #[tokio::test]
    async fn rate_limiter_cleanup_evicts_expired_keys_and_stops_on_cancel() {
        let cancel_token = CancellationToken::new();
        let (app, handle, tracked_keys) = build_app_with_rate_limit(
            test_state(),
            Duration::from_millis(10),
            1,
            cancel_token.clone(),
            Duration::from_millis(25),
        );

        let req = Request::builder()
            .uri("/api/status")
            .header("x-forwarded-for", "198.51.100.77")
            .body(Body::empty())
            .unwrap();
        let res = app.oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(tracked_keys(), 1);

        tokio::time::sleep(Duration::from_millis(80)).await;
        assert_eq!(tracked_keys(), 0);

        cancel_token.cancel();
        handle.await.unwrap();
    }
}
