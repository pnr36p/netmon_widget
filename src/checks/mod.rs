pub mod bedrock;
pub mod dns;
pub mod https;
pub mod minecraft;
pub mod ping;
pub mod tcp;
pub mod udp;

use crate::config::CheckConfig;
use crate::state::CheckResult;
use std::time::Instant;

/// What a successful check measured. Fields a check does not measure stay at their defaults;
/// without `latency_ms` the wall time of the whole check is used.
#[derive(Debug, Default)]
pub struct Probe {
    pub latency_ms: Option<u64>,
    pub cert_days_left: Option<u32>,
    pub detail: Option<String>,
    /// `(received, sent)` of a ping series.
    pub packets: Option<(u32, u32)>,
}

pub async fn run_check(cfg: &CheckConfig) -> CheckResult {
    let start = Instant::now();
    let kind = cfg.base_kind();
    let host = cfg.host.clone();
    let port = cfg.effective_port();
    let timeout = std::time::Duration::from_millis(cfg.timeout_ms);

    let outcome: Result<Probe, String> = match kind {
        "ping" => match cfg.ping_count.filter(|&n| n > 1) {
            Some(count) => ping::ping_series(&host, count, timeout)
                .await
                .map(|s| Probe {
                    latency_ms: Some(s.avg_ms),
                    packets: Some((s.received, s.sent)),
                    ..Default::default()
                }),
            None => ping::ping(&host, timeout).await.map(|ms| Probe {
                latency_ms: Some(ms),
                ..Default::default()
            }),
        },
        "https" | "http" => {
            let tls = kind == "https";
            https::check(
                &host,
                port,
                tls,
                timeout,
                cfg.expect_status,
                cfg.expect_text.as_deref(),
                cfg.detail_prefix.as_deref(),
                if tls { cfg.cert_warn_days } else { None },
            )
            .await
            .map(|cert_days_left| Probe {
                cert_days_left,
                ..Default::default()
            })
        }
        "dns" => dns::resolve(&host, port, timeout, cfg.expect_ip.as_deref())
            .await
            .map(|()| Probe::default()),
        "tcp" => tcp::connect(&host, port, timeout, cfg.expect_text.as_deref())
            .await
            .map(|banner| Probe {
                detail: banner,
                ..Default::default()
            }),
        "udp" => udp::probe(&host, port, timeout, cfg.payload_hex.as_deref())
            .await
            .map(|()| Probe::default()),
        "minecraft" => minecraft::status(&host, cfg.port, timeout).await,
        "bedrock" => bedrock::status(&host, port, timeout).await,
        other => Err(format!("unknown check type: {}", other)),
    };
    let elapsed_ms = ((start.elapsed().as_micros() + 500) / 1000) as u64;

    match outcome {
        Ok(probe) => CheckResult {
            ok: true,
            latency_ms: Some(probe.latency_ms.unwrap_or(elapsed_ms)),
            cert_days_left: probe.cert_days_left,
            detail: probe.detail,
            packets: probe.packets,
            error: None,
            timestamp: chrono::Local::now(),
        },
        Err(e) => CheckResult {
            ok: false,
            latency_ms: None,
            cert_days_left: None,
            detail: None,
            packets: None,
            error: Some(e),
            timestamp: chrono::Local::now(),
        },
    }
}
