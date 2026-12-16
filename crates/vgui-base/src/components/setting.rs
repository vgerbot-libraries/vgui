//! Settings preferences, row configuration and value updates.
//!
//! This module is rendering-free. The style layer maps row configurations to
//! controls and presents the reactive store returned by [`SettingsController`].

/// Keyed bag of preference values.
#[derive(Clone, Default)]
pub struct Settings {
    /// Boolean toggles keyed by row id.
    pub toggles: Vec<(String, bool)>,
    /// Currently selected option index per choice row id.
    pub choices: Vec<(String, usize)>,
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
}

/// Reactive settings store and update commands.
#[derive(Clone)]
pub struct SettingsController {
    store: vgui::Store<Settings>,
    set_store: vgui::SetStore<Settings>,
}

impl SettingsController {
    /// Create the panel state from its initial preferences.
    pub fn new(initial: Settings) -> Self {
        let (store, set_store) = vgui::create_store(initial);
        Self { store, set_store }
    }

    /// Current preferences snapshot.
    pub fn snapshot(&self) -> Settings {
        self.store.get()
    }

    /// Backing store returned to host readers.
    pub fn store(&self) -> vgui::Store<Settings> {
        self.store.clone()
    }

    /// Flip a boolean preference.
    pub fn flip_toggle(&self, id: &str, cx: &mut gpui::App) {
        self.set_store.update(cx, |settings| {
            settings.flip_toggle(id);
        });
    }

    /// Select one choice option.
    pub fn set_choice(&self, id: &str, index: usize, cx: &mut gpui::App) {
        self.set_store
            .update(cx, |settings| settings.set_choice(id, index));
    }
}

/// One labelled preference row.
pub enum SettingRow {
    /// A boolean toggle row.
    Toggle {
        id: String,
        label: String,
        description: Option<String>,
        default: bool,
    },
    /// A choose-one row rendered as option buttons.
    Choice {
        id: String,
        label: String,
        options: Vec<String>,
        default: usize,
    },
}

impl SettingRow {
    /// A switch-backed row.
    pub fn toggle(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self::Toggle {
            id: id.into(),
            label: label.into(),
            description: None,
            default: false,
        }
    }

    /// A choose-one row.
    pub fn choice(id: impl Into<String>, label: impl Into<String>, options: Vec<String>) -> Self {
        Self::Choice {
            id: id.into(),
            label: label.into(),
            options,
            default: 0,
        }
    }

    /// Attach explanatory text (toggle rows only).
    pub fn description(mut self, text: impl Into<String>) -> Self {
        if let SettingRow::Toggle { description, .. } = &mut self {
            *description = Some(text.into());
        }
        self
    }

    /// Stable settings key for either row kind.
    pub fn id(&self) -> &str {
        match self {
            SettingRow::Toggle { id, .. } | SettingRow::Choice { id, .. } => id,
        }
    }
}

/// A titled settings panel configuration.
pub struct SettingPanel {
    title: String,
    rows: Vec<SettingRow>,
    initial: Settings,
}

/// Owned contents of a [`SettingPanel`].
pub struct SettingPanelParts {
    pub title: String,
    pub rows: Vec<SettingRow>,
    pub initial: Settings,
}

impl SettingPanel {
    /// Create a panel with an initial settings snapshot.
    pub fn new(title: impl Into<String>, initial: Settings) -> Self {
        Self {
            title: title.into(),
            rows: Vec::new(),
            initial,
        }
    }

    /// Append a preference row.
    pub fn row(mut self, row: SettingRow) -> Self {
        self.rows.push(row);
        self
    }

    /// Consume the panel into its title, rows and initial values.
    pub fn into_parts(self) -> SettingPanelParts {
        SettingPanelParts {
            title: self.title,
            rows: self.rows,
            initial: self.initial,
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
    }

    #[test]
    fn updates_replace_existing_keys_in_place() {
        let mut settings = Settings::new();
        settings.set_toggle("wifi", true);
        settings.set_choice("theme", 1);
        settings.set_toggle("wifi", false);
        settings.set_choice("theme", 3);

        assert_eq!(settings.toggles, vec![("wifi".to_string(), false)]);
        assert_eq!(settings.choices, vec![("theme".to_string(), 3)]);
        assert!(!settings.toggle("wifi"));
        assert_eq!(settings.choice("theme"), 3);
    }

    #[test]
    fn flipping_a_missing_toggle_starts_from_false() {
        let mut settings = Settings::new();
        assert!(settings.flip_toggle("wifi"));
        assert!(!settings.flip_toggle("wifi"));
    }

    #[test]
    fn description_only_changes_toggle_rows() {
        let toggle = SettingRow::toggle("wifi", "Wi-Fi").description("Wireless network");
        match toggle {
            SettingRow::Toggle { description, .. } => {
                assert_eq!(description.as_deref(), Some("Wireless network"))
            }
            SettingRow::Choice { .. } => panic!("expected toggle"),
        }

        let choice =
            SettingRow::choice("theme", "Theme", vec!["Light".into()]).description("not attached");
        match choice {
            SettingRow::Choice { .. } => {}
            SettingRow::Toggle { .. } => panic!("expected choice"),
        }
    }
}
