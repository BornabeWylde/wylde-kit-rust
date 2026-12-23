//! Canonical 3-tab `Ctrl+Shift+L` Logs & Diagnostics dialog for Wylde Studio apps.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gtk4::prelude::*;
use gtk4::{gio, glib};
use libadwaita as adw;
use libadwaita::prelude::*;
use wylde_diag::AppPaths;

use crate::icons::{discord_icon_button, github_icon_button};

/// Official Wylde Studio Discord invite URL.
pub const DEFAULT_DISCORD_URL: &str = "https://discord.gg/EmadSpC82h";

/// Loaded snapshot of current log, previous log, and optional crash report.
#[derive(Debug, Clone, Default)]
pub struct DiagnosticsLogsSnapshot {
    pub current_log: String,
    pub previous_log: Option<String>,
    pub crash_report: Option<String>,
}

/// Callback type that builds the `WYLDE SUPPORT REPORT v1` text with an optional user note.
pub type ReportBuilderFn = Arc<dyn Fn(Option<String>) -> String + Send + Sync>;

/// Callback type that loads log & crash snapshots strictly read-only.
pub type LogsLoaderFn = Arc<dyn Fn() -> DiagnosticsLogsSnapshot + Send + Sync>;

/// Callback type that clears a file and returns its prior text for Undo.
pub type ClearBackupFn = Arc<dyn Fn() -> Result<Option<String>, String> + Send + Sync>;

/// Callback type that restores a cleared file from its Undo backup.
pub type RestoreBackupFn = Arc<dyn Fn(String) -> Result<(), String> + Send + Sync>;

/// Configuration for [`present_diagnostics_dialog`].
#[derive(Clone)]
pub struct DiagnosticsDialogConfig {
    pub app_name: String,
    pub app_slug: String,
    pub version: String,
    pub session_label: String,
    pub github_repo_url: String,
    pub discord_url: String,
    pub paths: AppPaths,
    pub initial_tab: Option<String>,
    pub report_builder: ReportBuilderFn,
    pub logs_loader: LogsLoaderFn,
    pub clear_current_log: Option<ClearBackupFn>,
    pub restore_current_log: Option<RestoreBackupFn>,
    pub clear_previous_log: Option<ClearBackupFn>,
    pub restore_previous_log: Option<RestoreBackupFn>,
    pub clear_crash_report: Option<ClearBackupFn>,
    pub restore_crash_report: Option<RestoreBackupFn>,
}

impl DiagnosticsDialogConfig {
    /// Construct a default configuration using standard Wylde Studio URLs.
    #[must_use]
    pub fn new(
        app_name: impl Into<String>,
        app_slug: impl Into<String>,
        version: impl Into<String>,
        github_repo_url: impl Into<String>,
        paths: AppPaths,
        report_builder: ReportBuilderFn,
        logs_loader: LogsLoaderFn,
    ) -> Self {
        let session = match std::env::var("XDG_SESSION_TYPE")
            .ok()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .as_deref()
        {
            Some(s) if s.eq_ignore_ascii_case("wayland") => "Wayland".to_owned(),
            Some(s) if s.eq_ignore_ascii_case("x11") => "X11".to_owned(),
            Some(s) => {
                let mut chars = s.chars();
                match chars.next() {
                    Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                    None => "Desktop".to_owned(),
                }
            }
            None => "Desktop".to_owned(),
        };
        Self {
            app_name: app_name.into(),
            app_slug: app_slug.into(),
            version: version.into(),
            session_label: session,
            github_repo_url: github_repo_url.into(),
            discord_url: DEFAULT_DISCORD_URL.to_owned(),
            paths,
            initial_tab: None,
            report_builder,
            logs_loader,
            clear_current_log: None,
            restore_current_log: None,
            clear_previous_log: None,
            restore_previous_log: None,
            clear_crash_report: None,
            restore_crash_report: None,
        }
    }
}

/// Present the canonical 3-tab Wylde Studio Logs & Diagnostics dialog (`Ctrl+Shift+L`).
///
/// Opening this dialog is strictly read-only and never clears or archives
/// `last-crash.log`. All report generation and disk I/O run via `gio::spawn_blocking`.
pub fn present_diagnostics_dialog(
    parent: &impl IsA<gtk4::Widget>,
    config: DiagnosticsDialogConfig,
) {
    let dialog = adw::Dialog::builder()
        .title(format!("{} Diagnostics", config.app_name))
        .content_width(760)
        .content_height(560)
        .width_request(360)
        .height_request(320)
        .build();

    let toast_overlay = adw::ToastOverlay::new();
    let toolbar = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();

    // --- Top-left official GitHub & Discord circular symbolic icons ---
    let github_issues_url = format!("{}/issues/new/choose", config.github_repo_url.trim_end_matches('/'));
    let github_btn = github_icon_button("Report a bug or crash on GitHub");
    let github_url_click = github_issues_url.clone();
    github_btn.connect_clicked(move |btn| {
        open_uri(btn, &github_url_click);
    });

    let discord_btn = discord_icon_button("Ask a quick question or get live help on Discord");
    let discord_url = config.discord_url.clone();
    discord_btn.connect_clicked(move |btn| {
        open_uri(btn, &discord_url);
    });

    header.pack_start(&github_btn);
    header.pack_start(&discord_btn);

    // --- Centered 3-Tab ViewStack ---
    let stack = adw::ViewStack::new();

    // Tab 1: Report
    let report_page = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(10)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(14)
        .margin_end(14)
        .build();

    let intro_card = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(10)
        .css_classes(["card"])
        .build();
    let intro_inner = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(10)
        .margin_top(10)
        .margin_bottom(10)
        .margin_start(12)
        .margin_end(12)
        .build();
    let info_icon = gtk4::Image::builder()
        .icon_name("dialog-information-symbolic")
        .valign(gtk4::Align::Start)
        .build();
    let intro_markup = format!(
        "<b>Need help with a bug?</b> Copy or save this report and open an issue on \
        <a href=\"{}\">GitHub</a> for bugs &amp; crashes, or drop by \
        <a href=\"{}\">Discord</a> for quick help. \
        Personal details are removed automatically before you share.",
        glib::markup_escape_text(&github_issues_url),
        glib::markup_escape_text(&config.discord_url),
    );
    let intro_label = gtk4::Label::builder()
        .label(intro_markup)
        .use_markup(true)
        .wrap(true)
        .xalign(0.0)
        .hexpand(true)
        .build();
    intro_label.connect_activate_link(move |lbl, uri| {
        open_uri(lbl, uri);
        glib::Propagation::Stop
    });
    intro_inner.append(&info_icon);
    intro_inner.append(&intro_label);
    intro_card.append(&intro_inner);
    report_page.append(&intro_card);

    let report_card = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .vexpand(true)
        .css_classes(["card"])
        .build();
    let report_hdr = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(8)
        .margin_top(6)
        .margin_bottom(6)
        .margin_start(10)
        .margin_end(10)
        .build();
    let preview_title = gtk4::Label::builder()
        .label("Privacy-scrubbed preview (exact text copied & saved)")
        .xalign(0.0)
        .hexpand(true)
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .css_classes(["dim-label", "caption"])
        .build();
    let meta_label = gtk4::Label::builder()
        .label(format!("v{} · {}", config.version, config.session_label))
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .css_classes(["dim-label", "caption", "monospace"])
        .build();
    report_hdr.append(&preview_title);
    report_hdr.append(&meta_label);
    report_card.append(&report_hdr);
    report_card.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));

    let (report_scroll, report_buf) = make_mono_pane();
    report_buf.set_text("Preparing privacy-scrubbed report…");
    report_card.append(&report_scroll);
    report_page.append(&report_card);

    let report_stack_page = stack.add_titled_with_icon(
        &report_page,
        Some("report"),
        "Report",
        "document-properties-symbolic",
    );

    // Tab 2: Logs
    let logs_page = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(10)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(14)
        .margin_end(14)
        .build();
    let logs_bar = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .spacing(10)
        .build();
    let session_box = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .css_classes(["linked"])
        .build();
    let current_toggle = gtk4::ToggleButton::builder()
        .label("This Session")
        .active(true)
        .build();
    let prev_toggle = gtk4::ToggleButton::builder()
        .label("Previous Session")
        .group(&current_toggle)
        .build();
    session_box.append(&current_toggle);
    session_box.append(&prev_toggle);

    let warn_only_check = gtk4::CheckButton::builder()
        .label("Warnings & errors only")
        .hexpand(true)
        .halign(gtk4::Align::End)
        .build();
    logs_bar.append(&session_box);
    logs_bar.append(&warn_only_check);
    logs_page.append(&logs_bar);

    let logs_card = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .vexpand(true)
        .css_classes(["card"])
        .build();
    let (logs_scroll, logs_buf) = make_mono_pane();
    logs_card.append(&logs_scroll);
    logs_page.append(&logs_card);

    let logs_stack_page = stack.add_titled_with_icon(
        &logs_page,
        Some("logs"),
        "Logs",
        "utilities-terminal-symbolic",
    );

    // Tab 3: Crash
    let crash_page = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(10)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(14)
        .margin_end(14)
        .build();
    let crash_stack = gtk4::Stack::new();
    crash_stack.set_vexpand(true);
    let crash_empty = adw::StatusPage::builder()
        .icon_name("emblem-ok-symbolic")
        .title("No crashes recorded")
        .description(format!(
            "{} hasn’t recorded any unexpected exits. If something looks off, use Copy Report below.",
            config.app_name
        ))
        .build();
    let crash_card = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .vexpand(true)
        .css_classes(["card"])
        .build();
    let (crash_scroll, crash_buf) = make_mono_pane();
    crash_card.append(&crash_scroll);
    crash_stack.add_named(&crash_empty, Some("empty"));
    crash_stack.add_named(&crash_card, Some("present"));
    crash_stack.set_visible_child_name("empty");
    crash_page.append(&crash_stack);

    let crash_stack_page = stack.add_titled_with_icon(
        &crash_page,
        Some("crash"),
        "Crash",
        "dialog-warning-symbolic",
    );
    let _ = (&report_stack_page, &logs_stack_page);

    let switcher = adw::ViewSwitcher::builder()
        .policy(adw::ViewSwitcherPolicy::Wide)
        .stack(&stack)
        .build();
    header.set_title_widget(Some(&switcher));

    let bp = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
        adw::BreakpointConditionLengthType::MaxWidth,
        620.0,
        adw::LengthUnit::Sp,
    ));
    bp.connect_apply(glib::clone!(
        #[weak]
        switcher,
        move |_| switcher.set_policy(adw::ViewSwitcherPolicy::Narrow)
    ));
    bp.connect_unapply(glib::clone!(
        #[weak]
        switcher,
        move |_| switcher.set_policy(adw::ViewSwitcherPolicy::Wide)
    ));
    dialog.add_breakpoint(bp);

    // --- Shared state ---
    let snapshot_state = Rc::new(RefCell::new(DiagnosticsLogsSnapshot::default()));
    let user_note_state = Rc::new(RefCell::new(String::new()));
    let showing_prev = Rc::new(Cell::new(false));
    let warn_only = Rc::new(Cell::new(false));

    // --- Footer Action Bar ---
    let footer = gtk4::ActionBar::new();

    let refresh_btn = gtk4::Button::builder()
        .icon_name("view-refresh-symbolic")
        .css_classes(["flat"])
        .tooltip_text("Reload the latest logs and status (F5)")
        .build();
    refresh_btn.update_property(&[gtk4::accessible::Property::Label(
        "Reload the latest logs and status",
    )]);

    let open_folder_btn = gtk4::Button::builder()
        .icon_name("folder-open-symbolic")
        .css_classes(["flat"])
        .tooltip_text("Open the folder on your computer where log files are stored")
        .build();
    open_folder_btn.update_property(&[gtk4::accessible::Property::Label(
        "Open the folder on your computer where log files are stored",
    )]);
    let logs_dir = config.paths.logs_dir.clone();
    open_folder_btn.connect_clicked(move |btn| {
        let _ = std::fs::create_dir_all(&logs_dir);
        let file = gio::File::for_path(&logs_dir);
        let launcher = gtk4::FileLauncher::new(Some(&file));
        let root_win = btn.root().and_downcast::<gtk4::Window>();
        launcher.launch(root_win.as_ref(), gio::Cancellable::NONE, |_| {});
    });

    let clear_btn = gtk4::Button::builder()
        .icon_name("user-trash-symbolic")
        .css_classes(["flat"])
        .tooltip_text("Switch to Logs or Crash to clear a saved log view")
        .sensitive(false)
        .build();
    clear_btn.update_property(&[gtk4::accessible::Property::Label(
        "Clear this log view — won’t affect your settings or saved data",
    )]);

    let sep = gtk4::Separator::new(gtk4::Orientation::Vertical);
    sep.set_margin_top(6);
    sep.set_margin_bottom(6);

    footer.pack_start(&refresh_btn);
    footer.pack_start(&open_folder_btn);
    footer.pack_start(&sep);
    footer.pack_start(&clear_btn);

    let copy_content = adw::ButtonContent::builder()
        .icon_name("edit-copy-symbolic")
        .label("Copy Report")
        .build();
    let copy_btn = gtk4::Button::builder()
        .child(&copy_content)
        .css_classes(["suggested-action"])
        .tooltip_text(
            "Copy a safe troubleshooting report to paste into GitHub or Discord — personal info is removed automatically",
        )
        .build();

    let save_content = adw::ButtonContent::builder()
        .icon_name("document-save-symbolic")
        .label("Save Report…")
        .build();
    let save_btn = gtk4::Button::builder()
        .child(&save_content)
        .css_classes(["raised"])
        .tooltip_text(
            "Save a safe troubleshooting file to attach to GitHub or Discord — personal info is removed automatically",
        )
        .build();

    // Order: Save packed last on pack_end so Copy Report sits LEFT of Save Report…
    footer.pack_end(&save_btn);
    footer.pack_end(&copy_btn);

    // --- Helpers to re-render views ---
    let update_clear_state: Rc<dyn Fn()> = Rc::new(glib::clone!(
        #[weak]
        stack,
        #[weak]
        clear_btn,
        #[strong]
        snapshot_state,
        #[strong]
        showing_prev,
        move || {
            let snap = snapshot_state.borrow();
            let active = stack.visible_child_name();
            let (enabled, tip) = match active.as_deref() {
                Some("logs") => {
                    let has_text = if showing_prev.get() {
                        snap.previous_log
                            .as_deref()
                            .is_some_and(|s| !s.trim().is_empty())
                    } else {
                        !snap.current_log.trim().is_empty()
                    };
                    if has_text {
                        (
                            true,
                            "Clear this log view — won’t affect your settings or saved data",
                        )
                    } else {
                        (false, "Nothing to clear in this tab")
                    }
                }
                Some("crash") => {
                    if snap
                        .crash_report
                        .as_deref()
                        .is_some_and(|s| !s.trim().is_empty())
                    {
                        (
                            true,
                            "Clear this crash report — won’t affect your settings or saved data",
                        )
                    } else {
                        (false, "Nothing to clear in this tab")
                    }
                }
                _ => (false, "Switch to Logs or Crash to clear a saved log view"),
            };
            clear_btn.set_sensitive(enabled);
            clear_btn.set_tooltip_text(Some(tip));
        }
    ));

    let render_logs: Rc<dyn Fn()> = Rc::new(glib::clone!(
        #[weak]
        logs_buf,
        #[strong]
        snapshot_state,
        #[strong]
        showing_prev,
        #[strong]
        warn_only,
        move || {
            let snap = snapshot_state.borrow();
            let source = if showing_prev.get() {
                snap.previous_log.as_deref().unwrap_or("")
            } else {
                snap.current_log.as_str()
            };
            if source.trim().is_empty() {
                logs_buf.set_text("No log entries recorded yet.");
                return;
            }
            if warn_only.get() {
                let filtered: Vec<&str> = source
                    .lines()
                    .filter(|l| l.contains("[WARN]") || l.contains("[ERROR]"))
                    .collect();
                if filtered.is_empty() {
                    logs_buf.set_text("No warnings or errors in this session.");
                } else {
                    logs_buf.set_text(&filtered.join("\n"));
                }
            } else {
                logs_buf.set_text(source);
            }
        }
    ));

    let report_builder_for_render = Arc::clone(&config.report_builder);
    let version_for_meta = config.version.clone();
    let session_for_meta = config.session_label.clone();
    let render_report: Rc<dyn Fn()> = Rc::new(glib::clone!(
        #[weak]
        report_buf,
        #[weak]
        meta_label,
        #[strong]
        user_note_state,
        move || {
            let note = user_note_state.borrow().clone();
            let note_opt = if note.trim().is_empty() {
                None
            } else {
                Some(note)
            };
            let builder = Arc::clone(&report_builder_for_render);
            let version_m = version_for_meta.clone();
            let session_m = session_for_meta.clone();
            glib::MainContext::default().spawn_local(glib::clone!(
                #[weak]
                report_buf,
                #[weak]
                meta_label,
                async move {
                    if let Ok(text) = gio::spawn_blocking(move || builder(note_opt)).await {
                        let kb = (text.len() as f64) / 1024.0;
                        report_buf.set_text(&text);
                        meta_label.set_label(&format!("v{version_m} · {session_m} · {kb:.1} KB"));
                    }
                }
            ));
        }
    ));

    let loader_fn = Arc::clone(&config.logs_loader);
    let initial_tab = config.initial_tab.clone();
    let refresh_all: Rc<dyn Fn(bool)> = Rc::new(glib::clone!(
        #[weak]
        stack,
        #[weak]
        crash_stack,
        #[weak]
        crash_buf,
        #[weak]
        crash_stack_page,
        #[strong]
        snapshot_state,
        #[strong]
        render_logs,
        #[strong]
        render_report,
        #[strong]
        update_clear_state,
        move |is_initial: bool| {
            let loader = Arc::clone(&loader_fn);
            let initial_tab_opt = initial_tab.clone();
            glib::MainContext::default().spawn_local(glib::clone!(
                #[weak]
                stack,
                #[weak]
                crash_stack,
                #[weak]
                crash_buf,
                #[weak]
                crash_stack_page,
                #[strong]
                snapshot_state,
                #[strong]
                render_logs,
                #[strong]
                render_report,
                #[strong]
                update_clear_state,
                async move {
                    let Ok(snap) = gio::spawn_blocking(move || loader()).await else {
                        return;
                    };
                    let has_crash = snap
                        .crash_report
                        .as_deref()
                        .is_some_and(|s| !s.trim().is_empty());
                    if let Some(crash) = snap
                        .crash_report
                        .as_deref()
                        .filter(|s| !s.trim().is_empty())
                    {
                        crash_buf.set_text(crash);
                        crash_stack.set_visible_child_name("present");
                        crash_stack_page.set_needs_attention(true);
                    } else {
                        crash_buf.set_text("");
                        crash_stack.set_visible_child_name("empty");
                        crash_stack_page.set_needs_attention(false);
                    }

                    *snapshot_state.borrow_mut() = snap;
                    if is_initial {
                        if let Some(tab) = initial_tab_opt.as_deref() {
                            stack.set_visible_child_name(tab);
                        } else if has_crash {
                            stack.set_visible_child_name("crash");
                        } else {
                            stack.set_visible_child_name("report");
                        }
                    }
                    render_logs();
                    render_report();
                    update_clear_state();
                }
            ));
        }
    ));

    // --- Signal wiring ---
    stack.connect_visible_child_name_notify(glib::clone!(
        #[strong]
        update_clear_state,
        move |_| update_clear_state()
    ));

    current_toggle.connect_toggled(glib::clone!(
        #[strong]
        showing_prev,
        #[strong]
        render_logs,
        #[strong]
        update_clear_state,
        move |btn| {
            if btn.is_active() {
                showing_prev.set(false);
                render_logs();
                update_clear_state();
            }
        }
    ));

    prev_toggle.connect_toggled(glib::clone!(
        #[strong]
        showing_prev,
        #[strong]
        render_logs,
        #[strong]
        update_clear_state,
        move |btn| {
            if btn.is_active() {
                showing_prev.set(true);
                render_logs();
                update_clear_state();
            }
        }
    ));

    warn_only_check.connect_toggled(glib::clone!(
        #[strong]
        warn_only,
        #[strong]
        render_logs,
        move |btn| {
            warn_only.set(btn.is_active());
            render_logs();
        }
    ));

    refresh_btn.connect_clicked(glib::clone!(
        #[strong]
        refresh_all,
        #[weak]
        toast_overlay,
        move |_| {
            refresh_all(false);
            toast_overlay.add_toast(
                adw::Toast::builder()
                    .title("Reloaded latest logs and status")
                    .timeout(2)
                    .build(),
            );
        }
    ));

    // Copy Report (optional note pop-up)
    let report_builder_copy = Arc::clone(&config.report_builder);
    copy_btn.connect_clicked(glib::clone!(
        #[weak]
        dialog,
        #[weak]
        copy_content,
        #[weak]
        toast_overlay,
        #[strong]
        user_note_state,
        #[strong]
        render_report,
        move |btn| {
            let initial_note = user_note_state.borrow().clone();
            let builder = Arc::clone(&report_builder_copy);
            let btn_weak = btn.downgrade();
            prompt_optional_note(
                &dialog,
                "Copy Report",
                &initial_note,
                glib::clone!(
                    #[weak]
                    copy_content,
                    #[weak]
                    toast_overlay,
                    #[strong]
                    user_note_state,
                    #[strong]
                    render_report,
                    move |note| {
                        *user_note_state.borrow_mut() = note.clone();
                        render_report();
                        let Some(btn) = btn_weak.upgrade() else {
                            return;
                        };
                        let note_opt = if note.trim().is_empty() {
                            None
                        } else {
                            Some(note)
                        };
                        let builder = Arc::clone(&builder);
                        btn.set_sensitive(false);
                        glib::MainContext::default().spawn_local(glib::clone!(
                            #[weak]
                            btn,
                            #[weak]
                            copy_content,
                            #[weak]
                            toast_overlay,
                            async move {
                                let res = gio::spawn_blocking(move || builder(note_opt)).await;
                                btn.set_sensitive(true);
                                if let Ok(text) = res
                                    && let Some(display) = gtk4::gdk::Display::default()
                                {
                                    display.clipboard().set_text(&text);
                                    copy_content.set_label("Copied ✓");
                                    toast_overlay.add_toast(
                                        adw::Toast::builder()
                                            .title("Report copied — paste into a GitHub issue or Discord")
                                            .timeout(3)
                                            .build(),
                                    );
                                    glib::timeout_add_local_once(
                                        Duration::from_millis(1500),
                                        glib::clone!(
                                            #[weak]
                                            copy_content,
                                            move || copy_content.set_label("Copy Report")
                                        ),
                                    );
                                }
                            }
                        ));
                    }
                ),
            );
        }
    ));

    // Save Report… (optional note pop-up)
    let report_builder_save = Arc::clone(&config.report_builder);
    let slug_for_file = config.app_slug.clone();
    save_btn.connect_clicked(glib::clone!(
        #[weak]
        dialog,
        #[weak]
        save_content,
        #[weak]
        toast_overlay,
        #[strong]
        user_note_state,
        #[strong]
        render_report,
        move |btn| {
            let initial_note = user_note_state.borrow().clone();
            let builder = Arc::clone(&report_builder_save);
            let slug = slug_for_file.clone();
            let btn_weak = btn.downgrade();
            prompt_optional_note(
                &dialog,
                "Save Report…",
                &initial_note,
                glib::clone!(
                    #[weak]
                    save_content,
                    #[weak]
                    toast_overlay,
                    #[strong]
                    user_note_state,
                    #[strong]
                    render_report,
                    move |note| {
                        *user_note_state.borrow_mut() = note.clone();
                        render_report();
                        let Some(btn) = btn_weak.upgrade() else {
                            return;
                        };
                        let file_dialog = gtk4::FileDialog::builder()
                            .title("Save Support Report")
                            .initial_name(format!("{slug}-support-report.txt"))
                            .modal(true)
                            .build();
                        let note_opt = if note.trim().is_empty() {
                            None
                        } else {
                            Some(note)
                        };
                        let builder = Arc::clone(&builder);
                        let root_win = btn.root().and_downcast::<gtk4::Window>();
                        let btn_inner = btn.downgrade();
                        file_dialog.save(
                            root_win.as_ref(),
                            gio::Cancellable::NONE,
                            glib::clone!(
                                #[weak]
                                save_content,
                                #[weak]
                                toast_overlay,
                                move |res| {
                                    let Ok(file) = res else {
                                        return;
                                    };
                                    let Some(btn) = btn_inner.upgrade() else {
                                        return;
                                    };
                                    btn.set_sensitive(false);
                                    let builder_inner = Arc::clone(&builder);
                                    let note_inner = note_opt.clone();
                                    glib::MainContext::default().spawn_local(glib::clone!(
                                        #[weak]
                                        btn,
                                        #[weak]
                                        save_content,
                                        #[weak]
                                        toast_overlay,
                                        async move {
                                            let Ok(report) = gio::spawn_blocking(move || {
                                                builder_inner(note_inner)
                                            })
                                            .await
                                            else {
                                                btn.set_sensitive(true);
                                                return;
                                            };
                                            file.replace_contents_async(
                                                report.into_bytes(),
                                                None,
                                                false,
                                                gio::FileCreateFlags::REPLACE_DESTINATION,
                                                None::<&gio::Cancellable>,
                                                glib::clone!(
                                                    #[weak]
                                                    btn,
                                                    #[weak]
                                                    save_content,
                                                    #[weak]
                                                    toast_overlay,
                                                    move |write_res| {
                                                        btn.set_sensitive(true);
                                                        if write_res.is_ok() {
                                                            save_content.set_label("Saved ✓");
                                                            toast_overlay.add_toast(
                                                                adw::Toast::builder()
                                                                    .title("Support report saved")
                                                                    .timeout(3)
                                                                    .build(),
                                                            );
                                                            glib::timeout_add_local_once(
                                                                Duration::from_millis(1500),
                                                                glib::clone!(
                                                                    #[weak]
                                                                    save_content,
                                                                    move || {
                                                                        save_content
                                                                            .set_label("Save Report…");
                                                                    }
                                                                ),
                                                            );
                                                        }
                                                    }
                                                ),
                                            );
                                        }
                                    ));
                                }
                            ),
                        );
                    }
                ),
            );
        }
    ));

    // Clear + Undo Toast
    let clear_cur = config.clear_current_log.clone();
    let restore_cur = config.restore_current_log.clone();
    let clear_prev = config.clear_previous_log.clone();
    let restore_prev = config.restore_previous_log.clone();
    let clear_cr = config.clear_crash_report.clone();
    let restore_cr = config.restore_crash_report.clone();
    clear_btn.connect_clicked(glib::clone!(
        #[weak]
        stack,
        #[weak]
        toast_overlay,
        #[strong]
        showing_prev,
        #[strong]
        refresh_all,
        move |_| {
            let (label, clear_fn, restore_fn) = match stack.visible_child_name().as_deref() {
                Some("crash") => (
                    "Cleared crash report",
                    clear_cr.clone(),
                    restore_cr.clone(),
                ),
                Some("logs") if showing_prev.get() => (
                    "Cleared previous session log",
                    clear_prev.clone(),
                    restore_prev.clone(),
                ),
                Some("logs") => (
                    "Cleared this session log",
                    clear_cur.clone(),
                    restore_cur.clone(),
                ),
                _ => return,
            };

            let Some(clear_fn) = clear_fn else {
                return;
            };
            if let Ok(backup_opt) = clear_fn() {
                refresh_all(false);
                let toast = adw::Toast::builder().title(label).timeout(6).build();
                if let (Some(backup), Some(restore_fn)) = (backup_opt, restore_fn) {
                    toast.set_button_label(Some("Undo"));
                    toast.connect_button_clicked(glib::clone!(
                        #[strong]
                        refresh_all,
                        move |_| {
                            let _ = restore_fn(backup.clone());
                            refresh_all(false);
                        }
                    ));
                }
                toast_overlay.add_toast(toast);
            }
        }
    ));

    // Keyboard shortcut: F5 reloads logs & status
    let key_ctrl = gtk4::EventControllerKey::new();
    key_ctrl.connect_key_pressed(glib::clone!(
        #[strong]
        refresh_all,
        move |_, key, _, _| {
            if key == gtk4::gdk::Key::F5 {
                refresh_all(false);
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        }
    ));
    dialog.add_controller(key_ctrl);

    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&stack));
    toolbar.add_bottom_bar(&footer);
    toast_overlay.set_child(Some(&toolbar));
    dialog.set_child(Some(&toast_overlay));

    refresh_all(true);
    let root_win = parent.root().and_downcast::<gtk4::Window>();
    let parent_fits = root_win
        .as_ref()
        .is_some_and(|w| w.width() >= 780 && w.height() >= 580);
    if parent_fits {
        dialog.present(Some(parent));
    } else {
        dialog.present(None::<&gtk4::Widget>);
    }
}

fn make_mono_pane() -> (gtk4::ScrolledWindow, gtk4::TextBuffer) {
    let buffer = gtk4::TextBuffer::new(None);
    let view = gtk4::TextView::builder()
        .buffer(&buffer)
        .editable(false)
        .cursor_visible(false)
        .monospace(true)
        .wrap_mode(gtk4::WrapMode::WordChar)
        .top_margin(10)
        .bottom_margin(10)
        .left_margin(12)
        .right_margin(12)
        .build();
    let scroll = gtk4::ScrolledWindow::builder()
        .hexpand(true)
        .vexpand(true)
        .child(&view)
        .build();
    (scroll, buffer)
}

fn open_uri(widget: &impl IsA<gtk4::Widget>, uri: &str) {
    let launcher = gtk4::UriLauncher::new(uri);
    let root_win = widget.root().and_downcast::<gtk4::Window>();
    launcher.launch(root_win.as_ref(), gio::Cancellable::NONE, |_| {});
}

fn prompt_optional_note(
    parent: &impl IsA<gtk4::Widget>,
    confirm_label: &str,
    initial_note: &str,
    on_confirm: impl Fn(String) + 'static,
) {
    let alert = adw::AlertDialog::builder()
        .heading("Add a quick note? (Optional)")
        .body("Briefly describe what you were doing — or press Enter to skip. Personal details are removed automatically.")
        .build();

    let entry = gtk4::Entry::builder()
        .text(initial_note)
        .placeholder_text("e.g. Froze right after switching tabs…")
        .max_length(200)
        .activates_default(true)
        .build();
    entry.connect_map(|e| {
        e.grab_focus();
    });
    alert.set_extra_child(Some(&entry));

    alert.add_response("cancel", "Cancel");
    alert.add_response("confirm", confirm_label);
    alert.set_response_appearance("confirm", adw::ResponseAppearance::Suggested);
    alert.set_default_response(Some("confirm"));
    alert.set_close_response("cancel");

    alert.connect_response(None, move |_, response| {
        if response == "confirm" {
            on_confirm(entry.text().to_string());
        }
    });

    alert.present(Some(parent));
}
