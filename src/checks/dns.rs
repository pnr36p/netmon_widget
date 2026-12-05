use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::Duration;
use tokio::net::UdpSocket;
use trust_dns_resolver::config::{LookupIpStrategy, ResolverConfig, ResolverOpts};
use trust_dns_resolver::TokioAsyncResolver;

static DNS_TX_ID: AtomicU16 = AtomicU16::new(0x1000);

fn build_dns_a_query(tx_id: u16, domain: &str) -> Vec<u8> {
    let mut pkt = Vec::with_capacity(64);
    pkt.extend_from_slice(&tx_id.to_be_bytes()); // Transaction ID
    pkt.extend_from_slice(&[0x01, 0x00]); // Flags: standard query, recursion desired (RD=1)
    pkt.extend_from_slice(&[0x00, 0x01]); // QDCOUNT = 1
    pkt.extend_from_slice(&[0x00, 0x00]); // ANCOUNT = 0
    pkt.extend_from_slice(&[0x00, 0x00]); // NSCOUNT = 0
    pkt.extend_from_slice(&[0x00, 0x00]); // ARCOUNT = 0

    for label in domain.trim_end_matches('.').split('.') {
        if !label.is_empty() {
            pkt.push(label.len() as u8);
            pkt.extend_from_slice(label.as_bytes());
        }
    }
    pkt.push(0); // Корень QNAME
    pkt.extend_from_slice(&[0x00, 0x01]); // QTYPE = A
    pkt.extend_from_slice(&[0x00, 0x01]); // QCLASS = IN
    pkt
}

async fn query_dns_server(server_ip: IpAddr, port: u16, timeout: Duration) -> Result<(), String> {
    let target = SocketAddr::new(server_ip, if port > 0 { port } else { 53 });
    let bind_addr = if server_ip.is_ipv6() {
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

    let tx_id = DNS_TX_ID.fetch_add(1, Ordering::Relaxed);
    let query = build_dns_a_query(tx_id, "google.com");

    sock.send(&query)
        .await
        .map_err(|e| format!("udp send: {}", e))?;

    let mut buf = [0u8; 512];
    let n = tokio::time::timeout(timeout, sock.recv(&mut buf))
        .await
        .map_err(|_| "timeout".to_string())?
        .map_err(|e| format!("udp recv: {}", e))?;

    if n < 12 {
        return Err("invalid DNS response (short)".to_string());
    }
    let resp_id = u16::from_be_bytes([buf[0], buf[1]]);
    if resp_id != tx_id {
        return Err("DNS transaction ID mismatch".to_string());
    }
    if (buf[2] & 0x80) == 0 {
        return Err("not a DNS response".to_string());
    }
    let rcode = buf[3] & 0x0F;
    if rcode == 0 || rcode == 3 {
        Ok(())
    } else {
        Err(format!("DNS RCODE {}", rcode))
    }
}

pub fn parse_expected_ips(raw: &str) -> Result<Vec<IpAddr>, String> {
    let mut expected = Vec::new();
    for part in raw.split(',') {
        let token = part.trim();
        if token.is_empty() {
            continue;
        }
        let ip = token
            .parse::<IpAddr>()
            .map_err(|_| format!("invalid expected IP: {}", token))?;
        if !expected.contains(&ip) {
            expected.push(ip);
        }
    }
    Ok(expected)
}

pub fn verify_expected_ips(resolved: &[IpAddr], expect_ip: &str) -> Result<(), String> {
    let expected = parse_expected_ips(expect_ip)?;
    if expected.is_empty() {
        return Ok(());
    }
    if resolved.iter().any(|ip| expected.contains(ip)) {
        return Ok(());
    }

    let mut unique_resolved: Vec<IpAddr> = Vec::with_capacity(resolved.len());
    for &ip in resolved {
        if !unique_resolved.contains(&ip) {
            unique_resolved.push(ip);
        }
    }
    let resolved_list = if unique_resolved.is_empty() {
        "<none>".to_string()
    } else {
        unique_resolved
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    };
    let expected_list = expected
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    Err(format!(
        "resolved {}, expected {}",
        resolved_list, expected_list
    ))
}

pub async fn resolve(
    host: &str,
    port: u16,
    timeout: Duration,
    expect_ip: Option<&str>,
) -> Result<(), String> {
    let trimmed = host.trim();
    let non_empty_expect = expect_ip.map(str::trim).filter(|s| !s.is_empty());

    // When `host` is a DNS server IP literal, send a live UDP DNS query to verify responsiveness.
    if let Ok(ip) = trimmed.parse::<IpAddr>() {
        query_dns_server(ip, port, timeout).await?;
        if let Some(exp) = non_empty_expect {
            verify_expected_ips(&[ip], exp)?;
        }
        return Ok(());
    }

    // Resolve domain uncached via system/default DNS servers.
    let (mut cfg, mut opts) = trust_dns_resolver::system_conf::read_system_conf()
        .unwrap_or_else(|_| (ResolverConfig::default(), ResolverOpts::default()));
    if port > 0 && port != 53 {
        let mut custom = ResolverConfig::new();
        for ns in cfg.name_servers() {
            let mut ns_cfg = ns.clone();
            ns_cfg.socket_addr.set_port(port);
            custom.add_name_server(ns_cfg);
        }
        cfg = custom;
    }
    opts.cache_size = 0;
    opts.use_hosts_file = false;
    opts.timeout = timeout;
    if non_empty_expect.is_some() {
        opts.ip_strategy = LookupIpStrategy::Ipv4AndIpv6;
    }

    let resolver = TokioAsyncResolver::tokio(cfg, opts);
    match tokio::time::timeout(timeout, resolver.lookup_ip(trimmed)).await {
        Ok(Ok(lookup)) => {
            let addrs: Vec<IpAddr> = lookup.iter().collect();
            if addrs.is_empty() {
                return Err("no addresses".to_string());
            }
            if let Some(exp) = non_empty_expect {
                verify_expected_ips(&addrs, exp)?;
            }
            Ok(())
        }
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => Err("timeout".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_valid_dns_query_packet() {
        let pkt = build_dns_a_query(0x1234, "google.com");
        assert_eq!(&pkt[0..4], &[0x12, 0x34, 0x01, 0x00]); // ID + RD
        assert_eq!(&pkt[4..6], &[0x00, 0x01]); // QDCOUNT=1
                                               // Labels: 6 "google" 3 "com" 0 + QTYPE A(1) + QCLASS IN(1)
        assert_eq!(
            &pkt[12..],
            &[6, b'g', b'o', b'o', b'g', b'l', b'e', 3, b'c', b'o', b'm', 0, 0, 1, 0, 1]
        );
    }

    #[test]
    fn verify_expected_ips_matches_ipv4_ipv6_lists_and_whitespace() {
        let resolved: Vec<IpAddr> = vec![
            "179.254.146.230".parse().unwrap(),
            "2001:db8::1".parse().unwrap(),
        ];

        // Single IPv4 match
        assert!(verify_expected_ips(&resolved, "179.254.146.230").is_ok());

        // Expanded/uppercase IPv6 matches canonical AAAA record
        assert!(verify_expected_ips(&resolved, "  2001:0DB8:0:0:0:0:0:1 ").is_ok());

        // Comma-separated list where at least one expected IP is in the resolved set
        assert!(verify_expected_ips(&resolved, "198.51.100.10, 179.254.146.230 , ").is_ok());

        // Empty / whitespace-only expect_ip is a no-op
        assert!(verify_expected_ips(&resolved, "   ,  ").is_ok());
    }

    #[test]
    fn verify_expected_ips_reports_mismatch_and_invalid_tokens() {
        let resolved: Vec<IpAddr> = vec![
            "203.0.113.5".parse().unwrap(),
            "203.0.113.5".parse().unwrap(),
            "2001:db8::dead".parse().unwrap(),
        ];

        let err = verify_expected_ips(&resolved, " 179.254.146.230 , 2001:0db8::1 ").unwrap_err();
        assert_eq!(
            err,
            "resolved 203.0.113.5, 2001:db8::dead, expected 179.254.146.230, 2001:db8::1"
        );

        let bad = verify_expected_ips(&resolved, "179.254.146.230, not-an-ip").unwrap_err();
        assert!(bad.contains("not-an-ip"));
    }
}
