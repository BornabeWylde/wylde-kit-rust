//! Embedded official symbolic SVG icons for GitHub, Discord, Bug Report, and Website.
//!
//! Cached once atomically under `$XDG_CACHE_HOME/wyldekit-rust/icons/` so GTK loads
//! them as theme-aware symbolic icons that recolor cleanly in Light & Dark modes.

use gtk4::prelude::*;
use gtk4::{gio, glib};
use wylde_diag::{AppPaths, write_atomic};

const DISCORD_SYMBOLIC_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24">
  <path fill="#bebebe" d="M20.317 4.37a19.791 19.791 0 0 0-4.885-1.515.074.074 0 0 0-.079.037c-.21.375-.444.864-.608 1.25a18.27 18.27 0 0 0-5.487 0 12.64 12.64 0 0 0-.617-1.25.077.077 0 0 0-.079-.037A19.736 19.736 0 0 0 3.677 4.37a.07.07 0 0 0-.032.027C.533 9.046-.32 13.58.099 18.057a.082.082 0 0 0 .031.057 19.9 19.9 0 0 0 5.993 3.03.078.078 0 0 0 .084-.028 14.09 14.09 0 0 0 1.226-1.994.076.076 0 0 0-.041-.106 13.107 13.107 0 0 1-1.872-.892.077.077 0 0 1-.008-.128 10.2 10.2 0 0 0 .372-.292.074.074 0 0 1 .077-.01c3.928 1.793 8.18 1.793 12.062 0a.074.074 0 0 1 .078.01c.12.098.246.198.373.292a.077.077 0 0 1-.006.127 12.299 12.299 0 0 1-1.873.892.077.077 0 0 0-.041.107c.36.698.772 1.362 1.225 1.993a.076.076 0 0 0 .084.028 19.839 19.839 0 0 0 6.002-3.03.077.077 0 0 0 .032-.054c.5-5.177-.838-9.674-3.549-13.66a.061.061 0 0 0-.031-.028ZM8.02 15.33c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.956-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.956 2.418-2.157 2.418Zm7.975 0c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.955-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.946 2.418-2.157 2.418Z"/>
</svg>"##;

const GITHUB_SYMBOLIC_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24">
  <path fill="#bebebe" d="M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12"/>
</svg>"##;

const BUG_SYMBOLIC_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16">
  <path fill="#bebebe" d="M5.5 1.2a.6.6 0 0 0-.42 1.02l.9.9A2.5 2.5 0 0 0 5.5 4.6V5H4a1 1 0 0 0-1 1v.5H1.6a.6.6 0 0 0 0 1.2H3v1.6H1.6a.6.6 0 0 0 0 1.2H3v.5a5 5 0 0 0 10 0v-.5h1.4a.6.6 0 0 0 0-1.2H13V7.7h1.4a.6.6 0 0 0 0-1.2H13V6a1 1 0 0 0-1-1h-1.5v-.4a2.5 2.5 0 0 0-.48-1.48l.9-.9a.6.6 0 1 0-.84-.84l-.95.95a2.5 2.5 0 0 0-2.26 0l-.95-.95a.6.6 0 0 0-.42-.18ZM7.4 7h1.2v6.1a3.8 3.8 0 0 1-1.2 0V7Zm-3.2 0h2v5.65A3.8 3.8 0 0 1 4.2 9.5V7Zm7.6 0v2.5a3.8 3.8 0 0 1-2 3.15V7h2Z"/>
</svg>"##;

const GLOBE_SYMBOLIC_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16">
  <path fill="#bebebe" fill-rule="evenodd" d="M8 1a7 7 0 1 0 0 14A7 7 0 0 0 8 1ZM6.3 2.52A5.52 5.52 0 0 0 2.67 7.2H5c.1-1.88.58-3.57 1.3-4.68Zm.1 4.68h3.2c-.12-1.85-.66-3.36-1.35-4.18A.35.35 0 0 0 8 2.9a.35.35 0 0 0-.25.12C7.06 3.84 6.52 5.35 6.4 7.2ZM9.7 2.52c.72 1.11 1.2 2.8 1.3 4.68h2.33A5.52 5.52 0 0 0 9.7 2.52ZM2.67 8.8A5.52 5.52 0 0 0 6.3 13.48C5.58 12.37 5.1 10.68 5 8.8H2.67Zm3.73 0c.12 1.85.66 3.36 1.35 4.18a.35.35 0 0 0 .5 0c.69-.82 1.23-2.33 1.35-4.18H6.4Zm4.6 0c-.1 1.88-.58 3.57-1.3 4.68a5.52 5.52 0 0 0 3.63-4.68H11Z"/>
</svg>"##;

/// Build a flat symbolic icon button for Discord, falling back to a standard
/// GNOME symbolic icon if writing the cache SVG fails.
#[must_use]
pub fn discord_icon_button(tooltip: &str) -> gtk4::Button {
    symbolic_brand_button(
        "wylde-discord-symbolic.svg",
        DISCORD_SYMBOLIC_SVG,
        "user-available-symbolic",
        tooltip,
    )
}

/// Build a flat symbolic icon button for GitHub, falling back to a standard
/// GNOME symbolic icon if writing the cache SVG fails.
#[must_use]
pub fn github_icon_button(tooltip: &str) -> gtk4::Button {
    symbolic_brand_button(
        "wylde-github-symbolic.svg",
        GITHUB_SYMBOLIC_SVG,
        "system-software-install-symbolic",
        tooltip,
    )
}

/// Build a 16px symbolic [`gtk4::Image`] for GitHub.
#[must_use]
pub fn github_icon_image() -> gtk4::Image {
    symbolic_brand_image(
        "wylde-github-symbolic.svg",
        GITHUB_SYMBOLIC_SVG,
        "system-software-install-symbolic",
    )
}

/// Build a 16px symbolic [`gtk4::Image`] for Discord.
#[must_use]
pub fn discord_icon_image() -> gtk4::Image {
    symbolic_brand_image(
        "wylde-discord-symbolic.svg",
        DISCORD_SYMBOLIC_SVG,
        "user-available-symbolic",
    )
}

/// Build a 16px symbolic [`gtk4::Image`] for Report an Issue / Bug.
#[must_use]
pub fn bug_icon_image() -> gtk4::Image {
    symbolic_brand_image(
        "wylde-bug-symbolic.svg",
        BUG_SYMBOLIC_SVG,
        "dialog-warning-symbolic",
    )
}

/// Build a 16px symbolic [`gtk4::Image`] for Website / Globe.
#[must_use]
pub fn globe_icon_image() -> gtk4::Image {
    symbolic_brand_image(
        "wylde-globe-symbolic.svg",
        GLOBE_SYMBOLIC_SVG,
        "web-browser-symbolic",
    )
}

fn symbolic_brand_button(
    file_name: &'static str,
    svg: &'static str,
    fallback_icon_name: &str,
    tooltip: &str,
) -> gtk4::Button {
    let img = symbolic_brand_image(file_name, svg, fallback_icon_name);
    let btn = gtk4::Button::builder()
        .css_classes(["flat", "circular"])
        .focus_on_click(false)
        .tooltip_text(tooltip)
        .valign(gtk4::Align::Center)
        .child(&img)
        .build();
    btn.update_property(&[gtk4::accessible::Property::Label(tooltip)]);
    btn
}

fn symbolic_brand_image(
    file_name: &'static str,
    svg: &'static str,
    fallback_icon_name: &str,
) -> gtk4::Image {
    let img = gtk4::Image::from_icon_name(fallback_icon_name);
    img.set_pixel_size(16);
    img.set_valign(gtk4::Align::Center);

    glib::MainContext::default().spawn_local(glib::clone!(
        #[weak]
        img,
        async move {
            let res = gio::spawn_blocking(move || {
                let icon_path = AppPaths::new("wyldekit-rust")
                    .cache_dir
                    .join("icons")
                    .join(file_name);
                if !icon_path.is_file() {
                    let _ = write_atomic(&icon_path, svg.as_bytes());
                }
                icon_path.is_file().then_some(icon_path)
            })
            .await;
            if let Ok(Some(icon_path)) = res {
                let file = gio::File::for_path(&icon_path);
                let paintable = gtk4::IconPaintable::for_file(&file, 16, 1);
                img.set_paintable(Some(&paintable));
            }
        }
    ));

    img
}
