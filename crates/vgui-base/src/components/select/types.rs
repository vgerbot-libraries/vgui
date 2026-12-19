//! Data types, renderer aliases, style slots and props for the headless select.

use std::rc::Rc;

use gpui::{AnyElement, App, ElementId, IntoElement, Pixels, SharedString};
use vgui::Css;

use crate::state_style::StateStyles;

/// Selection change callback; `None` represents clearing.
pub type ChangeHandler<V> = Rc<dyn Fn(Option<V>, &mut App)>;
/// Multi-selection change callback with the complete controlled value.
pub type MultiChangeHandler<V> = Rc<dyn Fn(Vec<V>, &mut App)>;
/// Called when the search query changes.
pub type QueryChangeHandler = Rc<dyn Fn(&str, &mut App)>;
/// Called when the user retries a failed option load.
pub type RetryHandler = Rc<dyn Fn(&mut App)>;
/// Called when the popup dismisses without a new selection.
pub type DismissHandler = Rc<dyn Fn(&mut App)>;
/// Group-header style factory.
pub type HeaderStyle = Rc<dyn Fn() -> Css>;
/// Option-row style factory for `(item, selected, highlighted)`.
pub type ItemStyle<V> = Rc<dyn Fn(&SelectItem<V>, bool, bool) -> Css>;
/// Selected-row indicator factory.
pub type IndicatorRenderer = Rc<dyn Fn(bool) -> AnyElement>;
/// Case-insensitive (by default) option filter. Receives the normalized
/// lowercase query.
pub type Matcher<V> = Rc<dyn Fn(&SelectItem<V>, &str) -> bool>;
/// Custom option content. Arguments: `(item, selected, highlighted)`.
pub type RowRenderer<V> = Rc<dyn Fn(&SelectItem<V>, bool, bool) -> AnyElement>;
/// Custom empty-state content.
pub type EmptyRenderer = Rc<dyn Fn() -> AnyElement>;

/// Asynchronous option loading state supplied by the host.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SelectLoadState {
    #[default]
    Ready,
    Loading,
    Error(SharedString),
}

/// One selectable value.
pub struct SelectItem<V> {
    pub(crate) title: String,
    pub(crate) value: V,
    pub(crate) disabled: bool,
    pub(crate) display_title: Option<Rc<dyn Fn() -> AnyElement>>,
}

impl<V> SelectItem<V> {
    pub fn new(title: impl Into<String>, value: V) -> Self {
        Self {
            title: title.into(),
            value,
            disabled: false,
            display_title: None,
        }
    }

    /// Disabled options may receive the keyboard highlight but cannot be confirmed.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Override the content shown in the trigger for this option.
    pub fn display_title<E>(mut self, renderer: impl Fn() -> E + 'static) -> Self
    where
        E: IntoElement + 'static,
    {
        self.display_title = Some(Rc::new(move || renderer().into_any_element()));
        self
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn value(&self) -> &V {
        &self.value
    }

    pub fn is_disabled(&self) -> bool {
        self.disabled
    }
}

/// A titled group of options. Empty groups are hidden while filtering.
pub struct SelectGroup<V> {
    pub(crate) title: String,
    pub(crate) items: Vec<SelectItem<V>>,
}

impl<V> SelectGroup<V> {
    pub fn new(title: impl Into<String>, items: Vec<SelectItem<V>>) -> Self {
        Self {
            title: title.into(),
            items,
        }
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn items(&self) -> &[SelectItem<V>] {
        &self.items
    }
}

/// Flat or grouped select data.
pub enum SelectItems<V> {
    Flat(Vec<SelectItem<V>>),
    Grouped(Vec<SelectGroup<V>>),
}

impl<V> SelectItems<V> {
    pub fn flat(items: Vec<SelectItem<V>>) -> Self {
        Self::Flat(items)
    }

    pub fn grouped(groups: Vec<SelectGroup<V>>) -> Self {
        Self::Grouped(groups)
    }

    pub(crate) fn get(&self, index: usize) -> Option<&SelectItem<V>> {
        match self {
            Self::Flat(items) => items.get(index),
            Self::Grouped(groups) => {
                let mut remaining = index;
                for group in groups {
                    if remaining < group.items.len() {
                        return group.items.get(remaining);
                    }
                    remaining -= group.items.len();
                }
                None
            }
        }
    }

    pub(crate) fn position(&self, value: &V) -> Option<usize>
    where
        V: PartialEq,
    {
        match self {
            Self::Flat(items) => items.iter().position(|item| &item.value == value),
            Self::Grouped(groups) => {
                let mut base = 0;
                for group in groups {
                    if let Some(index) = group.items.iter().position(|item| &item.value == value) {
                        return Some(base + index);
                    }
                    base += group.items.len();
                }
                None
            }
        }
    }
}

impl<V> From<Vec<SelectItem<V>>> for SelectItems<V> {
    fn from(items: Vec<SelectItem<V>>) -> Self {
        Self::Flat(items)
    }
}

impl<V> From<Vec<SelectGroup<V>>> for SelectItems<V> {
    fn from(groups: Vec<SelectGroup<V>>) -> Self {
        Self::Grouped(groups)
    }
}

/// A visible list row: either a group header or an option's global index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum VisibleRow {
    Header(String),
    Item(usize),
}

fn empty_css() -> Css {
    Css::new(|_| {})
}

/// Presentation slots for the headless select.
///
/// The base crate supplies structure, events and aria only. Every color,
/// radius, font metric, row height and padding value is injected here by the
/// style layer.
pub struct SelectStyles<V> {
    /// Trigger states: base resting style, `selected` while the popup is
    /// open, `focus` for the focus ring, and `disabled` last.
    pub trigger: StateStyles,
    /// Title text when a value is selected (and the control is enabled).
    pub title: Css,
    /// Title text for the placeholder or a disabled control.
    pub title_muted: Css,
    /// Popup surface (background, border, radius, padding).
    pub menu: Css,
    /// Wrapper around the search input and its icon.
    pub search_box: Css,
    /// The search text input itself.
    pub search_input: Css,
    /// Group-header row; called once per visible header.
    pub header: HeaderStyle,
    /// Option row style for `(item, selected, highlighted)`. The outer row
    /// keeps sizing, events and accessibility; the returned Css supplies
    /// colors, font metrics, padding and disabled treatment.
    pub item: ItemStyle<V>,
    /// Default empty-state content style.
    pub empty: Css,
    /// Wrapper around the clear icon.
    pub clear: Css,
    /// Fully positioned search icon element.
    pub search_icon: Option<AnyElement>,
    /// Trailing icon when a value cannot be cleared.
    pub chevron: Option<AnyElement>,
    /// Icon inside the clear affordance.
    pub clear_icon: Option<AnyElement>,
    /// Selected-row indicator; receives `selected` and may return a spacer.
    pub indicator: IndicatorRenderer,
}

impl<V> Default for SelectStyles<V> {
    fn default() -> Self {
        Self {
            trigger: StateStyles::default(),
            title: empty_css(),
            title_muted: empty_css(),
            menu: empty_css(),
            search_box: empty_css(),
            search_input: empty_css(),
            header: Rc::new(empty_css),
            item: Rc::new(|_, _, _| empty_css()),
            empty: empty_css(),
            clear: empty_css(),
            search_icon: None,
            chevron: None,
            clear_icon: None,
            indicator: Rc::new(|_| gpui::div().into_any_element()),
        }
    }
}

/// Props for the headless select.
///
/// The committed value is controlled by the caller. Search text, popup
/// visibility and the keyboard cursor are local signals; confirming an option
/// publishes a new value and dismissing never changes the committed value.
pub struct SelectProps<V> {
    pub items: SelectItems<V>,
    pub value: Option<V>,
    pub on_change: ChangeHandler<V>,
    pub on_dismiss: Option<DismissHandler>,
    pub id: Option<ElementId>,
    pub searchable: bool,
    pub search_placeholder: SharedString,
    pub placeholder: SharedString,
    pub accessibility_label: Option<SharedString>,
    pub menu_width: Option<Pixels>,
    pub menu_max_h: Pixels,
    /// Width used until the trigger's measured bounds are available.
    pub fallback_menu_width: Pixels,
    /// Gap between the trigger bottom and the popup top.
    pub popup_offset: Pixels,
    /// Height contributed by the optional search row, used for popup bounds.
    pub search_row_height: Pixels,
    pub title_prefix: Option<String>,
    pub clearable: bool,
    pub disabled: bool,
    pub matcher: Option<Matcher<V>>,
    pub render_item: Option<RowRenderer<V>>,
    pub empty: Option<EmptyRenderer>,
    pub styles: SelectStyles<V>,
}

/// Additional presentation slots used by [`super::multi_select`].
pub struct MultiSelectStyles<V> {
    pub select: SelectStyles<V>,
    /// Chip layout for every committed value.
    pub chip: Css,
    pub chip_label: Css,
    /// The remove affordance inside a chip.
    pub chip_remove: Css,
    pub chips: Css,
    /// Loading and error footer rows.
    pub status: Css,
    pub error: Css,
    pub retry: Css,
    /// Applied to unselected options when the selection limit is reached.
    pub unavailable: Css,
    /// Icon factory inside each chip's remove affordance.
    pub remove_icon: Option<Rc<dyn Fn() -> AnyElement>>,
}

impl<V> Default for MultiSelectStyles<V> {
    fn default() -> Self {
        Self {
            select: SelectStyles::default(),
            chip: empty_css(),
            chip_label: empty_css(),
            chip_remove: empty_css(),
            chips: empty_css(),
            status: empty_css(),
            error: empty_css(),
            retry: empty_css(),
            unavailable: Css::new(|style| style.opacity = Some(0.45)),
            remove_icon: None,
        }
    }
}

/// Custom chip content. The outer chip owns removal and accessibility.
pub type ChipRenderer<V> = Rc<dyn Fn(&SelectItem<V>) -> AnyElement>;

/// Props for the controlled, headless multi-select.
pub struct MultiSelectProps<V> {
    pub items: SelectItems<V>,
    pub value: Vec<V>,
    pub on_change: MultiChangeHandler<V>,
    /// Titles for committed values that are absent from the current item page.
    pub selected_items: Vec<SelectItem<V>>,
    pub max_selected: Option<usize>,
    pub load_state: SelectLoadState,
    pub on_query_change: Option<QueryChangeHandler>,
    pub query_debounce: std::time::Duration,
    pub on_retry: Option<RetryHandler>,
    pub on_dismiss: Option<DismissHandler>,
    pub id: Option<ElementId>,
    pub searchable: bool,
    pub search_placeholder: SharedString,
    pub placeholder: SharedString,
    pub accessibility_label: Option<SharedString>,
    pub menu_width: Option<Pixels>,
    pub menu_max_h: Pixels,
    pub fallback_menu_width: Pixels,
    pub popup_offset: Pixels,
    pub search_row_height: Pixels,
    pub clearable: bool,
    pub disabled: bool,
    pub matcher: Option<Matcher<V>>,
    pub render_item: Option<RowRenderer<V>>,
    pub render_chip: Option<ChipRenderer<V>>,
    pub empty: Option<EmptyRenderer>,
    pub styles: MultiSelectStyles<V>,
}
