pub mod dns;
pub mod https;
pub mod ping;
pub mod tcp;
pub mod udp;

use crate::config::CheckConfig;
use crate::state::CheckResult;
use std::time::Instant;

pub async fn run_check(cfg: &CheckConfig) -> CheckResult {
    let start = Instant::now();
    let kind = cfg.base_kind();
    let host = cfg.host.clone();
    let port = cfg.effective_port();
    let timeout = std::time::Duration::from_millis(cfg.timeout_ms);

    let (outcome, latency): (Result<Option<u32>, String>, u64) = match kind {
        "ping" => match ping::ping(&host, timeout).await {
            Ok(ms) => (Ok(None), ms),
            Err(e) => (Err(e), 0),
        },
        _ => {
            let outcome = match kind {
                "https" => {
                    https::check(
                        &host,
                        port,
                        true,
                        timeout,
                        cfg.expect_status,
                        cfg.expect_text.as_deref(),
                        cfg.detail_prefix.as_deref(),
                        cfg.cert_warn_days,
                    )
                    .await
                }
                "http" => {
                    https::check(
                        &host,
                        port,
                        false,
                        timeout,
                        cfg.expect_status,
                        cfg.expect_text.as_deref(),
                        cfg.detail_prefix.as_deref(),
                        None,
                    )
                    .await
                }
                "dns" => dns::resolve(&host, port, timeout, cfg.expect_ip.as_deref())
                    .await
                    .map(|()| None),
                "tcp" => tcp::connect(&host, port, timeout).await.map(|()| None),
                "udp" => udp::probe(&host, port, timeout, cfg.payload_hex.as_deref())
                    .await
                    .map(|()| None),
                other => Err(format!("unknown check type: {}", other)),
            };
            let ms = ((start.elapsed().as_micros() + 500) / 1000) as u64;
            (outcome, ms)
        }
    };

    match outcome {
        Ok(cert_days_left) => CheckResult {
            ok: true,
            latency_ms: Some(latency),
            cert_days_left,
            error: None,
            timestamp: chrono::Local::now(),
        },
        Err(e) => CheckResult {
            ok: false,
            latency_ms: None,
            cert_days_left: None,
            error: Some(e),
            timestamp: chrono::Local::now(),
        },
    }
}
