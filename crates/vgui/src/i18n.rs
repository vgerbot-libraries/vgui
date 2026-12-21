//! Reactive localization with nested catalogs, interpolation and CLDR plurals.
//!
//! [`I18nCore`] contains the locale state and message layers without touching
//! GPUI. The thread-local facade adds reactive subscriptions for render scopes.
//! Applications register messages in the user layer; built-in component catalogs
//! use a separate layer that never overrides them, regardless of registration
//! order.
//!
//! ```
//! use vgui::{i18n, translate};
//! i18n! {
//!     "en" => { "greeting" => "Hello", "farewell" => "Goodbye" },
//!     "zh" => { "greeting" => "你好", "farewell" => "再见" }
//! }
//! assert_eq!(translate("greeting"), "Hello");
//! ```

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fmt;

use gpui::App;
use icu_locale_core::Locale;
use icu_plurals::PluralRules;
pub use icu_plurals::{PluralCategory, PluralOperands};
use serde_json::Value;

use crate::reactive::{create_signal, on_cleanup, WriteSignal};

/// The default locale used before the first [`set_locale`].
pub const DEFAULT_LOCALE: &str = "en";

/// Errors produced by catalog parsing and checked interpolation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum I18nError {
    /// A catalog value or JSON document is invalid at `path`.
    InvalidCatalog {
        /// Dot-separated path of the invalid value; `$` for the document root.
        path: String,
        /// Parser or shape error.
        message: String,
    },
    /// A translation contains a placeholder absent from the supplied variables.
    MissingVariable {
        /// Translation key containing the placeholder.
        key: String,
        /// Placeholder name without `%{` and `}`.
        name: String,
    },
}

impl I18nError {
    fn catalog(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self::InvalidCatalog {
            path: path.into(),
            message: message.into(),
        }
    }

    /// Returns the invalid catalog path, or `None` for interpolation errors.
    pub fn path(&self) -> Option<&str> {
        match self {
            Self::InvalidCatalog { path, .. } => Some(path),
            Self::MissingVariable { .. } => None,
        }
    }
}

impl fmt::Display for I18nError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCatalog { path, message } => {
                write!(f, "invalid i18n catalog at `{path}`: {message}")
            }
            Self::MissingVariable { key, name } => {
                write!(f, "missing variable `{name}` in translation key `{key}`")
            }
        }
    }
}

impl std::error::Error for I18nError {}

#[derive(Clone, Debug)]
enum Message {
    Text(String),
    Plural(BTreeMap<PluralCategory, String>),
}

/// A locale's messages and plural forms.
#[derive(Clone, Debug, Default)]
pub struct Catalog {
    messages: BTreeMap<String, Message>,
}

impl Catalog {
    /// Build a catalog from flat message pairs.
    pub fn from_pairs<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let mut catalog = Self::default();
        for (key, value) in pairs {
            catalog.insert(key, value);
        }
        catalog
    }

    /// Parse a JSON catalog.
    ///
    /// Nested objects become dot-separated keys. An object whose keys are CLDR
    /// categories (`zero`, `one`, `two`, `few`, `many`, `other`) is a plural
    /// message; all its values must be strings. Parsing is transactional: an
    /// error does not produce a partially populated catalog.
    pub fn from_json(json: &str) -> Result<Self, I18nError> {
        let value: Value = serde_json::from_str(json)
            .map_err(|error| I18nError::catalog("$", error.to_string()))?;
        let Value::Object(object) = value else {
            return Err(I18nError::catalog("$", "catalog root must be an object"));
        };

        let mut catalog = Self::default();
        for (key, value) in object {
            insert_json_value(&mut catalog, value, &key)?;
        }
        Ok(catalog)
    }

    /// Insert or replace a plain message.
    pub fn insert(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.messages
            .insert(key.into(), Message::Text(value.into()));
    }

    /// Insert or replace all forms of a plural message.
    pub fn insert_plural(
        &mut self,
        key: impl Into<String>,
        forms: impl IntoIterator<Item = (PluralCategory, String)>,
    ) {
        self.messages
            .insert(key.into(), Message::Plural(forms.into_iter().collect()));
    }

    /// Number of distinct message keys, including plural messages once.
    pub fn len(&self) -> usize {
        self.messages.len()
    }

    /// Whether this catalog contains no messages.
    pub fn is_empty(&self) -> bool {
        self.messages.is_empty()
    }
}

fn join_path(parent: &str, child: &str) -> String {
    if parent.is_empty() {
        child.to_string()
    } else {
        format!("{parent}.{child}")
    }
}

fn category_name(category: &str) -> Option<PluralCategory> {
    PluralCategory::get_for_cldr_string(category)
}

fn insert_json_value(catalog: &mut Catalog, value: Value, key: &str) -> Result<(), I18nError> {
    match value {
        Value::String(text) => insert_unique(catalog, key, Message::Text(text)),
        Value::Object(object) => {
            if object.is_empty() {
                return Err(I18nError::catalog(key, "message object cannot be empty"));
            }

            if object.keys().any(|name| category_name(name).is_some()) {
                let mut forms = BTreeMap::new();
                for (name, value) in object {
                    let path = join_path(key, &name);
                    let category = category_name(&name).ok_or_else(|| {
                        I18nError::catalog(
                            &path,
                            "unknown plural category; expected zero, one, two, few, many, or other",
                        )
                    })?;
                    let text = value.as_str().ok_or_else(|| {
                        I18nError::catalog(&path, "plural message forms must be strings")
                    })?;
                    forms.insert(category, text.to_string());
                }
                insert_unique(catalog, key, Message::Plural(forms))
            } else {
                for (child, value) in object {
                    insert_json_value(catalog, value, &join_path(key, &child))?;
                }
                Ok(())
            }
        }
        _ => Err(I18nError::catalog(
            key,
            "message must be a string, a nested object, or a plural object",
        )),
    }
}

fn insert_unique(catalog: &mut Catalog, key: &str, message: Message) -> Result<(), I18nError> {
    if catalog.messages.contains_key(key) {
        return Err(I18nError::catalog(
            key,
            "duplicate message key after flattening",
        ));
    }
    catalog.messages.insert(key.to_string(), message);
    Ok(())
}

/// A locale-aware message catalog with user and built-in layers.
#[derive(Clone, Debug)]
pub struct I18nCore {
    locale: String,
    fallback_locales: Vec<String>,
    user: BTreeMap<String, Catalog>,
    builtin: BTreeMap<String, Catalog>,
}

impl Default for I18nCore {
    fn default() -> Self {
        Self::new(DEFAULT_LOCALE)
    }
}

impl I18nCore {
    /// Create an empty core for `locale`, falling back to English by default.
    pub fn new(locale: impl Into<String>) -> Self {
        Self {
            locale: locale.into(),
            fallback_locales: vec![DEFAULT_LOCALE.to_string()],
            user: BTreeMap::new(),
            builtin: BTreeMap::new(),
        }
    }

    /// Current locale.
    pub fn locale(&self) -> &str {
        if self.locale.is_empty() {
            DEFAULT_LOCALE
        } else {
            &self.locale
        }
    }

    /// Change the active locale, returning whether it changed.
    pub fn set_locale(&mut self, locale: impl Into<String>) -> bool {
        let locale = locale.into();
        if self.locale == locale {
            false
        } else {
            self.locale = locale;
            true
        }
    }

    /// Replace the configured fallback chain.
    pub fn set_fallback_locales<I, S>(&mut self, locales: I) -> bool
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let locales = locales.into_iter().map(Into::into).collect::<Vec<_>>();
        if self.fallback_locales == locales {
            false
        } else {
            self.fallback_locales = locales;
            true
        }
    }

    /// Configured fallback locales after the active locale and its language.
    pub fn fallback_locales(&self) -> &[String] {
        &self.fallback_locales
    }

    /// Merge messages into the application layer for `locale`.
    pub fn register_messages<'a>(
        &mut self,
        locale: &str,
        pairs: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) {
        self.register_catalog(locale, Catalog::from_pairs(pairs));
    }

    /// Merge a catalog into the application layer for `locale`.
    pub fn register_catalog(&mut self, locale: &str, catalog: Catalog) {
        let target = self.user.entry(locale.to_string()).or_default();
        merge_catalog(target, catalog);
    }

    /// Merge messages into the built-in layer for `locale`.
    pub fn register_builtin_messages<'a>(
        &mut self,
        locale: &str,
        pairs: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) {
        self.register_builtin_catalog(locale, Catalog::from_pairs(pairs));
    }

    /// Merge a catalog into the built-in layer for `locale`.
    pub fn register_builtin_catalog(&mut self, locale: &str, catalog: Catalog) {
        let target = self.builtin.entry(locale.to_string()).or_default();
        merge_catalog(target, catalog);
    }

    /// Parse and atomically merge JSON into the application layer.
    pub fn load_catalog_json(&mut self, locale: &str, json: &str) -> Result<(), I18nError> {
        let catalog = Catalog::from_json(json)?;
        self.register_catalog(locale, catalog);
        Ok(())
    }

    /// Parse and atomically merge JSON into the built-in layer.
    pub fn load_builtin_catalog_json(&mut self, locale: &str, json: &str) -> Result<(), I18nError> {
        let catalog = Catalog::from_json(json)?;
        self.register_builtin_catalog(locale, catalog);
        Ok(())
    }

    /// Translate and interpolate `%{name}` placeholders.
    ///
    /// Every occurrence is replaced. Missing variables and malformed
    /// placeholders are preserved verbatim.
    pub fn translate_with(&self, key: &str, args: &[(&str, &str)]) -> String {
        self.translate_inner(key, args.iter().copied(), None).0
    }

    /// Checked interpolation: returns the first missing variable.
    pub fn translate_checked(&self, key: &str, args: &[(&str, &str)]) -> Result<String, I18nError> {
        let (text, missing) = self.translate_inner(key, args.iter().copied(), None);
        match missing {
            Some(name) => Err(I18nError::MissingVariable {
                key: key.to_string(),
                name,
            }),
            None => Ok(text),
        }
    }

    /// Select a plural form for `count`, interpolate it, and provide `%{count}`.
    ///
    /// The count argument is inserted automatically and overrides any supplied
    /// variable with the same name.
    pub fn translate_count<N>(&self, key: &str, count: N, args: &[(&str, &str)]) -> String
    where
        N: Into<PluralOperands> + ToString,
    {
        let count_text = count.to_string();
        let operands = count.into();
        self.translate_inner(
            key,
            args.iter().copied().filter(|(name, _)| *name != "count"),
            Some((operands, &count_text)),
        )
        .0
    }

    /// Translate `key` without variables.
    pub fn translate(&self, key: &str) -> String {
        self.translate_with(key, &[])
    }

    fn translate_inner<I, K, V>(
        &self,
        key: &str,
        args: I,
        count: Option<(PluralOperands, &str)>,
    ) -> (String, Option<String>)
    where
        I: IntoIterator<Item = (K, V)>,
        K: AsRef<str>,
        V: ToString,
    {
        let mut variables = BTreeMap::new();
        for (name, value) in args {
            variables.insert(name.as_ref().to_string(), value.to_string());
        }
        let operands = if let Some((operands, count_text)) = count {
            variables.insert("count".to_string(), count_text.to_string());
            Some(operands)
        } else {
            None
        };

        let template = self.resolve_template(key, operands).unwrap_or(key);
        interpolate(template, &variables)
    }

    fn resolve_template(&self, key: &str, operands: Option<PluralOperands>) -> Option<&str> {
        for layer in [&self.user, &self.builtin] {
            for locale in self.locale_candidates() {
                let Some(catalog) = layer.get(&locale) else {
                    continue;
                };
                let Some(message) = catalog.messages.get(key) else {
                    continue;
                };
                let template = match message {
                    Message::Text(text) => text.as_str(),
                    Message::Plural(forms) => {
                        let category = operands
                            .map(|operands| plural_category_operands(&locale, operands))
                            .unwrap_or(PluralCategory::Other);
                        let Some(text) = forms
                            .get(&category)
                            .or_else(|| forms.get(&PluralCategory::Other))
                        else {
                            continue;
                        };
                        text.as_str()
                    }
                };
                return Some(template);
            }
        }
        None
    }

    fn locale_candidates(&self) -> Vec<String> {
        let mut candidates = Vec::new();
        for locale in
            std::iter::once(self.locale()).chain(self.fallback_locales.iter().map(String::as_str))
        {
            push_locale_candidate(&mut candidates, locale);
            if let Some((language, _)) = locale.split_once(['-', '_']) {
                push_locale_candidate(&mut candidates, language);
            }
        }
        candidates
    }
}

fn merge_catalog(target: &mut Catalog, source: Catalog) {
    for (key, message) in source.messages {
        target.messages.insert(key, message);
    }
}

fn push_locale_candidate(candidates: &mut Vec<String>, locale: &str) {
    if !locale.is_empty() && !candidates.iter().any(|existing| existing == locale) {
        candidates.push(locale.to_string());
    }
}

fn interpolate(template: &str, variables: &BTreeMap<String, String>) -> (String, Option<String>) {
    let mut output = String::with_capacity(template.len());
    let mut remaining = template;
    let mut first_missing = None;

    while let Some(start) = remaining.find("%{") {
        output.push_str(&remaining[..start]);
        let after_start = &remaining[start + 2..];
        let Some(end) = after_start.find('}') else {
            output.push_str(&remaining[start..]);
            remaining = "";
            break;
        };

        let name = &after_start[..end];
        if name.is_empty() || name.contains(['%', '{']) {
            output.push_str(&remaining[..start + 2]);
            remaining = after_start;
            continue;
        }

        let placeholder = &remaining[start..start + 2 + end + 1];
        match variables.get(name) {
            Some(value) => output.push_str(value),
            None => {
                output.push_str(placeholder);
                if first_missing.is_none() {
                    first_missing = Some(name.to_string());
                }
            }
        }
        remaining = &after_start[end + 1..];
    }
    output.push_str(remaining);
    (output, first_missing)
}

/// Select a CLDR cardinal plural category for `locale` and `count`.
///
/// Integers and decimal strings implement the ICU operand conversion. Invalid
/// locales or operands conservatively return [`PluralCategory::Other`].
pub fn plural_category(locale: &str, count: impl Into<PluralOperands>) -> PluralCategory {
    plural_category_operands(locale, count.into())
}

fn plural_category_operands(locale: &str, count: PluralOperands) -> PluralCategory {
    let normalized = locale.replace('_', "-");
    let Ok(parsed) = Locale::try_from_str(&normalized) else {
        return PluralCategory::Other;
    };
    PluralRules::try_new_cardinal((&parsed).into())
        .map(|rules| rules.category_for(count))
        .unwrap_or(PluralCategory::Other)
}

thread_local! {
    static CORE: RefCell<I18nCore> = RefCell::new(I18nCore::default());
    static REVISION: Cell<u64> = const { Cell::new(0) };
    static NEXT_SUB_ID: Cell<u64> = const { Cell::new(1) };
    static SUBSCRIBERS: RefCell<Vec<(u64, WriteSignal<u64>)>> = const { RefCell::new(Vec::new()) };
}

/// Register application messages for one locale.
///
/// These messages belong to the user layer and override built-in translations
/// for the same locale and key regardless of registration order.
pub fn register_messages(locale: &str, pairs: &[(&str, &str)]) {
    CORE.with(|core| {
        core.borrow_mut()
            .register_messages(locale, pairs.iter().copied())
    });
}

/// Register messages in the built-in layer for one locale.
pub fn register_builtin_messages(locale: &str, pairs: &[(&str, &str)]) {
    CORE.with(|core| {
        core.borrow_mut()
            .register_builtin_messages(locale, pairs.iter().copied())
    });
}

/// Parse and atomically merge application messages from nested JSON.
pub fn load_catalog_json(locale: &str, json: &str) -> Result<(), I18nError> {
    CORE.with(|core| core.borrow_mut().load_catalog_json(locale, json))
}

/// Parse and atomically merge built-in messages from nested JSON.
pub fn load_builtin_catalog_json(locale: &str, json: &str) -> Result<(), I18nError> {
    CORE.with(|core| core.borrow_mut().load_builtin_catalog_json(locale, json))
}

/// Current locale, falling back to [`DEFAULT_LOCALE`].
pub fn locale() -> String {
    CORE.with(|core| core.borrow().locale().to_string())
}

/// Replace the fallback locale chain and notify subscribers when it changes.
pub fn set_fallback_locales<I, S>(cx: &mut App, locales: I)
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let changed = CORE.with(|core| core.borrow_mut().set_fallback_locales(locales));
    if changed {
        notify_subscribers(cx);
    }
}

/// Translate `key` in the active locale without interpolation variables.
pub fn translate(key: &str) -> String {
    translate_with(key, &[])
}

/// Translate and interpolate `%{name}` placeholders in the active locale.
pub fn translate_with(key: &str, args: &[(&str, &str)]) -> String {
    CORE.with(|core| core.borrow().translate_with(key, args))
}

/// Checked translation and interpolation in the active locale.
pub fn translate_checked(key: &str, args: &[(&str, &str)]) -> Result<String, I18nError> {
    CORE.with(|core| core.borrow().translate_checked(key, args))
}

/// Select and interpolate a plural translation in the active locale.
pub fn translate_count<N>(key: &str, count: N, args: &[(&str, &str)]) -> String
where
    N: Into<PluralOperands> + ToString,
{
    CORE.with(|core| core.borrow().translate_count(key, count, args))
}

/// Switch the active locale and notify every [`use_i18n`] subscriber.
pub fn set_locale(cx: &mut App, locale: &str) {
    let changed = CORE.with(|core| core.borrow_mut().set_locale(locale));
    if changed
        && !crate::direction::set_direction(cx, crate::direction::Direction::from_locale(locale))
    {
        notify_subscribers(cx);
    }
}

/// Notify translation subscribers after a direction or related locale-context
/// change. This is intended for framework integrations; changing locale or
/// fallback chains already calls it automatically.
pub fn notify_i18n(cx: &mut App) {
    notify_subscribers(cx);
}

fn notify_subscribers(cx: &mut App) {
    let rev = REVISION.with(|revision| {
        let next = revision.get().wrapping_add(1);
        revision.set(next);
        next
    });
    let writers = SUBSCRIBERS.with(|subscribers| {
        subscribers
            .borrow()
            .iter()
            .map(|(_, writer)| writer.clone())
            .collect::<Vec<_>>()
    });
    for writer in writers {
        writer.set(cx, rev);
    }
}

/// Subscribe the current render scope to locale, fallback and direction changes.
///
/// Returns a revision signal: read it (`.get()`) before calling [`translate`]
/// (or the [`t!`] macro) so this subtree re-renders on notification. The
/// subscription detaches automatically when the owning scope is disposed.
pub fn use_i18n() -> crate::reactive::ReadSignal<u64> {
    let rev = REVISION.with(|revision| revision.get());
    let (reader, writer) = create_signal(rev);
    let id = NEXT_SUB_ID.with(|next| {
        let id = next.get();
        next.set(id.wrapping_add(1));
        id
    });
    SUBSCRIBERS.with(|subscribers| subscribers.borrow_mut().push((id, writer)));
    on_cleanup(move || {
        SUBSCRIBERS
            .with(|subscribers| subscribers.borrow_mut().retain(|(sub_id, _)| *sub_id != id));
    });
    reader
}

/// Macro implementation detail for arbitrary named translation arguments.
#[doc(hidden)]
pub fn __translate_args(key: &str, args: &[(&str, String)]) -> String {
    CORE.with(|core| {
        let core = core.borrow();
        let owned_args: Vec<(&str, &str)> = args
            .iter()
            .map(|(name, value)| (*name, value.as_str()))
            .collect();
        let Some(count_text) = args
            .iter()
            .find(|(name, _)| *name == "count")
            .map(|(_, value)| value)
        else {
            return core.translate_with(key, &owned_args);
        };

        let Ok(decimal) = count_text.parse::<fixed_decimal::Decimal>() else {
            return core.translate_with(key, &owned_args);
        };
        let operands = PluralOperands::from(&decimal);
        let mut variables = args
            .iter()
            .filter(|(name, _)| *name != "count")
            .map(|(name, value)| ((*name).to_string(), value.clone()))
            .collect::<BTreeMap<_, _>>();
        variables.insert("count".to_string(), count_text.clone());
        let (text, _) = core.translate_inner(key, variables, Some((operands, count_text.as_str())));
        text
    })
}

/// Translate a key while tracking locale changes in the current component.
///
/// The one-argument arm preserves the original macro. Named arguments use
/// `%{name}` interpolation; supplying `count = value` also selects a CLDR plural
/// category and makes `%{count}` available.
#[macro_export]
macro_rules! t {
    ($key:expr) => {{
        let __vgui_i18n_rev = $crate::use_i18n();
        let __vgui_i18n_n = __vgui_i18n_rev.get();
        let _ = __vgui_i18n_n;
        $crate::translate($key)
    }};
    ($key:expr, $($name:ident = $value:expr),+ $(,)?) => {{
        let __vgui_i18n_rev = $crate::use_i18n();
        let __vgui_i18n_n = __vgui_i18n_rev.get();
        let _ = __vgui_i18n_n;
        $crate::__translate_args(
            $key,
            &[$((stringify!($name), ::std::string::ToString::to_string(&$value))),*],
        )
    }};
}

/// Register message tables for one or more locales.
///
/// ```
/// vgui::i18n! {
///     "en" => { "ok" => "OK" },
///     "fr" => { "ok" => "D'accord" }
/// }
/// ```
#[macro_export]
macro_rules! i18n {
    ( $( $locale:expr => { $( $key:expr => $value:expr ),* $(,)? } ),* $(,)? ) => {
        $(
            $crate::register_messages($locale, &[ $( ($key, $value) ),* ]);
        )*
    };
}

#[cfg(test)]
mod tests {
    #[cfg(not(target_family = "wasm"))]
    use std::rc::Rc;

    use super::*;

    #[test]
    fn interpolation_repeats_and_preserves_missing_placeholders() {
        let mut core = I18nCore::new(DEFAULT_LOCALE);
        core.register_messages(
            DEFAULT_LOCALE,
            [(
                "greeting",
                "Hello %{name}; %{name}; missing=%{missing}; malformed=%{bad",
            )],
        );

        assert_eq!(
            core.translate_with("greeting", &[("name", "Ada")]),
            "Hello Ada; Ada; missing=%{missing}; malformed=%{bad"
        );
        assert_eq!(
            core.translate_checked("greeting", &[("name", "Ada")]),
            Err(I18nError::MissingVariable {
                key: "greeting".to_string(),
                name: "missing".to_string(),
            })
        );
    }

    #[test]
    fn json_flattens_and_reports_error_paths_without_partial_catalog() {
        let catalog = Catalog::from_json(
            r#"{
                "dialog": {"cancel": "Cancel"},
                "items": {"one": "%{count} item", "other": "%{count} items"}
            }"#,
        )
        .unwrap();
        assert_eq!(catalog.len(), 2);

        let error = Catalog::from_json(r#"{"dialog":{"cancel":42}}"#).unwrap_err();
        assert_eq!(error.path(), Some("dialog.cancel"));

        let error = Catalog::from_json(r#"{"items":{"one":1,"other":"items"}}"#).unwrap_err();
        assert_eq!(error.path(), Some("items.one"));

        let error =
            Catalog::from_json(r#"{"items":{"one":"one","nested":{"value":"bad"}}}"#).unwrap_err();
        assert_eq!(error.path(), Some("items.nested"));

        let error = Catalog::from_json(r#"{"dialog":"#).unwrap_err();
        assert_eq!(error.path(), Some("$"));

        let mut core = I18nCore::new("en");
        assert!(core
            .load_catalog_json("en", r#"{"ok":"OK","bad":false}"#)
            .is_err());
        assert_eq!(core.translate("ok"), "ok");
    }

    #[test]
    fn locale_language_fallback_chain_and_user_priority_work() {
        let mut core = I18nCore::new("zh-CN");
        core.set_fallback_locales(["fr"]);

        core.register_builtin_messages("zh-CN", [("active", "builtin active")]);
        core.register_messages("zh-CN", [("active", "user active"), ("override", "user")]);
        core.register_builtin_messages("zh-CN", [("override", "builtin")]);
        core.register_messages("zh", [("language", "语言"), ("layer.first", "user zh")]);
        core.register_builtin_messages("zh-CN", [("layer.first", "builtin zh-CN")]);
        core.register_builtin_messages("fr", [("fallback", "fr"), ("active", "fr")]);
        core.register_builtin_messages("en", [("english", "en")]);

        assert_eq!(core.translate("active"), "user active");
        assert_eq!(core.translate("override"), "user");
        assert_eq!(core.translate("language"), "语言");
        assert_eq!(core.translate("layer.first"), "user zh");
        assert_eq!(core.translate("english"), "english");

        core.set_fallback_locales(["fr", "en"]);
        assert_eq!(core.translate("english"), "en");
        assert_eq!(core.translate("missing.key"), "missing.key");
    }

    #[test]
    fn icu_rules_select_russian_and_arabic_forms() {
        assert_eq!(plural_category("ru", 1), PluralCategory::One);
        assert_eq!(plural_category("ru", 2), PluralCategory::Few);
        assert_eq!(plural_category("ru", 5), PluralCategory::Many);
        assert_eq!(plural_category("ar", 0), PluralCategory::Zero);
        assert_eq!(plural_category("ar", 1), PluralCategory::One);
        assert_eq!(plural_category("ar", 2), PluralCategory::Two);
        assert_eq!(plural_category("ar", 3), PluralCategory::Few);
        assert_eq!(plural_category("ar", 11), PluralCategory::Many);

        let mut core = I18nCore::new("ru");
        core.load_catalog_json(
            "ru",
            r#"{"rows": {
                "one": "%{count} строка",
                "few": "%{count} строки",
                "many": "%{count} строк",
                "other": "%{count} строки"
            }}"#,
        )
        .unwrap();
        assert_eq!(core.translate_count("rows", 2, &[]), "2 строки");
        assert_eq!(core.translate_count("rows", 5, &[]), "5 строк");

        core.set_locale("ar");
        core.load_catalog_json(
            "ar",
            r#"{"rows": {
                "zero": "zero %{count}",
                "one": "one %{count}",
                "two": "two %{count}",
                "few": "few %{count}",
                "many": "many %{count}",
                "other": "other %{count}"
            }}"#,
        )
        .unwrap();
        assert_eq!(core.translate_count("rows", 0, &[]), "zero 0");
        assert_eq!(core.translate_count("rows", 2, &[]), "two 2");
        assert_eq!(core.translate_count("rows", 11, &[]), "many 11");
    }

    #[test]
    fn missing_specific_form_uses_other_before_next_locale() {
        let mut core = I18nCore::new("ru");
        core.register_messages("ru", [("rows", "other")]);
        core.register_messages("en", [("rows", "english")]);
        let mut catalog = Catalog::default();
        catalog.insert_plural(
            "rows",
            [
                (PluralCategory::One, "one".to_string()),
                (PluralCategory::Other, "other".to_string()),
            ],
        );
        core.register_catalog("ru", catalog);

        assert_eq!(core.translate_count("rows", 2, &[]), "other");
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn locale_notification_reaches_render_subscribers() {
        let observed = Rc::new(Cell::new(0));
        let rendered = Rc::new(RefCell::new(String::new()));
        let render_observed = observed.clone();
        let render_rendered = rendered.clone();

        load_catalog_json(
            DEFAULT_LOCALE,
            r#"{"test.macro": {
                "one": "%{name}: %{count} row",
                "other": "%{name}: %{count} rows"
            }}"#,
        )
        .unwrap();

        crate::headless::run_headless(
            move || {
                let revision = use_i18n();
                render_observed.set(revision.get());
                *render_rendered.borrow_mut() = crate::t!("test.macro", name = "Ada", count = 2);
                gpui::div()
            },
            |window| {
                window.draw();
                assert_eq!(observed.get(), 0);
                assert_eq!(&*rendered.borrow(), "Ada: 2 rows");

                window.cx().update(|_window, cx| set_locale(cx, "fr"));
                window.draw();
                assert_eq!(observed.get(), 1);

                window.cx().update(|_window, cx| set_locale(cx, "fr"));
                window.draw();
                assert_eq!(observed.get(), 1);

                window.cx().update(|_window, cx| notify_i18n(cx));
                window.draw();
                assert_eq!(observed.get(), 2);

                window
                    .cx()
                    .update(|_window, cx| set_fallback_locales(cx, ["de"]));
                window.draw();
                assert_eq!(observed.get(), 3);

                window.cx().update(|_window, cx| {
                    set_fallback_locales(cx, [DEFAULT_LOCALE]);
                    set_locale(cx, DEFAULT_LOCALE);
                });
            },
        );
    }
}
