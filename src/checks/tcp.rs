use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::net::TcpStream;

/// Enough for SSH, SMTP, FTP, POP3 and IMAP greetings.
const MAX_BANNER_BYTES: usize = 512;
const MAX_BANNER_CHARS: usize = 80;

/// Connects to `host:port`. With `expect_banner` it also waits for the greeting the service
/// sends first (SSH, SMTP, FTP, ...) and requires it to contain that text; the greeting's first
/// line is returned for the tooltip.
pub async fn connect(
    host: &str,
    port: u16,
    timeout: Duration,
    expect_banner: Option<&str>,
) -> Result<Option<String>, String> {
    let trimmed = host.trim();
    let addr = if trimmed.contains(':') && !trimmed.starts_with('[') {
        format!("[{}]:{}", trimmed, port)
    } else {
        format!("{}:{}", trimmed, port)
    };
    let deadline = tokio::time::Instant::now() + timeout;
    let mut stream = match tokio::time::timeout_at(deadline, TcpStream::connect(&addr)).await {
        Ok(Ok(s)) => s,
        Ok(Err(e)) => return Err(e.to_string()),
        Err(_) => return Err("timeout".to_string()),
    };

    let Some(expect) = expect_banner.filter(|e| !e.is_empty()) else {
        return Ok(None);
    };
    let banner = tokio::time::timeout_at(deadline, read_banner(&mut stream))
        .await
        .map_err(|_| "no greeting from the service (timeout)".to_string())??;
    let line = first_line(&banner);
    if banner.contains(expect) {
        Ok(Some(line))
    } else if line.is_empty() {
        Err(format!("greeting does not contain \"{}\"", expect))
    } else {
        Err(format!(
            "greeting does not contain \"{}\": {}",
            expect, line
        ))
    }
}

/// Reads until the first line ends, the peer closes or `MAX_BANNER_BYTES` arrive.
async fn read_banner(stream: &mut TcpStream) -> Result<String, String> {
    let mut buf = Vec::with_capacity(MAX_BANNER_BYTES);
    let mut chunk = [0u8; MAX_BANNER_BYTES];
    while buf.len() < MAX_BANNER_BYTES && !buf.contains(&b'\n') {
        let n = stream
            .read(&mut chunk[..MAX_BANNER_BYTES - buf.len()])
            .await
            .map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

/// First line of the greeting, printable and shortened for display.
fn first_line(banner: &str) -> String {
    let line: String = banner
        .lines()
        .next()
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    let line = line.trim();
    if line.chars().count() <= MAX_BANNER_CHARS {
        line.to_string()
    } else {
        let mut t: String = line.chars().take(MAX_BANNER_CHARS - 1).collect();
        t.push('…');
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncWriteExt;

    async fn greeter(greeting: &'static [u8]) -> u16 {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let _ = sock.write_all(greeting).await;
            tokio::time::sleep(Duration::from_millis(300)).await;
        });
        port
    }

    #[tokio::test]
    async fn banner_is_matched_and_returned() {
        let port = greeter(b"SSH-2.0-OpenSSH_9.6p1 Ubuntu-3ubuntu13\r\n").await;
        let line = connect("127.0.0.1", port, Duration::from_secs(2), Some("SSH-2.0"))
            .await
            .unwrap();
        assert_eq!(
            line.as_deref(),
            Some("SSH-2.0-OpenSSH_9.6p1 Ubuntu-3ubuntu13")
        );
    }

    #[tokio::test]
    async fn wrong_banner_fails_with_what_was_seen() {
        let port = greeter(b"220 mail.lan ESMTP Postfix\r\n").await;
        let err = connect("127.0.0.1", port, Duration::from_secs(2), Some("SSH-2.0"))
            .await
            .unwrap_err();
        assert!(err.contains("220 mail.lan ESMTP Postfix"), "{err}");
    }

    #[tokio::test]
    async fn silent_service_times_out_only_when_a_banner_is_expected() {
        let port = greeter(b"").await;
        assert_eq!(
            connect("127.0.0.1", port, Duration::from_millis(500), None).await,
            Ok(None)
        );
        let port = greeter(b"").await;
        assert!(
            connect("127.0.0.1", port, Duration::from_millis(150), Some("SSH"))
                .await
                .is_err()
        );
    }

    #[test]
    fn first_line_strips_control_chars_and_shortens() {
        assert_eq!(first_line("220 ftp\r\nmore"), "220 ftp");
        assert_eq!(
            first_line(&"x".repeat(200)).chars().count(),
            MAX_BANNER_CHARS
        );
    }
}
