use std::rc::Rc;
use std::sync::LazyLock;

use vgui::prelude::*;
use vgui::theme::{ThemeDefinition, ThemeMode, ThemePreset, ThemeRegistry, ThemeSet};

const LIGHT_TOKENS: &[(&str, &str)] = &[
    ("background", "oklch(1 0 0)"),
    ("foreground", "oklch(0.145 0 0)"),
    ("card", "oklch(1 0 0)"),
    ("card-foreground", "oklch(0.145 0 0)"),
    ("popover", "oklch(1 0 0)"),
    ("popover-foreground", "oklch(0.145 0 0)"),
    ("primary", "oklch(0.205 0 0)"),
    ("primary-foreground", "oklch(0.985 0 0)"),
    ("secondary", "oklch(0.97 0 0)"),
    ("secondary-foreground", "oklch(0.205 0 0)"),
    ("muted", "oklch(0.97 0 0)"),
    ("muted-foreground", "oklch(0.556 0 0)"),
    ("accent", "oklch(0.97 0 0)"),
    ("accent-foreground", "oklch(0.205 0 0)"),
    ("destructive", "oklch(0.577 0.245 27.325)"),
    ("border", "oklch(0.922 0 0)"),
    ("input", "oklch(0.922 0 0)"),
    ("ring", "oklch(0.708 0 0)"),
    ("sidebar", "oklch(0.985 0 0)"),
    ("sidebar-foreground", "oklch(0.145 0 0)"),
    ("sidebar-primary", "oklch(0.205 0 0)"),
    ("sidebar-primary-foreground", "oklch(0.985 0 0)"),
    ("sidebar-accent", "oklch(0.97 0 0)"),
    ("sidebar-accent-foreground", "oklch(0.205 0 0)"),
    ("sidebar-border", "oklch(0.922 0 0)"),
    ("sidebar-ring", "oklch(0.708 0 0)"),
    ("radius", "10px"),
];

const DARK_TOKENS: &[(&str, &str)] = &[
    ("background", "oklch(0.145 0 0)"),
    ("foreground", "oklch(0.985 0 0)"),
    ("card", "oklch(0.205 0 0)"),
    ("card-foreground", "oklch(0.985 0 0)"),
    ("popover", "oklch(0.205 0 0)"),
    ("popover-foreground", "oklch(0.985 0 0)"),
    ("primary", "oklch(0.922 0 0)"),
    ("primary-foreground", "oklch(0.205 0 0)"),
    ("secondary", "oklch(0.269 0 0)"),
    ("secondary-foreground", "oklch(0.985 0 0)"),
    ("muted", "oklch(0.269 0 0)"),
    ("muted-foreground", "oklch(0.708 0 0)"),
    ("accent", "oklch(0.269 0 0)"),
    ("accent-foreground", "oklch(0.985 0 0)"),
    ("destructive", "oklch(0.704 0.191 22.216)"),
    ("border", "oklch(1 0 0 / 10%)"),
    ("input", "oklch(1 0 0 / 15%)"),
    ("ring", "oklch(0.556 0 0)"),
    ("sidebar", "oklch(0.205 0 0)"),
    ("sidebar-foreground", "oklch(0.985 0 0)"),
    ("sidebar-primary", "oklch(0.488 0.243 264.376)"),
    ("sidebar-primary-foreground", "oklch(0.985 0 0)"),
    ("sidebar-accent", "oklch(0.269 0 0)"),
    ("sidebar-accent-foreground", "oklch(0.985 0 0)"),
    ("sidebar-border", "oklch(1 0 0 / 10%)"),
    ("sidebar-ring", "oklch(0.556 0 0)"),
    ("radius", "10px"),
];

fn definition(name: &str, mode: ThemeMode, tokens: &[(&str, &str)]) -> ThemeDefinition {
    let mut definition = ThemeDefinition::new(name, mode);
    for (token, value) in tokens {
        definition.set_token(*token, *value);
    }
    definition
}

/// The default light shadcn definition and single source for its tokens.
pub fn light_definition() -> ThemeDefinition {
    definition("Light", ThemeMode::Light, LIGHT_TOKENS)
}

/// The default dark shadcn definition and single source for its tokens.
pub fn dark_definition() -> ThemeDefinition {
    definition("Dark", ThemeMode::Dark, DARK_TOKENS)
}

/// Light shadcn tokens (default preset).
pub fn light_theme() -> Theme {
    light_definition()
        .to_theme()
        .expect("built-in light theme must parse")
}

/// Dark shadcn tokens.
pub fn dark_theme() -> Theme {
    dark_definition()
        .to_theme()
        .expect("built-in dark theme must parse")
}

const COMMUNITY_THEMES: &[&str] = &[
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/themes/catppuccin.json"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/themes/gruvbox.json"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/themes/tokyonight.json"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/themes/ayu.json"
    )),
    include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/themes/nord.json"
    )),
];

fn community_definitions() -> Vec<Rc<ThemeDefinition>> {
    let mut result = Vec::new();
    for json in COMMUNITY_THEMES {
        let set = ThemeSet::from_json(json).expect("compiled community theme must be valid");
        result.extend(set.themes.into_iter().map(Rc::new));
    }
    result
}

/// Built-in presets and all compiled community definitions.
thread_local! {
    static PRESETS: Vec<Rc<ThemeDefinition>> = {
        let mut presets = vec![Rc::new(light_definition()), Rc::new(dark_definition())];
        presets.extend(community_definitions());
        presets
    };
}

pub fn presets() -> Vec<Rc<ThemeDefinition>> {
    PRESETS.with(|presets| presets.clone())
}

/// Look up a built-in or compiled community preset by name.
pub fn preset(name: &str) -> Option<ThemePreset> {
    let presets = presets();
    ThemePreset::lookup(name, &presets)
}

/// Resolve a preset to its complete runtime theme.
pub fn preset_theme(preset: &ThemePreset) -> Option<Theme> {
    let definition = match preset {
        ThemePreset::Light => return Some(light_theme()),
        ThemePreset::Dark => return Some(dark_theme()),
        ThemePreset::Custom(definition) => definition.as_ref(),
    };
    definition.to_theme().ok()
}

/// Create a registry containing the default and compiled community presets.
pub fn default_registry() -> ThemeRegistry {
    let set = ThemeSet::new(
        presets()
            .into_iter()
            .map(|definition| definition.as_ref().clone())
            .collect(),
    );
    let mut registry = ThemeRegistry::new();
    registry
        .register_set(set, true)
        .expect("compiled presets must be valid");
    registry
}

/// Install light or dark shadcn tokens. Call from a render closure that
/// already reads a theme signal so swapping re-renders.
pub fn apply_theme(dark: bool) {
    set_theme(if dark { dark_theme() } else { light_theme() });
}
