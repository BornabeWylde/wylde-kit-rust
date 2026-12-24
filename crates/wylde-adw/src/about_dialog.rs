//! Canonical Wylde Studio About dialog.

use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::diagnostics_dialog::DEFAULT_DISCORD_URL;

/// Declarative metadata for [`present_about_dialog`].
#[derive(Debug, Clone)]
pub struct AboutConfig {
    pub application_name: String,
    pub application_icon: String,
    pub version: String,
    pub website: String,
    pub issue_url: String,
    pub support_url: String,
    pub license_type: gtk4::License,
}

impl AboutConfig {
    /// Build a standard GPLv3 Wylde Studio About configuration.
    #[must_use]
    pub fn gplv3(
        application_name: impl Into<String>,
        application_icon: impl Into<String>,
        version: impl Into<String>,
        github_repo_url: impl Into<String>,
    ) -> Self {
        let repo = github_repo_url.into();
        let issue_url = format!("{}/issues", repo.trim_end_matches('/'));
        Self {
            application_name: application_name.into(),
            application_icon: application_icon.into(),
            version: version.into(),
            website: repo,
            issue_url,
            support_url: DEFAULT_DISCORD_URL.to_owned(),
            license_type: gtk4::License::Gpl30,
        }
    }
}

/// Present the canonical Wylde Studio `adw::AboutDialog`.
pub fn present_about_dialog(parent: &impl IsA<gtk4::Widget>, config: &AboutConfig) {
    let dialog = adw::AboutDialog::builder()
        .application_name(&config.application_name)
        .application_icon(&config.application_icon)
        .developer_name("BornabeWylde")
        .version(&config.version)
        .website(&config.website)
        .issue_url(&config.issue_url)
        .support_url(&config.support_url)
        .license_type(config.license_type)
        .build();
    dialog.present(Some(parent));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn about_config_gplv3_builds_canonical_urls() {
        let cfg = AboutConfig::gplv3(
            "Demo",
            "io.github.bornabewylde.Demo",
            "0.2.0",
            "https://github.com/BornabeWylde/demo/",
        );
        assert_eq!(cfg.application_name, "Demo");
        assert_eq!(cfg.version, "0.2.0");
        assert_eq!(cfg.website, "https://github.com/BornabeWylde/demo/");
        assert_eq!(cfg.issue_url, "https://github.com/BornabeWylde/demo/issues");
        assert_eq!(cfg.support_url, DEFAULT_DISCORD_URL);
        assert_eq!(cfg.license_type, gtk4::License::Gpl30);
    }
}
