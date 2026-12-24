//! Declarative Keyboard Shortcuts dialog (`Ctrl+?` / `F1`).

use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

/// Single keyboard shortcut row.
#[derive(Debug, Clone)]
pub struct ShortcutItem {
    pub title: String,
    pub subtitle: Option<String>,
    pub accelerator: String,
}

impl ShortcutItem {
    /// Create a shortcut item without a subtitle.
    #[must_use]
    pub fn new(title: impl Into<String>, accelerator: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            accelerator: accelerator.into(),
        }
    }

    /// Attach an explanatory subtitle to this shortcut item.
    #[must_use]
    pub fn with_subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }
}

/// Logical group of keyboard shortcuts.
#[derive(Debug, Clone)]
pub struct ShortcutGroup {
    pub title: String,
    pub items: Vec<ShortcutItem>,
}

/// Present the canonical Wylde Studio Keyboard Shortcuts dialog.
pub fn present_shortcuts_dialog(parent: &impl IsA<gtk4::Widget>, groups: &[ShortcutGroup]) {
    let dialog = adw::Dialog::builder()
        .title("Keyboard Shortcuts")
        .content_width(480)
        .content_height(460)
        .width_request(360)
        .height_request(300)
        .build();

    let header = adw::HeaderBar::new();
    let page = adw::PreferencesPage::new();

    for group in groups {
        let adw_group = adw::PreferencesGroup::builder()
            .title(glib::markup_escape_text(&group.title))
            .build();
        for item in &group.items {
            let row = adw::ActionRow::new();
            row.set_use_markup(false);
            row.set_title(&item.title);
            if let Some(sub) = &item.subtitle {
                row.set_subtitle(sub);
            }
            let label = gtk4::ShortcutLabel::builder()
                .accelerator(&item.accelerator)
                .valign(gtk4::Align::Center)
                .build();
            row.add_suffix(&label);
            adw_group.add(&row);
        }
        page.add(&adw_group);
    }

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&page));
    dialog.set_child(Some(&toolbar));
    dialog.present(Some(parent));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_item_builders() {
        let plain = ShortcutItem::new("Logs & Diagnostics", "<Control><Shift>l");
        assert_eq!(plain.title, "Logs & Diagnostics");
        assert!(plain.subtitle.is_none());
        assert_eq!(plain.accelerator, "<Control><Shift>l");

        let with_sub = ShortcutItem::new("Shortcuts", "<Control>question").with_subtitle("Also F1");
        assert_eq!(with_sub.subtitle.as_deref(), Some("Also F1"));
    }
}
