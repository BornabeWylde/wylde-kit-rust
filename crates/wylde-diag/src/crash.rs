//! Atomic panic capture and strictly non-erasing crash report helpers.

use std::backtrace::Backtrace;
use std::fs;
use std::io;
use std::panic;

use crate::atomic::write_atomic;
use crate::logger::utc_timestamp_now;
use crate::paths::AppPaths;
use crate::scrub::scrub_sensitive_text;

/// Install a panic hook that writes a privacy-scrubbed `last-crash.log`
/// atomically before delegating to the previous panic hook.
pub fn install_panic_hook(paths: AppPaths, app_name: &'static str, version: &'static str) {
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let ts = utc_timestamp_now();
        let thread = std::thread::current();
        let thread_name = thread.name().unwrap_or("unnamed");
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".to_owned());
        let payload = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| (*s).to_owned())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "panic".to_owned());
        let bt = Backtrace::force_capture();
        let raw = format!(
            "app: {app_name} {version}\ntimestamp: {ts} UTC\nthread: {thread_name}\nlocation: {location}\npanic: {payload}\n\nbacktrace:\n{bt}\n"
        );
        let scrubbed = scrub_sensitive_text(&raw);
        let _ = write_atomic(&paths.last_crash_path(), scrubbed.as_bytes());
        previous(info);
    }));
}

/// Strictly read-only check for an active `last-crash.log`.
#[must_use]
pub fn has_crash_report(paths: &AppPaths) -> bool {
    paths.last_crash_path().is_file()
        && fs::metadata(paths.last_crash_path())
            .map(|m| m.len() > 0)
            .unwrap_or(false)
}

/// Read `last-crash.log` strictly read-only (never clears or archives it).
#[must_use]
pub fn read_crash_report(paths: &AppPaths) -> Option<String> {
    let text = fs::read_to_string(paths.last_crash_path()).ok()?;
    if text.trim().is_empty() {
        None
    } else {
        Some(scrub_sensitive_text(&text))
    }
}

/// Move `last-crash.log` to `last-crash.prev.log`.
///
/// # Errors
/// Returns an [`io::Error`] if renaming fails.
pub fn archive_crash_report(paths: &AppPaths) -> io::Result<()> {
    let src = paths.last_crash_path();
    if !src.exists() {
        return Ok(());
    }
    fs::rename(src, paths.archived_crash_path())
}

/// Explicitly remove `last-crash.log` and return its text for Undo support.
///
/// # Errors
/// Returns an [`io::Error`] if removing the file fails.
pub fn clear_crash_report_with_backup(paths: &AppPaths) -> io::Result<Option<String>> {
    let src = paths.last_crash_path();
    if !src.exists() {
        return Ok(None);
    }
    let backup = fs::read_to_string(&src).ok();
    fs::remove_file(&src)?;
    Ok(backup)
}

/// Restore a cleared `last-crash.log` from its Undo backup.
///
/// # Errors
/// Returns an [`io::Error`] if writing fails.
pub fn restore_crash_report(paths: &AppPaths, backup: &str) -> io::Result<()> {
    write_atomic(&paths.last_crash_path(), backup.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_crash_report_never_erases_it() {
        let dir = std::env::temp_dir().join(format!("wylde-diag-crash-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let paths = AppPaths {
            slug: "demo".into(),
            config_dir: dir.clone(),
            data_dir: dir.clone(),
            state_dir: dir.clone(),
            cache_dir: dir.clone(),
            logs_dir: dir.join("logs"),
        };
        write_atomic(&paths.last_crash_path(), b"panic: boom").unwrap();

        assert!(has_crash_report(&paths));
        assert!(read_crash_report(&paths).unwrap().contains("boom"));
        assert!(has_crash_report(&paths));

        let backup = clear_crash_report_with_backup(&paths).unwrap().unwrap();
        assert!(!has_crash_report(&paths));
        restore_crash_report(&paths, &backup).unwrap();
        assert!(has_crash_report(&paths));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn archive_crash_report_moves_to_prev_and_handles_missing() {
        let dir = std::env::temp_dir().join(format!("wylde-diag-archive-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let paths = AppPaths {
            slug: "demo".into(),
            config_dir: dir.clone(),
            data_dir: dir.clone(),
            state_dir: dir.clone(),
            cache_dir: dir.clone(),
            logs_dir: dir.join("logs"),
        };

        // Missing crash file is a safe no-op.
        archive_crash_report(&paths).unwrap();
        assert!(!paths.archived_crash_path().exists());

        write_atomic(&paths.last_crash_path(), b"panic: archive me").unwrap();
        archive_crash_report(&paths).unwrap();
        assert!(!has_crash_report(&paths));
        assert!(
            fs::read_to_string(paths.archived_crash_path())
                .unwrap()
                .contains("archive me")
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
