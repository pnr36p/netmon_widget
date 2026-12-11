//! Minecraft Java Edition status check (`minecraft` / `minecraft_optional`).
//!
//! Speaks the Server List Ping protocol of 1.7+ servers: handshake with next state "status",
//! status request, then ping/pong for the round trip. Without an explicit port the
//! `_minecraft._tcp.<host>` SRV record is honoured as the game client does, else port 25565.
//! Bedrock Edition is probed by `bedrock.rs` (NetherNet LAN discovery).

use super::Probe;
use serde_json::Value;
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

pub const DEFAULT_PORT: u16 = 25565;
/// The status JSON carries a base64 favicon; anything far above that is not a status reply.
const MAX_PACKET_BYTES: usize = 512 * 1024;
const MAX_VERSION_CHARS: usize = 40;
const MAX_SAMPLE_NAMES: usize = 5;
/// Servers fill `players.sample` with fake entries (MOTD lines) under the nil UUID.
const NIL_UUID: &str = "00000000-0000-0000-0000-000000000000";

fn write_varint(buf: &mut Vec<u8>, value: i32) {
    let mut v = value as u32;
    loop {
        if v & !0x7F == 0 {
            buf.push(v as u8);
            return;
        }
        buf.push((v & 0x7F) as u8 | 0x80);
        v >>= 7;
    }
}

fn write_string(buf: &mut Vec<u8>, s: &str) {
    write_varint(buf, s.len() as i32);
    buf.extend_from_slice(s.as_bytes());
}

/// Prefixes a packet (id + fields) with its VarInt length.
fn frame(packet: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(packet.len() + 5);
    write_varint(&mut out, packet.len() as i32);
    out.extend_from_slice(packet);
    out
}

/// Handshake (next state 1 = status) followed by the empty status request.
fn status_request(host: &str, port: u16) -> Vec<u8> {
    let mut hs = Vec::new();
    write_varint(&mut hs, 0x00); // packet id: handshake
    write_varint(&mut hs, -1); // protocol version: -1 by convention when only pinging
    write_string(&mut hs, host);
    hs.extend_from_slice(&port.to_be_bytes());
    write_varint(&mut hs, 1); // next state: status
    let mut out = frame(&hs);
    out.extend_from_slice(&frame(&[0x00])); // status request
    out
}

fn take_varint(buf: &[u8], pos: &mut usize) -> Result<i32, String> {
    let mut result: u32 = 0;
    for i in 0..5 {
        let b = *buf.get(*pos).ok_or("truncated packet")?;
        *pos += 1;
        result |= ((b & 0x7F) as u32) << (7 * i);
        if b & 0x80 == 0 {
            return Ok(result as i32);
        }
    }
    Err("malformed VarInt".to_string())
}

async fn read_varint<R: AsyncRead + Unpin>(r: &mut R) -> Result<i32, String> {
    let mut result: u32 = 0;
    for i in 0..5 {
        let b = r.read_u8().await.map_err(|e| e.to_string())?;
        result |= ((b & 0x7F) as u32) << (7 * i);
        if b & 0x80 == 0 {
            return Ok(result as i32);
        }
    }
    Err("malformed VarInt".to_string())
}

/// Reads one packet: `(packet id, fields)`.
async fn read_packet<R: AsyncRead + Unpin>(r: &mut R) -> Result<(i32, Vec<u8>), String> {
    let len = read_varint(r).await?;
    if len <= 0 || len as usize > MAX_PACKET_BYTES {
        return Err(format!(
            "not a Minecraft status reply (packet length {})",
            len
        ));
    }
    let mut buf = vec![0u8; len as usize];
    r.read_exact(&mut buf).await.map_err(|e| e.to_string())?;
    let mut pos = 0;
    let id = take_varint(&buf, &mut pos)?;
    Ok((id, buf.split_off(pos)))
}

/// Drops `§x` formatting codes that servers put into version names and player lists.
pub(super) fn strip_formatting(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '§' {
            chars.next();
        } else {
            out.push(c);
        }
    }
    out.trim().to_string()
}

pub(super) fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(max.saturating_sub(1)).collect();
        t.push('…');
        t
    }
}

/// `3/20 (Steve, Alex) • Paper 1.21.4` from the status JSON; parts the server hides are left out.
fn format_detail(v: &Value) -> String {
    let mut parts = Vec::new();

    if let Some(players) = v.get("players") {
        let online = players.get("online").and_then(Value::as_u64);
        let max = players.get("max").and_then(Value::as_u64);
        if let (Some(online), Some(max)) = (online, max) {
            let names: Vec<String> = players
                .get("sample")
                .and_then(Value::as_array)
                .map(|list| {
                    list.iter()
                        .filter(|p| p.get("id").and_then(Value::as_str) != Some(NIL_UUID))
                        .filter_map(|p| p.get("name").and_then(Value::as_str))
                        .map(strip_formatting)
                        .filter(|n| !n.is_empty())
                        .take(MAX_SAMPLE_NAMES)
                        .collect()
                })
                .unwrap_or_default();
            let mut p = format!("{}/{}", online, max);
            if !names.is_empty() {
                p.push_str(&format!(" ({})", names.join(", ")));
            }
            parts.push(p);
        }
    }

    if let Some(name) = v
        .get("version")
        .and_then(|ver| ver.get("name"))
        .and_then(Value::as_str)
    {
        let name = strip_formatting(name);
        if !name.is_empty() {
            parts.push(truncate_chars(&name, MAX_VERSION_CHARS));
        }
    }

    parts.join(" • ")
}

/// Parses the status response fields: one length-prefixed JSON string.
fn parse_status(fields: &[u8]) -> Result<String, String> {
    let mut pos = 0;
    let len = take_varint(fields, &mut pos)?;
    let end = usize::try_from(len)
        .ok()
        .and_then(|l| pos.checked_add(l))
        .filter(|&end| end <= fields.len())
        .ok_or("truncated status JSON")?;
    let json = std::str::from_utf8(&fields[pos..end]).map_err(|_| "status JSON is not UTF-8")?;
    let v: Value = serde_json::from_str(json).map_err(|e| format!("invalid status JSON: {}", e))?;
    if !v.is_object() {
        return Err("invalid status JSON: not an object".to_string());
    }
    Ok(format_detail(&v))
}

fn socket_addr(host: &str, port: u16) -> String {
    if host.contains(':') {
        format!("[{}]:{}", host, port)
    } else {
        format!("{}:{}", host, port)
    }
}

pub(super) fn round_ms(d: Duration) -> u64 {
    ((d.as_micros() + 500) / 1000) as u64
}

/// Connects and reads the status. Returns the open stream for the ping, the detail line and the
/// status round trip.
async fn fetch_status(
    host: &str,
    port: Option<u16>,
) -> Result<(TcpStream, String, Duration), String> {
    let (connect_host, connect_port) = match port {
        Some(p) => (host.to_string(), p),
        None if host.parse::<std::net::IpAddr>().is_ok() => (host.to_string(), DEFAULT_PORT),
        // The SRV lookup gets its own short budget so a slow DNS server cannot eat the whole check.
        None => {
            super::dns::lookup_srv(&format!("_minecraft._tcp.{}", host), Duration::from_secs(1))
                .await
                .unwrap_or_else(|| (host.to_string(), DEFAULT_PORT))
        }
    };

    let mut stream = TcpStream::connect(socket_addr(&connect_host, connect_port))
        .await
        .map_err(|e| e.to_string())?;
    let _ = stream.set_nodelay(true);

    // The handshake names the host the player typed, as the game client does: proxies route by it.
    let request = status_request(host, connect_port);
    let started = Instant::now();
    stream
        .write_all(&request)
        .await
        .map_err(|e| e.to_string())?;
    let (id, fields) = read_packet(&mut stream).await?;
    if id != 0x00 {
        return Err(format!(
            "not a Minecraft status reply (packet 0x{:02x})",
            id
        ));
    }
    let rtt = started.elapsed();
    let detail = parse_status(&fields)?;
    Ok((stream, detail, rtt))
}

async fn ping_pong(stream: &mut TcpStream) -> Result<Duration, String> {
    let token = chrono::Local::now().timestamp_millis();
    let mut ping = vec![0x01]; // packet id: ping
    ping.extend_from_slice(&token.to_be_bytes());
    let started = Instant::now();
    stream
        .write_all(&frame(&ping))
        .await
        .map_err(|e| e.to_string())?;
    let (id, fields) = read_packet(stream).await?;
    if id != 0x01 || fields.as_slice() != token.to_be_bytes() {
        return Err("unexpected pong".to_string());
    }
    Ok(started.elapsed())
}

pub async fn status(host: &str, port: Option<u16>, timeout: Duration) -> Result<Probe, String> {
    let host = host.trim().trim_start_matches('[').trim_end_matches(']');
    if host.is_empty() {
        return Err("empty host".to_string());
    }
    let deadline = tokio::time::Instant::now() + timeout;
    let (mut stream, detail, status_rtt) =
        tokio::time::timeout_at(deadline, fetch_status(host, port))
            .await
            .map_err(|_| "timeout".to_string())??;

    // Some proxies close the connection right after the status reply: then the status round
    // trip stands in for the ping.
    let rtt = match tokio::time::timeout_at(deadline, ping_pong(&mut stream)).await {
        Ok(Ok(rtt)) => rtt,
        _ => status_rtt,
    };

    Ok(Probe {
        latency_ms: Some(round_ms(rtt)),
        detail: Some(detail).filter(|d| !d.is_empty()),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varint_encoding_matches_protocol_examples() {
        let enc = |v: i32| {
            let mut b = Vec::new();
            write_varint(&mut b, v);
            b
        };
        assert_eq!(enc(0), [0x00]);
        assert_eq!(enc(127), [0x7f]);
        assert_eq!(enc(128), [0x80, 0x01]);
        assert_eq!(enc(25565), [0xdd, 0xc7, 0x01]);
        assert_eq!(enc(-1), [0xff, 0xff, 0xff, 0xff, 0x0f]);

        for v in [
            0,
            1,
            127,
            128,
            255,
            25565,
            2_097_151,
            i32::MAX,
            -1,
            i32::MIN,
        ] {
            let b = enc(v);
            let mut pos = 0;
            assert_eq!(take_varint(&b, &mut pos).unwrap(), v);
            assert_eq!(pos, b.len());
        }
    }

    #[test]
    fn status_request_is_framed_handshake_then_request() {
        let req = status_request("mc.lan", 25565);
        // len, id 0x00, protocol -1 (5 bytes), "mc.lan", port, next state 1
        let mut expected = vec![16, 0x00, 0xff, 0xff, 0xff, 0xff, 0x0f, 6];
        expected.extend_from_slice(b"mc.lan");
        expected.extend_from_slice(&[0x63, 0xdd, 0x01]);
        expected.extend_from_slice(&[1, 0x00]);
        assert_eq!(req, expected);
    }

    #[test]
    fn detail_lists_players_and_version_without_formatting_or_fakes() {
        let v: Value = serde_json::from_str(
            r#"{
                "version": {"name": "§aPaper 1.21.4", "protocol": 769},
                "players": {"online": 3, "max": 20, "sample": [
                    {"name": "Steve", "id": "069a79f4-44e9-4726-a5be-fca90e38aaf5"},
                    {"name": "§6Welcome!", "id": "00000000-0000-0000-0000-000000000000"},
                    {"name": "Alex", "id": "853c80ef-3c37-49fd-aa49-938b674adae6"}
                ]},
                "description": {"text": "A Minecraft Server"}
            }"#,
        )
        .unwrap();
        assert_eq!(format_detail(&v), "3/20 (Steve, Alex) • Paper 1.21.4");

        let hidden: Value =
            serde_json::from_str(r#"{"version": {"name": "1.20.1"}, "description": ""}"#).unwrap();
        assert_eq!(format_detail(&hidden), "1.20.1");
    }

    #[test]
    fn parse_status_rejects_garbage() {
        let mut fields = Vec::new();
        write_string(
            &mut fields,
            r#"{"version":{"name":"1.21"},"players":{"online":0,"max":10}}"#,
        );
        assert_eq!(parse_status(&fields).unwrap(), "0/10 • 1.21");

        let mut not_json = Vec::new();
        write_string(&mut not_json, "HTTP/1.1 400 Bad Request");
        assert!(parse_status(&not_json).is_err());

        let mut truncated = Vec::new();
        write_varint(&mut truncated, 50);
        truncated.extend_from_slice(b"{}");
        assert!(parse_status(&truncated).is_err());
    }

    #[tokio::test]
    async fn talks_to_a_fake_server() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let (id, _) = read_packet(&mut sock).await.unwrap();
            assert_eq!(id, 0x00); // handshake
            let (id, _) = read_packet(&mut sock).await.unwrap();
            assert_eq!(id, 0x00); // status request
            let mut resp = vec![0x00];
            write_string(
                &mut resp,
                r#"{"version":{"name":"1.21.4"},"players":{"online":1,"max":8}}"#,
            );
            sock.write_all(&frame(&resp)).await.unwrap();
            let (id, payload) = read_packet(&mut sock).await.unwrap();
            assert_eq!(id, 0x01);
            let mut pong = vec![0x01];
            pong.extend_from_slice(&payload);
            sock.write_all(&frame(&pong)).await.unwrap();
        });

        let probe = status("127.0.0.1", Some(port), Duration::from_secs(2))
            .await
            .unwrap();
        assert_eq!(probe.detail.as_deref(), Some("1/8 • 1.21.4"));
        assert!(probe.latency_ms.is_some());
    }

    #[tokio::test]
    async fn non_minecraft_service_fails() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let _ = sock.write_all(b"SSH-2.0-OpenSSH_9.6\r\n").await;
        });
        assert!(status("127.0.0.1", Some(port), Duration::from_secs(2))
            .await
            .is_err());
    }
}
