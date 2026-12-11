use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::Duration;
use tokio::net::UdpSocket;
use trust_dns_resolver::config::{
    LookupIpStrategy, NameServerConfigGroup, ResolverConfig, ResolverOpts,
};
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

/// Windows assigns fec0:0:0:ffff::1..3 to adapters without IPv6 DNS: placeholders, never real servers.
fn is_windows_dns_placeholder(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V6(v6) => {
            let s = v6.segments();
            s[..7] == [0xfec0, 0, 0, 0xffff, 0, 0, 0] && (1..=3).contains(&s[7])
        }
        IpAddr::V4(_) => false,
    }
}

/// Drops unspecified addresses and Windows placeholders, removes duplicates, keeps the order.
fn usable_name_servers(ips: impl IntoIterator<Item = IpAddr>) -> Vec<IpAddr> {
    let mut out = Vec::new();
    for ip in ips {
        if !ip.is_unspecified() && !is_windows_dns_placeholder(&ip) && !out.contains(&ip) {
            out.push(ip);
        }
    }
    out
}

/// DNS servers of adapters that are up. `(is_up, dns_servers)` per adapter.
fn up_adapter_name_servers<'a>(
    adapters: impl IntoIterator<Item = (bool, &'a [IpAddr])>,
) -> Vec<IpAddr> {
    usable_name_servers(
        adapters
            .into_iter()
            .filter(|(up, _)| *up)
            .flat_map(|(_, servers)| servers.iter().copied()),
    )
}

/// trust-dns reads the DNS servers of every adapter, including disconnected ones that keep a stale
/// DHCP server; Windows ignores those, so take only adapters that are up.
#[cfg(windows)]
fn active_adapter_name_servers() -> Vec<IpAddr> {
    match ipconfig::get_adapters() {
        Ok(adapters) => up_adapter_name_servers(adapters.iter().map(|a| {
            (
                a.oper_status() == ipconfig::OperStatus::IfOperStatusUp,
                a.dns_servers(),
            )
        })),
        Err(_) => Vec::new(),
    }
}

#[cfg(not(windows))]
fn active_adapter_name_servers() -> Vec<IpAddr> {
    Vec::new()
}

/// Resolver config for domain checks: DNS servers of active adapters, falling back to the system
/// config and then to the trust-dns defaults. A "no such record" answer is trusted, as the OS
/// resolver does: otherwise a name without AAAA makes trust-dns ask every server in turn and
/// wait out the whole timeout on any dead one.
fn resolver_config(sys: &ResolverConfig, port: u16) -> ResolverConfig {
    let mut ips = active_adapter_name_servers();
    if ips.is_empty() {
        ips = usable_name_servers(sys.name_servers().iter().map(|ns| ns.socket_addr.ip()));
    }
    if ips.is_empty() {
        ips = usable_name_servers(
            ResolverConfig::default()
                .name_servers()
                .iter()
                .map(|ns| ns.socket_addr.ip()),
        );
    }
    ResolverConfig::from_parts(
        sys.domain().cloned(),
        sys.search().to_vec(),
        NameServerConfigGroup::from_ips_clear(&ips, port, true),
    )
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

/// Resolver for lookups the checks make themselves: uncached, through the DNS servers the OS uses.
fn uncached_resolver(timeout: Duration) -> TokioAsyncResolver {
    let (sys_cfg, mut opts) = trust_dns_resolver::system_conf::read_system_conf()
        .unwrap_or_else(|_| (ResolverConfig::default(), ResolverOpts::default()));
    opts.cache_size = 0;
    opts.use_hosts_file = false;
    opts.timeout = timeout;
    TokioAsyncResolver::tokio(resolver_config(&sys_cfg, 53), opts)
}

/// Target of the preferred SRV record for `name` (lowest priority, then highest weight).
/// `None` when there is no record or the lookup fails: callers fall back to the plain host.
pub async fn lookup_srv(name: &str, timeout: Duration) -> Option<(String, u16)> {
    let resolver = uncached_resolver(timeout);
    let lookup = tokio::time::timeout(timeout, resolver.srv_lookup(name))
        .await
        .ok()?
        .ok()?;
    let best = lookup
        .iter()
        .min_by_key(|r| (r.priority(), std::cmp::Reverse(r.weight())))?;
    let target = best.target().to_utf8();
    let target = target.trim_end_matches('.');
    if target.is_empty() || best.port() == 0 {
        return None;
    }
    Some((target.to_string(), best.port()))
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

    // Resolve domain uncached via the DNS servers the OS itself would use.
    let (sys_cfg, mut opts) = trust_dns_resolver::system_conf::read_system_conf()
        .unwrap_or_else(|_| (ResolverConfig::default(), ResolverOpts::default()));
    let cfg = resolver_config(&sys_cfg, if port > 0 { port } else { 53 });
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
    fn name_servers_skip_down_adapters_placeholders_and_duplicates() {
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        let wired = [
            ip("192.168.4.53"),
            ip("192.168.4.1"),
            ip("fec0:0:0:ffff::1"),
        ];
        let stale_wifi = [ip("192.168.21.53")];
        let other_up = [ip("192.168.4.1"), ip("0.0.0.0"), ip("fec0:0:0:ffff::3")];

        let got = up_adapter_name_servers([
            (true, &wired[..]),
            (false, &stale_wifi[..]),
            (true, &other_up[..]),
        ]);
        assert_eq!(got, vec![ip("192.168.4.53"), ip("192.168.4.1")]);

        // Only the exact placeholders are dropped, not the whole fec0::/10 range.
        assert!(is_windows_dns_placeholder(&ip("fec0:0:0:ffff::2")));
        assert!(!is_windows_dns_placeholder(&ip("fec0:0:0:ffff::4")));
        assert!(!is_windows_dns_placeholder(&ip("fec0::1")));
    }

    #[test]
    fn resolver_config_trusts_negative_answers_and_applies_port() {
        let cfg = resolver_config(&ResolverConfig::default(), 5353);
        assert!(!cfg.name_servers().is_empty());
        for ns in cfg.name_servers() {
            assert!(ns.trust_negative_responses);
            assert_eq!(ns.socket_addr.port(), 5353);
            assert!(!is_windows_dns_placeholder(&ns.socket_addr.ip()));
        }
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
