//! Atomic file writes (temp file in parent directory + flush + rename) and
//! format-agnostic corrupt-file recovery for XDG config and state files.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Result of attempting to atomically preserve a corrupt file's raw bytes.
#[derive(Debug)]
pub enum CorruptBackup {
    /// Raw corrupt bytes were atomically written to `<file>.corrupt`.
    Saved(PathBuf),
    /// Writing the backup file failed; carries the attempted path and
    /// underlying I/O error so callers never lose failure visibility.
    Failed {
        /// Target backup path (`<file>.corrupt`) that could not be written.
        path: PathBuf,
        /// Underlying I/O error returned while creating or renaming the backup.
        error: io::Error,
    },
}

impl CorruptBackup {
    /// Target backup path (`<file>.corrupt`), regardless of whether the backup succeeded.
    #[must_use]
    pub fn path(&self) -> &Path {
        match self {
            Self::Saved(path) | Self::Failed { path, .. } => path,
        }
    }

    /// Underlying I/O error if the backup write failed.
    #[must_use]
    pub fn error(&self) -> Option<&io::Error> {
        match self {
            Self::Saved(_) => None,
            Self::Failed { error, .. } => Some(error),
        }
    }

    /// Returns `true` if the corrupt payload was atomically preserved on disk.
    #[must_use]
    pub fn is_saved(&self) -> bool {
        matches!(self, Self::Saved(_))
    }
}

/// Outcome of loading and parsing an XDG config or state file with
/// [`load_or_recover`].
#[derive(Debug)]
pub enum LoadOutcome<T, E> {
    /// The file existed and parsed cleanly.
    Loaded(T),
    /// The file did not exist ([`io::ErrorKind::NotFound`]); returned the
    /// default value without writing anything to disk.
    Missing(T),
    /// The file existed but failed to parse; returned the default value
    /// alongside the parse error and the atomic backup result.
    Recovered {
        /// Fallback default value supplied by the caller.
        value: T,
        /// Parse error returned by the caller's parser closure.
        parse_error: E,
        /// Result of atomically backing up the raw corrupt bytes to `<file>.corrupt`.
        backup: CorruptBackup,
    },
}

impl<T, E> LoadOutcome<T, E> {
    /// Borrow the loaded, missing-default, or recovered value.
    #[must_use]
    pub fn value(&self) -> &T {
        match self {
            Self::Loaded(value) | Self::Missing(value) | Self::Recovered { value, .. } => value,
        }
    }

    /// Consume the outcome and return the underlying value.
    #[must_use]
    pub fn into_value(self) -> T {
        match self {
            Self::Loaded(value) | Self::Missing(value) | Self::Recovered { value, .. } => value,
        }
    }

    /// Returns `true` when the file existed but required corrupt-file recovery.
    #[must_use]
    pub fn is_recovered(&self) -> bool {
        matches!(self, Self::Recovered { .. })
    }
}

/// Write `bytes` to `path` atomically by creating a unique temporary file in
/// the same directory, flushing it to disk, and renaming it into place.
///
/// # Errors
/// Returns an [`io::Error`] if creating the parent directory, writing/syncing
/// the temporary file, or renaming into `path` fails.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;

    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let tmp_path: PathBuf = parent.join(format!(".{file_name}.{pid}.{seq}.tmp"));

    let write_res = (|| -> io::Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    #[cfg(unix)]
    if let Ok(dir) = fs::File::open(parent) {
        let _ = dir.sync_all();
    }

    Ok(())
}

/// Read `path` and parse its bytes using `parse`, falling back to `default`
/// when the file is missing or corrupt.
///
/// - If `path` does not exist ([`io::ErrorKind::NotFound`]), returns
///   [`LoadOutcome::Missing`] without writing to disk.
/// - If `path` parses cleanly, returns [`LoadOutcome::Loaded`].
/// - If `parse` fails, atomically preserves the raw bytes at `<file>.corrupt`
///   via [`write_atomic`] (replacing any previous `.corrupt` snapshot) while
///   leaving `path` intact, and returns [`LoadOutcome::Recovered`] carrying the
///   fallback value, `parse_error`, and [`CorruptBackup`] status.
///
/// # Errors
/// Returns an [`io::Error`] for read failures other than
/// [`io::ErrorKind::NotFound`] (for example permission denied or when `path`
/// refers to a directory).
pub fn load_or_recover<T, E, F, D>(
    path: &Path,
    parse: F,
    default: D,
) -> io::Result<LoadOutcome<T, E>>
where
    F: FnOnce(&[u8]) -> Result<T, E>,
    D: FnOnce() -> T,
{
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            return Ok(LoadOutcome::Missing(default()));
        }
        Err(err) => return Err(err),
    };

    match parse(&bytes) {
        Ok(value) => Ok(LoadOutcome::Loaded(value)),
        Err(parse_error) => {
            let backup_path = corrupt_backup_path(path);
            let backup = match write_atomic(&backup_path, &bytes) {
                Ok(()) => CorruptBackup::Saved(backup_path),
                Err(error) => CorruptBackup::Failed {
                    path: backup_path,
                    error,
                },
            };
            Ok(LoadOutcome::Recovered {
                value: default(),
                parse_error,
                backup,
            })
        }
    }
}

fn corrupt_backup_path(path: &Path) -> PathBuf {
    let mut backup = path.as_os_str().to_os_string();
    backup.push(".corrupt");
    PathBuf::from(backup)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_test_dir(label: &str) -> PathBuf {
        let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "wylde-diag-atomic-{label}-{}-{seq}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn count_tmp_files(dir: &Path) -> usize {
        fs::read_dir(dir)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .count()
    }

    fn parse_u32_bytes(bytes: &[u8]) -> Result<u32, String> {
        let text = std::str::from_utf8(bytes).map_err(|e| format!("invalid utf-8: {e}"))?;
        text.trim()
            .parse::<u32>()
            .map_err(|e| format!("invalid integer: {e}"))
    }

    #[test]
    fn write_atomic_creates_and_replaces_file() {
        let dir = unique_test_dir("write");
        let target = dir.join("nested/state.txt");

        write_atomic(&target, b"first").unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "first");

        write_atomic(&target, b"second").unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "second");
        assert_eq!(count_tmp_files(target.parent().unwrap()), 0);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_or_recover_returns_missing_without_writing() {
        let dir = unique_test_dir("missing");
        let target = dir.join("nested/config.toml");

        let outcome = load_or_recover(
            &target,
            |_| -> Result<u32, &'static str> { panic!("parse must not run for missing files") },
            || 42,
        )
        .unwrap();

        assert!(matches!(outcome, LoadOutcome::Missing(42)));
        assert!(!outcome.is_recovered());
        assert_eq!(*outcome.value(), 42);
        assert!(!target.exists());
        assert!(!corrupt_backup_path(&target).exists());
        assert!(!dir.exists());
    }

    #[test]
    fn load_or_recover_loads_valid_file() {
        let dir = unique_test_dir("valid");
        let target = dir.join("config.toml");
        write_atomic(&target, b"123\n").unwrap();

        let outcome = load_or_recover(&target, parse_u32_bytes, || {
            panic!("default must not run when file parses cleanly")
        })
        .unwrap();

        assert!(matches!(outcome, LoadOutcome::Loaded(123)));
        assert!(!outcome.is_recovered());
        assert_eq!(outcome.into_value(), 123);
        assert!(!corrupt_backup_path(&target).exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_or_recover_backs_up_corrupt_file_atomically() {
        let dir = unique_test_dir("corrupt");
        let target = dir.join("config.toml");
        let raw_corrupt = b"not-a-number\x00\xff";
        write_atomic(&target, raw_corrupt).unwrap();

        let outcome = load_or_recover(&target, parse_u32_bytes, || 7).unwrap();

        assert!(outcome.is_recovered());
        match outcome {
            LoadOutcome::Recovered {
                value,
                parse_error,
                backup,
            } => {
                assert_eq!(value, 7);
                assert!(parse_error.contains("invalid utf-8"));
                assert!(backup.is_saved());
                assert!(backup.error().is_none());
                let expected_backup = dir.join("config.toml.corrupt");
                assert_eq!(backup.path(), expected_backup.as_path());
                assert_eq!(fs::read(&expected_backup).unwrap(), raw_corrupt);
            }
            other => panic!("expected Recovered, got {other:?}"),
        }

        // Original file remains untouched until the caller persists a replacement.
        assert_eq!(fs::read(&target).unwrap(), raw_corrupt);
        assert_eq!(count_tmp_files(&dir), 0);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_or_recover_overwrites_existing_corrupt_backup_atomically() {
        let dir = unique_test_dir("repeated-corrupt");
        let target = dir.join("state");
        let expected_backup = dir.join("state.corrupt");

        write_atomic(&target, b"broken-first").unwrap();
        let first = load_or_recover(&target, parse_u32_bytes, || 1).unwrap();
        assert!(matches!(
            first,
            LoadOutcome::Recovered {
                backup: CorruptBackup::Saved(_),
                ..
            }
        ));
        assert_eq!(fs::read(&expected_backup).unwrap(), b"broken-first");

        write_atomic(&target, b"broken-second").unwrap();
        let second = load_or_recover(&target, parse_u32_bytes, || 2).unwrap();
        match second {
            LoadOutcome::Recovered { value, backup, .. } => {
                assert_eq!(value, 2);
                assert!(backup.is_saved());
                assert_eq!(backup.path(), expected_backup.as_path());
            }
            other => panic!("expected Recovered, got {other:?}"),
        }
        assert_eq!(fs::read(&expected_backup).unwrap(), b"broken-second");
        assert_eq!(count_tmp_files(&dir), 0);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_or_recover_reports_backup_failure_loudly() {
        let dir = unique_test_dir("backup-fail");
        let target = dir.join("config.toml");
        let blocking_backup_dir = dir.join("config.toml.corrupt");
        write_atomic(&target, b"corrupt-payload").unwrap();
        fs::create_dir_all(&blocking_backup_dir).unwrap();

        let outcome = load_or_recover(&target, parse_u32_bytes, || 99).unwrap();

        match outcome {
            LoadOutcome::Recovered {
                value,
                parse_error,
                backup,
            } => {
                assert_eq!(value, 99);
                assert!(parse_error.contains("invalid integer"));
                assert!(!backup.is_saved());
                assert_eq!(backup.path(), blocking_backup_dir.as_path());
                assert!(backup.error().is_some());
            }
            other => panic!("expected Recovered with Failed backup, got {other:?}"),
        }

        // Original corrupt file is preserved intact and no temp files linger.
        assert_eq!(fs::read(&target).unwrap(), b"corrupt-payload");
        assert_eq!(count_tmp_files(&dir), 0);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_or_recover_propagates_directory_read_error() {
        let dir = unique_test_dir("dir-error");
        fs::create_dir_all(&dir).unwrap();

        let err = load_or_recover(&dir, parse_u32_bytes, || 0).unwrap_err();
        assert_ne!(err.kind(), io::ErrorKind::NotFound);
        assert!(!corrupt_backup_path(&dir).exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn load_or_recover_propagates_permission_denied_when_non_root() {
        use std::os::unix::fs::PermissionsExt;

        let dir = unique_test_dir("perm-denied");
        let target = dir.join("secret.toml");
        write_atomic(&target, b"123").unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o000)).unwrap();

        if fs::read(&target).is_ok() {
            // Running with elevated privileges that bypass mode 0o000.
            let _ = fs::set_permissions(&target, fs::Permissions::from_mode(0o644));
            let _ = fs::remove_dir_all(&dir);
            return;
        }

        let err = load_or_recover(&target, parse_u32_bytes, || 0).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
        assert!(!corrupt_backup_path(&target).exists());

        let _ = fs::set_permissions(&target, fs::Permissions::from_mode(0o644));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_outcome_and_corrupt_backup_accessors() {
        let loaded: LoadOutcome<u32, &'static str> = LoadOutcome::Loaded(10);
        assert_eq!(*loaded.value(), 10);
        assert!(!loaded.is_recovered());
        assert_eq!(loaded.into_value(), 10);

        let missing: LoadOutcome<u32, &'static str> = LoadOutcome::Missing(20);
        assert_eq!(*missing.value(), 20);
        assert!(!missing.is_recovered());
        assert_eq!(missing.into_value(), 20);

        let saved = CorruptBackup::Saved(PathBuf::from("a.corrupt"));
        assert!(saved.is_saved());
        assert_eq!(saved.path(), Path::new("a.corrupt"));
        assert!(saved.error().is_none());

        let failed = CorruptBackup::Failed {
            path: PathBuf::from("b.corrupt"),
            error: io::Error::new(io::ErrorKind::PermissionDenied, "denied"),
        };
        assert!(!failed.is_saved());
        assert_eq!(failed.path(), Path::new("b.corrupt"));
        assert_eq!(
            failed.error().map(io::Error::kind),
            Some(io::ErrorKind::PermissionDenied)
        );

        let recovered: LoadOutcome<u32, &'static str> = LoadOutcome::Recovered {
            value: 30,
            parse_error: "bad",
            backup: saved,
        };
        assert!(recovered.is_recovered());
        assert_eq!(*recovered.value(), 30);
        assert_eq!(recovered.into_value(), 30);
    }
}
