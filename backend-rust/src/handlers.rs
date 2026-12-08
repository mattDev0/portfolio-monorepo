use axum::{extract::State, Json};
use crate::models::{AppState, SystemMetrics, TelemetryPoint, NetworkMetrics, NetworkHistoryPoint, SpotifyStatus};
use crate::services::{network_monitor, spotify_client};

pub async fn get_system_status(State(state): State<AppState>) -> Json<SystemMetrics> {
    let guard = state.metrics.read().await;
    Json(guard.clone())
}

pub async fn get_system_history(State(state): State<AppState>) -> Json<std::collections::VecDeque<TelemetryPoint>> {
    let guard = state.history.read().await;
    Json(guard.clone())
}

pub async fn get_network_status(State(state): State<AppState>) -> Json<NetworkMetrics> {
    network_monitor::refresh_if_stale(&state).await;
    let guard = state.network_metrics.read().await;
    Json(guard.clone())
}

pub async fn get_network_history(State(state): State<AppState>) -> Json<std::collections::VecDeque<NetworkHistoryPoint>> {
    network_monitor::refresh_if_stale(&state).await;
    let guard = state.network_history.read().await;
    Json(guard.clone())
}

pub async fn get_spotify(State(state): State<AppState>) -> Json<SpotifyStatus> {
    spotify_client::get_spotify_status(&state).await
}

pub async fn get_health() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "ok" }))
}
