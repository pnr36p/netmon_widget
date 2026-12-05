//! UDP datagram probe check (`udp` / `udp_optional`).
//!
//! Sends `payload_hex` (empty datagram by default) to `host:port` and succeeds if any UDP
//! datagram arrives before `timeout_ms`.
//!
//! Note: Silent UDP services such as WireGuard / AmneziaWG or Hysteria2 with obfuscation
//! intentionally ignore unauthenticated packets without replying and **cannot** be probed
//! with this check. Only use `udp` / `udp_optional` for protocols that send a response
//! datagram (e.g. DNS, QUIC version negotiation, game servers, NTP).

use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant};
use tokio::net::UdpSocket;

pub const MAX_UDP_PAYLOAD_BYTES: usize = 65_507;

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub fn decode_payload_hex(raw: Option<&str>) -> Result<Vec<u8>, String> {
    let Some(s) = raw else {
        return Ok(Vec::new());
    };
    let compact: Vec<u8> = s.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if compact.is_empty() {
        return Ok(Vec::new());
    }
    let digits = compact
        .strip_prefix(b"0x")
        .or_else(|| compact.strip_prefix(b"0X"))
        .unwrap_or(&compact);
    if digits.is_empty() {
        return Ok(Vec::new());
    }
    if !digits.len().is_multiple_of(2) {
        return Err("invalid payload_hex: odd number of hex digits".to_string());
    }
    let byte_len = digits.len() / 2;
    if byte_len > MAX_UDP_PAYLOAD_BYTES {
        return Err("invalid payload_hex: exceeds max UDP payload size".to_string());
    }
    let mut out = Vec::with_capacity(byte_len);
    for pair in digits.chunks_exact(2) {
        let hi = hex_nibble(pair[0])
            .ok_or_else(|| "invalid payload_hex: non-hex character".to_string())?;
        let lo = hex_nibble(pair[1])
            .ok_or_else(|| "invalid payload_hex: non-hex character".to_string())?;
        out.push((hi << 4) | lo);
    }
    Ok(out)
}

fn parse_ip_literal(host: &str) -> Option<IpAddr> {
    let stripped = host
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(host);
    stripped.parse::<IpAddr>().ok()
}

pub async fn probe(
    host: &str,
    port: u16,
    timeout: Duration,
    payload_hex: Option<&str>,
) -> Result<(), String> {
    if port == 0 {
        return Err("UDP check requires a port".to_string());
    }
    let payload = decode_payload_hex(payload_hex)?;
    let started = Instant::now();
    let trimmed = host.trim();

    let target: SocketAddr = if let Some(ip) = parse_ip_literal(trimmed) {
        SocketAddr::new(ip, port)
    } else {
        let addr_str = format!("{}:{}", trimmed, port);
        let mut addrs = tokio::time::timeout(timeout, tokio::net::lookup_host(&addr_str))
            .await
            .map_err(|_| "timeout".to_string())?
            .map_err(|e| e.to_string())?;
        addrs.next().ok_or_else(|| "no addresses".to_string())?
    };

    let bind_addr = if target.is_ipv6() {
        "[::]:0"
    } else {
        "0.0.0.0:0"
    };
    let sock = UdpSocket::bind(bind_addr)
        .await
        .map_err(|e| format!("udp bind: {}", e))?;
    sock.connect(target)
        .await
        .map_err(|e| format!("udp connect: {}", e))?;
    sock.send(&payload)
        .await
        .map_err(|e| format!("udp send: {}", e))?;

    let rem = timeout.saturating_sub(started.elapsed());
    if rem.is_zero() {
        return Err("timeout".to_string());
    }

    let mut buf = [0u8; 2048];
    tokio::time::timeout(rem, sock.recv(&mut buf))
        .await
        .map_err(|_| "timeout".to_string())?
        .map_err(|e| format!("udp recv: {}", e))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_empty_spaced_prefixed_and_rejects_malformed_hex() {
        assert_eq!(decode_payload_hex(None).unwrap(), Vec::<u8>::new());
        assert_eq!(decode_payload_hex(Some("   ")).unwrap(), Vec::<u8>::new());
        assert_eq!(decode_payload_hex(Some("0x")).unwrap(), Vec::<u8>::new());
        assert_eq!(
            decode_payload_hex(Some("0xde ad BE EF")).unwrap(),
            vec![0xDE, 0xAD, 0xBE, 0xEF]
        );
        assert!(decode_payload_hex(Some("abc")).is_err());
        assert!(decode_payload_hex(Some("zz00")).is_err());
    }

    #[test]
    fn parses_ipv4_and_bracketed_ipv6_literals() {
        assert_eq!(
            parse_ip_literal("179.254.146.230"),
            Some("179.254.146.230".parse().unwrap())
        );
        assert_eq!(
            parse_ip_literal("[2001:db8::1]"),
            Some("2001:db8::1".parse().unwrap())
        );
        assert_eq!(
            parse_ip_literal("2001:db8::1"),
            Some("2001:db8::1".parse().unwrap())
        );
        assert_eq!(parse_ip_literal("example.com"), None);
    }

    async fn udp_loopback_permitted() -> bool {
        let Ok(sock) = UdpSocket::bind("127.0.0.1:0").await else {
            return false;
        };
        let Ok(addr) = sock.local_addr() else {
            return false;
        };
        if sock.send_to(&[0x42], addr).await.is_err() {
            return false;
        }
        let mut buf = [0u8; 4];
        tokio::time::timeout(Duration::from_millis(30), sock.recv_from(&mut buf))
            .await
            .is_ok_and(|r| r.is_ok())
    }

    #[tokio::test]
    async fn udp_probe_validates_port_and_handles_reply_vs_silent_socket() {
        assert_eq!(
            probe("127.0.0.1", 0, Duration::from_millis(100), None)
                .await
                .unwrap_err(),
            "UDP check requires a port"
        );
        assert!(
            probe("127.0.0.1", 53, Duration::from_millis(100), Some("xyz"))
                .await
                .is_err()
        );

        if !udp_loopback_permitted().await {
            // Restricted Windows AppContainer sandboxes block loopback UDP without LoopbackExempt.
            return;
        }

        let server = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let port = server.local_addr().unwrap().port();
        let srv_task = tokio::spawn(async move {
            let mut buf = [0u8; 64];
            let (n, peer) = server.recv_from(&mut buf).await.unwrap();
            assert_eq!(&buf[..n], &[0xCA, 0xFE]);
            server.send_to(b"ok", peer).await.unwrap();
        });

        probe("127.0.0.1", port, Duration::from_millis(500), Some("ca fe"))
            .await
            .unwrap();
        srv_task.await.unwrap();

        let silent = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let silent_port = silent.local_addr().unwrap().port();
        let err = probe("127.0.0.1", silent_port, Duration::from_millis(100), None)
            .await
            .unwrap_err();
        assert_eq!(err, "timeout");
    }
}
