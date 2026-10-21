//! Catalogue de messages (lot U2). Ressources intégrées par `include_str!` depuis `locales/`.
#![expect(unused_variables, dead_code)]

use std::fmt;

/// Ressources Fluent intégrées : `main.ftl` (UI) + un fichier par producteur d'erreurs (lot U2 les charge toutes).
const RESOURCES_EN: &[&str] = &[
    include_str!("../locales/en/main.ftl"),
    include_str!("../locales/en/errors-coords.ftl"),
    include_str!("../locales/en/errors-render.ftl"),
    include_str!("../locales/en/errors-sim.ftl"),
    include_str!("../locales/en/errors-model.ftl"),
    include_str!("../locales/en/errors-events.ftl"),
    include_str!("../locales/en/errors-data.ftl"),
    include_str!("../locales/en/errors-scenario.ftl"),
    include_str!("../locales/en/errors-world.ftl"),
    include_str!("../locales/en/impact.ftl"),
];
const RESOURCES_FR: &[&str] = &[
    include_str!("../locales/fr/main.ftl"),
    include_str!("../locales/fr/errors-coords.ftl"),
    include_str!("../locales/fr/errors-render.ftl"),
    include_str!("../locales/fr/errors-sim.ftl"),
    include_str!("../locales/fr/errors-model.ftl"),
    include_str!("../locales/fr/errors-events.ftl"),
    include_str!("../locales/fr/errors-data.ftl"),
    include_str!("../locales/fr/errors-scenario.ftl"),
    include_str!("../locales/fr/errors-world.ftl"),
    include_str!("../locales/fr/impact.ftl"),
];

/// Défaut `En` (D09).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Fr,
}

/// Deux `FluentBundle`, langue courante.
pub struct Catalog {
    lang: Lang,
}

/// Les nombres réels sont formatés par `ui::format`, pas par Fluent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arg<'a> {
    Str(&'a str),
    Int(i64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum I18nError {
    Parse { lang: Lang, message: String },
}

impl fmt::Display for I18nError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for I18nError {}

impl I18nError {
    /// Clé i18n du message (lot U2).
    pub fn message_key(&self) -> &'static str {
        unimplemented!("lot U2")
    }

    /// Arguments du message (lot U2).
    pub fn message_args(&self) -> Vec<(String, String)> {
        unimplemented!("lot U2")
    }
}

impl Catalog {
    pub fn new(lang: Lang) -> Result<Self, I18nError> {
        unimplemented!("lot U2")
    }

    /// Bascule à chaud (EF-33).
    pub fn with_lang(&self, lang: Lang) -> Self {
        unimplemented!("lot U2")
    }

    pub fn lang(&self) -> Lang {
        unimplemented!("lot U2")
    }

    /// Clé absente : `"⟦key⟧"` + journal, jamais de panique.
    pub fn tr(&self, key: &str, args: &[(&str, Arg<'_>)]) -> String {
        unimplemented!("lot U2")
    }
}

/// Test de parité EF-33.
pub fn missing_keys(lang: Lang) -> Vec<&'static str> {
    unimplemented!("lot U2")
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
