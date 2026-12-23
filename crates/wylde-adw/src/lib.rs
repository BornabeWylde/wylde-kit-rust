//! Canonical GTK4 / Libadwaita shared chrome components for Wylde Studio apps.
//!
//! Includes:
//! - 3-tab `Ctrl+Shift+L` Logs & Diagnostics dialog ([`present_diagnostics_dialog`])
//! - Crash-recovery launch toast ([`present_crash_recovery_toast`])
//! - Declarative Keyboard Shortcuts dialog ([`present_shortcuts_dialog`])
//! - Wylde Studio About dialog ([`present_about_dialog`])

pub mod about_dialog;
pub mod crash_toast;
pub mod diagnostics_dialog;
pub mod icons;
pub mod shortcuts_dialog;

pub use about_dialog::{AboutConfig, present_about_dialog};
pub use crash_toast::present_crash_recovery_toast;
pub use diagnostics_dialog::{
    DEFAULT_DISCORD_URL, DiagnosticsDialogConfig, DiagnosticsLogsSnapshot,
    present_diagnostics_dialog,
};
pub use shortcuts_dialog::{ShortcutGroup, ShortcutItem, present_shortcuts_dialog};
