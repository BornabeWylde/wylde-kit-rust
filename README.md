<div align="center">

# wylde-kit-rust

**Shared GPLv3 Rust diagnostics, zero-leak privacy scrubbing, and Libadwaita chrome crates for the Wylde Studio suite.**

[![Version](https://img.shields.io/badge/version-0.1.3-3584e4?style=flat-square)](CHANGELOG.md)
[![License](https://img.shields.io/badge/license-GPLv3-blue?style=flat-square)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-edition%202024-orange?style=flat-square)](Cargo.toml)
[![Discord](https://img.shields.io/badge/discord-join%20community-5865F2?style=flat-square)](https://discord.gg/EmadSpC82h)

</div>

---

## Crates

| Crate | Dependencies | Purpose |
| :--- | :--- | :--- |
| **`wylde-diag`** | Pure Rust (`regex`) | Zero-leak `scrub_sensitive_text()` + audit counts, XDG paths (`config_file`/`state_file`/`log_file`), atomic writes & corrupt-file recovery (`load_or_recover`), non-blocking rotating logger, zero-PII `BreadcrumbRing`, non-erasing crash capture, and `WYLDE SUPPORT REPORT v1` builder |
| **`wylde-adw`** | `gtk4 0.11` / `libadwaita 0.9` | Canonical 3-tab `Ctrl+Shift+L` Diagnostics dialog, Crash-Recovery Launch Toast, Keyboard Shortcuts dialog (`Ctrl+?` / `F1`), About dialog, and embedded symbolic Discord/GitHub icons |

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
