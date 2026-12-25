//! Standalone visual preview launcher for all `wylde-adw` components.
//!
//! Run with:
//! `cargo run -p wylde-adw --example preview`

use std::sync::{Arc, Mutex};

use gtk4::gio;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use wylde_adw::{
    AboutConfig, DiagnosticsDialogConfig, DiagnosticsLogsSnapshot, ShortcutGroup, ShortcutItem,
    build_primary_menu_button, present_about_dialog, present_crash_recovery_toast,
    present_diagnostics_dialog, present_shortcuts_dialog,
};
use wylde_diag::{AppPaths, SupportReportInput, build_support_report, write_atomic};

const APP_DISPLAY_NAME: &str = "wyldekit-rust Preview";
const PREVIEW_REPO_URL: &str = "https://github.com/BornabeWylde/wyldekit-rust";
const PREVIEW_WEBSITE_URL: &str = "https://bornabewylde.github.io";

fn main() {
    let app = adw::Application::builder()
        .application_id("io.github.bornabewylde.WyldeKitPreview")
        .build();

    app.set_accels_for_action("win.preferences", &["<Control>comma"]);
    app.set_accels_for_action("win.diagnostics", &["<Control><Shift>l"]);
    app.set_accels_for_action("win.shortcuts", &["<Control>question", "F1"]);
    app.set_accels_for_action("win.quit", &["<Control>q"]);

    app.connect_activate(|app| {
        let paths = AppPaths::new("wyldekit-rust-preview");
        let _ = std::fs::create_dir_all(&paths.logs_dir);

        let cur_log = Arc::new(Mutex::new(
            "[2026-12-23 13:02:11] [INFO] [startup] wyldekit-rust preview initialized\n\
             [2026-12-23 13:02:12] [INFO] [audio] PipeWire sink ready\n\
             [2026-12-23 13:04:19] [WARN] [audio] Transient buffer underrun; recovered in 12ms\n\
             [2026-12-23 13:08:29] [INFO] [ui] Opened Diagnostics preview\n"
                .to_owned(),
        ));
        let prev_log = Arc::new(Mutex::new(Some(
            "[2026-12-23 11:10:04] [INFO] [startup] Previous session started\n\
             [2026-12-23 11:42:18] [INFO] [shutdown] Exited cleanly\n"
                .to_owned(),
        )));
        let crash_state = Arc::new(Mutex::new(None::<String>));

        let overlay = adw::ToastOverlay::new();
        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("wyldekit-rust — Component Preview")
            .default_width(520)
            .default_height(430)
            .build();

        let header = adw::HeaderBar::new();
        let menu_btn = build_primary_menu_button(APP_DISPLAY_NAME, &[]);
        header.pack_end(&menu_btn);

        let content = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(12)
            .margin_top(20)
            .margin_bottom(20)
            .margin_start(20)
            .margin_end(20)
            .build();

        let group = adw::PreferencesGroup::builder()
            .title("Shared wylde-adw Components")
            .description("Preview every canonical Wylde Studio dialog live in GTK4 / Libadwaita.")
            .build();

        let make_diag_config = {
            let paths = paths.clone();
            let cur_log = Arc::clone(&cur_log);
            let prev_log = Arc::clone(&prev_log);
            let crash_state = Arc::clone(&crash_state);
            move |initial_tab: Option<String>| {
                let cur_r = Arc::clone(&cur_log);
                let crash_r = Arc::clone(&crash_state);
                let report_builder = Arc::new(move |note: Option<String>| {
                    let log = cur_r.lock().map(|g| g.clone()).unwrap_or_default();
                    let crash = crash_r.lock().ok().and_then(|g| g.clone());
                    build_support_report(&SupportReportInput {
                        app_name: "Recess Preview".into(),
                        version: env!("CARGO_PKG_VERSION").into(),
                        commit: Some("preview".into()),
                        package_source: Some("wyldekit-rust example".into()),
                        user_note: note,
                        health_lines: vec![
                            ("audio_backend".into(), "PipeWire (48 kHz)".into()),
                            ("fullscreen_mode".into(), "Windowed".into()),
                        ],
                        recent_steps: vec![
                            "13:02:11 app_started".into(),
                            "13:05:03 started_game:freecell".into(),
                            "13:08:29 opened_diagnostics".into(),
                        ],
                        current_log: log,
                        crash_report: crash,
                        system_info: None,
                    })
                });

                let cur_l = Arc::clone(&cur_log);
                let prev_l = Arc::clone(&prev_log);
                let crash_l = Arc::clone(&crash_state);
                let logs_loader = Arc::new(move || DiagnosticsLogsSnapshot {
                    current_log: cur_l.lock().map(|g| g.clone()).unwrap_or_default(),
                    previous_log: prev_l.lock().ok().and_then(|g| g.clone()),
                    crash_report: crash_l.lock().ok().and_then(|g| g.clone()),
                });

                let mut cfg = DiagnosticsDialogConfig::new(
                    "Recess Preview",
                    "recess-preview",
                    env!("CARGO_PKG_VERSION"),
                    PREVIEW_REPO_URL,
                    paths.clone(),
                    report_builder,
                    logs_loader,
                );
                cfg.initial_tab = initial_tab;

                let cur_c = Arc::clone(&cur_log);
                cfg.clear_current_log = Some(Arc::new(move || {
                    let mut g = cur_c.lock().map_err(|e| e.to_string())?;
                    let backup = if g.is_empty() { None } else { Some(g.clone()) };
                    g.clear();
                    Ok(backup)
                }));
                let cur_res = Arc::clone(&cur_log);
                cfg.restore_current_log = Some(Arc::new(move |text| {
                    let mut g = cur_res.lock().map_err(|e| e.to_string())?;
                    *g = text;
                    Ok(())
                }));

                let prev_c = Arc::clone(&prev_log);
                cfg.clear_previous_log = Some(Arc::new(move || {
                    let mut g = prev_c.lock().map_err(|e| e.to_string())?;
                    Ok(g.take())
                }));
                let prev_res = Arc::clone(&prev_log);
                cfg.restore_previous_log = Some(Arc::new(move |text| {
                    let mut g = prev_res.lock().map_err(|e| e.to_string())?;
                    *g = Some(text);
                    Ok(())
                }));

                let cr_c = Arc::clone(&crash_state);
                let paths_c = paths.clone();
                cfg.clear_crash_report = Some(Arc::new(move || {
                    let mut g = cr_c.lock().map_err(|e| e.to_string())?;
                    let _ = std::fs::remove_file(paths_c.last_crash_path());
                    Ok(g.take())
                }));
                let cr_res = Arc::clone(&crash_state);
                let paths_r = paths.clone();
                cfg.restore_crash_report = Some(Arc::new(move |text| {
                    let _ = write_atomic(&paths_r.last_crash_path(), text.as_bytes());
                    let mut g = cr_res.lock().map_err(|e| e.to_string())?;
                    *g = Some(text);
                    Ok(())
                }));

                cfg
            }
        };

        // Row 1: Logs & Diagnostics
        let diag_row = adw::ActionRow::builder()
            .title("Logs & Diagnostics (Ctrl+Shift+L)")
            .subtitle("3-tab Report / Logs / Crash dialog")
            .use_markup(false)
            .activatable(true)
            .build();
        let diag_btn = gtk4::Button::builder()
            .label("Open")
            .css_classes(["suggested-action"])
            .valign(gtk4::Align::Center)
            .build();
        let mk1 = make_diag_config.clone();
        let win1 = window.clone();
        diag_btn.connect_clicked(move |_| {
            present_diagnostics_dialog(&win1, mk1(None));
        });
        diag_row.add_suffix(&diag_btn);
        diag_row.set_activatable_widget(Some(&diag_btn));
        group.add(&diag_row);

        // Row 2: Simulate Crash + Launch Toast
        let crash_row = adw::ActionRow::builder()
            .title("Simulate Crash Recovery Toast")
            .subtitle("Writes a sample crash report and triggers the next-launch toast")
            .use_markup(false)
            .build();
        let crash_btn = gtk4::Button::builder()
            .label("Trigger")
            .valign(gtk4::Align::Center)
            .build();
        let cr_sim = Arc::clone(&crash_state);
        let paths_sim = paths.clone();
        let mk2 = make_diag_config.clone();
        let win2 = window.clone();
        let ov2 = overlay.clone();
        crash_btn.connect_clicked(move |_| {
            let sample = "timestamp: 2026-12-23T12:58:44Z\nthread: main\nlocation: src/demo.rs:42\npanic: simulated preview crash\n";
            if let Ok(mut g) = cr_sim.lock() {
                *g = Some(sample.to_owned());
            }
            let _ = write_atomic(&paths_sim.last_crash_path(), sample.as_bytes());
            let mk_inner = mk2.clone();
            let win_inner = win2.clone();
            present_crash_recovery_toast(&ov2, paths_sim.clone(), "Recess Preview", move || {
                present_diagnostics_dialog(&win_inner, mk_inner(Some("crash".into())));
            });
        });
        crash_row.add_suffix(&crash_btn);
        group.add(&crash_row);

        // Row 3: Shortcuts Dialog
        let sc_row = adw::ActionRow::builder()
            .title("Keyboard Shortcuts (Ctrl+? / F1)")
            .subtitle("Canonical declarative shortcuts dialog")
            .use_markup(false)
            .build();
        let sc_btn = gtk4::Button::builder()
            .label("Open")
            .valign(gtk4::Align::Center)
            .build();
        let win3 = window.clone();
        let open_shortcuts = move || {
            let groups = vec![ShortcutGroup {
                title: "General".into(),
                items: vec![
                    ShortcutItem::new("Preferences", "<Control>comma"),
                    ShortcutItem::new("Logs & Diagnostics", "<Control><Shift>l"),
                    ShortcutItem::new("Keyboard Shortcuts", "<Control>question")
                        .with_subtitle("Also F1"),
                    ShortcutItem::new("Primary Menu", "F10"),
                    ShortcutItem::new("Close Dialog", "Escape"),
                    ShortcutItem::new("Quit", "<Control>q"),
                ],
            }];
            present_shortcuts_dialog(&win3, &groups);
        };
        let sc_open = open_shortcuts.clone();
        sc_btn.connect_clicked(move |_| {
            sc_open();
        });
        sc_row.add_suffix(&sc_btn);
        group.add(&sc_row);

        // Row 4: About Dialog Website Toggle
        let website_toggle = adw::SwitchRow::builder()
            .title("Include Website Row in About")
            .subtitle("Toggle optional website_url in AboutConfig")
            .use_markup(false)
            .active(false)
            .build();
        group.add(&website_toggle);

        // Row 5: About Dialog
        let about_row = adw::ActionRow::builder()
            .title("About Dialog")
            .subtitle("Native adw::Dialog with GitHub, Discord, Issues, and Legal")
            .use_markup(false)
            .build();
        let about_btn = gtk4::Button::builder()
            .label("Open")
            .valign(gtk4::Align::Center)
            .build();
        let win4 = window.clone();
        let wt_open = website_toggle.clone();
        let open_about = move || {
            let mut cfg = AboutConfig::gplv3(
                APP_DISPLAY_NAME,
                "application-x-executable",
                env!("CARGO_PKG_VERSION"),
                PREVIEW_REPO_URL,
            );
            if wt_open.is_active() {
                cfg = cfg.with_website(PREVIEW_WEBSITE_URL);
            }
            present_about_dialog(&win4, &cfg);
        };
        let ab_open = open_about.clone();
        about_btn.connect_clicked(move |_| {
            ab_open();
        });
        about_row.add_suffix(&about_btn);
        group.add(&about_row);

        // Wire canonical Primary Menu actions (win.*)
        let prefs_action = gio::SimpleAction::new("preferences", None);
        let ov_prefs = overlay.clone();
        prefs_action.connect_activate(move |_, _| {
            ov_prefs.add_toast(
                adw::Toast::builder()
                    .title("Preferences triggered (win.preferences)")
                    .timeout(2)
                    .build(),
            );
        });
        window.add_action(&prefs_action);

        let diag_action = gio::SimpleAction::new("diagnostics", None);
        let mk_action = make_diag_config;
        let win_diag = window.clone();
        diag_action.connect_activate(move |_, _| {
            present_diagnostics_dialog(&win_diag, mk_action(None));
        });
        window.add_action(&diag_action);

        let sc_action = gio::SimpleAction::new("shortcuts", None);
        sc_action.connect_activate(move |_, _| {
            open_shortcuts();
        });
        window.add_action(&sc_action);

        let about_action = gio::SimpleAction::new("about", None);
        about_action.connect_activate(move |_, _| {
            open_about();
        });
        window.add_action(&about_action);

        let quit_action = gio::SimpleAction::new("quit", None);
        let win_quit = window.clone();
        quit_action.connect_activate(move |_, _| {
            win_quit.close();
        });
        window.add_action(&quit_action);

        content.append(&group);
        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&header);
        toolbar.set_content(Some(&content));
        overlay.set_child(Some(&toolbar));
        window.set_content(Some(&overlay));
        window.present();
    });

    app.run();
}
