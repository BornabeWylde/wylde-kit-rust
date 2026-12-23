//! Canonical `WYLDE SUPPORT REPORT v1` plain-text formatter.

use std::fs;

use crate::logger::utc_timestamp_now;
use crate::scrub::{ScrubCounts, scrub_with_audit};

/// Environment metadata included in `[System & Session]` (zero serials).
#[derive(Debug, Clone)]
pub struct ReportSystemInfo {
    pub os: String,
    pub kernel: String,
    pub desktop: String,
}

/// Inputs required to assemble a `WYLDE SUPPORT REPORT v1`.
#[derive(Debug, Clone)]
pub struct SupportReportInput {
    pub app_name: String,
    pub version: String,
    pub commit: Option<String>,
    pub package_source: Option<String>,
    pub user_note: Option<String>,
    pub health_lines: Vec<(String, String)>,
    pub recent_steps: Vec<String>,
    pub current_log: String,
    pub crash_report: Option<String>,
    pub system_info: Option<ReportSystemInfo>,
}

/// Detect basic OS, kernel, and desktop session info without gathering serials.
#[must_use]
pub fn detect_system_info() -> ReportSystemInfo {
    let os = detect_os_pretty_name().unwrap_or_else(|| std::env::consts::OS.to_owned());
    let kernel = fs::read_to_string("/proc/sys/kernel/osrelease")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_owned());
    let de = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "unknown".to_owned());
    let session = std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "unknown".to_owned());
    ReportSystemInfo {
        os: format!("{os} ({})", std::env::consts::ARCH),
        kernel,
        desktop: format!("{de} · {session}"),
    }
}

/// Build the canonical `=== WYLDE SUPPORT REPORT v1 ===` plain-text report.
#[must_use]
pub fn build_support_report(input: &SupportReportInput) -> String {
    let mut audit = ScrubCounts::default();
    let scrub_line = |s: &str, audit: &mut ScrubCounts| -> String {
        let res = scrub_with_audit(s);
        audit.add_assign(res.counts);
        res.text
    };

    let sys = input
        .system_info
        .clone()
        .unwrap_or_else(detect_system_info);
    let ts = utc_timestamp_now().replace(' ', "T");
    let build = match input.commit.as_deref().filter(|s| !s.trim().is_empty()) {
        Some(hash) => format!("{} ({hash})", input.version),
        None => input.version.clone(),
    };
    let pkg = input
        .package_source
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Local Build");

    let mut out = String::new();
    out.push_str("=== WYLDE SUPPORT REPORT v1 ===\n");

    if let Some(note) = input
        .user_note
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        out.push_str("[User Note]\n");
        out.push_str(&scrub_line(note, &mut audit));
        out.push_str("\n\n");
    }

    out.push_str("[App & Build]\n");
    out.push_str(&format!("app: {}\n", input.app_name));
    out.push_str(&format!("version: {build}\n"));
    out.push_str(&format!("package: {pkg}\n"));
    out.push_str(&format!("timestamp: {ts}Z\n\n"));

    out.push_str("[System & Session]\n");
    out.push_str(&format!("os: {} · kernel {}\n", sys.os, sys.kernel));
    out.push_str(&format!("desktop: {}\n\n", sys.desktop));

    out.push_str("[App Health]\n");
    if input.health_lines.is_empty() {
        out.push_str("none\n");
    } else {
        for (k, v) in &input.health_lines {
            out.push_str(&format!("{k}: {}\n", scrub_line(v, &mut audit)));
        }
    }
    out.push('\n');

    out.push_str("[Recent Steps]\n");
    if input.recent_steps.is_empty() {
        out.push_str("none\n");
    } else {
        let start = input.recent_steps.len().saturating_sub(10);
        for step in &input.recent_steps[start..] {
            out.push_str(&scrub_line(step, &mut audit));
            out.push('\n');
        }
    }
    out.push('\n');

    let warnings: Vec<&str> = input
        .current_log
        .lines()
        .filter(|l| l.contains("[WARN]") || l.contains("[ERROR]"))
        .collect();
    out.push_str("[Recent Warnings & Errors]\n");
    if warnings.is_empty() {
        out.push_str("none\n");
    } else {
        let start = warnings.len().saturating_sub(20);
        for line in &warnings[start..] {
            out.push_str(&scrub_line(line, &mut audit));
            out.push('\n');
        }
    }
    out.push('\n');

    out.push_str("[Crash Report]\n");
    match input
        .crash_report
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(crash) => {
            out.push_str(&scrub_line(crash, &mut audit));
            out.push('\n');
        }
        None => out.push_str("none\n"),
    }
    out.push('\n');

    out.push_str("[Recent Activity]\n");
    let lines: Vec<&str> = input.current_log.lines().collect();
    if lines.is_empty() {
        out.push_str("none\n");
    } else {
        let start = lines.len().saturating_sub(80);
        for line in &lines[start..] {
            out.push_str(&scrub_line(line, &mut audit));
            out.push('\n');
        }
    }
    out.push('\n');

    out.push_str("[Privacy Scrub Audit]\n");
    out.push_str(&format!("{audit}\n"));
    out.push_str("=== END SUPPORT REPORT ===");
    out
}

fn detect_os_pretty_name() -> Option<String> {
    let raw = fs::read_to_string("/etc/os-release").ok()?;
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("PRETTY_NAME=") {
            let trimmed = rest.trim().trim_matches('"');
            if !trimmed.is_empty() {
                return Some(trimmed.to_owned());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emits_canonical_v1_sections_and_scrubs_note() {
        let report = build_support_report(&SupportReportInput {
            app_name: "Recess".into(),
            version: "0.4.2".into(),
            commit: Some("abc1234".into()),
            package_source: Some("Test".into()),
            user_note: Some("Email me at test@example.com when fixed".into()),
            health_lines: vec![("audio".into(), "PipeWire OK".into())],
            recent_steps: vec!["12:00:00 app_started".into()],
            current_log: "[2026-12-23 12:00:01] [WARN] [audio] underrun\n".into(),
            crash_report: None,
            system_info: Some(ReportSystemInfo {
                os: "TestOS".into(),
                kernel: "7.0".into(),
                desktop: "GNOME · wayland".into(),
            }),
        });
        assert!(report.starts_with("=== WYLDE SUPPORT REPORT v1 ===\n"));
        assert!(report.contains("[User Note]"));
        assert!(report.contains("[REDACTED_EMAIL]"));
        assert!(!report.contains("test@example.com"));
        assert!(report.contains("[App & Build]"));
        assert!(report.contains("[System & Session]"));
        assert!(report.contains("[App Health]"));
        assert!(report.contains("[Recent Steps]"));
        assert!(report.contains("[Recent Warnings & Errors]"));
        assert!(report.contains("[Crash Report]\nnone"));
        assert!(report.contains("[Recent Activity]"));
        assert!(report.contains("[Privacy Scrub Audit]"));
        assert!(report.contains("emails=1"));
        assert!(report.ends_with("=== END SUPPORT REPORT ==="));
    }
}
