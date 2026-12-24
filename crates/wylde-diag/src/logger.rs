//! Non-blocking rotating file logger and fixed-capacity zero-PII breadcrumb ring.

use std::collections::VecDeque;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::paths::AppPaths;
use crate::scrub::scrub_sensitive_text;

/// Severity level for structured log lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
}

impl LogLevel {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        }
    }
}

/// Configuration for [`BackgroundLogger`].
#[derive(Debug, Clone)]
pub struct LogConfig {
    pub paths: AppPaths,
    pub file_name: String,
    pub max_bytes: u64,
    pub rotate_on_start: bool,
}

impl LogConfig {
    /// Default `1 MiB` rotating log configuration that rotates on startup.
    #[must_use]
    pub fn new(paths: AppPaths, file_name: impl Into<String>) -> Self {
        Self {
            paths,
            file_name: file_name.into(),
            max_bytes: 1024 * 1024,
            rotate_on_start: true,
        }
    }
}

enum LogCommand {
    Entry {
        ts: String,
        level: LogLevel,
        subsystem: String,
        message: String,
    },
    Flush(mpsc::SyncSender<()>),
}

/// Non-blocking file logger backed by a single background writer thread.
#[derive(Clone)]
pub struct BackgroundLogger {
    tx: mpsc::Sender<LogCommand>,
    config: LogConfig,
    breadcrumbs: BreadcrumbRing,
}

impl BackgroundLogger {
    /// Spawn a background writer thread for `config`.
    ///
    /// # Errors
    /// Returns an [`io::Error`] if the logs directory cannot be created or the
    /// writer thread cannot be spawned.
    pub fn start(config: LogConfig) -> io::Result<Self> {
        fs::create_dir_all(&config.paths.logs_dir)?;
        let log_path = config.paths.log_file(&config.file_name);
        let prev_path = config.paths.previous_log_file(&config.file_name);
        if config.rotate_on_start {
            rotate_if_nonempty(&log_path, &prev_path);
        }

        let (tx, rx) = mpsc::channel::<LogCommand>();
        let max_bytes = config.max_bytes.max(16 * 1024);
        thread::Builder::new()
            .name(format!("{}-log", config.paths.slug))
            .spawn(move || {
                while let Ok(cmd) = rx.recv() {
                    match cmd {
                        LogCommand::Entry {
                            ts,
                            level,
                            subsystem,
                            message,
                        } => {
                            let scrubbed_sub = scrub_sensitive_text(&subsystem);
                            let scrubbed_msg = scrub_sensitive_text(&message);
                            let line = format!(
                                "[{ts}] [{}] [{scrubbed_sub}] {scrubbed_msg}",
                                level.as_str()
                            );
                            if let Ok(meta) = fs::metadata(&log_path)
                                && meta.len() >= max_bytes
                            {
                                rotate_if_nonempty(&log_path, &prev_path);
                            }
                            if let Ok(mut file) =
                                OpenOptions::new().create(true).append(true).open(&log_path)
                            {
                                let _ = writeln!(file, "{line}");
                            }
                        }
                        LogCommand::Flush(ack) => {
                            let _ = ack.send(());
                        }
                    }
                }
            })?;

        Ok(Self {
            tx,
            config,
            breadcrumbs: BreadcrumbRing::new(10),
        })
    }

    /// Enqueue a log entry for privacy scrubbing and writing on the background
    /// thread without performing regex work or disk I/O on the calling thread.
    pub fn log(&self, level: LogLevel, subsystem: &str, message: impl AsRef<str>) {
        let ts = utc_timestamp_now();
        let _ = self.tx.send(LogCommand::Entry {
            ts,
            level,
            subsystem: subsystem.to_owned(),
            message: message.as_ref().to_owned(),
        });
    }

    /// Block until all log entries enqueued before this call have been
    /// scrubbed and written by the background thread.
    ///
    /// Intended for clean shutdown or tests rather than UI or audio hot paths.
    pub fn flush(&self) {
        let (ack_tx, ack_rx) = mpsc::sync_channel::<()>(1);
        if self.tx.send(LogCommand::Flush(ack_tx)).is_ok() {
            let _ = ack_rx.recv();
        }
    }

    /// Convenience helper for `INFO` lifecycle events.
    pub fn info(&self, subsystem: &str, message: impl AsRef<str>) {
        self.log(LogLevel::Info, subsystem, message);
    }

    /// Convenience helper for `WARN` events.
    pub fn warn(&self, subsystem: &str, message: impl AsRef<str>) {
        self.log(LogLevel::Warn, subsystem, message);
    }

    /// Convenience helper for `ERROR` events.
    pub fn error(&self, subsystem: &str, message: impl AsRef<str>) {
        self.log(LogLevel::Error, subsystem, message);
    }

    /// Record a short non-PII user/state step into the companion breadcrumb ring.
    pub fn record_step(&self, event_tag: &str) {
        self.breadcrumbs.push(event_tag);
    }

    /// Snapshot recent non-PII steps recorded in the ring buffer.
    #[must_use]
    pub fn recent_steps(&self) -> Vec<String> {
        self.breadcrumbs.snapshot()
    }

    /// Access the underlying log configuration.
    #[must_use]
    pub fn config(&self) -> &LogConfig {
        &self.config
    }
}

/// Thread-safe fixed-capacity ring buffer of non-PII state transitions.
#[derive(Clone)]
pub struct BreadcrumbRing {
    inner: Arc<Mutex<VecDeque<String>>>,
    capacity: usize,
}

impl BreadcrumbRing {
    /// Create a ring buffer storing at most `capacity` scrubbed step tags.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self {
            inner: Arc::new(Mutex::new(VecDeque::with_capacity(capacity))),
            capacity: capacity.max(1),
        }
    }

    /// Push a short non-PII event tag (scrubbed and capped to 80 chars).
    pub fn push(&self, event_tag: &str) {
        let time = utc_time_now();
        let clean: String = scrub_sensitive_text(event_tag.trim())
            .chars()
            .take(80)
            .collect();
        if clean.is_empty() {
            return;
        }
        if let Ok(mut guard) = self.inner.lock() {
            if guard.len() == self.capacity {
                guard.pop_front();
            }
            guard.push_back(format!("{time} {clean}"));
        }
    }

    /// Return recent steps oldest-first.
    #[must_use]
    pub fn snapshot(&self) -> Vec<String> {
        self.inner
            .lock()
            .map(|g| g.iter().cloned().collect())
            .unwrap_or_default()
    }
}

/// Read the current session log strictly read-only.
#[must_use]
pub fn read_current_log(paths: &AppPaths, file_name: &str) -> String {
    fs::read_to_string(paths.log_file(file_name)).unwrap_or_default()
}

/// Read the previous session log strictly read-only.
#[must_use]
pub fn read_previous_log(paths: &AppPaths, file_name: &str) -> Option<String> {
    let text = fs::read_to_string(paths.previous_log_file(file_name)).ok()?;
    if text.trim().is_empty() {
        None
    } else {
        Some(text)
    }
}

/// Clear a log file and return its previous contents so callers can offer Undo.
///
/// # Errors
/// Returns an [`io::Error`] if clearing the file fails.
pub fn clear_log_with_backup(path: &Path) -> io::Result<Option<String>> {
    if !path.exists() {
        return Ok(None);
    }
    let backup = fs::read_to_string(path).ok();
    crate::atomic::write_atomic(path, b"")?;
    Ok(backup)
}

/// Restore a previously cleared log file from its Undo backup.
///
/// # Errors
/// Returns an [`io::Error`] if writing fails.
pub fn restore_log_backup(path: &Path, backup: &str) -> io::Result<()> {
    crate::atomic::write_atomic(path, backup.as_bytes())
}

// --- Helpers ---

fn rotate_if_nonempty(current: &Path, prev: &Path) {
    if let Ok(meta) = fs::metadata(current)
        && meta.len() > 0
    {
        let _ = fs::rename(current, prev);
    }
}

pub(crate) fn utc_timestamp_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format_utc(secs, true)
}

pub(crate) fn utc_time_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format_utc(secs, false)
}

fn format_utc(secs: u64, include_date: bool) -> String {
    let sod = secs % 86_400;
    let hour = sod / 3_600;
    let minute = (sod % 3_600) / 60;
    let second = sod % 60;
    if !include_date {
        return format!("{hour:02}:{minute:02}:{second:02}");
    }
    let days = (secs / 86_400) as i64;
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}")
}

/// Howard Hinnant's civil-from-days algorithm (UTC, zero external dependencies).
fn civil_from_days(z: i64) -> (i64, u64, u64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breadcrumb_ring_caps_capacity() {
        let ring = BreadcrumbRing::new(3);
        ring.push("step_1");
        ring.push("step_2");
        ring.push("step_3");
        ring.push("step_4");
        let snap = ring.snapshot();
        assert_eq!(snap.len(), 3);
        assert!(snap[0].ends_with("step_2"));
        assert!(snap[2].ends_with("step_4"));
    }

    #[test]
    fn clear_and_restore_log_backup_roundtrip() {
        let dir = std::env::temp_dir().join(format!("wylde-diag-log-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("gui.log");
        fs::write(&file, "line1\nline2\n").unwrap();

        let backup = clear_log_with_backup(&file).unwrap().unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "");
        restore_log_backup(&file, &backup).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "line1\nline2\n");

        let _ = fs::remove_dir_all(&dir);
    }

    fn test_paths(label: &str) -> (std::path::PathBuf, AppPaths) {
        use std::sync::atomic::{AtomicU64, Ordering};
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "wylde-diag-logger-{label}-{}-{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        let paths = AppPaths {
            slug: format!("test-{label}"),
            config_dir: dir.join("config"),
            data_dir: dir.join("data"),
            state_dir: dir.join("state"),
            cache_dir: dir.join("cache"),
            logs_dir: dir.join("logs"),
        };
        (dir, paths)
    }

    #[test]
    fn background_logger_writes_scrubbed_lines_and_flushes() {
        let (dir, paths) = test_paths("scrub");
        let logger = BackgroundLogger::start(LogConfig::new(paths.clone(), "gui.log")).unwrap();
        logger.info("auth", "connected as alice@example.com from 192.168.1.42");
        logger.warn("net", "timeout");
        logger.flush();

        let text = read_current_log(&paths, "gui.log");
        assert!(text.contains("[INFO] [auth]"));
        assert!(text.contains("[WARN] [net] timeout"));
        assert!(!text.contains("alice@example.com"));
        assert!(!text.contains("192.168.1.42"));
        assert!(text.contains("[REDACTED_EMAIL]"));
        assert!(text.contains("[REDACTED_IP]"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn background_logger_rotates_on_start() {
        let (dir, paths) = test_paths("start-rot");
        fs::create_dir_all(&paths.logs_dir).unwrap();
        fs::write(paths.log_file("gui.log"), "previous session line\n").unwrap();

        let logger = BackgroundLogger::start(LogConfig::new(paths.clone(), "gui.log")).unwrap();
        logger.info("startup", "fresh session");
        logger.flush();

        assert!(read_current_log(&paths, "gui.log").contains("fresh session"));
        let prev = read_previous_log(&paths, "gui.log").unwrap();
        assert!(prev.contains("previous session line"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn background_logger_rotates_at_max_bytes() {
        let (dir, paths) = test_paths("size-rot");
        let mut cfg = LogConfig::new(paths.clone(), "gui.log");
        cfg.max_bytes = 16 * 1024;
        cfg.rotate_on_start = false;
        let logger = BackgroundLogger::start(cfg).unwrap();

        let payload = "x".repeat(2048);
        for i in 0..10 {
            logger.info("load", format!("chunk_{i:02} {payload}"));
        }
        logger.flush();

        assert!(
            read_previous_log(&paths, "gui.log")
                .unwrap()
                .contains("chunk_00")
        );
        assert!(read_current_log(&paths, "gui.log").contains("chunk_09"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn background_logger_scrubs_subsystem_on_writer_thread() {
        let (dir, paths) = test_paths("scrub-sub");
        let logger = BackgroundLogger::start(LogConfig::new(paths.clone(), "gui.log")).unwrap();
        logger.info("auth/alice@example.com", "login ok");
        logger.flush();

        let text = read_current_log(&paths, "gui.log");
        assert!(!text.contains("alice@example.com"));
        assert!(text.contains("[auth/[REDACTED_EMAIL]]"));
        assert!(text.contains("login ok"));

        let _ = fs::remove_dir_all(&dir);
    }
}
