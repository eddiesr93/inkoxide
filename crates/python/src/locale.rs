//! The case of text by language, as `toLocaleUpperCase` and
//! `toLocaleLowerCase` of JavaScript give it (both follow ICU): `QuickJS`
//! ignores the language.

use icu_casemap::CaseMapper;
use icu_locale_core::{LanguageIdentifier, Locale};

fn language(lang: &str) -> LanguageIdentifier {
    LanguageIdentifier::try_from_str(lang).unwrap_or(LanguageIdentifier::UNKNOWN)
}

pub fn upper(text: &str, lang: &str) -> String {
    CaseMapper::new()
        .uppercase_to_string(text, &language(lang))
        .into_owned()
}

pub fn lower(text: &str, lang: &str) -> String {
    CaseMapper::new()
        .lowercase_to_string(text, &language(lang))
        .into_owned()
}

/// Whether `tag` is a BCP-47 tag, as `Intl.getCanonicalLocales` takes them.
pub fn is_locale(tag: &str) -> bool {
    Locale::try_from_str(tag).is_ok()
}
