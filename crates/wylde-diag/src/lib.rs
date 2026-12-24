//! Pure Rust diagnostics, zero-leak privacy scrubbing, rotating file logging,
//! crash capture, atomic writes, and `WYLDE SUPPORT REPORT v1` formatting.
//!
//! Designed to stay strictly free of GUI toolkit dependencies so desktop apps
//! and headless daemons share one identical implementation.

pub mod atomic;
pub mod crash;
pub mod logger;
pub mod paths;
pub mod report;
pub mod scrub;

pub use atomic::{CorruptBackup, LoadOutcome, load_or_recover, write_atomic};
pub use crash::{
    archive_crash_report, clear_crash_report_with_backup, has_crash_report, install_panic_hook,
    read_crash_report, restore_crash_report,
};
pub use logger::{
    BackgroundLogger, BreadcrumbRing, LogConfig, LogLevel, clear_log_with_backup, read_current_log,
    read_previous_log, restore_log_backup,
};
pub use paths::AppPaths;
pub use report::{ReportSystemInfo, SupportReportInput, build_support_report, detect_system_info};
pub use scrub::{
    ScrubCounts, ScrubResult, scrub_sensitive_text, scrub_with_audit, scrub_with_context,
};
