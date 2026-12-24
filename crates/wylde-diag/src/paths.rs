//! OS-agnostic XDG base directory paths for Wylde applications.

use std::env;
use std::path::PathBuf;

/// Standard directories for a Wylde application identified by its slug.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    pub slug: String,
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub state_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub logs_dir: PathBuf,
}

impl AppPaths {
    /// Resolve XDG-compliant directories for `slug` (for example `"recess"`).
    #[must_use]
    pub fn new(slug: impl Into<String>) -> Self {
        let slug = slug.into();
        let home = home_dir();

        let config_base = env_path("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"));
        let data_base = env_path("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share"));
        let state_base = env_path("XDG_STATE_HOME").unwrap_or_else(|| home.join(".local/state"));
        let cache_base = env_path("XDG_CACHE_HOME").unwrap_or_else(|| home.join(".cache"));

        let state_dir = state_base.join(&slug);
        let logs_dir = state_dir.join("logs");

        Self {
            config_dir: config_base.join(&slug),
            data_dir: data_base.join(&slug),
            state_dir,
            cache_dir: cache_base.join(&slug),
            logs_dir,
            slug,
        }
    }

    /// Path to `last-crash.log` inside `logs_dir`.
    #[must_use]
    pub fn last_crash_path(&self) -> PathBuf {
        self.logs_dir.join("last-crash.log")
    }

    /// Path to the archived crash report inside `logs_dir`.
    #[must_use]
    pub fn archived_crash_path(&self) -> PathBuf {
        self.logs_dir.join("last-crash.prev.log")
    }

    /// Path to a named configuration file inside `config_dir`
    /// (for example `"config.toml"` or `"settings.json"`).
    #[must_use]
    pub fn config_file(&self, file_name: &str) -> PathBuf {
        self.config_dir.join(file_name)
    }

    /// Path to a named persistent state file inside `state_dir`
    /// (for example `"session.json"` or `"window-state.toml"`).
    #[must_use]
    pub fn state_file(&self, file_name: &str) -> PathBuf {
        self.state_dir.join(file_name)
    }

    /// Path to a named log file (for example `"gui.log"` or `"daemon.log"`).
    #[must_use]
    pub fn log_file(&self, file_name: &str) -> PathBuf {
        self.logs_dir.join(file_name)
    }

    /// Path to the rotated `.prev.log` companion for `file_name`.
    #[must_use]
    pub fn previous_log_file(&self, file_name: &str) -> PathBuf {
        let stem = file_name.strip_suffix(".log").unwrap_or(file_name);
        self.logs_dir.join(format!("{stem}.prev.log"))
    }
}

fn env_path(key: &str) -> Option<PathBuf> {
    env::var_os(key)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

fn home_dir() -> PathBuf {
    env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("USERPROFILE")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        })
        .unwrap_or_else(|| PathBuf::from("."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_expected_log_filenames() {
        let paths = AppPaths::new("demo-app");
        assert!(paths.logs_dir.ends_with("demo-app/logs"));
        assert!(paths.log_file("gui.log").ends_with("gui.log"));
        assert!(paths.previous_log_file("gui.log").ends_with("gui.prev.log"));
        assert!(paths.last_crash_path().ends_with("last-crash.log"));
    }

    #[test]
    fn resolves_config_and_state_files() {
        let paths = AppPaths::new("demo-app");
        let config = paths.config_file("config.toml");
        let state = paths.state_file("session.json");

        assert_eq!(config, paths.config_dir.join("config.toml"));
        assert!(config.ends_with("demo-app/config.toml"));
        assert_eq!(state, paths.state_dir.join("session.json"));
        assert!(state.ends_with("demo-app/session.json"));
    }
}
