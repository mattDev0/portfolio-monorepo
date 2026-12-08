use std::net::SocketAddr;
use std::time::Instant;

use tokio::net::{lookup_host, TcpStream};
use tokio::time::{sleep, timeout, Duration};
use tokio_util::sync::CancellationToken;

use crate::models::{AppState, NetworkHistoryPoint, NetworkMetrics, NetworkTarget};

/// A probe slower than this reports its target as offline.
const PROBE_TIMEOUT: Duration = Duration::from_secs(2);
const PROBE_INTERVAL: Duration = Duration::from_secs(5);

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

pub fn start_network_monitor(state: AppState, cancel_token: CancellationToken) -> tokio::task::JoinHandle<()> {
    let net_metrics_clone = state.network_metrics.clone();
    let net_history_clone = state.network_history.clone();

    tokio::spawn(async move {
        loop {
            let net_metrics = tokio::select! {
                _ = cancel_token.cancelled() => break,
                metrics = probe_all() => metrics,
            };

            {
                let mut guard = net_metrics_clone.write().await;
                *guard = net_metrics.clone();
            }

            {
                let mut history_guard = net_history_clone.write().await;
                history_guard.push_back(NetworkHistoryPoint {
                    google_dns: net_metrics.google_dns.latency_ms,
                    cloudflare_dns: net_metrics.cloudflare_dns.latency_ms,
                    aws_us_east: net_metrics.aws_us_east.latency_ms,
                });
                if history_guard.len() > 20 {
                    history_guard.pop_front();
                }
            }

            tokio::select! {
                _ = cancel_token.cancelled() => break,
                _ = sleep(PROBE_INTERVAL) => {}
            }
        }
        tracing::info!("Network monitor gracefully shutting down.");
    })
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
    use tokio::net::TcpListener;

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
