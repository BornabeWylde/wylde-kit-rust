<div align="center">

# wyldekit-rust

**Shared GPLv3 Rust diagnostics, zero-leak privacy scrubbing, and Libadwaita chrome crates for the Wylde Studio suite.**

[![Version](https://img.shields.io/badge/version-0.3.0-3584e4?style=flat-square)](CHANGELOG.md)
[![License](https://img.shields.io/badge/license-GPLv3-blue?style=flat-square)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-edition%202024-orange?style=flat-square)](Cargo.toml)
[![Discord](https://img.shields.io/badge/discord-join%20community-5865F2?style=flat-square)](https://discord.gg/EmadSpC82h)

</div>

---

## Crates

| Crate | Dependencies | Purpose |
| :--- | :--- | :--- |
| **`wylde-diag`** | Pure Rust (`regex`) | Zero-leak `scrub_sensitive_text()` + audit counts, XDG paths (`config_file`/`state_file`/`log_file`), atomic writes & corrupt-file recovery (`load_or_recover`), non-blocking rotating logger, zero-PII `BreadcrumbRing`, non-erasing crash capture, and `WYLDE SUPPORT REPORT v1` builder |
| **`wylde-adw`** | `gtk4 0.11` / `libadwaita 0.9` | Canonical 3-tab `Ctrl+Shift+L` Diagnostics dialog, Crash-Recovery Launch Toast, Keyboard Shortcuts dialog (`Ctrl+?` / `F1`), native Studio About dialog (`adw::Dialog`), canonical 3-dot Primary Menu (`F10`), and embedded symbolic GitHub/Discord/Bug/Globe icons |

## Quick Usage

### `Cargo.toml`

```toml
[dependencies]
# Headless daemons & pure-Rust core crates (zero GUI deps):
wylde-diag = { git = "https://github.com/BornabeWylde/wyldekit-rust.git", tag = "v0.3.0" }

# Optional — Linux GTK4 / Libadwaita desktop apps:
wylde-adw = { git = "https://github.com/BornabeWylde/wyldekit-rust.git", tag = "v0.3.0" }
```

### `wylde-diag` *(Core & Headless Daemons)*

```rust
use wylde_diag::{
    AppPaths, BackgroundLogger, LogConfig, SupportReportInput, build_support_report,
    install_panic_hook, load_or_recover,
};

let paths = AppPaths::new("my-app");
install_panic_hook(paths.clone(), "My App", env!("CARGO_PKG_VERSION"));

let logger = BackgroundLogger::start(LogConfig::new(paths.clone(), "gui.log"))?;
let outcome = load_or_recover(&paths.config_file("config.toml"), parse_cfg, MyConfig::default)?;
logger.info("startup", "app ready");

let report = build_support_report(&SupportReportInput { /* ... */ });
```

### `wylde-adw` *(GTK4 / Libadwaita)*

```rust
use std::sync::Arc;
use wylde_adw::{
    AboutConfig, DiagnosticsDialogConfig, build_primary_menu_button, present_about_dialog,
    present_diagnostics_dialog,
};

let menu_btn = build_primary_menu_button("My App", &[]);
header.pack_end(&menu_btn);

let about = AboutConfig::gplv3(
    "My App",
    "io.github.bornabewylde.MyApp",
    env!("CARGO_PKG_VERSION"),
    "https://github.com/BornabeWylde/my-app",
);
present_about_dialog(&window, &about);

let cfg = DiagnosticsDialogConfig::for_standard_app(
    "My App",
    "my-app",
    env!("CARGO_PKG_VERSION"),
    "https://github.com/BornabeWylde/my-app",
    paths.clone(),
    "gui.log",
    Arc::new(move |note| build_report(note)),
);
present_diagnostics_dialog(&window, cfg);
```

### Requirements
- **Rust:** `1.85+` (Edition 2024).
- **GTK4 / Libadwaita (`wylde-adw` only):** GTK `4.14+` and Libadwaita `1.5+` system libraries.
- **License:** GPLv3 (`GPL-3.0-or-later`) — strictly excluded from closed-source apps.

## Diagnostics & Privacy

`wylde-diag` powers Wylde Studio's canonical read-only `--diagnostics` bundles and in-app **Logs & Diagnostics** (`Ctrl+Shift+L`) dialog:
- Zero telemetry or phone-home.
- Opening diagnostics never rotates logs or deletes `last-crash.log`.
- Every log line, breadcrumb, crash report, and optional `[User Note]` passes through unit-tested `scrub_sensitive_text()` with a `[Privacy Scrub Audit]` count summary.

<details>
<summary>Build & Preview from Source</summary>

```sh
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p wylde-adw --example preview
```

</details>

---

<div align="center">

Built by **BornabeWylde** · [Discord](https://discord.gg/EmadSpC82h) · [GitHub](https://github.com/BornabeWylde) · GPLv3

</div>
