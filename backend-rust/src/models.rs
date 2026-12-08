use serde::Deserialize;
use std::collections::VecDeque;
use std::sync::Arc;
use tokio::sync::RwLock;

pub use portfolio_api_types::{
    NetworkHistoryPoint, NetworkMetrics, NetworkTarget, SpotifyStatus, SystemMetrics,
    TelemetryPoint,
};

#[derive(Deserialize)]
pub struct SpotifyTokenResponse {
    pub access_token: String,
    #[serde(default)]
    pub scope: String,
    #[serde(default)]
    pub expires_in: u64,
}

// An access token held in memory so we stop trading the refresh token on
// every single request. `scope` is kept so callers can skip endpoints the
// token was never granted access to.
#[derive(Clone)]
pub struct CachedToken {
    pub access_token: String,
    pub scope: String,
    pub expires_at: std::time::Instant,
}

#[derive(Clone)]
pub struct AppState {
    pub metrics: Arc<RwLock<SystemMetrics>>,
    pub history: Arc<RwLock<VecDeque<TelemetryPoint>>>,
    pub network_metrics: Arc<RwLock<NetworkMetrics>>,
    pub network_history: Arc<RwLock<VecDeque<NetworkHistoryPoint>>>,
    /// When the network targets were last probed. Its lock also makes
    /// concurrent requests share one probe round instead of each starting one.
    pub network_probed_at: Arc<tokio::sync::Mutex<Option<std::time::Instant>>>,
    pub spotify_cache: Arc<RwLock<Option<SpotifyStatus>>>,
    pub spotify_token: Arc<RwLock<Option<CachedToken>>>,
    pub spotify_fresh: Arc<RwLock<Option<(SpotifyStatus, std::time::Instant)>>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_shared_types_serialization_snapshot() {
        let system_metrics = SystemMetrics {
            service: "backend-rust".to_string(),
            os_info: "Linux 6.6.137 x86_64".to_string(),
            cpu_core_count: 8,
            cpu_usage_percent: 24.5,
            memory_used_mb: 512,
            memory_total_mb: 2048,
        };

        let spotify_status = SpotifyStatus {
            is_playing: true,
            is_recently_played: false,
            title: "Time".to_string(),
            artist: "Hans Zimmer".to_string(),
            album_art: "https://example.com/art.jpg".to_string(),
            progress_ms: 120000,
            duration_ms: 275000,
            track_url: "https://open.spotify.com/track/12345".to_string(),
        };

        let telemetry_point = TelemetryPoint {
            cpu: 18.25,
            memory: 45.5,
        };

        let google_dns = NetworkTarget {
            target: "8.8.8.8".to_string(),
            name: "Google DNS".to_string(),
            latency_ms: 14.5,
            status: "online".to_string(),
        };

        let cloudflare_dns = NetworkTarget {
            target: "1.1.1.1".to_string(),
            name: "Cloudflare DNS".to_string(),
            latency_ms: 9.75,
            status: "online".to_string(),
        };

        let aws_us_east = NetworkTarget {
            target: "ec2.us-east-1.amazonaws.com".to_string(),
            name: "AWS us-east-1".to_string(),
            latency_ms: 32.0,
            status: "degraded".to_string(),
        };

        let network_metrics = NetworkMetrics {
            google_dns: google_dns.clone(),
            cloudflare_dns: cloudflare_dns.clone(),
            aws_us_east: aws_us_east.clone(),
        };

        let network_history_point = NetworkHistoryPoint {
            google_dns: 14.5,
            cloudflare_dns: 9.75,
            aws_us_east: 32.0,
        };

        // Field names, field order and number formatting are the API contract the
        // frontend reads, so compare the exact JSON text, not individual fields.
        assert_eq!(
            serde_json::to_string(&system_metrics).unwrap(),
            r#"{"service":"backend-rust","os_info":"Linux 6.6.137 x86_64","cpu_core_count":8,"cpu_usage_percent":24.5,"memory_used_mb":512,"memory_total_mb":2048}"#
        );
        assert_eq!(
            serde_json::to_string(&spotify_status).unwrap(),
            r#"{"is_playing":true,"is_recently_played":false,"title":"Time","artist":"Hans Zimmer","album_art":"https://example.com/art.jpg","progress_ms":120000,"duration_ms":275000,"track_url":"https://open.spotify.com/track/12345"}"#
        );
        assert_eq!(
            serde_json::to_string(&telemetry_point).unwrap(),
            r#"{"cpu":18.25,"memory":45.5}"#
        );
        assert_eq!(
            serde_json::to_string(&google_dns).unwrap(),
            r#"{"target":"8.8.8.8","name":"Google DNS","latency_ms":14.5,"status":"online"}"#
        );
        assert_eq!(
            serde_json::to_string(&network_metrics).unwrap(),
            r#"{"google_dns":{"target":"8.8.8.8","name":"Google DNS","latency_ms":14.5,"status":"online"},"cloudflare_dns":{"target":"1.1.1.1","name":"Cloudflare DNS","latency_ms":9.75,"status":"online"},"aws_us_east":{"target":"ec2.us-east-1.amazonaws.com","name":"AWS us-east-1","latency_ms":32.0,"status":"degraded"}}"#
        );
        assert_eq!(
            serde_json::to_string(&network_history_point).unwrap(),
            r#"{"google_dns":14.5,"cloudflare_dns":9.75,"aws_us_east":32.0}"#
        );
    }
}
