use std::future::Future;
use std::net::SocketAddr;
use std::time::Instant;

use tokio::net::{lookup_host, TcpStream};
use tokio::time::{timeout, Duration};

use crate::models::{AppState, NetworkHistoryPoint, NetworkMetrics, NetworkTarget};

/// A lookup or handshake slower than this reports its target as offline.
/// Lookup plus handshake stays under the frontend's 4.5 s request timeout.
const PROBE_TIMEOUT: Duration = Duration::from_millis(1500);
/// Requests within this window reuse the last probe round.
const REFRESH_AFTER: Duration = Duration::from_secs(4);
const MAX_HISTORY: usize = 20;

/// A TCP endpoint whose handshake time stands in for round-trip latency.
/// Cloud Run cannot send ICMP, but a TCP connect completes after one round
/// trip, so it measures the same thing from inside the container.
struct ProbeTarget {
    name: &'static str,
    host: &'static str,
    port: u16,
}

const GOOGLE_DNS: ProbeTarget = ProbeTarget { name: "Google DNS", host: "8.8.8.8", port: 443 };
const CLOUDFLARE_DNS: ProbeTarget = ProbeTarget { name: "Cloudflare DNS", host: "1.1.1.1", port: 443 };
const AWS_US_EAST: ProbeTarget = ProbeTarget {
    name: "AWS us-east-1",
    host: "ec2.us-east-1.amazonaws.com",
    port: 443,
};

/// Probes the targets if the last round is older than `REFRESH_AFTER`.
///
/// This runs inside a request on purpose. Cloud Run throttles an instance's
/// CPU between requests, so a background loop timing a handshake there also
/// timed the throttling pauses, which come in 100 ms slices. During a request
/// the instance has full CPU and the handshake time is the network's.
pub async fn refresh_if_stale(state: &AppState) {
    refresh_with(state, probe_all).await;
}

async fn refresh_with<F, Fut>(state: &AppState, probe: F)
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = NetworkMetrics>,
{
    // Held across the probe, so concurrent requests wait for one round
    // and then find it fresh instead of each probing.
    let mut probed_at = state.network_probed_at.lock().await;
    if probed_at.is_some_and(|at| at.elapsed() < REFRESH_AFTER) {
        return;
    }
    let metrics = probe().await;
    {
        let mut history = state.network_history.write().await;
        history.push_back(NetworkHistoryPoint {
            google_dns: metrics.google_dns.latency_ms,
            cloudflare_dns: metrics.cloudflare_dns.latency_ms,
            aws_us_east: metrics.aws_us_east.latency_ms,
        });
        while history.len() > MAX_HISTORY {
            history.pop_front();
        }
    }
    *state.network_metrics.write().await = metrics;
    *probed_at = Some(Instant::now());
}

async fn probe_all() -> NetworkMetrics {
    let (google_dns, cloudflare_dns, aws_us_east) =
        tokio::join!(probe(&GOOGLE_DNS), probe(&CLOUDFLARE_DNS), probe(&AWS_US_EAST));
    NetworkMetrics { google_dns, cloudflare_dns, aws_us_east }
}

async fn probe(target: &ProbeTarget) -> NetworkTarget {
    let latency = measure_connect(target.host, target.port).await;
    if latency.is_none() {
        tracing::debug!(target = target.host, "network probe failed");
    }
    to_network_target(target, latency)
}

/// Resolves the host, then times only the TCP handshake, so DNS lookup time
/// is not counted as network latency.
async fn measure_connect(host: &str, port: u16) -> Option<Duration> {
    let addr: SocketAddr = timeout(PROBE_TIMEOUT, lookup_host((host, port)))
        .await
        .ok()?
        .ok()?
        .next()?;
    let started = Instant::now();
    timeout(PROBE_TIMEOUT, TcpStream::connect(addr)).await.ok()?.ok()?;
    Some(started.elapsed())
}

fn to_network_target(target: &ProbeTarget, latency: Option<Duration>) -> NetworkTarget {
    match latency {
        Some(elapsed) => NetworkTarget {
            target: target.host.to_string(),
            name: target.name.to_string(),
            latency_ms: (elapsed.as_secs_f32() * 10_000.0).round() / 10.0,
            status: "online".to_string(),
        },
        None => NetworkTarget {
            target: target.host.to_string(),
            name: target.name.to_string(),
            latency_ms: 0.0,
            status: "offline".to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use tokio::net::TcpListener;
    use tokio::sync::{Mutex, RwLock};

    fn test_state() -> AppState {
        AppState {
            metrics: Arc::new(RwLock::new(Default::default())),
            history: Arc::new(RwLock::new(VecDeque::new())),
            network_metrics: Arc::new(RwLock::new(Default::default())),
            network_history: Arc::new(RwLock::new(VecDeque::new())),
            network_probed_at: Arc::new(Mutex::new(None)),
            spotify_cache: Arc::new(RwLock::new(None)),
            spotify_token: Arc::new(RwLock::new(None)),
            spotify_fresh: Arc::new(RwLock::new(None)),
        }
    }

    fn fixed_metrics(ms: f32) -> NetworkMetrics {
        let t = |name: &str| NetworkTarget {
            target: name.to_string(),
            name: name.to_string(),
            latency_ms: ms,
            status: "online".to_string(),
        };
        NetworkMetrics { google_dns: t("g"), cloudflare_dns: t("c"), aws_us_east: t("a") }
    }

    #[tokio::test]
    async fn refresh_probes_once_then_reuses_the_result() {
        let state = test_state();
        let calls = Arc::new(AtomicUsize::new(0));
        for _ in 0..3 {
            let calls = calls.clone();
            refresh_with(&state, || async move {
                calls.fetch_add(1, Ordering::SeqCst);
                fixed_metrics(12.5)
            })
            .await;
        }
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(state.network_metrics.read().await.google_dns.latency_ms, 12.5);
        assert_eq!(state.network_history.read().await.len(), 1);
    }

    #[tokio::test]
    async fn concurrent_requests_share_one_probe_round() {
        let state = test_state();
        let calls = Arc::new(AtomicUsize::new(0));
        let refresh = || {
            let calls = calls.clone();
            let state = state.clone();
            async move {
                refresh_with(&state, || async move {
                    calls.fetch_add(1, Ordering::SeqCst);
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    fixed_metrics(3.0)
                })
                .await;
            }
        };
        tokio::join!(refresh(), refresh(), refresh());
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn refresh_probes_again_once_stale() {
        let state = test_state();
        *state.network_probed_at.lock().await =
            Some(Instant::now() - REFRESH_AFTER - Duration::from_millis(1));
        refresh_with(&state, || async { fixed_metrics(7.0) }).await;
        assert_eq!(state.network_metrics.read().await.aws_us_east.latency_ms, 7.0);
    }

    #[tokio::test]
    async fn history_keeps_the_newest_points() {
        let state = test_state();
        for i in 0..(MAX_HISTORY + 5) {
            *state.network_probed_at.lock().await = None;
            refresh_with(&state, || async move { fixed_metrics(i as f32) }).await;
        }
        let history = state.network_history.read().await;
        assert_eq!(history.len(), MAX_HISTORY);
        assert_eq!(history.back().unwrap().google_dns, (MAX_HISTORY + 4) as f32);
    }

    #[tokio::test]
    async fn measures_a_listening_port() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let latency = measure_connect("127.0.0.1", port).await;
        assert!(latency.is_some());
        assert!(latency.unwrap() < PROBE_TIMEOUT);
    }

    #[tokio::test]
    async fn reports_none_for_a_closed_port() {
        // Bind then drop to get a port that is very likely closed.
        let port = TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap().port();
        assert!(measure_connect("127.0.0.1", port).await.is_none());
    }

    #[tokio::test]
    async fn reports_none_for_an_unresolvable_host() {
        assert!(measure_connect("does-not-exist.invalid", 443).await.is_none());
    }

    #[test]
    fn online_target_rounds_to_one_decimal() {
        let t = to_network_target(&GOOGLE_DNS, Some(Duration::from_micros(12_345)));
        assert_eq!(t.status, "online");
        assert_eq!(t.latency_ms, 12.3);
        assert_eq!(t.target, "8.8.8.8");
        assert_eq!(t.name, "Google DNS");
    }

    #[test]
    fn failed_probe_is_offline_with_zero_latency() {
        let t = to_network_target(&AWS_US_EAST, None);
        assert_eq!(t.status, "offline");
        assert_eq!(t.latency_ms, 0.0);
        assert_eq!(t.target, "ec2.us-east-1.amazonaws.com");
    }
}
