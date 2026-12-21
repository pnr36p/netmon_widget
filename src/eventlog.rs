//! Status transitions as plain text lines in `netmon_events.log`, next to the config.

use std::io::Write;
use std::path::{Path, PathBuf};

/// Past this size the log is moved to `netmon_events.log.1` and a new one is started.
const MAX_BYTES: u64 = 1024 * 1024;

pub fn log_path() -> PathBuf {
    let mut p = crate::config::config_path();
    p.set_file_name("netmon_events.log");
    p
}

/// Appends `2026-12-13 03:12:05  <line>`. Errors are ignored: the log must never
/// get in the way of monitoring.
pub fn append(path: &Path, line: &str) {
    if std::fs::metadata(path).is_ok_and(|m| m.len() >= MAX_BYTES) {
        let mut old = path.as_os_str().to_owned();
        old.push(".1");
        let _ = std::fs::rename(path, old);
    }
    let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    else {
        return;
    };
    let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    let _ = write!(file, "{}  {}\r\n", stamp, line);
}

pub fn crash_path() -> PathBuf {
    let mut p = log_path();
    p.set_file_name("netmon_crash.log");
    p
}

/// Release builds use `panic = "abort"` and have no console, so a panic would otherwise
/// end the process without a trace. The hook runs before the abort.
pub fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        let text = describe_panic(
            thread.name().unwrap_or("<unnamed>"),
            info.location().map(|l| (l.file(), l.line(), l.column())),
            payload_str(info.payload()),
        );
        append(&crash_path(), &text);
        append(&log_path(), "PANIC  see netmon_crash.log");
        previous(info);
    }));
}

fn payload_str(payload: &(dyn std::any::Any + Send)) -> &str {
    if let Some(s) = payload.downcast_ref::<&str>() {
        s
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s
    } else {
        "<non-string panic payload>"
    }
}

fn describe_panic(thread: &str, location: Option<(&str, u32, u32)>, message: &str) -> String {
    let at = match location {
        Some((file, line, col)) => format!("{file}:{line}:{col}"),
        None => "<unknown location>".to_string(),
    };
    format!(
        "v{} panic in thread '{}' at {}: {}",
        env!("CARGO_PKG_VERSION"),
        thread,
        at,
        message
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panic_description_carries_thread_location_and_message() {
        let s = describe_panic("main", Some(("src/x.rs", 7, 3)), "boom");
        assert!(s.contains("thread 'main' at src/x.rs:7:3: boom"), "{s}");
        let s = describe_panic("t", None, "boom");
        assert!(s.contains("<unknown location>: boom"), "{s}");
    }

    #[test]
    fn installed_hook_writes_crash_and_event_lines() {
        // In tests both paths resolve into the temp dir, never next to a real config.
        let _ = std::fs::remove_file(crash_path());
        install_panic_hook();
        let _ = std::panic::catch_unwind(|| panic!("hook-probe"));
        let crash = std::fs::read_to_string(crash_path()).unwrap();
        assert!(crash.contains("hook-probe"), "{crash}");
        let events = std::fs::read_to_string(log_path()).unwrap();
        assert!(events.contains("PANIC  see netmon_crash.log"), "{events}");
        let _ = std::fs::remove_file(crash_path());
        let _ = std::fs::remove_file(log_path());
    }

    #[test]
    fn payload_text_is_extracted_from_str_and_string() {
        assert_eq!(payload_str(&"lit"), "lit");
        assert_eq!(payload_str(&String::from("owned")), "owned");
        assert_eq!(payload_str(&42u8), "<non-string panic payload>");
    }

    #[test]
    fn a_full_log_is_moved_aside() {
        let dir = std::env::temp_dir().join(format!("netmon_evlog_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("netmon_events.log");
        std::fs::write(&path, vec![b'x'; MAX_BYTES as usize]).unwrap();
        append(&path, "UP     NAS");
        let fresh = std::fs::read_to_string(&path).unwrap();
        assert!(fresh.ends_with("  UP     NAS\r\n"), "{fresh}");
        assert_eq!(
            std::fs::metadata(dir.join("netmon_events.log.1"))
                .unwrap()
                .len(),
            MAX_BYTES
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
