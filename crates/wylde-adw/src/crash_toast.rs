//! Next-launch crash recovery toast that opens Diagnostics on the `Crash` tab
//! without auto-erasing `last-crash.log` on click.

use gtk4::glib;
use libadwaita as adw;
use wylde_diag::{AppPaths, archive_crash_report, has_crash_report};

/// Check `last-crash.log` strictly read-only and, when present, show a 10s
/// Libadwaita toast offering a one-click jump straight to the `Crash` tab.
///
/// The crash report is archived only if the user dismisses the toast without
/// viewing it (opening Diagnostics never erases `last-crash.log`).
pub fn present_crash_recovery_toast(
    overlay: &adw::ToastOverlay,
    paths: AppPaths,
    app_name: &str,
    on_view_crash: impl Fn() + 'static,
) {
    if !has_crash_report(&paths) {
        return;
    }

    let toast = adw::Toast::builder()
        .title(format!("{app_name} recovered from an unexpected exit"))
        .button_label("View Crash Report")
        .timeout(10)
        .build();

    let viewed = std::rc::Rc::new(std::cell::Cell::new(false));
    let viewed_click = std::rc::Rc::clone(&viewed);
    toast.connect_button_clicked(move |_| {
        viewed_click.set(true);
        on_view_crash();
    });

    toast.connect_dismissed(glib::clone!(
        #[strong]
        paths,
        move |_| {
            if !viewed.get() {
                let _ = archive_crash_report(&paths);
            }
        }
    ));

    overlay.add_toast(toast);
}
