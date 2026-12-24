//! Case-insensitive zero-leak privacy scrubber with structured audit counts.

use std::fmt;
use std::sync::OnceLock;

use regex::{Captures, Regex};

const GENERIC_HOSTNAMES: &[&str] = &[
    "localhost",
    "linux",
    "arch",
    "archlinux",
    "cachyos",
    "ubuntu",
    "fedora",
    "debian",
    "mint",
    "manjaro",
    "nixos",
    "desktop",
    "laptop",
    "workstation",
    "server",
    "host",
    "machine",
    "sandbox",
    "container",
];

/// Count of redacted items per category for `[Privacy Scrub Audit]`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ScrubCounts {
    pub paths: usize,
    pub usernames: usize,
    pub hostnames: usize,
    pub ips: usize,
    pub emails: usize,
    pub serials: usize,
    pub tokens: usize,
}

impl ScrubCounts {
    /// Merge another count snapshot into this one.
    pub fn add_assign(&mut self, other: Self) {
        self.paths += other.paths;
        self.usernames += other.usernames;
        self.hostnames += other.hostnames;
        self.ips += other.ips;
        self.emails += other.emails;
        self.serials += other.serials;
        self.tokens += other.tokens;
    }
}

impl fmt::Display for ScrubCounts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "paths={}, usernames={}, hostnames={}, ips={}, emails={}, serials={}, tokens={}",
            self.paths,
            self.usernames,
            self.hostnames,
            self.ips,
            self.emails,
            self.serials,
            self.tokens
        )
    }
}

/// Output of [`scrub_with_audit`] containing both redacted text and counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScrubResult {
    pub text: String,
    pub counts: ScrubCounts,
}

/// Redact personal paths, usernames, hostnames, network addresses, emails,
/// hardware serials, and credentials using the current environment identity.
#[must_use]
pub fn scrub_sensitive_text(input: &str) -> String {
    scrub_with_audit(input).text
}

/// Redact sensitive values and return category counts for `[Privacy Scrub Audit]`.
#[must_use]
pub fn scrub_with_audit(input: &str) -> ScrubResult {
    let user = detect_username();
    let host = detect_hostname();
    scrub_with_context(input, user.as_deref(), host.as_deref())
}

/// Deterministic scrubber accepting explicit `username` and `hostname` for tests.
#[must_use]
pub fn scrub_with_context(
    input: &str,
    username: Option<&str>,
    hostname: Option<&str>,
) -> ScrubResult {
    let mut counts = ScrubCounts::default();
    let mut out = input.to_owned();

    // 1. Secrets, URLs with credentials, webhooks, auth headers, JWTs, API keys.
    out = replace_counted(
        &out,
        token_webhook_re(),
        "[REDACTED_TOKEN]",
        &mut counts.tokens,
    );
    out = replace_counted(
        &out,
        token_db_url_re(),
        "$1[REDACTED_TOKEN]@",
        &mut counts.tokens,
    );
    out = replace_counted(
        &out,
        token_auth_header_re(),
        "$1[REDACTED_TOKEN]",
        &mut counts.tokens,
    );
    out = replace_counted(&out, token_jwt_re(), "[REDACTED_TOKEN]", &mut counts.tokens);
    out = replace_counted(
        &out,
        token_api_key_re(),
        "[REDACTED_TOKEN]",
        &mut counts.tokens,
    );

    // 2. Emails (before generic hostname/username sweeps).
    out = replace_counted(&out, email_re(), "[REDACTED_EMAIL]", &mut counts.emails);

    // 3. Hardware / EDID / USB / machine serial key-value pairs.
    out = replace_counted(
        &out,
        serial_kv_re(),
        "$1[REDACTED_SERIAL]",
        &mut counts.serials,
    );

    // 4. Home paths normalized to ~/...
    out = replace_counted(&out, home_posix_re(), "~", &mut counts.paths);
    out = replace_counted(&out, home_win_re(), "~", &mut counts.paths);

    // 5. Network addresses (MAC, IPv6, IPv4).
    out = replace_counted(&out, mac_re(), "[REDACTED_MAC]", &mut counts.ips);
    out = replace_counted(&out, ipv6_re(), "[REDACTED_IP]", &mut counts.ips);
    out = replace_counted(&out, ipv6_loopback_re(), "$1[REDACTED_IP]", &mut counts.ips);
    out = replace_counted(&out, ipv4_re(), "[REDACTED_IP]", &mut counts.ips);

    // 6. Active username (word-boundary, case-insensitive, len >= 3).
    if let Some(user) = username.map(str::trim).filter(|u| is_scrubbable_name(u))
        && let Ok(re) = Regex::new(&format!(r"(?i)\b{}\b", regex::escape(user)))
    {
        out = replace_counted(&out, &re, "[REDACTED_USER]", &mut counts.usernames);
    }

    // 7. Local short hostname (word-boundary, case-insensitive, skipping generics).
    if let Some(host) = hostname.map(str::trim).filter(|h| is_scrubbable_name(h))
        && let Ok(re) = Regex::new(&format!(r"(?i)\b{}\b", regex::escape(host)))
    {
        out = replace_counted(&out, &re, "[REDACTED_HOST]", &mut counts.hostnames);
    }

    ScrubResult { text: out, counts }
}

// --- Helpers ---

fn replace_counted(input: &str, re: &Regex, replacement: &str, counter: &mut usize) -> String {
    re.replace_all(input, |caps: &Captures<'_>| {
        *counter += 1;
        let mut expanded = String::new();
        caps.expand(replacement, &mut expanded);
        expanded
    })
    .into_owned()
}

fn is_scrubbable_name(name: &str) -> bool {
    if name.len() < 3 {
        return false;
    }
    let low = name.to_ascii_lowercase();
    !GENERIC_HOSTNAMES.contains(&low.as_str())
}

fn detect_username() -> Option<String> {
    std::env::var("USER")
        .or_else(|_| std::env::var("LOGNAME"))
        .or_else(|_| std::env::var("USERNAME"))
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| is_scrubbable_name(s))
}

fn detect_hostname() -> Option<String> {
    let raw = std::env::var("HOSTNAME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| std::fs::read_to_string("/etc/hostname").ok())?;
    let short = raw.trim().split('.').next().unwrap_or("").trim();
    if is_scrubbable_name(short) {
        Some(short.to_owned())
    } else {
        None
    }
}

fn compiled(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| {
        Regex::new(pattern).unwrap_or_else(|_| {
            // Unreachable for valid static patterns; fall back to a never-matching regex.
            Regex::new(r"\z.").unwrap_or_else(|_| unreachable!())
        })
    })
}

fn token_webhook_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    compiled(
        &RE,
        r"(?i)https?://(?:ptb\.|canary\.)?discord(?:app)?\.com/api/webhooks/\S+",
    )
}

fn token_db_url_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    compiled(
        &RE,
        r"(?i)((?:postgres(?:ql)?|mysql|redis|mongodb(?:\+srv)?):\/\/)[^@\s/]+@",
    )
}

fn token_auth_header_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    compiled(
        &RE,
        r"(?i)((?:authorization|cookie|set-cookie|x-api-key)\s*[:=]\s*(?:bearer\s+|basic\s+)?)[A-Za-z0-9._~+/=-]{8,}",
    )
}

fn token_jwt_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    compiled(
        &RE,
        r"\beyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\b",
    )
}

fn token_api_key_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    compiled(
        &RE,
        r"\b(?:sk-[A-Za-z0-9_-]{16,}|gh[pousr]_[A-Za-z0-9]{16,}|AIza[A-Za-z0-9_-]{20,}|xox[baprs]-[A-Za-z0-9-]{10,})\b",
    )
}

fn email_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    compiled(&RE, r"\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b")
}

fn serial_kv_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    compiled(
        &RE,
        r"(?i)((?:serial(?:[_ -]?number)?|edid|machine[_ -]?id|usb[_ -]?id)\s*[:=]\s*)[A-Za-z0-9:-]{4,}",
    )
}

fn home_posix_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    compiled(&RE, r"(?i)/(?:home|users)/[A-Za-z0-9._-]+")
}

fn home_win_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    compiled(&RE, r"(?i)[A-Z]:\\Users\\[A-Za-z0-9._-]+")
}

fn mac_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    compiled(&RE, r"(?i)\b(?:[0-9a-f]{2}[:-]){5}[0-9a-f]{2}\b")
}

fn ipv6_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    // Match only full 8-group IPv6 or `::`-compressed IPv6 so `HH:MM:SS`
    // timestamps and Rust `module::path` identifiers are never false-matched.
    compiled(
        &RE,
        r"(?i)\b(?:[0-9a-f]{1,4}:){7}[0-9a-f]{1,4}\b|\b(?:[0-9a-f]{1,4}:){1,6}:[0-9a-f]{1,4}(?::[0-9a-f]{1,4}){0,5}\b",
    )
}

fn ipv6_loopback_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    compiled(&RE, r"(?i)(^|[\s=\[\(])::(?:1|ffff:[0-9a-f.:]+)\b")
}

fn ipv4_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    compiled(
        &RE,
        r"\b(?:25[0-5]|2[0-4]\d|1?\d?\d)(?:\.(?:25[0-5]|2[0-4]\d|1?\d?\d)){3}\b",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_all_sensitive_categories_and_counts() {
        let sample = concat!(
            "path=/home/alice/.config/app mac=AA:BB:CC:DD:EE:FF ",
            "win=C:\\Users\\alice\\AppData macos=/Users/alice/Library ",
            "ip=192.168.1.42 ipv6=fe80::1 email=alice@example.com ",
            "host=MyWorkbox linux MyWorkboxExtra user=Alice ",
            "serial=ABC12345678 ",
            "Authorization: Bearer supersecretvalue123 ",
            "ghp_1234567890abcdef1234567890 ",
            "sk-1234567890abcdef1234 ",
            "https://discord.com/api/webhooks/12345/abcdef ",
            "postgres://admin:pw123@db.internal/app ",
            "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3OCJ9.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c"
        );
        let res = scrub_with_context(sample, Some("alice"), Some("MyWorkbox"));
        assert!(!res.text.contains("/home/alice"));
        assert!(!res.text.contains("/Users/alice"));
        assert!(!res.text.contains("C:\\Users\\alice"));
        assert!(!res.text.contains("192.168.1.42"));
        assert!(!res.text.contains("fe80::1"));
        assert!(!res.text.contains("AA:BB:CC:DD:EE:FF"));
        assert!(!res.text.contains("alice@example.com"));
        assert!(!res.text.contains("ABC12345678"));
        assert!(!res.text.contains("supersecretvalue123"));
        assert!(!res.text.contains("ghp_1234567890abcdef1234567890"));
        assert!(!res.text.contains("sk-1234567890abcdef1234"));
        assert!(!res.text.contains("webhooks/12345"));
        assert!(!res.text.contains("pw123"));
        assert!(!res.text.contains("eyJhbGciOiJIUzI1NiJ9"));
        // Word-boundary + generic exclusions preserved:
        assert!(res.text.contains("linux"));
        assert!(res.text.contains("MyWorkboxExtra"));
        assert!(res.counts.paths >= 3);
        assert!(res.counts.usernames >= 1);
        assert!(res.counts.hostnames >= 1);
        assert!(res.counts.ips >= 3);
        assert!(res.counts.emails == 1);
        assert!(res.counts.serials == 1);
        assert!(res.counts.tokens >= 5);
    }

    #[test]
    fn clean_text_is_unchanged_with_zero_counts() {
        let input = "Started Recess 0.4.2 on linux (Wayland, PipeWire OK)";
        let res = scrub_with_context(input, Some("alice"), Some("linux"));
        assert_eq!(res.text, input);
        assert_eq!(res.counts, ScrubCounts::default());
    }

    #[test]
    fn preserves_timestamps_and_rust_paths_while_redacting_ipv6() {
        let safe = concat!(
            "[2026-12-23 13:02:11] [INFO] [startup] ok\n",
            "13:02:11 app_started\n",
            "timestamp: 2026-12-23T12:58:44Z\n",
            "0: recess_gui::games::pool_view::tick_physics\n",
            "1: std::io::Error"
        );
        let safe_res = scrub_with_context(safe, Some("alice"), Some("linux"));
        assert_eq!(safe_res.text, safe);
        assert_eq!(safe_res.counts.ips, 0);

        let unsafe_ips =
            "a=fe80::1 b=::1 c=2001:db8::8a2e:370:7334 d=2001:0db8:85a3:0000:0000:8a2e:0370:7334";
        let res = scrub_with_context(unsafe_ips, Some("alice"), Some("linux"));
        assert!(!res.text.contains("fe80::1"));
        assert!(!res.text.contains("::1"));
        assert!(!res.text.contains("2001:db8::8a2e:370:7334"));
        assert!(!res.text.contains("2001:0db8:85a3:0000:0000:8a2e:0370:7334"));
        assert_eq!(res.counts.ips, 4);
    }
}
