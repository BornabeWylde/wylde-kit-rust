//! Canonical Wylde Studio About dialog (`adw::Dialog` with GNOME HIG proportions).

use std::sync::Once;

use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::diagnostics_dialog::DEFAULT_DISCORD_URL;
use crate::icons::{bug_icon_image, discord_icon_image, github_icon_image, globe_icon_image};
use crate::open_uri;

const GPL3_URL: &str = "https://www.gnu.org/licenses/gpl-3.0.html";

const ABOUT_CSS: &str = r#"
button.wylde-about-version {
    border-radius: 9999px;
    padding: 3px 14px;
    min-height: 24px;
    font-weight: 600;
    background-color: alpha(@accent_bg_color, 0.16);
    color: @accent_color;
}
button.wylde-about-version:hover {
    background-color: alpha(@accent_bg_color, 0.24);
}
button.wylde-about-version:active {
    background-color: alpha(@accent_bg_color, 0.32);
}
"#;

static CSS_INIT: Once = Once::new();

/// Declarative metadata for [`present_about_dialog`].
#[derive(Debug, Clone)]
pub struct AboutConfig {
    pub application_name: String,
    pub application_icon: String,
    pub version: String,
    pub github_repo_url: String,
    pub issue_url: String,
    pub discord_url: String,
    pub website_url: Option<String>,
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
            github_repo_url: repo,
            issue_url,
            discord_url: DEFAULT_DISCORD_URL.to_owned(),
            website_url: None,
        }
    }

    /// Set an optional website URL to render the **Website** link row.
    #[must_use]
    pub fn with_website(mut self, website_url: impl Into<String>) -> Self {
        self.website_url = Some(website_url.into());
        self
    }
}

/// Present the canonical Wylde Studio About dialog.
pub fn present_about_dialog(parent: &impl IsA<gtk4::Widget>, config: &AboutConfig) {
    ensure_about_css();

    let dialog = adw::Dialog::builder()
        .title(format!("About {}", config.application_name))
        .content_width(380)
        .width_request(340)
        .height_request(280)
        .build();

    let toast_overlay = adw::ToastOverlay::new();
    let nav_view = adw::NavigationView::new();

    let main_page = build_main_page(config, &nav_view, &toast_overlay);
    let legal_page = build_legal_page();

    nav_view.add(&main_page);
    nav_view.add(&legal_page);

    toast_overlay.set_child(Some(&nav_view));
    dialog.set_child(Some(&toast_overlay));
    let root_win = parent.root().and_downcast::<gtk4::Window>();
    let parent_fits = root_win
        .as_ref()
        .is_some_and(|w| w.width() >= 420 && w.height() >= 560);
    if parent_fits {
        dialog.present(Some(parent));
    } else {
        dialog.present(None::<&gtk4::Widget>);
    }
}

fn ensure_about_css() {
    CSS_INIT.call_once(|| {
        if let Some(display) = gtk4::gdk::Display::default() {
            let provider = gtk4::CssProvider::new();
            provider.load_from_string(ABOUT_CSS);
            gtk4::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
    });
}

fn build_main_page(
    config: &AboutConfig,
    nav_view: &adw::NavigationView,
    toast_overlay: &adw::ToastOverlay,
) -> adw::NavigationPage {
    let header = adw::HeaderBar::builder().show_title(false).build();

    let hero = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(0)
        .margin_top(4)
        .margin_bottom(24)
        .margin_start(20)
        .margin_end(20)
        .build();

    let icon = gtk4::Image::builder()
        .icon_name(&config.application_icon)
        .pixel_size(96)
        .css_classes(["icon-dropshadow"])
        .accessible_role(gtk4::AccessibleRole::Presentation)
        .build();
    hero.append(&icon);

    let name_label = gtk4::Label::builder()
        .label(&config.application_name)
        .css_classes(["title-1"])
        .wrap(true)
        .justify(gtk4::Justification::Center)
        .margin_top(12)
        .build();
    hero.append(&name_label);

    let dev_label = gtk4::Label::builder()
        .label("CJ Page (Bornabe Wylde)")
        .css_classes(["dimmed"])
        .wrap(true)
        .justify(gtk4::Justification::Center)
        .margin_top(4)
        .build();
    hero.append(&dev_label);

    let version_btn = gtk4::Button::builder()
        .label(&config.version)
        .halign(gtk4::Align::Center)
        .css_classes(["flat", "wylde-about-version"])
        .tooltip_text("Copy version")
        .margin_top(12)
        .margin_bottom(24)
        .build();
    let version_to_copy = config.version.clone();
    version_btn.connect_clicked(glib::clone!(
        #[weak]
        toast_overlay,
        move |btn| {
            btn.clipboard().set_text(&version_to_copy);
            toast_overlay.add_toast(
                adw::Toast::builder()
                    .title("Copied version to clipboard")
                    .timeout(2)
                    .build(),
            );
        }
    ));
    hero.append(&version_btn);

    let links_group = adw::PreferencesGroup::new();
    links_group.add(&link_row(
        "Discord Community",
        Some("Support, Feedback & Updates"),
        discord_icon_image(),
        config.discord_url.clone(),
    ));
    links_group.add(&link_row(
        "GitHub Repository",
        Some("Source Code & Releases"),
        github_icon_image(),
        config.github_repo_url.clone(),
    ));
    links_group.add(&link_row(
        "Report an Issue",
        Some("Bug Reports & Feature Requests"),
        bug_icon_image(),
        config.issue_url.clone(),
    ));
    if let Some(website) = config
        .website_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        links_group.add(&link_row(
            "Website",
            Some("Project Homepage"),
            globe_icon_image(),
            website.to_owned(),
        ));
    }
    hero.append(&links_group);

    let legal_group = adw::PreferencesGroup::builder().margin_top(12).build();
    let legal_row = plain_action_row("Legal", None);
    legal_row.set_activatable(true);
    let next_icon = gtk4::Image::from_icon_name("go-next-symbolic");
    next_icon.set_valign(gtk4::Align::Center);
    next_icon.add_css_class("dimmed");
    legal_row.add_suffix(&next_icon);
    legal_row.connect_activated(glib::clone!(
        #[weak]
        nav_view,
        move |_| {
            nav_view.push_by_tag("legal");
        }
    ));
    legal_group.add(&legal_row);
    hero.append(&legal_group);

    let clamp = adw::Clamp::builder().maximum_size(400).child(&hero).build();
    let scroll = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .propagate_natural_height(true)
        .child(&clamp)
        .build();

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&scroll));

    adw::NavigationPage::builder()
        .tag("main")
        .title(&config.application_name)
        .child(&toolbar)
        .build()
}

fn build_legal_page() -> adw::NavigationPage {
    let header = adw::HeaderBar::new();

    let body = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(16)
        .margin_top(16)
        .margin_bottom(24)
        .margin_start(20)
        .margin_end(20)
        .build();

    let copyright_label = gtk4::Label::builder()
        .label("Copyright © 2026 CJ Page (Bornabe Wylde)")
        .css_classes(["heading"])
        .wrap(true)
        .xalign(0.0)
        .build();
    body.append(&copyright_label);

    let summary_label = gtk4::Label::builder()
        .label(
            "This application comes with absolutely no warranty. \
             See the GNU General Public License, version 3 or later, for details.",
        )
        .wrap(true)
        .xalign(0.0)
        .build();
    body.append(&summary_label);

    let license_group = adw::PreferencesGroup::new();
    let license_row = plain_action_row("GNU General Public License v3.0", Some("GPL-3.0-or-later"));
    license_row.set_activatable(true);
    let ext_icon = gtk4::Image::from_icon_name("adw-external-link-symbolic");
    ext_icon.set_valign(gtk4::Align::Center);
    ext_icon.add_css_class("dimmed");
    license_row.add_suffix(&ext_icon);
    license_row.connect_activated(|row| {
        open_uri(row, GPL3_URL);
    });
    license_group.add(&license_row);
    body.append(&license_group);

    let privacy_label = gtk4::Label::builder()
        .label("Privacy-first: zero telemetry, analytics, or background phone-home.")
        .wrap(true)
        .xalign(0.0)
        .build();
    body.append(&privacy_label);

    let credit_label = gtk4::Label::builder()
        .label("Built with Rust, GTK4, and Libadwaita in Google Antigravity.")
        .css_classes(["dimmed"])
        .wrap(true)
        .xalign(0.0)
        .build();
    body.append(&credit_label);

    let clamp = adw::Clamp::builder().maximum_size(400).child(&body).build();
    let scroll = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .propagate_natural_height(true)
        .child(&clamp)
        .build();

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&scroll));

    adw::NavigationPage::builder()
        .tag("legal")
        .title("Legal")
        .child(&toolbar)
        .build()
}

fn plain_action_row(title: &str, subtitle: Option<&str>) -> adw::ActionRow {
    let row = adw::ActionRow::new();
    row.set_use_markup(false);
    row.set_title(title);
    if let Some(sub) = subtitle {
        row.set_subtitle(sub);
    }
    row
}

fn link_row(
    title: &str,
    subtitle: Option<&str>,
    prefix_icon: gtk4::Image,
    url: String,
) -> adw::ActionRow {
    let row = plain_action_row(title, subtitle);
    row.set_activatable(true);
    row.add_prefix(&prefix_icon);
    let ext_icon = gtk4::Image::from_icon_name("adw-external-link-symbolic");
    ext_icon.set_valign(gtk4::Align::Center);
    ext_icon.add_css_class("dimmed");
    row.add_suffix(&ext_icon);
    row.connect_activated(move |row| {
        open_uri(row, &url);
    });
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn about_config_gplv3_builds_canonical_urls() {
        let cfg = AboutConfig::gplv3(
            "Demo",
            "io.github.bornabewylde.Demo",
            "0.3.0",
            "https://github.com/BornabeWylde/demo/",
        );
        assert_eq!(cfg.application_name, "Demo");
        assert_eq!(cfg.version, "0.3.0");
        assert_eq!(cfg.github_repo_url, "https://github.com/BornabeWylde/demo/");
        assert_eq!(cfg.issue_url, "https://github.com/BornabeWylde/demo/issues");
        assert_eq!(cfg.discord_url, DEFAULT_DISCORD_URL);
        assert!(cfg.website_url.is_none());
    }

    #[test]
    fn about_config_with_website_sets_optional_url() {
        let cfg = AboutConfig::gplv3(
            "Demo",
            "io.github.bornabewylde.Demo",
            "0.3.0",
            "https://github.com/BornabeWylde/demo",
        )
        .with_website("https://bornabewylde.github.io");
        assert_eq!(
            cfg.website_url.as_deref(),
            Some("https://bornabewylde.github.io")
        );
    }
}
