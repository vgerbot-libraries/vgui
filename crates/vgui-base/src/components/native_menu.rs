//! Platform-neutral menu model and explicit native-popup availability.
//!
//! The locked GPUI revision exposes application menus but no safe transient
//! OS popup API for callback-based items. Therefore popup menus use the
//! self-drawn implementation on every target. Existing GPUI application menus
//! can still be installed through [`install_gpui_app_menus`].

use super::menu::{IntoMenuItems, MenuEntry, MenuItem};
use gpui::App;

/// Availability of transient OS-native popup menus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NativeMenuAvailability {
    /// An OS-native popup backend is available.
    Native,
    /// The menu is rendered by vgui's GPUI popup implementation.
    #[default]
    Fallback,
}

/// A platform-neutral menu description.
#[derive(Clone)]
pub struct NativeMenu {
    title: String,
    items: Vec<MenuItem>,
}

impl NativeMenu {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            items: Vec::new(),
        }
    }

    pub fn items(mut self, items: impl IntoMenuItems) -> Self {
        self.items = items.into_menu_items();
        self
    }

    pub fn action(mut self, label: impl Into<String>, action: impl Fn(&mut App) + 'static) -> Self {
        self.items.push(MenuItem::action(label).on_action(action));
        self
    }

    pub fn checked(
        mut self,
        label: impl Into<String>,
        checked: bool,
        action: impl Fn(&mut App) + 'static,
    ) -> Self {
        self.items
            .push(MenuItem::check(label, checked).on_action(action));
        self
    }

    pub fn separator(mut self) -> Self {
        self.items.push(MenuItem::separator());
        self
    }

    pub fn submenu(mut self, label: impl Into<String>, menu: NativeMenu) -> Self {
        self.items.push(MenuItem::submenu(label, menu.items));
        self
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn menu_items(&self) -> &[MenuItem] {
        &self.items
    }

    /// Transient popup support in this implementation is always self-drawn.
    pub fn availability(&self) -> NativeMenuAvailability {
        NativeMenuAvailability::Fallback
    }

    /// Convert to the menu-bar fallback without changing item semantics.
    pub fn into_entry(self) -> MenuEntry {
        MenuEntry {
            title: self.title,
            items: self.items,
        }
    }
}

/// Handle returned after installing GPUI application menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NativeMenuHandle {
    availability: NativeMenuAvailability,
    application_menus: usize,
}

impl NativeMenuHandle {
    pub fn availability(&self) -> NativeMenuAvailability {
        self.availability
    }

    pub fn application_menus(&self) -> usize {
        self.application_menus
    }

    /// Whether the application-menu installation call was made. This does not
    /// assert that the host desktop provides a visible global menu bar.
    pub fn installation_requested(&self) -> bool {
        true
    }
}

/// Install GPUI application menus through vgui's existing `set_app_menus`
/// wrapper. Must be called inside a reactive render scope.
pub fn install_gpui_app_menus(menus: impl IntoIterator<Item = gpui::Menu>) -> NativeMenuHandle {
    let menus: Vec<_> = menus.into_iter().collect();
    let application_menus = menus.len();
    vgui::set_app_menus(menus);
    NativeMenuHandle {
        availability: NativeMenuAvailability::Fallback,
        application_menus,
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;

    #[test]
    fn neutral_menu_converts_to_fallback_entry() {
        let menu = NativeMenu::new("File")
            .action("New", |_| {})
            .separator()
            .checked("Visible", true, |_| {})
            .submenu("More", NativeMenu::new("More").action("Child", |_| {}));
        assert_eq!(menu.availability(), NativeMenuAvailability::Fallback);
        assert_eq!(menu.menu_items().len(), 4);
        let entry = menu.into_entry();
        assert_eq!(entry.title, "File");
        assert_eq!(entry.items.len(), 4);
    }
}
