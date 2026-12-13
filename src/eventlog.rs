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

#[cfg(test)]
mod tests {
    use super::*;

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
