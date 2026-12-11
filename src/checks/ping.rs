use std::net::{IpAddr, Ipv4Addr};
use std::time::{Duration, Instant};

#[cfg(target_os = "windows")]
#[repr(C)]
struct IpOptionInformation {
    ttl: u8,
    tos: u8,
    flags: u8,
    options_size: u8,
    options_data: *mut u8,
}

#[cfg(target_os = "windows")]
#[repr(C)]
struct IcmpEchoReply {
    address: u32,
    status: u32,
    round_trip_time: u32,
    data_size: u16,
    reserved: u16,
    data: *mut std::ffi::c_void,
    options: IpOptionInformation,
}

#[cfg(target_os = "windows")]
type Handle = *mut std::ffi::c_void;

#[cfg(target_os = "windows")]
#[link(name = "iphlpapi")]
extern "system" {
    fn IcmpCreateFile() -> Handle;
    fn IcmpCloseHandle(handle: Handle) -> i32;
    fn IcmpSendEcho(
        icmp_handle: Handle,
        destination_address: u32,
        request_data: *const u8,
        request_size: u16,
        request_options: *const IpOptionInformation,
        reply_buffer: *mut u8,
        reply_size: u32,
        timeout: u32,
    ) -> u32;
}

fn clean_host(host: &str) -> &str {
    let mut h = host.trim();
    if let Some(rest) = h
        .strip_prefix("https://")
        .or_else(|| h.strip_prefix("http://"))
    {
        h = rest;
    }
    if let Some((before_slash, _)) = h.split_once('/') {
        h = before_slash;
    }
    if let Some(stripped) = h.strip_prefix('[') {
        if let Some((inside, _)) = stripped.split_once(']') {
            return inside;
        }
    }
    if h.matches(':').count() == 1 {
        if let Some((host_only, port_part)) = h.split_once(':') {
            if !port_part.is_empty() && port_part.chars().all(|c| c.is_ascii_digit()) {
                return host_only;
            }
        }
    }
    h
}

async fn resolve_ipv4(host: &str, timeout: Duration) -> Option<Ipv4Addr> {
    let clean = clean_host(host);
    if clean.is_empty() {
        return None;
    }
    if let Ok(ip) = clean.parse::<IpAddr>() {
        return match ip {
            IpAddr::V4(v4) => Some(v4),
            IpAddr::V6(_) => None,
        };
    }
    if let Ok(Ok(addrs)) = tokio::time::timeout(timeout, tokio::net::lookup_host((clean, 0))).await
    {
        for sa in addrs {
            if let IpAddr::V4(v4) = sa.ip() {
                return Some(v4);
            }
        }
    }
    None
}

#[cfg(target_os = "windows")]
pub async fn ping(host: &str, timeout: Duration) -> Result<u64, String> {
    let ip = resolve_ipv4(host, timeout)
        .await
        .ok_or_else(|| "cannot resolve IPv4".to_string())?;
    ping_ip(ip, timeout).await
}

#[cfg(target_os = "windows")]
async fn ping_ip(ip: Ipv4Addr, timeout: Duration) -> Result<u64, String> {
    let timeout_ms = timeout.as_millis().clamp(1, u32::MAX as u128) as u32;
    tokio::task::spawn_blocking(move || ping_windows(ip, timeout_ms))
        .await
        .map_err(|e| format!("join error: {}", e))?
}

pub const MAX_PING_COUNT: u32 = 10;
/// Gap between echoes of one series: spread out like `ping`, yet the whole series costs about
/// one timeout, not `count` of them, so a lossy host does not hold up the polling cycle.
const SERIES_GAP: Duration = Duration::from_millis(100);

/// Outcome of a ping series: the average round trip of the replies and how many came back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Series {
    pub avg_ms: u64,
    pub received: u32,
    pub sent: u32,
}

/// Sends `count` echoes, `SERIES_GAP` apart, and succeeds if any reply arrives.
pub async fn ping_series(host: &str, count: u32, timeout: Duration) -> Result<Series, String> {
    let count = count.clamp(1, MAX_PING_COUNT);
    let target = resolve_target(host, timeout).await?;

    let mut tasks = tokio::task::JoinSet::new();
    for i in 0..count {
        #[allow(clippy::clone_on_copy)] // `Target` is a `String` off Windows
        let target = target.clone();
        tasks.spawn(async move {
            tokio::time::sleep(SERIES_GAP * i).await;
            ping_target(target, timeout).await
        });
    }

    let mut replies = Vec::with_capacity(count as usize);
    let mut last_err = None;
    while let Some(joined) = tasks.join_next().await {
        match joined {
            Ok(Ok(ms)) => replies.push(ms),
            Ok(Err(e)) => last_err = Some(e),
            Err(e) => last_err = Some(format!("join error: {}", e)),
        }
    }
    summarize(&replies, count).ok_or_else(|| {
        format!(
            "{} (0/{})",
            last_err.unwrap_or_else(|| "no reply".to_string()),
            count
        )
    })
}

/// What one echo of a series is sent to: the address resolved once on Windows, the host
/// name for the TCP fallback elsewhere.
#[cfg(target_os = "windows")]
type Target = Ipv4Addr;
#[cfg(not(target_os = "windows"))]
type Target = String;

#[cfg(target_os = "windows")]
async fn resolve_target(host: &str, timeout: Duration) -> Result<Target, String> {
    resolve_ipv4(host, timeout)
        .await
        .ok_or_else(|| "cannot resolve IPv4".to_string())
}

#[cfg(not(target_os = "windows"))]
async fn resolve_target(host: &str, _timeout: Duration) -> Result<Target, String> {
    Ok(host.to_string())
}

#[cfg(target_os = "windows")]
async fn ping_target(target: Target, timeout: Duration) -> Result<u64, String> {
    ping_ip(target, timeout).await
}

#[cfg(not(target_os = "windows"))]
async fn ping_target(target: Target, timeout: Duration) -> Result<u64, String> {
    ping(&target, timeout).await
}

fn summarize(replies: &[u64], sent: u32) -> Option<Series> {
    if replies.is_empty() {
        return None;
    }
    let n = replies.len() as u64;
    Some(Series {
        avg_ms: (replies.iter().sum::<u64>() + n / 2) / n,
        received: n as u32,
        sent,
    })
}

#[cfg(target_os = "windows")]
fn ping_windows(ip: Ipv4Addr, timeout_ms: u32) -> Result<u64, String> {
    unsafe {
        let handle = IcmpCreateFile();
        if handle.is_null() {
            return Err("IcmpCreateFile failed".to_string());
        }

        let request_data: [u8; 32] = [0xAB; 32];
        let mut reply_buf =
            vec![0u8; std::mem::size_of::<IcmpEchoReply>() + request_data.len() + 8];

        let start = Instant::now();
        let ret = IcmpSendEcho(
            handle,
            u32::from(ip).to_be(),
            request_data.as_ptr(),
            request_data.len() as u16,
            std::ptr::null(),
            reply_buf.as_mut_ptr(),
            reply_buf.len() as u32,
            timeout_ms,
        );
        let elapsed_ms = ((start.elapsed().as_micros() + 500) / 1000) as u64;

        IcmpCloseHandle(handle);

        if ret == 0 {
            return Err("no reply / timeout".to_string());
        }

        let reply = &*(reply_buf.as_ptr() as *const IcmpEchoReply);
        // IP_SUCCESS == 0
        if reply.status != 0 {
            return Err(format!("icmp status: {}", reply.status));
        }
        Ok(elapsed_ms)
    }
}

#[cfg(not(target_os = "windows"))]
pub async fn ping(host: &str, timeout: Duration) -> Result<u64, String> {
    use tokio::net::TcpStream;
    use tokio::time::timeout as tokio_timeout;
    let clean = clean_host(host);
    let start = Instant::now();
    for port in [443u16, 80u16] {
        let addr = format!("{}:{}", clean, port);
        if let Ok(Ok(_)) = tokio_timeout(timeout, TcpStream::connect(&addr)).await {
            return Ok(((start.elapsed().as_micros() + 500) / 1000) as u64);
        }
    }
    Err("host unreachable (tcp fallback)".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summarize_averages_replies_and_counts_loss() {
        assert_eq!(summarize(&[], 4), None);
        assert_eq!(
            summarize(&[10, 11, 14], 4),
            Some(Series {
                avg_ms: 12,
                received: 3,
                sent: 4
            })
        );
    }

    #[tokio::test]
    async fn series_to_loopback_gets_every_reply() {
        let s = ping_series("127.0.0.1", 3, Duration::from_millis(1000))
            .await
            .unwrap();
        assert_eq!((s.received, s.sent), (3, 3));
    }
}
