//! Settings preferences, row configuration and value updates.
//!
//! This module is rendering-free. The style layer maps row configurations to
//! controls and presents the reactive store returned by [`SettingsController`].

use std::cell::RefCell;
use std::rc::Rc;

use gpui::App;
use vgui::{create_store, SetStore, Store};

/// Called whenever a setting changes through the controller.
pub type SettingsChangeHandler = Rc<dyn Fn(&Settings, &mut App)>;

/// Keyed bag of preference values.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Settings {
    /// Boolean toggles keyed by row id.
    pub toggles: Vec<(String, bool)>,
    /// Currently selected option index per choice row id.
    pub choices: Vec<(String, usize)>,
    /// Text values keyed by stable row id.
    pub strings: Vec<(String, String)>,
    /// Numeric values keyed by stable row id.
    pub numbers: Vec<(String, f64)>,
}

impl Settings {
    /// Empty settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Read a toggle, defaulting to `false`.
    pub fn toggle(&self, id: &str) -> bool {
        self.toggles
            .iter()
            .find(|(k, _)| k == id)
            .map(|(_, v)| *v)
            .unwrap_or(false)
    }

    /// Read a toggle, falling back to the row default when it is absent.
    pub fn toggle_or(&self, id: &str, default: bool) -> bool {
        if self.has_toggle(id) {
            self.toggle(id)
        } else {
            default
        }
    }

    /// Whether this id already has a stored toggle.
    pub fn has_toggle(&self, id: &str) -> bool {
        self.toggles.iter().any(|(k, _)| k == id)
    }

    /// Set a toggle, replacing an existing value or appending a new entry.
    pub fn set_toggle(&mut self, id: &str, value: bool) {
        if let Some(slot) = self.toggles.iter_mut().find(|(k, _)| k == id) {
            slot.1 = value;
        } else {
            self.toggles.push((id.to_string(), value));
        }
    }

    /// Flip a stored toggle, treating an absent value as `false`.
    pub fn flip_toggle(&mut self, id: &str) -> bool {
        let next = !self.toggle(id);
        self.set_toggle(id, next);
        next
    }

    /// Read a choice index, defaulting to `0`.
    pub fn choice(&self, id: &str) -> usize {
        self.choices
            .iter()
            .find(|(k, _)| k == id)
            .map(|(_, v)| *v)
            .unwrap_or(0)
    }

    /// Read a choice, falling back to the row default when it is absent.
    pub fn choice_or(&self, id: &str, default: usize) -> usize {
        if self.has_choice(id) {
            self.choice(id)
        } else {
            default
        }
    }

    /// Whether this id already has a stored choice.
    pub fn has_choice(&self, id: &str) -> bool {
        self.choices.iter().any(|(k, _)| k == id)
    }

    /// Set a choice index, replacing an existing value or appending a new entry.
    pub fn set_choice(&mut self, id: &str, value: usize) {
        if let Some(slot) = self.choices.iter_mut().find(|(k, _)| k == id) {
            slot.1 = value;
        } else {
            self.choices.push((id.to_string(), value));
        }
    }

    /// Read a string setting.
    pub fn string(&self, id: &str) -> Option<&str> {
        self.strings
            .iter()
            .find(|(k, _)| k == id)
            .map(|(_, value)| value.as_str())
    }

    /// Read a string setting, falling back to a row default.
    pub fn string_or<'a>(&'a self, id: &str, default: &'a str) -> &'a str {
        self.string(id).unwrap_or(default)
    }

    /// Set a string setting.
    pub fn set_string(&mut self, id: &str, value: impl Into<String>) {
        let value = value.into();
        if let Some(slot) = self.strings.iter_mut().find(|(k, _)| k == id) {
            slot.1 = value;
        } else {
            self.strings.push((id.to_string(), value));
        }
    }

    /// Read a numeric setting.
    pub fn number(&self, id: &str) -> Option<f64> {
        self.numbers
            .iter()
            .find(|(k, _)| k == id)
            .map(|(_, value)| *value)
    }

    /// Read a numeric setting, falling back to a row default.
    pub fn number_or(&self, id: &str, default: f64) -> f64 {
        self.number(id).unwrap_or(default)
    }

    /// Set a numeric setting. Non-finite values are ignored by interactive
    /// row parsing, but direct model writes retain the caller's value.
    pub fn set_number(&mut self, id: &str, value: f64) {
        if let Some(slot) = self.numbers.iter_mut().find(|(k, _)| k == id) {
            slot.1 = value;
        } else {
            self.numbers.push((id.to_string(), value));
        }
    }

    /// Restore all values from another snapshot.
    pub fn replace(&mut self, other: Settings) {
        *self = other;
    }
}

/// Reactive settings store and update commands.
#[derive(Clone)]
pub struct SettingsController {
    store: Store<Settings>,
    set_store: SetStore<Settings>,
    on_change: Rc<RefCell<Option<SettingsChangeHandler>>>,
}

impl SettingsController {
    /// Create the panel state from its initial preferences.
    pub fn new(initial: Settings) -> Self {
        let (store, set_store) = create_store(initial);
        Self {
            store,
            set_store,
            on_change: Rc::new(RefCell::new(None)),
        }
    }

    /// Replace the change handler used by subsequent user edits.
    pub fn set_on_change(&self, handler: Option<SettingsChangeHandler>) {
        *self.on_change.borrow_mut() = handler;
    }

    /// Current preferences snapshot.
    pub fn snapshot(&self) -> Settings {
        self.store.get()
    }

    /// Fresh preferences snapshot from GPUI, for event handlers.
    pub fn snapshot_with(&self, cx: &App) -> Settings {
        self.store.get_with(cx)
    }

    /// Backing store returned to host readers.
    pub fn store(&self) -> Store<Settings> {
        self.store.clone()
    }

    fn changed(&self, cx: &mut App) {
        if let Some(handler) = self.on_change.borrow().clone() {
            handler(&self.store.get_with(cx), cx);
        }
    }

    /// Flip a boolean preference.
    pub fn flip_toggle(&self, id: &str, cx: &mut App) {
        self.set_store.update(cx, |settings| {
            settings.flip_toggle(id);
        });
        self.changed(cx);
    }

    /// Set a boolean preference explicitly.
    pub fn set_toggle(&self, id: &str, value: bool, cx: &mut App) {
        self.set_store
            .update(cx, |settings| settings.set_toggle(id, value));
        self.changed(cx);
    }

    /// Select one choice option.
    pub fn set_choice(&self, id: &str, index: usize, cx: &mut App) {
        self.set_store
            .update(cx, |settings| settings.set_choice(id, index));
        self.changed(cx);
    }

    /// Update a text preference.
    pub fn set_string(&self, id: &str, value: impl Into<String>, cx: &mut App) {
        let value = value.into();
        self.set_store
            .update(cx, |settings| settings.set_string(id, value));
        self.changed(cx);
    }

    /// Update a numeric preference.
    pub fn set_number(&self, id: &str, value: f64, cx: &mut App) {
        self.set_store
            .update(cx, |settings| settings.set_number(id, value));
        self.changed(cx);
    }

    /// Replace the complete settings snapshot, for example after Reset.
    pub fn reset(&self, initial: Settings, cx: &mut App) {
        self.set_store.set(cx, initial);
        self.changed(cx);
    }

    /// Replace the complete snapshot without emitting the user-change handler.
    pub fn set_snapshot(&self, settings: Settings, cx: &mut App) {
        self.set_store.set(cx, settings);
    }
}

/// A custom row renderer. It receives the stable row id and current settings.
pub type SettingCustomRenderer =
    Rc<dyn Fn(&str, &SettingsController, &Settings) -> gpui::AnyElement>;

/// One labelled preference row.
pub enum SettingRow {
    /// A boolean toggle row.
    Toggle {
        id: String,
        label: String,
        description: Option<String>,
        default: bool,
        disabled: bool,
    },
    /// A choose-one row rendered as option buttons.
    Choice {
        id: String,
        label: String,
        description: Option<String>,
        options: Vec<String>,
        default: usize,
        disabled: bool,
    },
    /// A single-line text value.
    Text {
        id: String,
        label: String,
        description: Option<String>,
        default: String,
        placeholder: Option<String>,
        disabled: bool,
    },
    /// A numeric value.
    Number {
        id: String,
        label: String,
        description: Option<String>,
        default: f64,
        min: Option<f64>,
        max: Option<f64>,
        step: f64,
        disabled: bool,
    },
    /// A native select control. The option at the stored index is selected.
    Select {
        id: String,
        label: String,
        description: Option<String>,
        options: Vec<String>,
        default: usize,
        disabled: bool,
    },
    /// Host-defined control rendered inside the standard row layout.
    Custom {
        id: String,
        label: String,
        description: Option<String>,
        disabled: bool,
        render: SettingCustomRenderer,
    },
}

impl std::fmt::Debug for SettingRow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SettingRow")
            .field("id", &self.id())
            .finish()
    }
}

impl SettingRow {
    /// A switch-backed row.
    pub fn toggle(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self::Toggle {
            id: id.into(),
            label: label.into(),
            description: None,
            default: false,
            disabled: false,
        }
    }

    /// A choose-one row.
    pub fn choice(id: impl Into<String>, label: impl Into<String>, options: Vec<String>) -> Self {
        Self::Choice {
            id: id.into(),
            label: label.into(),
            description: None,
            options,
            default: 0,
            disabled: false,
        }
    }

    /// A text row.
    pub fn text(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self::Text {
            id: id.into(),
            label: label.into(),
            description: None,
            default: String::new(),
            placeholder: None,
            disabled: false,
        }
    }

    /// A numeric row.
    pub fn number(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self::Number {
            id: id.into(),
            label: label.into(),
            description: None,
            default: 0.0,
            min: None,
            max: None,
            step: 1.0,
            disabled: false,
        }
    }

    /// A native select row.
    pub fn select(id: impl Into<String>, label: impl Into<String>, options: Vec<String>) -> Self {
        Self::Select {
            id: id.into(),
            label: label.into(),
            description: None,
            options,
            default: 0,
            disabled: false,
        }
    }

    /// A host-rendered row.
    pub fn custom(
        id: impl Into<String>,
        label: impl Into<String>,
        render: impl Fn(&str, &SettingsController, &Settings) -> gpui::AnyElement + 'static,
    ) -> Self {
        Self::Custom {
            id: id.into(),
            label: label.into(),
            description: None,
            disabled: false,
            render: Rc::new(render),
        }
    }

    /// Attach explanatory text to any row kind.
    pub fn description(mut self, text: impl Into<String>) -> Self {
        let description = match &mut self {
            SettingRow::Toggle { description, .. }
            | SettingRow::Choice { description, .. }
            | SettingRow::Text { description, .. }
            | SettingRow::Number { description, .. }
            | SettingRow::Select { description, .. }
            | SettingRow::Custom { description, .. } => description,
        };
        *description = Some(text.into());
        self
    }

    /// Set the fallback value used when the id is absent from [`Settings`].
    pub fn default_value(mut self, value: impl Into<SettingDefault>) -> Self {
        match (&mut self, value.into()) {
            (SettingRow::Toggle { default, .. }, SettingDefault::Bool(value)) => *default = value,
            (
                SettingRow::Choice { default, .. } | SettingRow::Select { default, .. },
                SettingDefault::Index(value),
            ) => *default = value,
            (SettingRow::Text { default, .. }, SettingDefault::Text(value)) => *default = value,
            (SettingRow::Number { default, .. }, SettingDefault::Number(value)) => *default = value,
            _ => {}
        }
        self
    }

    /// Set a text placeholder.
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        if let SettingRow::Text {
            placeholder: slot, ..
        } = &mut self
        {
            *slot = Some(placeholder.into());
        }
        self
    }

    /// Configure numeric bounds and step.
    pub fn numeric_range(mut self, min: Option<f64>, max: Option<f64>, step: f64) -> Self {
        if let SettingRow::Number {
            min: min_slot,
            max: max_slot,
            step: step_slot,
            ..
        } = &mut self
        {
            *min_slot = min;
            *max_slot = max;
            *step_slot = if step.is_finite() && step > 0.0 {
                step
            } else {
                1.0
            };
        }
        self
    }

    /// Enable or disable the row control.
    pub fn disabled(mut self, disabled: bool) -> Self {
        match &mut self {
            SettingRow::Toggle { disabled: slot, .. }
            | SettingRow::Choice { disabled: slot, .. }
            | SettingRow::Text { disabled: slot, .. }
            | SettingRow::Number { disabled: slot, .. }
            | SettingRow::Select { disabled: slot, .. }
            | SettingRow::Custom { disabled: slot, .. } => *slot = disabled,
        }
        self
    }

    /// Stable settings key for every row kind.
    pub fn id(&self) -> &str {
        match self {
            SettingRow::Toggle { id, .. }
            | SettingRow::Choice { id, .. }
            | SettingRow::Text { id, .. }
            | SettingRow::Number { id, .. }
            | SettingRow::Select { id, .. }
            | SettingRow::Custom { id, .. } => id,
        }
    }

    /// Visible label used by search filtering.
    pub fn label(&self) -> &str {
        match self {
            SettingRow::Toggle { label, .. }
            | SettingRow::Choice { label, .. }
            | SettingRow::Text { label, .. }
            | SettingRow::Number { label, .. }
            | SettingRow::Select { label, .. }
            | SettingRow::Custom { label, .. } => label,
        }
    }

    /// Explanatory text used by search filtering.
    pub fn description_text(&self) -> Option<&str> {
        match self {
            SettingRow::Toggle { description, .. }
            | SettingRow::Choice { description, .. }
            | SettingRow::Text { description, .. }
            | SettingRow::Number { description, .. }
            | SettingRow::Select { description, .. }
            | SettingRow::Custom { description, .. } => description.as_deref(),
        }
    }
}

/// Typed default accepted by [`SettingRow::default_value`].
pub enum SettingDefault {
    Bool(bool),
    Index(usize),
    Text(String),
    Number(f64),
}

impl From<bool> for SettingDefault {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}
impl From<usize> for SettingDefault {
    fn from(value: usize) -> Self {
        Self::Index(value)
    }
}
impl From<String> for SettingDefault {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}
impl From<&str> for SettingDefault {
    fn from(value: &str) -> Self {
        Self::Text(value.to_string())
    }
}
impl From<f64> for SettingDefault {
    fn from(value: f64) -> Self {
        Self::Number(value)
    }
}

/// A titled group of settings.
#[derive(Default)]
pub struct SettingSection {
    pub title: Option<String>,
    pub description: Option<String>,
    pub rows: Vec<SettingRow>,
}

impl SettingSection {
    /// Create an untitled section.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a titled section.
    pub fn titled(title: impl Into<String>) -> Self {
        Self {
            title: Some(title.into()),
            description: None,
            rows: Vec::new(),
        }
    }

    /// Attach section help text.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Append a row.
    pub fn row(mut self, row: SettingRow) -> Self {
        self.rows.push(row);
        self
    }

    /// Return whether any row matches a case-insensitive query against its
    /// id, label, description, choice labels or section text.
    pub fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return true;
        }
        let in_text = |text: &str| text.to_lowercase().contains(&query);
        if self.title.as_deref().is_some_and(&in_text)
            || self.description.as_deref().is_some_and(in_text)
        {
            return true;
        }
        self.rows.iter().any(|row| {
            in_text(row.id())
                || in_text(row.label())
                || row.description_text().is_some_and(in_text)
                || match row {
                    SettingRow::Choice { options, .. } | SettingRow::Select { options, .. } => {
                        options.iter().any(|option| in_text(option))
                    }
                    _ => false,
                }
        })
    }
}

/// Save/reset actions for a panel.
pub struct SettingPanelActions {
    pub on_save: Option<Rc<dyn Fn(&Settings, &mut App)>>,
    pub on_reset: Option<Rc<dyn Fn(&Settings, &mut App)>>,
    /// Snapshot restored by Reset. Defaults to the panel's initial values.
    pub reset_values: Option<Settings>,
}

impl Default for SettingPanelActions {
    fn default() -> Self {
        Self {
            on_save: None,
            on_reset: None,
            reset_values: None,
        }
    }
}

/// A titled settings panel configuration.
pub struct SettingPanel {
    title: String,
    sections: Vec<SettingSection>,
    initial: Settings,
    searchable: bool,
    actions: SettingPanelActions,
    on_change: Option<SettingsChangeHandler>,
}

/// Owned contents of a [`SettingPanel`].
pub struct SettingPanelParts {
    pub title: String,
    pub sections: Vec<SettingSection>,
    pub initial: Settings,
    pub searchable: bool,
    pub actions: SettingPanelActions,
    pub on_change: Option<SettingsChangeHandler>,
}

impl SettingPanel {
    /// Create a panel with an initial settings snapshot and one implicit
    /// untitled section for rows appended through [`Self::row`].
    pub fn new(title: impl Into<String>, initial: Settings) -> Self {
        Self {
            title: title.into(),
            sections: vec![SettingSection::new()],
            initial,
            searchable: false,
            actions: SettingPanelActions::default(),
            on_change: None,
        }
    }

    /// Append a preference row to the first section.
    pub fn row(mut self, row: SettingRow) -> Self {
        self.sections[0].rows.push(row);
        self
    }

    /// Append an explicit section.
    pub fn section(mut self, section: SettingSection) -> Self {
        self.sections.push(section);
        self
    }

    /// Show a search field that filters sections and rows.
    pub fn searchable(mut self, searchable: bool) -> Self {
        self.searchable = searchable;
        self
    }

    /// Install save/reset callbacks.
    pub fn actions(mut self, actions: SettingPanelActions) -> Self {
        self.actions = actions;
        self
    }

    /// Set the save callback.
    pub fn on_save(mut self, handler: impl Fn(&Settings, &mut App) + 'static) -> Self {
        self.actions.on_save = Some(Rc::new(handler));
        self
    }

    /// Set the reset callback.
    pub fn on_reset(mut self, handler: impl Fn(&Settings, &mut App) + 'static) -> Self {
        self.actions.on_reset = Some(Rc::new(handler));
        self
    }

    /// Install a callback invoked after every user-originated value update.
    pub fn on_change(mut self, handler: impl Fn(&Settings, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Consume the panel into its sections, initial values and actions.
    pub fn into_parts(self) -> SettingPanelParts {
        SettingPanelParts {
            title: self.title,
            sections: self.sections,
            initial: self.initial,
            searchable: self.searchable,
            actions: self.actions,
            on_change: self.on_change,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_values_use_row_defaults() {
        let settings = Settings::new();
        assert!(!settings.toggle("wifi"));
        assert!(settings.toggle_or("wifi", true));
        assert_eq!(settings.choice("theme"), 0);
        assert_eq!(settings.choice_or("theme", 2), 2);
        assert_eq!(settings.string_or("name", "Ada"), "Ada");
        assert_eq!(settings.number_or("volume", 0.5), 0.5);
    }

    #[test]
    fn updates_replace_existing_keys_in_place() {
        let mut settings = Settings::new();
        settings.set_toggle("wifi", true);
        settings.set_choice("theme", 1);
        settings.set_string("name", "Ada");
        settings.set_number("volume", 0.4);
        settings.set_toggle("wifi", false);
        settings.set_choice("theme", 3);
        settings.set_string("name", "Grace");
        settings.set_number("volume", 0.8);

        assert_eq!(settings.toggles, vec![("wifi".to_string(), false)]);
        assert_eq!(settings.choices, vec![("theme".to_string(), 3)]);
        assert_eq!(settings.strings, vec![("name".to_string(), "Grace".into())]);
        assert_eq!(settings.numbers, vec![("volume".to_string(), 0.8)]);
    }

    #[test]
    fn flipping_a_missing_toggle_starts_from_false() {
        let mut settings = Settings::new();
        assert!(settings.flip_toggle("wifi"));
        assert!(!settings.flip_toggle("wifi"));
    }

    #[test]
    fn descriptions_and_ids_apply_to_every_row_kind() {
        let rows = [
            SettingRow::toggle("a", "A").description("help"),
            SettingRow::choice("b", "B", vec![]).description("help"),
            SettingRow::text("c", "C").description("help"),
            SettingRow::number("d", "D").description("help"),
            SettingRow::select("e", "E", vec![]).description("help"),
        ];
        for (index, row) in rows.into_iter().enumerate() {
            assert_eq!(row.id(), char::from(b'a' + index as u8).to_string());
            assert_eq!(row.description_text(), Some("help"));
        }
    }

    #[test]
    fn section_search_matches_rows_and_choice_labels() {
        let section = SettingSection::titled("Appearance")
            .row(SettingRow::text("username", "User name"))
            .row(SettingRow::choice(
                "theme",
                "Theme",
                vec!["Light".into(), "Dark".into()],
            ));
        assert!(section.matches("appear"));
        assert!(section.matches("user"));
        assert!(section.matches("dark"));
        assert!(!section.matches("network"));
        assert!(section.matches(""));
    }
}
