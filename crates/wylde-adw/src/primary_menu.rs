//! Canonical 3-dot Primary Menu for Wylde Studio GTK4 / Libadwaita apps.

use gtk4::gio;
use gtk4::prelude::*;

/// Build the canonical [`gio::Menu`] model for a Wylde Studio Primary Menu.
///
/// Section order:
/// 1. Each non-empty section from `extra_top_sections`
/// 2. Standard Studio section (`Preferences…`, `Logs & Diagnostics…`,
///    `Keyboard Shortcuts…`, `About <app_name>`)
/// 3. Separated `Quit` section
#[must_use]
pub fn build_primary_menu_model(app_name: &str, extra_top_sections: &[gio::Menu]) -> gio::Menu {
    let root = gio::Menu::new();

    for section in extra_top_sections {
        if section.n_items() > 0 {
            root.append_section(None, section);
        }
    }

    let studio_section = gio::Menu::new();
    studio_section.append(Some("Preferences…"), Some("win.preferences"));
    studio_section.append(Some("Logs & Diagnostics…"), Some("win.diagnostics"));
    studio_section.append(Some("Keyboard Shortcuts…"), Some("win.shortcuts"));
    studio_section.append(Some(&format!("About {app_name}")), Some("win.about"));
    root.append_section(None, &studio_section);

    let quit_section = gio::Menu::new();
    quit_section.append(Some("Quit"), Some("win.quit"));
    root.append_section(None, &quit_section);

    root
}

/// Build the canonical 3-dot [`gtk4::MenuButton`] with `F10` primary-menu
/// activation (`primary(true)`), tooltip, and accessible label.
#[must_use]
pub fn build_primary_menu_button(
    app_name: &str,
    extra_top_sections: &[gio::Menu],
) -> gtk4::MenuButton {
    let menu = build_primary_menu_model(app_name, extra_top_sections);
    let btn = gtk4::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .tooltip_text("Main Menu")
        .menu_model(&menu)
        .primary(true)
        .build();
    btn.update_property(&[gtk4::accessible::Property::Label("Main Menu")]);
    btn
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section_items(menu: &gio::Menu, section_idx: i32) -> Vec<(String, String)> {
        let link = menu
            .item_link(section_idx, gio::MENU_LINK_SECTION)
            .expect("section link should exist");
        (0..link.n_items())
            .map(|i| {
                let label = link
                    .item_attribute_value(i, gio::MENU_ATTRIBUTE_LABEL, None)
                    .and_then(|v| v.str().map(str::to_owned))
                    .unwrap_or_default();
                let action = link
                    .item_attribute_value(i, gio::MENU_ATTRIBUTE_ACTION, None)
                    .and_then(|v| v.str().map(str::to_owned))
                    .unwrap_or_default();
                (label, action)
            })
            .collect()
    }

    #[test]
    fn default_menu_has_canonical_studio_and_quit_sections() {
        let menu = build_primary_menu_model("DemoApp", &[]);
        assert_eq!(menu.n_items(), 2);

        assert_eq!(
            section_items(&menu, 0),
            vec![
                ("Preferences…".to_owned(), "win.preferences".to_owned()),
                (
                    "Logs & Diagnostics…".to_owned(),
                    "win.diagnostics".to_owned()
                ),
                ("Keyboard Shortcuts…".to_owned(), "win.shortcuts".to_owned()),
                ("About DemoApp".to_owned(), "win.about".to_owned()),
            ]
        );
        assert_eq!(
            section_items(&menu, 1),
            vec![("Quit".to_owned(), "win.quit".to_owned())]
        );
    }

    #[test]
    fn skips_empty_extra_sections_and_places_populated_ones_first() {
        let empty = gio::Menu::new();
        let top = gio::Menu::new();
        top.append(Some("Open File…"), Some("win.open"));

        let menu = build_primary_menu_model("HexWave", &[empty, top]);
        assert_eq!(menu.n_items(), 3);
        assert_eq!(
            section_items(&menu, 0),
            vec![("Open File…".to_owned(), "win.open".to_owned())]
        );
        assert_eq!(
            section_items(&menu, 1)[3],
            ("About HexWave".to_owned(), "win.about".to_owned())
        );
        assert_eq!(
            section_items(&menu, 2),
            vec![("Quit".to_owned(), "win.quit".to_owned())]
        );
    }
}
