//! Canonical GTK4 / Libadwaita shared chrome components for Wylde Studio apps.
//!
//! Includes:
//! - 3-tab `Ctrl+Shift+L` Logs & Diagnostics dialog ([`present_diagnostics_dialog`])
//! - Crash-recovery launch toast ([`present_crash_recovery_toast`])
//! - Declarative Keyboard Shortcuts dialog ([`present_shortcuts_dialog`])
//! - Studio About dialog ([`present_about_dialog`])
//! - Canonical 3-dot Primary Menu ([`build_primary_menu_button`])

use gtk4::gio;
use gtk4::prelude::*;

pub mod about_dialog;
pub mod crash_toast;
pub mod diagnostics_dialog;
pub mod icons;
pub mod primary_menu;
pub mod shortcuts_dialog;

pub use about_dialog::{AboutConfig, present_about_dialog};
pub use crash_toast::present_crash_recovery_toast;
pub use diagnostics_dialog::{
    DEFAULT_DISCORD_URL, DiagnosticsDialogConfig, DiagnosticsLogsSnapshot,
    present_diagnostics_dialog,
};
pub use primary_menu::{build_primary_menu_button, build_primary_menu_model};
pub use shortcuts_dialog::{ShortcutGroup, ShortcutItem, present_shortcuts_dialog};

pub(crate) fn open_uri(widget: &impl IsA<gtk4::Widget>, uri: &str) {
    let launcher = gtk4::UriLauncher::new(uri);
    let root_win = widget.root().and_downcast::<gtk4::Window>();
    launcher.launch(root_win.as_ref(), gio::Cancellable::NONE, |_| {});
}
