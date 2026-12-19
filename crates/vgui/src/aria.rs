//! ARIA helper functions for the `view!` macro.
//!
//! These functions map string values from `role` and `aria:*` attributes to
//! the corresponding AccessKit enums.

use gpui::accesskit::{AutoComplete, HasPopup, Role, Toggled};

/// Resolve a WAI-ARIA role to the corresponding AccessKit role.
///
/// Unknown roles and `none`/`presentation` produce `None`; GPUI filters
/// generic containers out of its accessibility tree and rejects them in
/// `StatefulInteractiveElement::role`.
#[doc(hidden)]
pub fn __resolve_aria_role(s: &str) -> Option<Role> {
    Some(match s {
        "button" => Role::Button,
        "link" => Role::Link,
        "checkbox" => Role::CheckBox,
        "radio" => Role::RadioButton,
        "switch" => Role::Switch,
        "textbox" => Role::TextInput,
        "searchbox" => Role::SearchInput,
        "slider" => Role::Slider,
        "spinbutton" => Role::SpinButton,
        "combobox" => Role::ComboBox,
        "listbox" => Role::ListBox,
        "option" => Role::ListBoxOption,
        "menu" => Role::Menu,
        "menubar" => Role::MenuBar,
        "menuitem" => Role::MenuItem,
        "menuitemcheckbox" => Role::MenuItemCheckBox,
        "menuitemradio" => Role::MenuItemRadio,
        "tab" => Role::Tab,
        "tablist" => Role::TabList,
        "tabpanel" => Role::TabPanel,
        "tree" => Role::Tree,
        "treeitem" => Role::TreeItem,
        "group" => Role::Group,
        "toolbar" => Role::Toolbar,
        "list" => Role::List,
        "listitem" => Role::ListItem,
        "grid" => Role::Grid,
        "gridcell" => Role::Cell,
        "cell" => Role::Cell,
        "row" => Role::Row,
        "rowgroup" => Role::RowGroup,
        "radiogroup" => Role::RadioGroup,
        "rowheader" => Role::RowHeader,
        "columnheader" => Role::ColumnHeader,
        "table" => Role::Table,
        "heading" => Role::Heading,
        "img" | "image" => Role::Image,
        "separator" => Role::Splitter,
        "progressbar" => Role::ProgressIndicator,
        "scrollbar" => Role::ScrollBar,
        "alert" => Role::Alert,
        "alertdialog" => Role::AlertDialog,
        "dialog" => Role::Dialog,
        "status" => Role::Status,
        "marquee" => Role::Marquee,
        "timer" => Role::Timer,
        "tooltip" => Role::Tooltip,
        "application" => Role::Application,
        "document" => Role::Document,
        "region" => Role::Region,
        "navigation" => Role::Navigation,
        "article" => Role::Article,
        "main" => Role::Main,
        "header" => Role::Header,
        "footer" => Role::Footer,
        "form" => Role::Form,
        "complementary" => Role::Complementary,
        "contentinfo" => Role::ContentInfo,
        "figure" => Role::Figure,
        "math" => Role::Math,
        "note" => Role::Note,
        "definition" => Role::Definition,
        "term" => Role::Term,
        "log" => Role::Log,
        "banner" => Role::Banner,
        "directory" => Role::List,
        "none" | "presentation" => return None,
        _ => return None,
    })
}

/// Resolve a string to accesskit::Toggled.
#[doc(hidden)]
pub fn __resolve_toggled(s: &str) -> Toggled {
    match s {
        "true" => Toggled::True,
        "mixed" => Toggled::Mixed,
        _ => Toggled::False,
    }
}

/// Resolve a string to accesskit::AutoComplete.
#[doc(hidden)]
pub fn __resolve_autocomplete(s: &str) -> Option<AutoComplete> {
    match s {
        "inline" => Some(AutoComplete::Inline),
        "list" => Some(AutoComplete::List),
        "both" => Some(AutoComplete::Both),
        "none" | _ => None,
    }
}

/// Resolve a string to accesskit::HasPopup.
#[doc(hidden)]
pub fn __resolve_has_popup(s: &str) -> Option<HasPopup> {
    match s {
        "menu" | "true" => Some(HasPopup::Menu),
        "listbox" => Some(HasPopup::Listbox),
        "tree" => Some(HasPopup::Tree),
        "grid" => Some(HasPopup::Grid),
        "dialog" => Some(HasPopup::Dialog),
        "false" | _ => None,
    }
}

/// Resolve an ARIA invalid value. `"false"` and unknown values clear the state.
#[doc(hidden)]
pub fn __resolve_invalid(s: &str) -> Option<gpui::accesskit::Invalid> {
    match s {
        "true" => Some(gpui::accesskit::Invalid::True),
        "grammar" => Some(gpui::accesskit::Invalid::Grammar),
        "spelling" => Some(gpui::accesskit::Invalid::Spelling),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_common_roles() {
        assert_eq!(__resolve_aria_role("button"), Some(Role::Button));
        assert_eq!(__resolve_aria_role("link"), Some(Role::Link));
        assert_eq!(__resolve_aria_role("checkbox"), Some(Role::CheckBox));
        assert_eq!(__resolve_aria_role("navigation"), Some(Role::Navigation));
        assert_eq!(__resolve_aria_role("listbox"), Some(Role::ListBox));
        assert_eq!(__resolve_aria_role("option"), Some(Role::ListBoxOption));
        assert_eq!(__resolve_aria_role("gridcell"), Some(Role::Cell));
        assert_eq!(__resolve_aria_role("rowgroup"), Some(Role::RowGroup));
        assert_eq!(__resolve_aria_role("radiogroup"), Some(Role::RadioGroup));
    }

    #[test]
    fn resolve_unknown_or_presentational_role_as_none() {
        assert_eq!(__resolve_aria_role("nonexistent"), None);
        assert_eq!(__resolve_aria_role("none"), None);
        assert_eq!(__resolve_aria_role("presentation"), None);
    }

    #[test]
    fn resolve_popup_and_autocomplete() {
        assert_eq!(__resolve_has_popup("menu"), Some(HasPopup::Menu));
        assert_eq!(__resolve_has_popup("dialog"), Some(HasPopup::Dialog));
        assert_eq!(__resolve_has_popup("false"), None);
        assert_eq!(__resolve_autocomplete("both"), Some(AutoComplete::Both));
        assert_eq!(__resolve_autocomplete("none"), None);
        assert_eq!(__resolve_autocomplete("invalid"), None);
    }

    #[test]
    fn resolve_toggled() {
        assert_eq!(__resolve_toggled("true"), Toggled::True);
        assert_eq!(__resolve_toggled("mixed"), Toggled::Mixed);
        assert_eq!(__resolve_toggled("false"), Toggled::False);
    }
}
