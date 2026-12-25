# Changelog

All notable changes to `wyldekit-rust` are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this workspace adheres to [Semantic Versioning](https://semver.org/).

## [0.3.0] - 2026-12-25

### Added
- `wylde-adw`: replaced stock `adw::AboutDialog` with a native `adw::Dialog` matching GNOME HIG proportions (`96px` app icon, `parent_fits` short-window fallback for `< 420×560` parents, `CJ Page (Bornabe Wylde)` developer label, click-to-copy accent version pill with toast, boxed link rows for **Discord Community** — `Support, Feedback & Updates`, **GitHub Repository** — `Source Code & Releases`, **Report an Issue** — `Bug Reports & Feature Requests`, optional **Website** — `Project Homepage` via `AboutConfig::with_website()`, and **Legal** sub-page with `Copyright © 2026 CJ Page (Bornabe Wylde)`, GPL-3.0-or-later details & link row, privacy guarantee, credit line, and Back navigation).
- `wylde-adw`: added `build_primary_menu_model(app_name, extra_top_sections)` and `build_primary_menu_button(app_name, extra_top_sections)` with `F10` primary-menu activation (`primary(true)`), skipping empty extra sections, standard Studio items (`Preferences…`, `Logs & Diagnostics…`, `Keyboard Shortcuts…`, `About <App>`), and separated `Quit`.
- `wylde-adw`: embedded symbolic 16×16 SVGs for Bug (`bug_icon_image()`) and Globe (`globe_icon_image()`) alongside `github_icon_image()` and `discord_icon_image()`, sharing a single non-blocking `symbolic_brand_image()` helper.

### Changed
- Updated repository/GitHub URLs, preview metadata, and the `wylde-adw` symbolic icon cache slug (`$XDG_CACHE_HOME/wyldekit-rust/icons/`) from `wylde-kit-rust` to `wyldekit-rust` while keeping crate names `wylde-diag` and `wylde-adw` unchanged.
- `wylde-adw`: promoted `open_uri()` to a shared `pub(crate)` helper reused by both `diagnostics_dialog.rs` and `about_dialog.rs`, and wired `examples/preview.rs` with the canonical 3-dot Primary Menu (`win.*` actions + accelerators) and a live `Include Website Row in About` toggle.

## [0.2.0] - 2026-12-24

### Added
- `wylde-diag`: format-agnostic `load_or_recover()` (`LoadOutcome`, `CorruptBackup`) for atomic `<file>.corrupt` recovery on parse failures alongside unchanged `write_atomic()`.
- `wylde-diag`: `AppPaths::config_file()` and `AppPaths::state_file()` convenience helpers matching `log_file()`.
- `wylde-diag`: re-exported `scrub_with_context()` at crate root and added `BackgroundLogger::flush()` for deterministic log draining.
- `wylde-adw`: added non-breaking `DiagnosticsDialogConfig::for_standard_app()` and `with_standard_log_files()` convenience helpers wired to `wylde-diag` log and crash files with Undo-backed Clear/Restore.
- `README.md`: added `Quick Usage` section with Cargo git-tag dependency snippets, minimal bootstrap examples, and requirements.

### Changed
- Updated repository/GitHub URLs, preview metadata, and the `wylde-adw` symbolic icon cache slug (`$XDG_CACHE_HOME/wylde-kit-rust/icons/`) from `wylde-kit` to `wylde-kit-rust` while keeping crate names `wylde-diag` and `wylde-adw` unchanged.
- `wylde-diag`: moved privacy scrubbing onto `BackgroundLogger`'s writer thread, bounded the logger channel (`2048` entries with dropped-entry warning), kept an open log `File` handle with Unix inode reopen detection, deferred `BreadcrumbRing` scrubbing to `snapshot()`, switched `replace_counted()` to `Cow<'_, str>` for zero-alloc clean lines, cached detected environment user/host regexes (with `/proc/sys/kernel/hostname` and `COMPUTERNAME` fallbacks), switched `clear_log_with_backup()` to `write_atomic()`, and deduplicated `[Privacy Scrub Audit]` counts across `[Recent Warnings & Errors]` and `[Recent Activity]`.
- `wylde-adw`: offloaded `crash_toast` check/archive, `open_folder_btn` `create_dir_all()`, and symbolic icon cache writes to `gio::spawn_blocking`.

### Fixed
- `wylde-diag`: hardened `scrub_sensitive_text()` for JSON-quoted secret/serial/auth-header key-value pairs, multi-cookie `Cookie:`/`Set-Cookie:` headers, credentialed `http(s)`/`amqp`/`smtp`/`ftp`/`socks5` URLs, `github_pat_`/`glpat-` tokens, generic secret key-value pairs, and trailing/leading-`::` IPv6 addresses; scrubbed `BackgroundLogger` `subsystem` values and `build_support_report()` system metadata and health keys.
- `wylde-diag`: switched `write_atomic()` temp file creation to `O_EXCL` (`create_new(true)`) with best-effort Unix parent-directory `sync_all()`.
- `wylde-adw`: surfaced error toasts/fallbacks for report, load, copy, save, clear, and undo failures, moved Clear/Undo onto `gio::spawn_blocking`, disabled Clear when no callback is configured or while an async clear is in flight, added `F5` reload toast, added `360×300` minimum size on `ShortcutsDialog`, fixed the `adw::ActionRow` Pango `&` markup trap, and wired `preview.rs` row activation.

## [0.1.3] - 2026-12-23

### Changed
- Restored instant 1-click **`Copy Report`** and **`Save Report…`** by removing the intermediate `"Add a quick note?"` modal pop-up (`wylde-diag` retains `user_note: Option<String>` with zero breaking API change).
- Set initial dialog keyboard focus to **`Copy Report`** (`dialog.set_focus(Some(&copy_btn))`) and added `.focus_on_click(false)` on the top-left **GitHub** and **Discord** icon buttons so opening `Ctrl+Shift+L` no longer places an unintended focus ring on the GitHub button.

## [0.1.2] - 2026-12-23

### Changed
- Moved **GitHub** and **Discord** symbolic icons to the top-left of the HeaderBar (`pack_start`) with `.circular` styling matching the solo close `(X)` button, ordered **GitHub → Discord**.
- Refined intro help strip, tooltips, and copy toast to clearly guide users to **GitHub** for bugs & crashes and **Discord** for quick help.
- Capitalized session labels (`Wayland` / `X11`) in the report preview header.

## [0.1.1] - 2026-12-23

### Changed
- Moved the optional `"What happened?"` note out of the `Report` tab into a compact, pre-focused `"Add a quick note? (Optional)"` `adw::AlertDialog` on **`Copy Report`** / **`Save Report…`** (pressing `Enter` skips immediately; remembers note while dialog stays open).
- Styled **`Save Report…`** with `.raised` inside `gtk4::ActionBar` so it matches **`Copy Report`** (`.suggested-action`) with balanced Libadwaita button geometry.
- Added explicit minimum size (`width_request(360)`, `height_request(320)`) on `adw::Dialog` to eliminate `AdwDialog does not have a minimum size` warnings.
- Tightened the intro sentence to *"Copy or save this report to share in Discord or GitHub"*.

## [0.1.0] - 2026-12-23

### Added
- `wylde-diag` (pure Rust, zero GUI dependencies):
  - `scrub_sensitive_text()` and `scrub_with_audit()` returning `ScrubCounts` across paths, usernames, word-boundary hostnames, IPs/MACs, emails, serials, and tokens/URLs.
  - `AppPaths` XDG path resolution and `write_atomic()` (temp file + rename).
  - Non-blocking rotating file logger (`LogConfig`, `LogLevel`, `.prev.log`) and zero-PII fixed-capacity `BreadcrumbRing`.
  - Read-only crash capture (`install_panic_hook`, `has_crash_report`, `read_crash_report`, explicit `archive_crash_report`, and `clear_crash_report_with_backup` / `restore_crash_report` for Undo).
  - `WYLDE SUPPORT REPORT v1` builder (`build_support_report`) with `[User Note]`, `[App & Build]`, `[System & Session]`, `[App Health]`, `[Recent Steps]`, `[Recent Warnings & Errors]`, `[Crash Report]`, `[Recent Activity]`, and `[Privacy Scrub Audit]`.
- `wylde-adw` (`gtk4 0.11`, `libadwaita 0.9`):
  - Embedded theme-aware symbolic SVGs for official Discord Clyde and GitHub Octocat icons.
  - Canonical 3-tab `Ctrl+Shift+L` `present_diagnostics_dialog()` matching Wylde Studio's `shared-systems` blueprint.
  - `present_crash_recovery_toast()`, `present_shortcuts_dialog()`, and `present_about_dialog()`.
  - Standalone visual preview binary (`examples/preview.rs`).
