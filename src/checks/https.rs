use chrono::{TimeZone, Utc};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub const MAX_DETAIL_CHARS: usize = 160;

const TAG_INTEGER: u8 = 0x02;
const TAG_SEQUENCE: u8 = 0x30;
const TAG_CTX_CONSTRUCTED_0: u8 = 0xA0;
const TAG_UTC_TIME: u8 = 0x17;
const TAG_GENERALIZED_TIME: u8 = 0x18;

fn shared_http_client() -> Result<&'static reqwest::Client, String> {
    static CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();
    let res = CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .danger_accept_invalid_certs(false)
            .pool_max_idle_per_host(0)
            .user_agent(concat!("netmon_widget/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| e.to_string())
    });
    res.as_ref().map_err(|e| e.clone())
}

/// Dedicated client with `tls_info(true)` used only for HTTPS checks that inspect
/// certificate expiry (`cert_warn_days`), avoiding per-response DER cloning on plain checks
/// while keeping `TlsInfo` populated in `Response::extensions()` across pooled/redirected hops.
fn tls_info_http_client() -> Result<&'static reqwest::Client, String> {
    static TLS_CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();
    let res = TLS_CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .danger_accept_invalid_certs(false)
            .tls_info(true)
            .pool_max_idle_per_host(0)
            .user_agent(concat!("netmon_widget/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| e.to_string())
    });
    res.as_ref().map_err(|e| e.clone())
}

pub fn build_url(host: &str, port: u16, use_https: bool) -> String {
    let trimmed = host.trim();
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        let scheme = if use_https || port == 443 || port == 8443 {
            "https"
        } else {
            "http"
        };
        let is_default_port =
            (scheme == "https" && port == 443) || (scheme == "http" && port == 80) || port == 0;
        if is_default_port {
            format!("{}://{}", scheme, trimmed)
        } else {
            format!("{}://{}:{}", scheme, trimmed, port)
        }
    }
}

fn sanitize_detail_line(line: &str) -> String {
    line.chars()
        .filter_map(|c| {
            if c == '\t' {
                Some(' ')
            } else if c.is_control() {
                None
            } else {
                Some(c)
            }
        })
        .collect::<String>()
        .trim()
        .to_string()
}

fn truncate_detail_chars(s: &str) -> String {
    let count = s.chars().count();
    if count <= MAX_DETAIL_CHARS {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(MAX_DETAIL_CHARS - 1).collect();
        out.push('…');
        out
    }
}

/// Extracts at most one sanitized, truncated (`<= 160` chars) failure line from an HTTP body.
/// If `detail_prefix` is non-empty, returns the first line starting with that prefix;
/// otherwise returns the first non-empty line.
pub fn extract_failure_detail(body: &str, detail_prefix: Option<&str>) -> Option<String> {
    let prefix = detail_prefix.filter(|p| !p.trim().is_empty());
    if let Some(pfx) = prefix {
        for raw_line in body.lines() {
            let cleaned = sanitize_detail_line(raw_line);
            if !cleaned.is_empty() && cleaned.starts_with(pfx) {
                return Some(truncate_detail_chars(&cleaned));
            }
        }
        None
    } else {
        for raw_line in body.lines() {
            let cleaned = sanitize_detail_line(raw_line);
            if !cleaned.is_empty() {
                return Some(truncate_detail_chars(&cleaned));
            }
        }
        None
    }
}

pub fn format_failure_with_detail(
    base_err: String,
    body: Option<&str>,
    detail_prefix: Option<&str>,
) -> String {
    if let Some(detail) = body.and_then(|b| extract_failure_detail(b, detail_prefix)) {
        format!("{} | {}", base_err, detail)
    } else {
        base_err
    }
}

fn read_der_tlv<'a>(
    reader: &mut untrusted::Reader<'a>,
) -> Result<(u8, untrusted::Input<'a>), &'static str> {
    let tag = reader.read_byte().map_err(|_| "truncated DER tag")?;
    let b0 = reader.read_byte().map_err(|_| "truncated DER length")?;
    let len = if (b0 & 0x80) == 0 {
        b0 as usize
    } else {
        let num_octets = (b0 & 0x7F) as usize;
        if num_octets == 0 || num_octets > 4 {
            return Err("invalid DER length encoding");
        }
        let mut acc = 0usize;
        for _ in 0..num_octets {
            let byte = reader.read_byte().map_err(|_| "truncated DER length")?;
            acc = (acc << 8) | (byte as usize);
        }
        acc
    };
    let value = reader.read_bytes(len).map_err(|_| "truncated DER value")?;
    Ok((tag, value))
}

fn expect_der_tlv<'a>(
    reader: &mut untrusted::Reader<'a>,
    expected_tag: u8,
) -> Result<untrusted::Input<'a>, &'static str> {
    let (tag, value) = read_der_tlv(reader)?;
    if tag != expected_tag {
        return Err("unexpected ASN.1 DER tag");
    }
    Ok(value)
}

fn parse_two_digits(bytes: &[u8]) -> Result<u32, &'static str> {
    if bytes.len() != 2 || !bytes[0].is_ascii_digit() || !bytes[1].is_ascii_digit() {
        return Err("invalid digits in X.509 time");
    }
    Ok(((bytes[0] - b'0') as u32) * 10 + ((bytes[1] - b'0') as u32))
}

fn parse_four_digits(bytes: &[u8]) -> Result<i32, &'static str> {
    if bytes.len() != 4 || !bytes.iter().all(u8::is_ascii_digit) {
        return Err("invalid year in X.509 GeneralizedTime");
    }
    Ok(bytes
        .iter()
        .fold(0i32, |acc, &b| acc * 10 + (b - b'0') as i32))
}

fn parse_asn1_time_utc(tag: u8, raw: &[u8]) -> Result<i64, String> {
    let core = raw
        .strip_suffix(b"Z")
        .ok_or_else(|| "X.509 validity time must end with Z".to_string())?;
    let main = match core.iter().position(|&b| b == b'.') {
        Some(dot) => &core[..dot],
        None => core,
    };

    let (year, month, day, hour, minute, second) = match tag {
        TAG_UTC_TIME => {
            if main.len() != 12 && main.len() != 10 {
                return Err("invalid X.509 UTCTime length".to_string());
            }
            let yy = parse_two_digits(&main[0..2])? as i32;
            // RFC 5280 section 4.1.2.5.1: YY >= 50 -> 19YY, YY < 50 -> 20YY.
            let year = if yy >= 50 { 1900 + yy } else { 2000 + yy };
            let month = parse_two_digits(&main[2..4])?;
            let day = parse_two_digits(&main[4..6])?;
            let hour = parse_two_digits(&main[6..8])?;
            let minute = parse_two_digits(&main[8..10])?;
            let second = if main.len() == 12 {
                parse_two_digits(&main[10..12])?
            } else {
                0
            };
            (year, month, day, hour, minute, second)
        }
        TAG_GENERALIZED_TIME => {
            if main.len() != 14 && main.len() != 12 {
                return Err("invalid X.509 GeneralizedTime length".to_string());
            }
            let year = parse_four_digits(&main[0..4])?;
            let month = parse_two_digits(&main[4..6])?;
            let day = parse_two_digits(&main[6..8])?;
            let hour = parse_two_digits(&main[8..10])?;
            let minute = parse_two_digits(&main[10..12])?;
            let second = if main.len() == 14 {
                parse_two_digits(&main[12..14])?
            } else {
                0
            };
            (year, month, day, hour, minute, second)
        }
        _ => return Err("unsupported X.509 validity time tag".to_string()),
    };

    Utc.with_ymd_and_hms(year, month, day, hour, minute, second)
        .single()
        .map(|dt| dt.timestamp())
        .ok_or_else(|| "invalid calendar date in X.509 notAfter".to_string())
}

/// Parses RFC 5280 `Certificate.tbsCertificate.validity.notAfter` from DER bytes
/// and returns its Unix timestamp (UTC seconds).
pub fn parse_cert_not_after_ts(cert_der: &[u8]) -> Result<i64, String> {
    let mut root = untrusted::Reader::new(untrusted::Input::from(cert_der));
    let cert_seq = expect_der_tlv(&mut root, TAG_SEQUENCE).map_err(str::to_string)?;
    let mut cert_reader = untrusted::Reader::new(cert_seq);
    let tbs_seq = expect_der_tlv(&mut cert_reader, TAG_SEQUENCE).map_err(str::to_string)?;
    let mut tbs = untrusted::Reader::new(tbs_seq);

    if tbs.peek(TAG_CTX_CONSTRUCTED_0) {
        let _version = expect_der_tlv(&mut tbs, TAG_CTX_CONSTRUCTED_0).map_err(str::to_string)?;
    }
    let _serial = expect_der_tlv(&mut tbs, TAG_INTEGER).map_err(str::to_string)?;
    let _sig_alg = expect_der_tlv(&mut tbs, TAG_SEQUENCE).map_err(str::to_string)?;
    let _issuer = expect_der_tlv(&mut tbs, TAG_SEQUENCE).map_err(str::to_string)?;
    let validity = expect_der_tlv(&mut tbs, TAG_SEQUENCE).map_err(str::to_string)?;

    let mut val_reader = untrusted::Reader::new(validity);
    let (nb_tag, _not_before) = read_der_tlv(&mut val_reader).map_err(str::to_string)?;
    if nb_tag != TAG_UTC_TIME && nb_tag != TAG_GENERALIZED_TIME {
        return Err("invalid X.509 notBefore tag".to_string());
    }
    let (na_tag, not_after) = read_der_tlv(&mut val_reader).map_err(str::to_string)?;
    parse_asn1_time_utc(na_tag, not_after.as_slice_less_safe())
}

/// Computes remaining whole days before `not_after_ts`, failing when already expired.
pub fn compute_cert_days_left(not_after_ts: i64, now_ts: i64) -> Result<u32, String> {
    let remaining = not_after_ts - now_ts;
    if remaining <= 0 {
        return Err("certificate expired".to_string());
    }
    Ok((remaining / 86_400).min(u32::MAX as i64) as u32)
}

#[allow(clippy::too_many_arguments)]
pub async fn check(
    host: &str,
    port: u16,
    use_https: bool,
    timeout: Duration,
    expect_status: Option<u16>,
    expect_text: Option<&str>,
    detail_prefix: Option<&str>,
    cert_warn_days: Option<u32>,
) -> Result<Option<u32>, String> {
    let started = Instant::now();
    let url = build_url(host, port, use_https);
    let inspect_cert = cert_warn_days.filter(|&d| d > 0).is_some() && url.starts_with("https://");

    let client = if inspect_cert {
        tls_info_http_client()?
    } else {
        shared_http_client()?
    };

    let resp = client
        .get(&url)
        .timeout(timeout)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    let peer_cert_der = if inspect_cert {
        resp.extensions()
            .get::<reqwest::tls::TlsInfo>()
            .and_then(|ti| ti.peer_certificate().map(|b| b.to_vec()))
    } else {
        None
    };

    let status = resp.status();
    let status_ok = match expect_status {
        Some(code) => status.as_u16() == code,
        None => status.is_success() || status.is_redirection(),
    };
    if !status_ok {
        let rem = timeout
            .saturating_sub(started.elapsed())
            .max(Duration::from_millis(50));
        let body_opt = tokio::time::timeout(rem, resp.bytes())
            .await
            .ok()
            .and_then(|r| r.ok())
            .map(|bytes| {
                let slice = &bytes[..bytes.len().min(64 * 1024)];
                String::from_utf8_lossy(slice).into_owned()
            });
        return Err(format_failure_with_detail(
            format!("HTTP {}", status),
            body_opt.as_deref(),
            detail_prefix,
        ));
    }

    if let Some(needle) = expect_text.filter(|s| !s.is_empty()) {
        let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
        let slice = &bytes[..bytes.len().min(512 * 1024)];
        let body = String::from_utf8_lossy(slice);
        if !body.contains(needle) {
            return Err(format_failure_with_detail(
                format!("Missing text: {}", needle),
                Some(&body),
                detail_prefix,
            ));
        }
    }

    if inspect_cert {
        let der = peer_cert_der.ok_or_else(|| "missing peer TLS certificate".to_string())?;
        let not_after_ts = parse_cert_not_after_ts(&der)?;
        let days_left = compute_cert_days_left(not_after_ts, Utc::now().timestamp())?;
        return Ok(Some(days_left));
    }

    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn der_tlv(tag: u8, payload: &[u8]) -> Vec<u8> {
        let mut out = vec![tag];
        let len = payload.len();
        if len < 128 {
            out.push(len as u8);
        } else if len <= 0xFF {
            out.push(0x81);
            out.push(len as u8);
        } else {
            out.push(0x82);
            out.push((len >> 8) as u8);
            out.push((len & 0xFF) as u8);
        }
        out.extend_from_slice(payload);
        out
    }

    fn build_synthetic_cert_der(
        include_v3: bool,
        not_after_tag: u8,
        not_after_ascii: &[u8],
    ) -> Vec<u8> {
        let mut tbs = Vec::new();
        if include_v3 {
            let v3_int = der_tlv(TAG_INTEGER, &[0x02]);
            tbs.extend(der_tlv(TAG_CTX_CONSTRUCTED_0, &v3_int));
        }
        tbs.extend(der_tlv(TAG_INTEGER, &[0x01, 0x23, 0x45])); // serialNumber
        tbs.extend(der_tlv(TAG_SEQUENCE, &[0x06, 0x03, 0x2A, 0x03, 0x04])); // signature alg
        tbs.extend(der_tlv(TAG_SEQUENCE, &[0x31, 0x00])); // issuer

        let mut validity = Vec::new();
        validity.extend(der_tlv(TAG_UTC_TIME, b"240101000000Z"));
        validity.extend(der_tlv(not_after_tag, not_after_ascii));
        tbs.extend(der_tlv(TAG_SEQUENCE, &validity));

        // Pad subject so outer DER exercises multi-byte (>128) length decoding as well
        let large_subject = vec![0x41u8; 180];
        tbs.extend(der_tlv(TAG_SEQUENCE, &large_subject));

        let mut cert = Vec::new();
        cert.extend(der_tlv(TAG_SEQUENCE, &tbs));
        cert.extend(der_tlv(TAG_SEQUENCE, &[0x05, 0x00]));
        cert.extend(der_tlv(0x03, &[0x00, 0xAA, 0xBB]));
        der_tlv(TAG_SEQUENCE, &cert)
    }

    #[test]
    fn detail_prefix_extracts_matching_line_or_first_non_empty_and_truncates() {
        let body = "\n  \nstatus=FAIL\nfail=e2e:xhttp/reality@host:2083\nextra=ignored\n";
        let formatted = format_failure_with_detail(
            "Missing text: status=OK".to_string(),
            Some(body),
            Some("fail="),
        );
        assert_eq!(
            formatted,
            "Missing text: status=OK | fail=e2e:xhttp/reality@host:2083"
        );

        // Without detail_prefix, falls back to first non-empty line
        let fallback =
            format_failure_with_detail("Missing text: status=OK".to_string(), Some(body), None);
        assert_eq!(fallback, "Missing text: status=OK | status=FAIL");

        // Non-matching detail_prefix does not leak unrelated lines
        assert_eq!(extract_failure_detail(body, Some("err=")), None);

        // Truncates long Unicode line to exactly 160 chars without UTF-8 boundary panic
        let long_line = format!("fail={}", "я".repeat(200));
        let extracted = extract_failure_detail(&long_line, Some("fail=")).unwrap();
        assert_eq!(extracted.chars().count(), MAX_DETAIL_CHARS);
        assert!(extracted.starts_with("fail=яя"));
        assert!(extracted.ends_with('…'));
    }

    #[test]
    fn cert_days_computation_handles_expired_boundary_and_future() {
        let now = 1_800_000_000i64;
        assert_eq!(
            compute_cert_days_left(now, now).unwrap_err(),
            "certificate expired"
        );
        assert_eq!(
            compute_cert_days_left(now - 3600, now).unwrap_err(),
            "certificate expired"
        );

        // Fewer than 24h left -> 0 whole days (< warn_days)
        assert_eq!(compute_cert_days_left(now + 3600, now).unwrap(), 0);
        // 13d 23h 59m 59s -> 13 days (< 14 warn_days)
        assert_eq!(
            compute_cert_days_left(now + 14 * 86_400 - 1, now).unwrap(),
            13
        );
        // Exactly 14d -> 14 days (not < 14)
        assert_eq!(compute_cert_days_left(now + 14 * 86_400, now).unwrap(), 14);
    }

    #[test]
    fn parses_x509_not_after_utctime_generalized_time_and_v1() {
        let v3_utc = build_synthetic_cert_der(true, TAG_UTC_TIME, b"270615123045Z");
        let expected_utc = Utc
            .with_ymd_and_hms(2027, 6, 15, 12, 30, 45)
            .unwrap()
            .timestamp();
        assert_eq!(parse_cert_not_after_ts(&v3_utc).unwrap(), expected_utc);

        let v3_gen = build_synthetic_cert_der(true, TAG_GENERALIZED_TIME, b"20551231235959Z");
        let expected_gen = Utc
            .with_ymd_and_hms(2055, 12, 31, 23, 59, 59)
            .unwrap()
            .timestamp();
        assert_eq!(parse_cert_not_after_ts(&v3_gen).unwrap(), expected_gen);

        let v1_utc = build_synthetic_cert_der(false, TAG_UTC_TIME, b"991231235959Z");
        let expected_1999 = Utc
            .with_ymd_and_hms(1999, 12, 31, 23, 59, 59)
            .unwrap()
            .timestamp();
        assert_eq!(parse_cert_not_after_ts(&v1_utc).unwrap(), expected_1999);

        assert!(parse_cert_not_after_ts(&[0x30, 0x03, 0x01]).is_err());
    }
}
