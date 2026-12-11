//! Minecraft Bedrock Edition status via NetherNet LAN discovery.
//!
//! Since 1.26.70 dedicated servers use the NetherNet transport only and no longer answer RakNet
//! pings. With `enable-lan-visibility=true` they answer a discovery request on UDP 7551, which is
//! accepted unicast too, so a single request/response is enough to see players and version.
//! Wire format as implemented by df-mc/go-nethernet (`discovery` package): every datagram is
//! HMAC-SHA256(payload) followed by AES-256-ECB/PKCS7(payload), both keyed with
//! SHA-256(u64 LE 0xdeadbeef); the payload is a little-endian u16 length, u16 packet ID,
//! u64 sender ID and u64 discovery version, then the packet body.

use super::minecraft::{round_ms, strip_formatting, truncate_chars};
use super::Probe;
use aws_lc_rs::cipher::{
    DecryptionContext, PaddedBlockDecryptingKey, PaddedBlockEncryptingKey, UnboundCipherKey,
    AES_256,
};
use aws_lc_rs::{digest, hmac};
use std::time::{Duration, Instant};

pub const DEFAULT_PORT: u16 = 7551;

const APPLICATION_ID: u64 = 0xdead_beef;
const CHECKSUM_LEN: usize = 32;
const HEADER_LEN: usize = 2 + 2 + 8 + 8;
const ID_REQUEST: u16 = 0;
const ID_RESPONSE: u16 = 1;
/// Written by vanilla since 1.26.70; older peers write 0 and still answer.
const DISCOVERY_VERSION: u64 = 1;
const SERVER_DATA_VERSION: u8 = 7;
const MAX_LEVEL_CHARS: usize = 40;

fn key() -> [u8; 32] {
    let d = digest::digest(&digest::SHA256, &APPLICATION_ID.to_le_bytes());
    let mut k = [0u8; 32];
    k.copy_from_slice(d.as_ref());
    k
}

fn seal(payload: &[u8]) -> Vec<u8> {
    let key = key();
    let tag = hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, &key), payload);
    let mut body = payload.to_vec();
    PaddedBlockEncryptingKey::ecb_pkcs7(
        UnboundCipherKey::new(&AES_256, &key).expect("AES-256 key"),
    )
    .expect("AES-256-ECB")
    .encrypt(&mut body)
    .expect("ECB encryption");
    let mut out = tag.as_ref().to_vec();
    out.extend_from_slice(&body);
    out
}

/// Decrypts a datagram and checks its checksum.
fn open(datagram: &[u8]) -> Result<Vec<u8>, String> {
    const NOT_NETHERNET: &str = "not a NetherNet discovery reply";
    if datagram.len() <= CHECKSUM_LEN {
        return Err(NOT_NETHERNET.to_string());
    }
    let key = key();
    let (tag, encrypted) = datagram.split_at(CHECKSUM_LEN);
    let mut buf = encrypted.to_vec();
    let payload = PaddedBlockDecryptingKey::ecb_pkcs7(
        UnboundCipherKey::new(&AES_256, &key).map_err(|_| NOT_NETHERNET)?,
    )
    .map_err(|_| NOT_NETHERNET)?
    .decrypt(&mut buf, DecryptionContext::None)
    .map_err(|_| NOT_NETHERNET)?
    .to_vec();
    hmac::verify(&hmac::Key::new(hmac::HMAC_SHA256, &key), &payload, tag)
        .map_err(|_| "NetherNet reply checksum mismatch".to_string())?;
    Ok(payload)
}

fn request_packet(sender_id: u64) -> Vec<u8> {
    let mut p = Vec::with_capacity(HEADER_LEN);
    p.extend_from_slice(&(HEADER_LEN as u16).to_le_bytes());
    p.extend_from_slice(&ID_REQUEST.to_le_bytes());
    p.extend_from_slice(&sender_id.to_le_bytes());
    p.extend_from_slice(&DISCOVERY_VERSION.to_le_bytes());
    seal(&p)
}

#[derive(Debug, PartialEq)]
struct ServerData {
    server_name: String,
    protocol: i32,
    version: String,
    level_name: String,
    players: i32,
    max_players: i32,
}

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl Reader<'_> {
    fn byte(&mut self) -> Result<u8, String> {
        let b = *self.buf.get(self.pos).ok_or("truncated server data")?;
        self.pos += 1;
        Ok(b)
    }

    fn var_u32(&mut self) -> Result<u32, String> {
        let mut value = 0u32;
        for i in 0..5 {
            let b = self.byte()?;
            value |= u32::from(b & 0x7f) << (7 * i);
            if b & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err("varint too long".to_string())
    }

    fn var_i32(&mut self) -> Result<i32, String> {
        let u = self.var_u32()?;
        let v = (u >> 1) as i32;
        Ok(if u & 1 != 0 { !v } else { v })
    }

    fn string(&mut self) -> Result<String, String> {
        let len = self.var_u32()? as usize;
        let end = self.pos.checked_add(len).ok_or("bad string length")?;
        let s = self.buf.get(self.pos..end).ok_or("truncated server data")?;
        self.pos = end;
        Ok(String::from_utf8_lossy(s).into_owned())
    }
}

fn parse_server_data(buf: &[u8]) -> Result<ServerData, String> {
    let mut r = Reader { buf, pos: 0 };
    let format = r.byte()?;
    if format != SERVER_DATA_VERSION {
        return Err(format!("unsupported Bedrock server data format {}", format));
    }
    let server_name = r.string()?;
    let protocol = r.var_i32()?;
    let version = r.string()?;
    let level_name = r.string()?;
    let players = r.var_i32()?;
    let max_players = r.var_i32()?;
    // Game type, editor/hardcore/auth flags, nonce and connection type follow; not shown.
    Ok(ServerData {
        server_name,
        protocol,
        version,
        level_name,
        players,
        max_players,
    })
}

fn hex_decode(s: &[u8]) -> Option<Vec<u8>> {
    fn nibble(c: u8) -> Option<u8> {
        (c as char).to_digit(16).map(|d| d as u8)
    }
    if s.len() % 2 != 0 {
        return None;
    }
    s.chunks_exact(2)
        .map(|p| Some(nibble(p[0])? << 4 | nibble(p[1])?))
        .collect()
}

/// Returns `None` for other packet types (messages between peers), which are skipped.
fn parse_response(payload: &[u8]) -> Result<Option<ServerData>, String> {
    if payload.len() < HEADER_LEN {
        return Err("truncated NetherNet reply".to_string());
    }
    if u16::from_le_bytes([payload[2], payload[3]]) != ID_RESPONSE {
        return Ok(None);
    }
    // A u32 length precedes the hex text; like vanilla, read to the end instead of trusting it.
    let hex = payload
        .get(HEADER_LEN + 4..)
        .ok_or("truncated NetherNet reply")?;
    let data = hex_decode(hex).ok_or("malformed NetherNet server data")?;
    parse_server_data(&data).map(Some)
}

fn format_detail(d: &ServerData) -> String {
    let mut parts = vec![format!("{}/{}", d.players, d.max_players)];
    let version = strip_formatting(&d.version);
    if !version.is_empty() {
        parts.push(truncate_chars(&version, MAX_LEVEL_CHARS));
    }
    let level = strip_formatting(&d.level_name);
    if !level.is_empty() {
        parts.push(truncate_chars(&level, MAX_LEVEL_CHARS));
    }
    parts.join(" • ")
}

/// Minecraft Bedrock status: one NetherNet discovery request, one response.
pub async fn status(host: &str, port: u16, timeout: Duration) -> Result<Probe, String> {
    let host = host.trim().trim_start_matches('[').trim_end_matches(']');
    if host.is_empty() {
        return Err("empty host".to_string());
    }
    let deadline = tokio::time::Instant::now() + timeout;
    tokio::time::timeout_at(deadline, exchange(host, port))
        .await
        .map_err(|_| "timeout (is enable-lan-visibility on?)".to_string())?
}

async fn exchange(host: &str, port: u16) -> Result<Probe, String> {
    let addr = tokio::net::lookup_host((host, port))
        .await
        .map_err(|e| e.to_string())?
        .next()
        .ok_or("cannot resolve host")?;
    let bind = if addr.is_ipv6() {
        "[::]:0"
    } else {
        "0.0.0.0:0"
    };
    let sock = tokio::net::UdpSocket::bind(bind)
        .await
        .map_err(|e| format!("udp bind: {}", e))?;
    sock.connect(addr)
        .await
        .map_err(|e| format!("udp connect: {}", e))?;

    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let sender_id = nanos ^ (u64::from(std::process::id()) << 32);
    let started = Instant::now();
    sock.send(&request_packet(sender_id))
        .await
        .map_err(|e| format!("udp send: {}", e))?;
    let mut buf = [0u8; 2048];
    loop {
        let n = sock
            .recv(&mut buf)
            .await
            .map_err(|e| format!("udp recv: {}", e))?;
        if let Some(data) = parse_response(&open(&buf[..n])?)? {
            return Ok(Probe {
                latency_ms: Some(round_ms(started.elapsed())),
                detail: Some(format_detail(&data)),
                ..Default::default()
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A reply captured from a 1.26.70 dedicated server ("bedrock-server", world "Max Damage").
    const CAPTURED_REPLY: &str = "836c408ef2560ff75c514b2f253fc6a5a3243a9f71fc2a54bc91af2242c1fb44\
        4ba6a7f27842daa0f39fb3189ab52faae9b0827573699222a6363b5704929b028314387e3da3de8ca49773a4\
        0088700c0776cce120de085b5deb583bc3baf99743562dc00aac745baa9b6699950b9d5452c205c46560b5f3\
        13adef46bdb4587874828b1d68ca8031117b8a2a1d67a5a6aeef970202477620555a1d744f5a3983883f7bf0\
        a39d46c8072b1cfad3926a3b8ff36388d9ece1549d9f8c74ad484073";

    fn put_var_u32(out: &mut Vec<u8>, mut v: u32) {
        while v >= 0x80 {
            out.push(v as u8 | 0x80);
            v >>= 7;
        }
        out.push(v as u8);
    }

    fn put_var_i32(out: &mut Vec<u8>, v: i32) {
        put_var_u32(out, ((v << 1) ^ (v >> 31)) as u32);
    }

    fn put_string(out: &mut Vec<u8>, s: &str) {
        put_var_u32(out, s.len() as u32);
        out.extend_from_slice(s.as_bytes());
    }

    fn response(server: &str, version: &str, level: &str, players: i32, max: i32) -> Vec<u8> {
        let mut sd = vec![SERVER_DATA_VERSION];
        put_string(&mut sd, server);
        put_var_i32(&mut sd, 2259);
        put_string(&mut sd, version);
        put_string(&mut sd, level);
        put_var_i32(&mut sd, players);
        put_var_i32(&mut sd, max);
        put_var_i32(&mut sd, 0);
        sd.extend_from_slice(&[0, 0, 1, 0]);
        put_string(&mut sd, "0123456789abcdef");
        put_var_i32(&mut sd, 4);
        let hex: String = sd.iter().map(|b| format!("{:02x}", b)).collect();

        let mut p = Vec::new();
        p.extend_from_slice(&((HEADER_LEN + 4 + hex.len()) as u16).to_le_bytes());
        p.extend_from_slice(&ID_RESPONSE.to_le_bytes());
        p.extend_from_slice(&7u64.to_le_bytes());
        p.extend_from_slice(&DISCOVERY_VERSION.to_le_bytes());
        p.extend_from_slice(&(hex.len() as u32).to_le_bytes());
        p.extend_from_slice(hex.as_bytes());
        seal(&p)
    }

    #[test]
    fn captured_server_reply_decodes() {
        let raw = hex_decode(CAPTURED_REPLY.replace(char::is_whitespace, "").as_bytes()).unwrap();
        let data = parse_response(&open(&raw).unwrap()).unwrap().unwrap();
        assert_eq!(data.server_name, "bedrock-server");
        assert_eq!(data.version, "1.26.70");
        assert_eq!(data.protocol, 2259);
        assert_eq!(format_detail(&data), "0/10 • 1.26.70 • Max Damage");
    }

    #[test]
    fn request_round_trips_and_has_expected_size() {
        let pkt = request_packet(0x1122_3344_5566_7788);
        // 32-byte checksum + 20-byte header padded to two AES blocks
        assert_eq!(pkt.len(), 64);
        let payload = open(&pkt).unwrap();
        assert_eq!(payload.len(), HEADER_LEN);
        assert_eq!(&payload[..2], &(HEADER_LEN as u16).to_le_bytes());
        assert_eq!(&payload[2..4], &ID_REQUEST.to_le_bytes());
        assert_eq!(&payload[4..12], &0x1122_3344_5566_7788u64.to_le_bytes());
    }

    #[test]
    fn tampered_or_foreign_datagrams_are_rejected() {
        let mut pkt = response("s", "1.26.70", "w", 1, 10);
        pkt[0] ^= 1;
        assert!(open(&pkt).unwrap_err().contains("checksum"));
        assert!(open(b"\x1c some RakNet pong").is_err());
        assert!(open(&[0u8; 40]).is_err());
    }

    #[test]
    fn server_data_with_another_format_version_is_rejected() {
        assert!(parse_server_data(&[6, 0]).unwrap_err().contains("format 6"));
        assert!(parse_server_data(&[SERVER_DATA_VERSION, 9, b'x']).is_err());
    }

    #[test]
    fn detail_strips_formatting_codes() {
        let payload = open(&response("§bLobby", "1.26.70", "§aSky§r Block", 3, 20)).unwrap();
        let data = parse_response(&payload).unwrap().unwrap();
        assert_eq!(format_detail(&data), "3/20 • 1.26.70 • Sky Block");
    }

    #[tokio::test]
    async fn talks_to_a_fake_server() {
        let server = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let port = server.local_addr().unwrap().port();
        tokio::spawn(async move {
            let mut buf = [0u8; 256];
            let (n, from) = server.recv_from(&mut buf).await.unwrap();
            let request = open(&buf[..n]).unwrap();
            assert_eq!(&request[2..4], &ID_REQUEST.to_le_bytes());
            server
                .send_to(&response("bedrock-server", "1.26.70", "Home", 0, 10), from)
                .await
                .unwrap();
        });
        let probe = status("127.0.0.1", port, Duration::from_secs(2))
            .await
            .unwrap();
        assert_eq!(probe.detail.as_deref(), Some("0/10 • 1.26.70 • Home"));
    }
}
