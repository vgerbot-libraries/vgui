//! Built-in translations for shadcn components.
//!
//! Call [`register_builtin`] once per UI thread before rendering. Registration
//! is idempotent and writes only the built-in layer, so repeated calls and test
//! setup cannot overwrite application messages registered with
//! [`vgui::register_messages`]. Missing locale-specific keys fall back through
//! the core's language and fallback-chain rules to English and finally to the
//! key itself.

use vgui::{load_builtin_catalog_json, I18nError};

/// Locale tags with bundled component catalogs.
pub const SUPPORTED_LOCALES: &[&str] = &[
    "en", "zh-CN", "zh-TW", "ja", "ko", "fr", "de", "es", "ru", "uk", "ar",
];

const EN: &str = include_str!("en.json");
const ZH_CN: &str = include_str!("zh-CN.json");
const ZH_TW: &str = include_str!("zh-TW.json");
const JA: &str = include_str!("ja.json");
const KO: &str = include_str!("ko.json");
const FR: &str = include_str!("fr.json");
const DE: &str = include_str!("de.json");
const ES: &str = include_str!("es.json");
const RU: &str = include_str!("ru.json");
const UK: &str = include_str!("uk.json");
const AR: &str = include_str!("ar.json");

thread_local! {
    static REGISTERED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Register all bundled catalogs on the current UI thread.
///
/// Returns the first malformed catalog error. Bundled data is validated by
/// tests, so application code can normally ignore the result.
pub fn register_builtin() -> Result<(), I18nError> {
    if REGISTERED.with(std::cell::Cell::get) {
        return Ok(());
    }

    for (locale, json) in [
        ("en", EN),
        ("zh-CN", ZH_CN),
        ("zh-TW", ZH_TW),
        ("ja", JA),
        ("ko", KO),
        ("fr", FR),
        ("de", DE),
        ("es", ES),
        ("ru", RU),
        ("uk", UK),
        ("ar", AR),
    ] {
        load_builtin_catalog_json(locale, json)?;
    }
    REGISTERED.with(|registered| registered.set(true));
    Ok(())
}

/// Register one bundled locale, primarily for lazy loading and tests.
pub fn register_locale(locale: &str) -> Result<(), I18nError> {
    let json = match locale {
        "en" => EN,
        "zh-CN" => ZH_CN,
        "zh-TW" => ZH_TW,
        "ja" => JA,
        "ko" => KO,
        "fr" => FR,
        "de" => DE,
        "es" => ES,
        "ru" => RU,
        "uk" => UK,
        "ar" => AR,
        _ => return Ok(()),
    };
    load_builtin_catalog_json(locale, json)
}

#[cfg(test)]
mod tests {
    use vgui::I18nCore;

    use super::*;

    const COMMON_KEYS: &[&str] = &[
        "Cancel",
        "Close",
        "Search",
        "NoData",
        "Loading",
        "Retry",
        "Remove",
        "Save",
        "Reset",
        "Previous",
        "Next",
        "Finish",
        "Back",
        "JumpToLatest",
    ];

    fn json_for(locale: &str) -> &'static str {
        match locale {
            "en" => EN,
            "zh-CN" => ZH_CN,
            "zh-TW" => ZH_TW,
            "ja" => JA,
            "ko" => KO,
            "fr" => FR,
            "de" => DE,
            "es" => ES,
            "ru" => RU,
            "uk" => UK,
            "ar" => AR,
            _ => unreachable!("unsupported test locale"),
        }
    }

    #[test]
    fn every_bundled_catalog_parses_and_covers_common_actions() {
        for locale in SUPPORTED_LOCALES {
            let json = json_for(locale);
            let mut core = I18nCore::new(*locale);
            core.load_builtin_catalog_json(locale, json).unwrap();
            for key in COMMON_KEYS {
                let full_key = format!("vgui.Common.{key}");
                assert_ne!(
                    core.translate(&full_key),
                    full_key,
                    "{locale} is missing Common.{key}"
                );
            }

            let selected = core.translate_count("vgui.Table.SelectedRows", 2, &[]);
            assert_ne!(selected, "vgui.Table.SelectedRows");
            assert!(!selected.is_empty());
        }
    }

    #[test]
    fn builtin_registration_is_idempotent() {
        register_builtin().unwrap();
        register_builtin().unwrap();
    }
}
