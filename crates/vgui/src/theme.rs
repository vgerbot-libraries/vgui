//! Runtime theme store for CSS custom properties (`var()`).
//!
//! `--name: value` inside `css!` provides a compile-time default (inlined as
//! the fallback); `var(--name)` / `var(--name, fallback)` emits a runtime
//! lookup against the thread-local current theme. Cross-block sharing and
//! dark/light theming work by swapping the theme via [`set_theme`] or
//! [`with_theme`]. Scope is global (no DOM-subtree cascade).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
#[cfg(not(target_family = "wasm"))]
use std::path::Path;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    px, relative, AbsoluteLength, App, DefiniteLength, FontWeight, Hsla, Length, SharedString,
    StyleRefinement, Task,
};
use serde::{Deserialize, Serialize};

/// A typed CSS value stored in a [`Theme`].
///
/// Each variant corresponds to a value category the `css!` macro can produce.
/// The `as_*` methods coerce to the concrete gpui type expected by a given
/// property, panicking with a descriptive message on a type mismatch.
#[derive(Clone, Debug)]
pub enum CssValue {
    /// A color (`#rrggbb`, `rgb(...)`, named colors, …).
    Color(Hsla),
    /// A length that may be `auto` (`px`, `rem`, `%`, `auto`).
    Length(Length),
    /// A definite length (`px`, `rem`, `%` — never `auto`).
    DefiniteLength(DefiniteLength),
    /// An absolute length (`px`, `rem` — never `%` or `auto`).
    AbsoluteLength(AbsoluteLength),
    /// A bare number (`0.5`, `2`, …).
    Number(f32),
    /// A keyword identifier (`column`, `bold`, `none`, …).
    Keyword(SharedString),
}

impl CssValue {
    fn found(&self) -> &'static str {
        match self {
            CssValue::Color(_) => "color",
            CssValue::Length(_) => "length",
            CssValue::DefiniteLength(_) => "definite length",
            CssValue::AbsoluteLength(_) => "absolute length",
            CssValue::Number(_) => "number",
            CssValue::Keyword(_) => "keyword",
        }
    }

    /// Coerce to a color, panicking on mismatch.
    pub fn as_color(&self, name: &str) -> Hsla {
        match self {
            CssValue::Color(c) => *c,
            _ => panic!("css var '{name}' holds a {}, expected color", self.found()),
        }
    }

    /// Coerce to a length (definite/absolute widen via `Into`), panicking on mismatch.
    pub fn as_length(&self, name: &str) -> Length {
        match self {
            CssValue::Length(l) => *l,
            CssValue::DefiniteLength(d) => (*d).into(),
            CssValue::AbsoluteLength(a) => (*a).into(),
            _ => panic!("css var '{name}' holds a {}, expected length", self.found()),
        }
    }

    /// Coerce to a definite length (absolute widens; `Length`/`Auto` panics).
    pub fn as_definite(&self, name: &str) -> DefiniteLength {
        match self {
            CssValue::DefiniteLength(d) => *d,
            CssValue::AbsoluteLength(a) => (*a).into(),
            _ => panic!(
                "css var '{name}' holds a {}, expected definite length",
                self.found()
            ),
        }
    }

    /// Coerce to an absolute length, panicking on mismatch.
    pub fn as_absolute(&self, name: &str) -> AbsoluteLength {
        match self {
            CssValue::AbsoluteLength(a) => *a,
            _ => panic!(
                "css var '{name}' holds a {}, expected absolute length",
                self.found()
            ),
        }
    }

    /// Coerce to a number, panicking on mismatch.
    pub fn as_number(&self, name: &str) -> f32 {
        match self {
            CssValue::Number(n) => *n,
            _ => panic!("css var '{name}' holds a {}, expected number", self.found()),
        }
    }

    /// Coerce to a keyword, panicking on mismatch.
    pub fn as_keyword(&self, name: &str) -> SharedString {
        match self {
            CssValue::Keyword(k) => k.clone(),
            _ => panic!(
                "css var '{name}' holds a {}, expected keyword",
                self.found()
            ),
        }
    }
}

/// A collection of CSS custom-property values applied at runtime.
///
/// Build with the `set_*` convenience methods or the [`theme!`](crate::theme)
/// macro, then install via [`set_theme`] or scope via [`with_theme`].
#[derive(Clone, Default)]
pub struct Theme {
    /// Variable name (without `--`) → typed value.
    pub vars: HashMap<String, CssValue>,
}

impl Theme {
    /// Create an empty theme.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set a variable to a typed value. Returns `&mut Self` for chaining.
    pub fn set(&mut self, name: impl Into<String>, value: CssValue) -> &mut Self {
        self.vars.insert(name.into(), value);
        self
    }

    /// Set a color variable.
    pub fn set_color(&mut self, name: impl Into<String>, value: Hsla) -> &mut Self {
        self.set(name, CssValue::Color(value))
    }

    /// Set a length variable.
    pub fn set_length(&mut self, name: impl Into<String>, value: Length) -> &mut Self {
        self.set(name, CssValue::Length(value))
    }

    /// Set a definite-length variable.
    pub fn set_definite(&mut self, name: impl Into<String>, value: DefiniteLength) -> &mut Self {
        self.set(name, CssValue::DefiniteLength(value))
    }

    /// Set an absolute-length variable.
    pub fn set_absolute(&mut self, name: impl Into<String>, value: AbsoluteLength) -> &mut Self {
        self.set(name, CssValue::AbsoluteLength(value))
    }

    /// Set a number variable.
    pub fn set_number(&mut self, name: impl Into<String>, value: f32) -> &mut Self {
        self.set(name, CssValue::Number(value))
    }

    /// Set a keyword variable.
    pub fn set_keyword(
        &mut self,
        name: impl Into<String>,
        value: impl Into<SharedString>,
    ) -> &mut Self {
        self.set(name, CssValue::Keyword(value.into()))
    }
}

thread_local! {
    static CURRENT: RefCell<Theme> = RefCell::new(Theme::default());
}

/// Replace the current thread-local theme with `theme`.
///
/// Not auto-reactive: gpui is not notified. To re-render on a theme swap, read
/// a signal inside the render closure and call `set_theme` there.
pub fn set_theme(theme: Theme) {
    CURRENT.with(|c| *c.borrow_mut() = theme);
}

/// Run `f` with `theme` as the current theme, restoring the previous theme
/// afterwards. Enables scoped overrides (a future `<ThemeProvider>`).
pub fn with_theme<R>(theme: &Theme, f: impl FnOnce() -> R) -> R {
    let prev = CURRENT.with(|c| std::mem::replace(&mut *c.borrow_mut(), theme.clone()));
    let r = f();
    CURRENT.with(|c| *c.borrow_mut() = prev);
    r
}

// ---------------------------------------------------------------------------
// Hidden accessors — called by macro-emitted code. Not part of the public API.
// ---------------------------------------------------------------------------

macro_rules! var_accessor {
    ($fn:ident, $ret:ty, $method:ident) => {
        #[doc(hidden)]
        pub fn $fn(name: &str, default: Option<$ret>) -> $ret {
            CURRENT.with(|c| {
                if let Some(v) = c.borrow().vars.get(name) {
                    v.$method(name)
                } else {
                    default.unwrap_or_else(|| panic!("css var '{name}' is not set"))
                }
            })
        }
    };
}

var_accessor!(__var_color, Hsla, as_color);
var_accessor!(__var_length, Length, as_length);
var_accessor!(__var_definite, DefiniteLength, as_definite);
var_accessor!(__var_absolute, AbsoluteLength, as_absolute);
var_accessor!(__var_number, f32, as_number);
var_accessor!(__var_keyword, SharedString, as_keyword);
var_accessor!(__var_font_family, SharedString, as_keyword);

/// Resolve a `var()` for `font-weight`. Theme `Number` → numeric weight;
/// `Keyword` → named weight; else panic.
#[doc(hidden)]
pub fn __var_font_weight(name: &str, default: Option<FontWeight>) -> FontWeight {
    CURRENT.with(|c| {
        if let Some(v) = c.borrow().vars.get(name) {
            match v {
                CssValue::Number(n) => __weight_from_number(*n as i64),
                CssValue::Keyword(s) => __weight_from_name(s.as_str()),
                _ => panic!(
                    "css var '{name}' holds a {}, expected number or keyword for font-weight",
                    v.found()
                ),
            }
        } else {
            default.unwrap_or_else(|| panic!("css var '{name}' is not set"))
        }
    })
}

/// Resolve a `var()` for `line-height`. Theme `Number(n)` → `relative(n)`;
/// length variants → definite length; else panic.
#[doc(hidden)]
pub fn __var_line_height(name: &str, default: Option<DefiniteLength>) -> DefiniteLength {
    CURRENT.with(|c| {
        if let Some(v) = c.borrow().vars.get(name) {
            match v {
                CssValue::Number(n) => gpui::relative(*n),
                CssValue::DefiniteLength(d) => *d,
                CssValue::AbsoluteLength(a) => (*a).into(),
                _ => panic!(
                    "css var '{name}' holds a {}, expected number or length for line-height",
                    v.found()
                ),
            }
        } else {
            default.unwrap_or_else(|| panic!("css var '{name}' is not set"))
        }
    })
}

// ---------------------------------------------------------------------------
// Runtime keyword resolvers — transcribed from the compile-time match tables
// in `vgui-css/src/keywords.rs`, `layout.rs`, `visual.rs`, `text.rs`. Kept
// separate so literal keywords retain compile-time validation.
// ---------------------------------------------------------------------------

#[doc(hidden)]
pub fn __resolve_display(s: &str) -> gpui::Display {
    match s {
        "flex" => gpui::Display::Flex,
        "block" => gpui::Display::Block,
        "none" => gpui::Display::None,
        "grid" => gpui::Display::Grid,
        _ => panic!("unsupported CSS value for 'display': {s}"),
    }
}

#[doc(hidden)]
pub fn __resolve_visibility(s: &str) -> gpui::Visibility {
    match s {
        "hidden" => gpui::Visibility::Hidden,
        "visible" => gpui::Visibility::Visible,
        _ => panic!("unsupported CSS value for 'visibility': {s}"),
    }
}

#[doc(hidden)]
pub fn __resolve_overflow(s: &str) -> gpui::Overflow {
    match s {
        "hidden" => gpui::Overflow::Hidden,
        "scroll" => gpui::Overflow::Scroll,
        "visible" => gpui::Overflow::Visible,
        _ => panic!("unsupported CSS value for 'overflow': {s}"),
    }
}

#[doc(hidden)]
pub fn __resolve_position(s: &str) -> gpui::Position {
    match s {
        "relative" => gpui::Position::Relative,
        "absolute" => gpui::Position::Absolute,
        _ => panic!("unsupported CSS value for 'position': {s}"),
    }
}

#[doc(hidden)]
pub fn __resolve_flex_direction(s: &str) -> gpui::FlexDirection {
    match s {
        "row" => gpui::FlexDirection::Row,
        "column" => gpui::FlexDirection::Column,
        "row-reverse" => gpui::FlexDirection::RowReverse,
        "column-reverse" => gpui::FlexDirection::ColumnReverse,
        _ => panic!("unsupported CSS value for 'flex-direction': {s}"),
    }
}

#[doc(hidden)]
pub fn __resolve_flex_wrap(s: &str) -> gpui::FlexWrap {
    match s {
        "nowrap" => gpui::FlexWrap::NoWrap,
        "wrap" => gpui::FlexWrap::Wrap,
        "wrap-reverse" => gpui::FlexWrap::WrapReverse,
        _ => panic!("unsupported CSS value for 'flex-wrap': {s}"),
    }
}

#[doc(hidden)]
pub fn __resolve_justify(s: &str) -> gpui::JustifyContent {
    match s {
        "flex-start" | "start" => gpui::JustifyContent::FlexStart,
        "flex-end" | "end" => gpui::JustifyContent::FlexEnd,
        "center" => gpui::JustifyContent::Center,
        "space-between" => gpui::JustifyContent::SpaceBetween,
        "space-around" => gpui::JustifyContent::SpaceAround,
        "space-evenly" => gpui::JustifyContent::SpaceEvenly,
        _ => panic!("unsupported CSS value for 'justify-content': {s}"),
    }
}

#[doc(hidden)]
pub fn __resolve_align_items(s: &str) -> gpui::AlignItems {
    match s {
        "flex-start" | "start" => gpui::AlignItems::FlexStart,
        "flex-end" | "end" => gpui::AlignItems::FlexEnd,
        "center" => gpui::AlignItems::Center,
        "baseline" => gpui::AlignItems::Baseline,
        "stretch" => gpui::AlignItems::Stretch,
        _ => panic!("unsupported CSS value for 'align-items': {s}"),
    }
}

#[doc(hidden)]
pub fn __resolve_align_content(s: &str) -> gpui::AlignContent {
    match s {
        "flex-start" | "start" => gpui::AlignContent::FlexStart,
        "flex-end" | "end" => gpui::AlignContent::FlexEnd,
        "center" => gpui::AlignContent::Center,
        "space-between" => gpui::AlignContent::SpaceBetween,
        "space-around" => gpui::AlignContent::SpaceAround,
        "stretch" => gpui::AlignContent::Stretch,
        "space-evenly" => gpui::AlignContent::SpaceEvenly,
        _ => panic!("unsupported CSS value for 'align-content': {s}"),
    }
}

#[doc(hidden)]
pub fn __resolve_cursor(s: &str) -> gpui::CursorStyle {
    match s {
        "pointer" => gpui::CursorStyle::PointingHand,
        "default" => gpui::CursorStyle::Arrow,
        "text" => gpui::CursorStyle::IBeam,
        "crosshair" => gpui::CursorStyle::Crosshair,
        "not-allowed" => gpui::CursorStyle::OperationNotAllowed,
        "grab" => gpui::CursorStyle::OpenHand,
        "grabbing" => gpui::CursorStyle::ClosedHand,
        _ => panic!("unsupported CSS value for 'cursor': {s}"),
    }
}

#[doc(hidden)]
pub fn __resolve_border_style(s: &str) -> gpui::BorderStyle {
    match s {
        "solid" => gpui::BorderStyle::Solid,
        "dashed" => gpui::BorderStyle::Dashed,
        _ => panic!("unsupported CSS value for 'border-style': {s}"),
    }
}

#[doc(hidden)]
pub fn __resolve_font_style(s: &str) -> gpui::FontStyle {
    match s {
        "italic" => gpui::FontStyle::Italic,
        "normal" => gpui::FontStyle::Normal,
        _ => panic!("unsupported CSS value for 'font-style': {s}"),
    }
}

#[doc(hidden)]
pub fn __resolve_text_align(s: &str) -> gpui::TextAlign {
    match s {
        "left" => gpui::TextAlign::Left,
        "center" => gpui::TextAlign::Center,
        "right" => gpui::TextAlign::Right,
        "start" => crate::direction::__resolve_logical_text_align("start"),
        "end" => crate::direction::__resolve_logical_text_align("end"),
        _ => panic!("unsupported CSS value for 'text-align': {s}"),
    }
}

#[doc(hidden)]
pub fn __resolve_white_space(s: &str) -> gpui::WhiteSpace {
    match s {
        "nowrap" => gpui::WhiteSpace::Nowrap,
        "normal" => gpui::WhiteSpace::Normal,
        _ => panic!("unsupported CSS value for 'white-space': {s}"),
    }
}

#[doc(hidden)]
pub fn __resolve_text_overflow(s: &str) -> gpui::TextOverflow {
    match s {
        "ellipsis" => gpui::TextOverflow::Truncate(SharedString::new_static("…")),
        "clip" => gpui::TextOverflow::Truncate(SharedString::new_static("")),
        _ => panic!("unsupported text-overflow: {s}"),
    }
}

#[doc(hidden)]
pub fn __resolve_box_shadow(s: &str) -> Vec<gpui::BoxShadow> {
    match s {
        "none" => Vec::new(),
        "sm" => vec![
            gpui::BoxShadow {
                color: gpui::hsla(0., 0., 0., 0.1),
                offset: gpui::point(gpui::px(0.), gpui::px(1.)),
                blur_radius: gpui::px(3.),
                spread_radius: gpui::px(0.),
                inset: false,
            },
            gpui::BoxShadow {
                color: gpui::hsla(0., 0., 0., 0.1),
                offset: gpui::point(gpui::px(0.), gpui::px(1.)),
                blur_radius: gpui::px(2.),
                spread_radius: gpui::px(-1.),
                inset: false,
            },
        ],
        "md" => vec![
            gpui::BoxShadow {
                color: gpui::hsla(0., 0., 0., 0.1),
                offset: gpui::point(gpui::px(0.), gpui::px(4.)),
                blur_radius: gpui::px(6.),
                spread_radius: gpui::px(-1.),
                inset: false,
            },
            gpui::BoxShadow {
                color: gpui::hsla(0., 0., 0., 0.1),
                offset: gpui::point(gpui::px(0.), gpui::px(2.)),
                blur_radius: gpui::px(4.),
                spread_radius: gpui::px(-2.),
                inset: false,
            },
        ],
        "lg" => vec![
            gpui::BoxShadow {
                color: gpui::hsla(0., 0., 0., 0.1),
                offset: gpui::point(gpui::px(0.), gpui::px(10.)),
                blur_radius: gpui::px(15.),
                spread_radius: gpui::px(-3.),
                inset: false,
            },
            gpui::BoxShadow {
                color: gpui::hsla(0., 0., 0., 0.1),
                offset: gpui::point(gpui::px(0.), gpui::px(4.)),
                blur_radius: gpui::px(6.),
                spread_radius: gpui::px(-4.),
                inset: false,
            },
        ],
        "xl" => vec![
            gpui::BoxShadow {
                color: gpui::hsla(0., 0., 0., 0.1),
                offset: gpui::point(gpui::px(0.), gpui::px(20.)),
                blur_radius: gpui::px(25.),
                spread_radius: gpui::px(-5.),
                inset: false,
            },
            gpui::BoxShadow {
                color: gpui::hsla(0., 0., 0., 0.1),
                offset: gpui::point(gpui::px(0.), gpui::px(8.)),
                blur_radius: gpui::px(10.),
                spread_radius: gpui::px(-6.),
                inset: false,
            },
        ],
        _ => panic!("unsupported CSS value for 'box-shadow': {s}"),
    }
}

#[doc(hidden)]
pub fn __resolve_scrollbar_width(s: &str) -> Option<AbsoluteLength> {
    match s {
        "thin" => Some(AbsoluteLength::Pixels(gpui::px(4.))),
        "none" => Some(AbsoluteLength::Pixels(gpui::px(0.))),
        _ => Some(AbsoluteLength::Pixels(gpui::px(12.))),
    }
}

#[doc(hidden)]
pub fn __weight_from_number(n: i64) -> FontWeight {
    match n {
        100 => FontWeight::THIN,
        200 => FontWeight::EXTRA_LIGHT,
        300 => FontWeight::LIGHT,
        400 => FontWeight::NORMAL,
        500 => FontWeight::MEDIUM,
        600 => FontWeight::SEMIBOLD,
        700 => FontWeight::BOLD,
        800 => FontWeight::EXTRA_BOLD,
        900 => FontWeight::BLACK,
        _ => panic!("unsupported font-weight number: {n}"),
    }
}

#[doc(hidden)]
pub fn __weight_from_name(s: &str) -> FontWeight {
    match s {
        "thin" => FontWeight::THIN,
        "extra-light" => FontWeight::EXTRA_LIGHT,
        "light" => FontWeight::LIGHT,
        "normal" => FontWeight::NORMAL,
        "medium" => FontWeight::MEDIUM,
        "semibold" => FontWeight::SEMIBOLD,
        "bold" => FontWeight::BOLD,
        "extrabold" | "extra-bold" => FontWeight::EXTRA_BOLD,
        "black" => FontWeight::BLACK,
        _ => panic!("unsupported font-weight keyword: {s}"),
    }
}

#[doc(hidden)]
pub fn __apply_text_decoration(s: &mut StyleRefinement, kw: &str) {
    match kw {
        "underline" => {
            s.text.underline = Some(gpui::UnderlineStyle {
                thickness: gpui::px(1.),
                ..Default::default()
            });
        }
        "line-through" => {
            s.text.strikethrough = Some(gpui::StrikethroughStyle {
                thickness: gpui::px(1.),
                ..Default::default()
            });
        }
        "none" => {
            s.text.underline = None;
            s.text.strikethrough = None;
        }
        _ => panic!("unsupported CSS value for 'text-decoration': {kw}"),
    }
}

#[doc(hidden)]
pub fn __apply_text_decoration_style(s: &mut StyleRefinement, kw: &str) {
    let wavy = match kw {
        "solid" => false,
        "wavy" => true,
        _ => panic!("unsupported text-decoration-style: {kw}"),
    };
    s.text.underline.get_or_insert_with(Default::default).wavy = wavy;
}

// ---------------------------------------------------------------------------
// Portable theme schema
// ---------------------------------------------------------------------------

/// Light or dark appearance for a theme definition.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    /// A light theme.
    #[default]
    Light,
    /// A dark theme.
    Dark,
}

impl ThemeMode {
    /// Return the serialized mode name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

/// A portable theme containing only string-valued CSS custom properties.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeDefinition {
    /// Unique registry name.
    pub name: String,
    /// Light or dark appearance.
    pub mode: ThemeMode,
    /// CSS values keyed by custom-property name, with or without `--`.
    pub tokens: BTreeMap<String, String>,
}

impl ThemeDefinition {
    /// Create an empty named definition.
    pub fn new(name: impl Into<String>, mode: ThemeMode) -> Self {
        Self {
            name: name.into(),
            mode,
            tokens: BTreeMap::new(),
        }
    }

    /// Set a token value, normalizing its key.
    pub fn set_token(&mut self, name: impl Into<String>, value: impl Into<String>) -> &mut Self {
        self.tokens
            .insert(normalize_token_name(&name.into()), value.into());
        self
    }

    /// Parse this definition into a runtime typed theme.
    pub fn to_theme(&self) -> Result<Theme, ThemeError> {
        definition_to_theme(self)
    }
}

/// A versioned collection of theme definitions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeSet {
    /// Schema version; currently `1`.
    pub version: u32,
    /// Theme definitions.
    pub themes: Vec<ThemeDefinition>,
}

impl Default for ThemeSet {
    fn default() -> Self {
        Self {
            version: 1,
            themes: Vec::new(),
        }
    }
}

impl ThemeSet {
    /// Create a version 1 set.
    pub fn new(themes: Vec<ThemeDefinition>) -> Self {
        Self { version: 1, themes }
    }

    /// Parse a versioned set or a single theme definition.
    pub fn from_json(json: &str) -> Result<Self, ThemeError> {
        let value: serde_json::Value =
            serde_json::from_str(json).map_err(|source| ThemeError::Json { path: None, source })?;
        if value.get("themes").is_some() {
            let set: Self = serde_json::from_value(value)
                .map_err(|source| ThemeError::Json { path: None, source })?;
            if set.version != 1 {
                return Err(ThemeError::UnsupportedVersion(set.version));
            }
            Ok(set)
        } else {
            let definition: ThemeDefinition = serde_json::from_value(value)
                .map_err(|source| ThemeError::Json { path: None, source })?;
            Ok(Self::new(vec![definition]))
        }
    }

    /// Serialize this set as pretty JSON.
    pub fn to_json_string(&self) -> Result<String, ThemeError> {
        serde_json::to_string_pretty(self).map_err(ThemeError::Serialize)
    }
}

/// A built-in or host-supplied preset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThemePreset {
    /// The default light shadcn preset.
    Light,
    /// The default dark shadcn preset.
    Dark,
    /// A host-supplied preset.
    Custom(Rc<ThemeDefinition>),
}

impl ThemePreset {
    /// Find a built-in preset by name, or a custom definition in `custom`.
    pub fn lookup(name: &str, custom: &[Rc<ThemeDefinition>]) -> Option<Self> {
        let name = name.trim();
        match name.to_ascii_lowercase().as_str() {
            "light" | "default-light" | "default light" => Some(Self::Light),
            "dark" | "default-dark" | "default dark" => Some(Self::Dark),
            _ => custom
                .iter()
                .find(|definition| definition.name.eq_ignore_ascii_case(name))
                .cloned()
                .map(Self::Custom),
        }
    }

    /// The custom definition, or `None` for a built-in preset.
    pub fn definition(&self) -> Option<&ThemeDefinition> {
        match self {
            Self::Custom(definition) => Some(definition),
            Self::Light | Self::Dark => None,
        }
    }
}

/// Errors produced while validating or loading themes.
#[derive(Debug)]
pub enum ThemeError {
    /// JSON parsing failed, optionally for a specific file.
    Json {
        /// Source file for directory loads.
        path: Option<PathBuf>,
        /// JSON error.
        source: serde_json::Error,
    },
    /// JSON serialization failed.
    Serialize(serde_json::Error),
    /// Unsupported schema version.
    UnsupportedVersion(u32),
    /// A theme has an empty name.
    EmptyName,
    /// More than one definition uses the same name.
    DuplicateName(String),
    /// A theme contains an empty or duplicate normalized token.
    InvalidTokenName {
        /// Theme name.
        theme: String,
        /// Offending normalized token.
        token: String,
    },
    /// A length-like token is a bare number.
    UnitRequired {
        /// Token name.
        token: String,
        /// Original value.
        value: String,
    },
    /// A token has an invalid value.
    InvalidToken {
        /// Theme name.
        theme: String,
        /// Token name.
        token: String,
        /// Parser detail.
        message: String,
    },
    /// Filesystem access failed.
    Io {
        /// Path involved.
        path: PathBuf,
        /// I/O error.
        source: std::io::Error,
    },
    /// Directory watching is not available on this target.
    WatchUnsupported,
}

impl std::fmt::Display for ThemeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Json {
                path: Some(path),
                source,
            } => {
                write!(f, "{}: {source}", path.display())
            }
            Self::Json { path: None, source } => write!(f, "invalid theme JSON: {source}"),
            Self::Serialize(source) => write!(f, "could not serialize theme JSON: {source}"),
            Self::UnsupportedVersion(version) => {
                write!(f, "unsupported theme set version {version}; expected 1")
            }
            Self::EmptyName => write!(f, "theme name must not be empty"),
            Self::DuplicateName(name) => write!(f, "duplicate theme name '{name}'"),
            Self::InvalidTokenName { theme, token } => {
                write!(f, "empty or duplicate token '{token}' in theme '{theme}'")
            }
            Self::UnitRequired { token, value } => write!(
                f,
                "length token '{token}' value '{value}' requires a unit (px, rem, or %)"
            ),
            Self::InvalidToken {
                theme,
                token,
                message,
            } => {
                write!(f, "invalid token '{token}' in theme '{theme}': {message}")
            }
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::WatchUnsupported => {
                write!(f, "theme directory watching is unsupported on WASM")
            }
        }
    }
}

impl std::error::Error for ThemeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json { source, .. } | Self::Serialize(source) => Some(source),
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// Normalize a token key by trimming it and removing one leading `--`.
pub fn normalize_token_name(name: &str) -> String {
    name.trim()
        .strip_prefix("--")
        .unwrap_or(name.trim())
        .to_owned()
}

fn looks_like_length(token: &str) -> bool {
    const EXACT: &[&str] = &[
        "radius",
        "gap",
        "padding",
        "margin",
        "width",
        "height",
        "size",
        "font-size",
        "border-width",
        "border-radius",
        "letter-spacing",
        "leading",
    ];
    EXACT.contains(&token)
        || token.ends_with("-radius")
        || token.starts_with("radius-")
        || token.starts_with("gap-")
        || token.starts_with("padding-")
        || token.starts_with("margin-")
        || token.starts_with("spacing-")
        || token.ends_with("-width")
        || token.ends_with("-height")
        || token.ends_with("-size")
        || token.ends_with("-spacing")
        || token.starts_with("leading-")
        || token.ends_with("-length")
}

fn parse_length_token(token: &str, value: &str) -> Result<CssValue, ThemeError> {
    let invalid = || ThemeError::InvalidToken {
        theme: String::new(),
        token: token.to_owned(),
        message: format!("'{value}' is not a valid length"),
    };
    if value == "auto" {
        return Ok(CssValue::Length(Length::Auto));
    }
    let (number, unit) = if let Some(number) = value.strip_suffix("px") {
        (number, "px")
    } else if let Some(number) = value.strip_suffix("rem") {
        (number, "rem")
    } else if let Some(number) = value.strip_suffix('%') {
        (number, "%")
    } else {
        if value.parse::<f32>().is_ok() {
            return Err(ThemeError::UnitRequired {
                token: token.to_owned(),
                value: value.to_owned(),
            });
        }
        return Err(invalid());
    };
    let number = number.parse::<f32>().map_err(|_| invalid())?;
    if !number.is_finite() {
        return Err(invalid());
    }
    match unit {
        "px" => Ok(CssValue::AbsoluteLength(px(number).into())),
        "rem" => Ok(CssValue::AbsoluteLength(gpui::rems(number).into())),
        "%" => Ok(CssValue::DefiniteLength(relative(number / 100.0))),
        _ => unreachable!(),
    }
}

fn is_recognized_color(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    value.starts_with('#')
        || ["rgb(", "rgba(", "hsl(", "hsla(", "oklch("]
            .iter()
            .any(|prefix| lower.starts_with(prefix))
}

fn parse_token_value(token: &str, value: &str) -> Result<CssValue, ThemeError> {
    if looks_like_length(token) {
        return parse_length_token(token, value);
    }
    match crate::canvas::parse_color(value) {
        Ok(color) => return Ok(CssValue::Color(color)),
        Err(_) if is_recognized_color(value) => {
            return Err(ThemeError::InvalidToken {
                theme: String::new(),
                token: token.to_owned(),
                message: format!("malformed color '{value}'"),
            })
        }
        Err(_) => {}
    }
    if let Ok(number) = value.parse::<f32>() {
        if number.is_finite() {
            return Ok(CssValue::Number(number));
        }
    }
    if value.is_empty() {
        return Err(ThemeError::InvalidToken {
            theme: String::new(),
            token: token.to_owned(),
            message: "value must not be empty".into(),
        });
    }
    Ok(CssValue::Keyword(SharedString::from(value.to_owned())))
}

fn normalize_definition_tokens(
    definition: &ThemeDefinition,
) -> Result<BTreeMap<String, String>, ThemeError> {
    if definition.name.trim().is_empty() {
        return Err(ThemeError::EmptyName);
    }
    let mut tokens = BTreeMap::new();
    for (raw_token, value) in &definition.tokens {
        let token = normalize_token_name(raw_token);
        if token.is_empty() || tokens.insert(token.clone(), value.clone()).is_some() {
            return Err(ThemeError::InvalidTokenName {
                theme: definition.name.clone(),
                token,
            });
        }
    }
    Ok(tokens)
}

fn definition_to_theme(definition: &ThemeDefinition) -> Result<Theme, ThemeError> {
    let tokens = normalize_definition_tokens(definition)?;
    let mut theme = Theme::new();
    for (token, raw_value) in tokens {
        let value = parse_token_value(&token, &raw_value).map_err(|error| match error {
            ThemeError::InvalidToken { message, .. } => ThemeError::InvalidToken {
                theme: definition.name.clone(),
                token: token.clone(),
                message,
            },
            other => other,
        })?;
        if requires_absolute_length(&token)
            && matches!(value, CssValue::DefiniteLength(DefiniteLength::Fraction(_)))
        {
            return Err(ThemeError::InvalidToken {
                theme: definition.name.clone(),
                token,
                message: "this length must use px or rem, not %".into(),
            });
        }
        theme.vars.insert(token, value);
    }
    Ok(theme)
}

fn requires_absolute_length(token: &str) -> bool {
    token == "font-size"
        || token == "scrollbar-width"
        || token.contains("radius")
        || (token.starts_with("border-") && token.ends_with("-width"))
}

#[derive(Clone)]
struct RegistryEntry {
    definition: ThemeDefinition,
    theme: Theme,
    source: Option<PathBuf>,
}

fn prepare_definitions(
    definitions: impl IntoIterator<Item = ThemeDefinition>,
) -> Result<BTreeMap<String, RegistryEntry>, ThemeError> {
    let mut prepared = BTreeMap::new();
    for mut definition in definitions {
        if definition.name.trim().is_empty() {
            return Err(ThemeError::EmptyName);
        }
        definition.name = definition.name.trim().to_owned();
        definition.tokens = normalize_definition_tokens(&definition)?;
        let theme = definition_to_theme(&definition)?;
        let name = definition.name.clone();
        if prepared.contains_key(&name) {
            return Err(ThemeError::DuplicateName(name));
        }
        prepared.insert(
            name,
            RegistryEntry {
                definition,
                theme,
                source: None,
            },
        );
    }
    Ok(prepared)
}

/// Result of importing a gpui-kit theme document.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GpuiKitImport {
    /// Definitions created from explicitly supported keys.
    pub definitions: Vec<ThemeDefinition>,
    /// Unmapped source keys, prefixed by theme name and sorted.
    pub unsupported_keys: BTreeSet<String>,
}

/// Import the explicitly supported color subset of a gpui-kit theme document.
///
/// Hover/active variants, typography, syntax highlighting, motion, and other
/// component-specific values are retained in [`GpuiKitImport::unsupported_keys`]
/// rather than assigned to a potentially unrelated vgui token.
pub fn import_gpui_kit_theme(json: &str) -> Result<GpuiKitImport, ThemeError> {
    let source: serde_json::Value =
        serde_json::from_str(json).map_err(|source| ThemeError::Json { path: None, source })?;
    let themes = source
        .get("themes")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| ThemeError::InvalidToken {
            theme: String::new(),
            token: "themes".into(),
            message: "gpui-kit import requires a themes array".into(),
        })?;
    let mut import = GpuiKitImport::default();
    for source_theme in themes {
        let name = source_theme
            .get("name")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .ok_or(ThemeError::EmptyName)?
            .to_owned();
        let mode = match source_theme.get("mode").and_then(serde_json::Value::as_str) {
            Some("dark") => ThemeMode::Dark,
            Some("light") | None => ThemeMode::Light,
            Some(other) => {
                return Err(ThemeError::InvalidToken {
                    theme: name,
                    token: "mode".into(),
                    message: format!("unknown theme mode '{other}'"),
                })
            }
        };
        let mut definition = ThemeDefinition::new(name.clone(), mode);
        if let Some(radius) = source_theme
            .get("radius")
            .and_then(serde_json::Value::as_u64)
        {
            definition.set_token("radius", format!("{radius}px"));
        }
        if let Some(colors) = source_theme.get("colors").and_then(|v| v.as_object()) {
            for (key, value) in colors {
                let Some(value) = value.as_str() else {
                    import
                        .unsupported_keys
                        .insert(format!("{name}.colors.{key}"));
                    continue;
                };
                if let Some(token) = gpui_kit_token(key) {
                    definition.set_token(token, value);
                } else {
                    import
                        .unsupported_keys
                        .insert(format!("{name}.colors.{key}"));
                }
            }
        }
        if let Some(object) = source_theme.as_object() {
            for (section, value) in object {
                if !matches!(section.as_str(), "name" | "mode" | "colors" | "radius") {
                    let detail = if value.is_object() {
                        format!("{name}.{section}")
                    } else {
                        format!("{name}.{section} (unsupported)")
                    };
                    import.unsupported_keys.insert(detail);
                }
            }
        }
        if !definition.tokens.is_empty() {
            import.definitions.push(definition);
        }
    }
    Ok(import)
}

fn gpui_kit_token(key: &str) -> Option<&'static str> {
    match key {
        "background"
        | "foreground"
        | "card"
        | "card-foreground"
        | "popover"
        | "popover-foreground"
        | "primary"
        | "primary-foreground"
        | "secondary"
        | "secondary-foreground"
        | "muted"
        | "muted-foreground"
        | "accent"
        | "accent-foreground"
        | "destructive"
        | "destructive-foreground"
        | "border"
        | "input"
        | "ring"
        | "sidebar"
        | "sidebar-foreground"
        | "sidebar-primary"
        | "sidebar-primary-foreground"
        | "sidebar-accent"
        | "sidebar-accent-foreground"
        | "sidebar-border"
        | "sidebar-ring" => Some(match key {
            "background" => "background",
            "foreground" => "foreground",
            "card" => "card",
            "card-foreground" => "card-foreground",
            "popover" => "popover",
            "popover-foreground" => "popover-foreground",
            "primary" => "primary",
            "primary-foreground" => "primary-foreground",
            "secondary" => "secondary",
            "secondary-foreground" => "secondary-foreground",
            "muted" => "muted",
            "muted-foreground" => "muted-foreground",
            "accent" => "accent",
            "accent-foreground" => "accent-foreground",
            "destructive" => "destructive",
            "destructive-foreground" => "destructive-foreground",
            "border" => "border",
            "input" => "input",
            "ring" => "ring",
            "sidebar" => "sidebar",
            "sidebar-foreground" => "sidebar-foreground",
            "sidebar-primary" => "sidebar-primary",
            "sidebar-primary-foreground" => "sidebar-primary-foreground",
            "sidebar-accent" => "sidebar-accent",
            "sidebar-accent-foreground" => "sidebar-accent-foreground",
            "sidebar-border" => "sidebar-border",
            "sidebar-ring" => "sidebar-ring",
            _ => unreachable!(),
        }),
        "card.background" => Some("card"),
        "card.foreground" => Some("card-foreground"),
        "popover.background" => Some("popover"),
        "popover.foreground" => Some("popover-foreground"),
        "primary.background" => Some("primary"),
        "primary.foreground" => Some("primary-foreground"),
        "secondary.background" => Some("secondary"),
        "secondary.foreground" => Some("secondary-foreground"),
        "muted.background" => Some("muted"),
        "muted.foreground" => Some("muted-foreground"),
        "accent.background" => Some("accent"),
        "accent.foreground" => Some("accent-foreground"),
        "danger.background" | "destructive.background" => Some("destructive"),
        "danger.foreground" | "destructive.foreground" => Some("destructive-foreground"),
        "input.border" | "input.background" => Some("input"),
        "sidebar.background" => Some("sidebar"),
        "sidebar.foreground" => Some("sidebar-foreground"),
        "sidebar.primary.background" => Some("sidebar-primary"),
        "sidebar.primary.foreground" => Some("sidebar-primary-foreground"),
        "sidebar.accent.background" => Some("sidebar-accent"),
        "sidebar.accent.foreground" => Some("sidebar-accent-foreground"),
        "sidebar.border" => Some("sidebar-border"),
        "sidebar.ring" => Some("sidebar-ring"),
        _ => None,
    }
}

struct RegistryState {
    themes: BTreeMap<String, RegistryEntry>,
    directory: Option<PathBuf>,
    #[cfg(not(target_family = "wasm"))]
    files: BTreeMap<PathBuf, Vec<u8>>,
}

/// An atomically replaced, sorted collection of validated themes.
pub struct ThemeRegistry {
    state: Rc<RefCell<RegistryState>>,
    watch_task: Option<Rc<Task<()>>>,
}

impl Default for ThemeRegistry {
    fn default() -> Self {
        Self {
            state: Rc::new(RefCell::new(RegistryState {
                themes: BTreeMap::new(),
                directory: None,
                #[cfg(not(target_family = "wasm"))]
                files: BTreeMap::new(),
            })),
            watch_task: None,
        }
    }
}

impl std::fmt::Debug for ThemeRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let state = self.state.borrow();
        f.debug_struct("ThemeRegistry")
            .field("names", &state.themes.keys().collect::<Vec<_>>())
            .field("directory", &state.directory)
            .finish_non_exhaustive()
    }
}

impl ThemeRegistry {
    /// Create an empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register one definition, optionally replacing an existing name.
    pub fn register(
        &mut self,
        definition: ThemeDefinition,
        replace: bool,
    ) -> Result<(), ThemeError> {
        self.register_set(ThemeSet::new(vec![definition]), replace)
    }

    /// Validate and register a complete set before modifying the registry.
    pub fn register_set(&mut self, set: ThemeSet, replace: bool) -> Result<(), ThemeError> {
        let prepared = prepare_definitions(set.themes)?;
        let state = self.state.borrow();
        if !replace {
            if let Some(name) = prepared
                .keys()
                .find(|name| state.themes.contains_key(*name))
            {
                return Err(ThemeError::DuplicateName(name.clone()));
            }
        }
        drop(state);
        let mut state = self.state.borrow_mut();
        if replace {
            state.themes = prepared;
        } else {
            state.themes.extend(prepared);
        }
        Ok(())
    }

    /// Parse and atomically register a theme set or single definition.
    pub fn load_str(&mut self, json: &str, replace: bool) -> Result<(), ThemeError> {
        let set = ThemeSet::from_json(json)?;
        self.register_set(set, replace)
    }

    /// Load all JSON files from a directory, validate the complete result, and
    /// then apply it. A bad file leaves the previous registry unchanged.
    #[cfg(not(target_family = "wasm"))]
    pub fn load_dir(&mut self, path: impl AsRef<Path>, replace: bool) -> Result<(), ThemeError> {
        let path = path.as_ref();
        let files = read_theme_bytes(path)?;
        let prepared = parse_theme_files(&files)?;
        let mut state = self.state.borrow_mut();
        if !replace {
            if let Some(name) = prepared
                .keys()
                .find(|name| state.themes.contains_key(*name))
            {
                return Err(ThemeError::DuplicateName(name.clone()));
            }
        }
        let entries = prepared.into_iter().map(|(name, mut entry)| {
            entry.source = entry.source.clone();
            (name, entry)
        });
        if replace {
            state.themes.clear();
        }
        state.themes.extend(entries);
        state.directory = Some(path.to_owned());
        state.files = files;
        Ok(())
    }

    /// Return an owned sorted list of theme names.
    pub fn names(&self) -> Vec<String> {
        self.state.borrow().themes.keys().cloned().collect()
    }

    /// Return an owned sorted list of theme names.
    pub fn name_list(&self) -> Vec<String> {
        self.names()
    }

    /// Look up a definition.
    pub fn definition(&self, name: &str) -> Option<ThemeDefinition> {
        self.state
            .borrow()
            .themes
            .get(name)
            .map(|entry| entry.definition.clone())
    }

    /// Look up a parsed theme.
    pub fn theme(&self, name: &str) -> Option<Theme> {
        self.state
            .borrow()
            .themes
            .get(name)
            .map(|entry| entry.theme.clone())
    }

    /// Return the file from which a directory-loaded theme came.
    pub fn source_path(&self, name: &str) -> Option<PathBuf> {
        self.state
            .borrow()
            .themes
            .get(name)
            .and_then(|entry| entry.source.clone())
    }

    /// Serialize all registered definitions into a versioned set.
    pub fn to_set(&self) -> ThemeSet {
        ThemeSet::new(
            self.state
                .borrow()
                .themes
                .values()
                .map(|entry| entry.definition.clone())
                .collect(),
        )
    }

    /// Serialize all registered definitions as pretty JSON.
    pub fn to_json_string(&self) -> Result<String, ThemeError> {
        self.to_set().to_json_string()
    }

    /// Check the watched directory's bytes and reload when changed.
    ///
    /// Returns `true` only when the validated theme document changed. Invalid
    /// bytes or definitions preserve the previous registry.
    #[cfg(not(target_family = "wasm"))]
    pub fn reload_changed(&mut self) -> Result<bool, ThemeError> {
        let (directory, previous_files, before) = {
            let state = self.state.borrow();
            let Some(directory) = state.directory.clone() else {
                return Ok(false);
            };
            (directory, state.files.clone(), state.themes.clone())
        };
        let files = read_theme_bytes(&directory)?;
        if files == previous_files {
            return Ok(false);
        }
        let prepared = parse_theme_files(&files)?;
        let after: BTreeMap<String, RegistryEntry> = prepared;
        if theme_definitions_equal(&before, &after) {
            let mut state = self.state.borrow_mut();
            state.files = files;
            return Ok(false);
        }
        let mut state = self.state.borrow_mut();
        state.themes = after;
        state.files = files;
        Ok(true)
    }

    /// Poll a directory on GPUI's foreground executor and retain the task.
    ///
    /// `on_change` runs after each changed or failed reload. The callback may
    /// install a returned theme through [`set_theme`] and trigger a redraw.
    #[cfg(not(target_family = "wasm"))]
    pub fn watch_dir<F>(
        &mut self,
        directory: impl Into<PathBuf>,
        interval: Duration,
        cx: &mut App,
        on_change: F,
    ) -> Result<(), ThemeError>
    where
        F: Fn(Result<bool, ThemeError>, &mut App) + 'static,
    {
        let directory = directory.into();
        self.load_dir(&directory, true)?;
        let state = self.state.clone();
        let interval = interval.max(Duration::from_millis(50));
        let task = cx.to_async().spawn(async move |cx| loop {
            cx.background_executor().timer(interval).await;
            let result = reload_shared(&state);
            if !matches!(&result, Ok(false)) {
                cx.update(|cx| on_change(result, cx));
            }
        });
        self.watch_task = Some(Rc::new(task));
        Ok(())
    }

    /// WASM does not provide filesystem directory watching.
    #[cfg(target_family = "wasm")]
    pub fn watch_dir<F>(
        &mut self,
        _directory: impl Into<PathBuf>,
        _interval: Duration,
        _cx: &mut App,
        _on_change: F,
    ) -> Result<(), ThemeError>
    where
        F: Fn(Result<bool, ThemeError>, &mut App) + 'static,
    {
        Err(ThemeError::WatchUnsupported)
    }

    /// Stop the active polling task.
    pub fn stop_watching(&mut self) {
        self.watch_task = None;
    }
}

#[cfg(not(target_family = "wasm"))]
fn reload_shared(state: &Rc<RefCell<RegistryState>>) -> Result<bool, ThemeError> {
    let (directory, previous_files, before) = {
        let state = state.borrow();
        let Some(directory) = state.directory.clone() else {
            return Ok(false);
        };
        (directory, state.files.clone(), state.themes.clone())
    };
    let files = read_theme_bytes(&directory)?;
    if files == previous_files {
        return Ok(false);
    }
    let after = parse_theme_files(&files)?;
    let changed = !theme_definitions_equal(&before, &after);
    let mut state = state.borrow_mut();
    state.themes = after;
    state.files = files;
    Ok(changed)
}

#[cfg(not(target_family = "wasm"))]
fn theme_definitions_equal(
    before: &BTreeMap<String, RegistryEntry>,
    after: &BTreeMap<String, RegistryEntry>,
) -> bool {
    before.len() == after.len()
        && before.iter().all(|(name, entry)| {
            after
                .get(name)
                .is_some_and(|other| entry.definition == other.definition)
        })
}

#[cfg(not(target_family = "wasm"))]
fn read_theme_bytes(path: &Path) -> Result<BTreeMap<PathBuf, Vec<u8>>, ThemeError> {
    let read_dir = std::fs::read_dir(path).map_err(|source| ThemeError::Io {
        path: path.to_owned(),
        source,
    })?;
    let mut files = BTreeMap::new();
    for item in read_dir {
        let item = item.map_err(|source| ThemeError::Io {
            path: path.to_owned(),
            source,
        })?;
        let file = item.path();
        if !file.is_file() || file.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let bytes = std::fs::read(&file).map_err(|source| ThemeError::Io {
            path: file.clone(),
            source,
        })?;
        files.insert(file, bytes);
    }
    Ok(files)
}

#[cfg(not(target_family = "wasm"))]
fn parse_theme_files(
    files: &BTreeMap<PathBuf, Vec<u8>>,
) -> Result<BTreeMap<String, RegistryEntry>, ThemeError> {
    let mut all = Vec::new();
    for (path, bytes) in files {
        let json = std::str::from_utf8(bytes).map_err(|_| ThemeError::InvalidToken {
            theme: path.display().to_string(),
            token: "encoding".into(),
            message: "theme JSON must be UTF-8".into(),
        })?;
        let set = ThemeSet::from_json(json).map_err(|error| match error {
            ThemeError::Json { source, .. } => ThemeError::Json {
                path: Some(path.clone()),
                source,
            },
            other => other,
        })?;
        all.extend(set.themes.into_iter().map(|definition| {
            let mut definition = definition;
            definition.name = definition.name.trim().to_owned();
            (definition, path.clone())
        }));
    }
    let mut prepared = BTreeMap::new();
    for (definition, path) in all {
        let mut one = prepare_definitions([definition])?;
        let (name, mut entry) = one.pop_first().expect("one definition");
        if prepared.contains_key(&name) {
            return Err(ThemeError::DuplicateName(name));
        }
        entry.source = Some(path);
        prepared.insert(name, entry);
    }
    Ok(prepared)
}

#[cfg(not(target_family = "wasm"))]
#[cfg(test)]
mod registry_tests {
    use super::*;

    fn definition(name: &str) -> ThemeDefinition {
        let mut definition = ThemeDefinition::new(name, ThemeMode::Light);
        definition.set_token("background", "#ffffff");
        definition
    }

    #[test]
    fn registry_imports_json_replaces_and_rejects_duplicates_atomically() {
        let mut registry = ThemeRegistry::new();
        registry.register(definition("paper"), false).unwrap();
        assert_eq!(registry.names(), vec!["paper"]);
        assert!(registry.register(definition("paper"), false).is_err());

        let json = r##"{
            "name": "night",
            "mode": "dark",
            "tokens": {"background": "#101010", "foreground": "#fafafa"}
        }"##;
        registry.load_str(json, false).unwrap();
        assert_eq!(registry.names(), vec!["night", "paper"]);
        assert_eq!(registry.definition("night").unwrap().mode, ThemeMode::Dark);
        assert!(registry.theme("night").is_some());

        let invalid = r##"{"name":"broken","mode":"dark","tokens":{"background":"#xyz"}}"##;
        assert!(registry.load_str(invalid, false).is_err());
        assert_eq!(registry.names(), vec!["night", "paper"]);

        registry.load_str(json, true).unwrap();
        assert_eq!(registry.names(), vec!["night"]);
        assert_eq!(registry.to_set().themes.len(), 1);
    }

    #[test]
    fn gpui_kit_import_preserves_source_tokens() {
        let json =
            r##"{"themes":[{"name":"kit","mode":"dark","colors":{"background":"#111111"}}]}"##;
        let imported = import_gpui_kit_theme(json).unwrap();
        let definition = &imported.definitions[0];
        assert_eq!(definition.name, "kit");
        assert_eq!(definition.mode, ThemeMode::Dark);
        assert!(!definition.tokens.is_empty());
    }
}
