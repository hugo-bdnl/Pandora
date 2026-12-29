//! Catalogue de messages (lot U2). Ressources intégrées par `include_str!` depuis `locales/`.

use std::fmt;
use std::sync::Arc;

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use unic_langid::LanguageIdentifier;

use crate::keys;

/// Ressources Fluent intégrées : `main.ftl` (UI) + un fichier par producteur.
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
    include_str!("../locales/en/errors-save.ftl"),
    include_str!("../locales/en/impact.ftl"),
    include_str!("../locales/en/errors-time.ftl"),
    include_str!("../locales/en/bodies.ftl"),
    include_str!("../locales/en/aid.ftl"),
    include_str!("../locales/en/creator.ftl"),
    include_str!("../locales/en/system.ftl"),
    include_str!("../locales/en/disruption.ftl"),
    include_str!("../locales/en/supernova.ftl"),
    include_str!("../locales/en/visitor.ftl"),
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
    include_str!("../locales/fr/errors-save.ftl"),
    include_str!("../locales/fr/impact.ftl"),
    include_str!("../locales/fr/errors-time.ftl"),
    include_str!("../locales/fr/bodies.ftl"),
    include_str!("../locales/fr/aid.ftl"),
    include_str!("../locales/fr/creator.ftl"),
    include_str!("../locales/fr/system.ftl"),
    include_str!("../locales/fr/disruption.ftl"),
    include_str!("../locales/fr/supernova.ftl"),
    include_str!("../locales/fr/visitor.ftl"),
];

/// Défaut `En` (D09).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    Fr,
}

impl Lang {
    fn identifier(self) -> LanguageIdentifier {
        self.code().parse().unwrap_or_default()
    }

    fn resources(self) -> &'static [&'static str] {
        match self {
            Self::En => RESOURCES_EN,
            Self::Fr => RESOURCES_FR,
        }
    }

    fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Fr => "fr",
        }
    }
}

type Bundle = FluentBundle<FluentResource>;

/// Les deux paquets (EN, FR), partagés entre les copies d'un catalogue.
struct Shared {
    en: Bundle,
    fr: Bundle,
}

impl Shared {
    fn bundle(&self, lang: Lang) -> &Bundle {
        match lang {
            Lang::En => &self.en,
            Lang::Fr => &self.fr,
        }
    }
}

/// Deux `FluentBundle`, langue courante. Le cloner ou changer de langue ne relit aucune ressource.
#[derive(Clone)]
pub struct Catalog {
    shared: Arc<Shared>,
    lang: Lang,
}

impl fmt::Debug for Catalog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Catalog").field("lang", &self.lang).finish()
    }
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
    /// Clé i18n du message.
    pub fn message_key(&self) -> &'static str {
        match self {
            Self::Parse { .. } => keys::ui::I18N_PARSE,
        }
    }

    /// Arguments du message : `lang` (`en` ou `fr`) et `message` (texte technique de l'analyse).
    pub fn message_args(&self) -> Vec<(String, String)> {
        match self {
            Self::Parse { lang, message } => vec![
                ("lang".to_owned(), lang.code().to_owned()),
                ("message".to_owned(), message.clone()),
            ],
        }
    }
}

fn build_bundle(lang: Lang) -> Result<Bundle, I18nError> {
    let parse_error = |message: String| I18nError::Parse { lang, message };
    let mut bundle = FluentBundle::new_concurrent(vec![lang.identifier()]);
    // Sans cela Fluent entoure chaque argument de U+2068 / U+2069, que egui dessine comme des carrés.
    bundle.set_use_isolating(false);
    for (index, source) in lang.resources().iter().enumerate() {
        let resource = FluentResource::try_new((*source).to_owned())
            .map_err(|(_, errors)| parse_error(format!("resource {index}: {errors:?}")))?;
        bundle
            .add_resource(resource)
            .map_err(|errors| parse_error(format!("resource {index}: {errors:?}")))?;
    }
    Ok(bundle)
}

impl Catalog {
    /// Construit les deux paquets ; une ressource mal formée ou un doublon d'identifiant est une erreur.
    pub fn new(lang: Lang) -> Result<Self, I18nError> {
        let shared = Shared {
            en: build_bundle(Lang::En)?,
            fr: build_bundle(Lang::Fr)?,
        };
        Ok(Self {
            shared: Arc::new(shared),
            lang,
        })
    }

    /// Bascule à chaud (EF-33) : mêmes paquets, autre langue.
    pub fn with_lang(&self, lang: Lang) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
            lang,
        }
    }

    pub fn lang(&self) -> Lang {
        self.lang
    }

    /// Vrai si les deux catalogues partagent les mêmes paquets (la bascule n'a rien relu).
    pub fn shares_resources_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.shared, &other.shared)
    }

    /// Clé absente : `"⟦key⟧"`, jamais de panique.
    pub fn tr(&self, key: &str, args: &[(&str, Arg<'_>)]) -> String {
        let bundle = self.shared.bundle(self.lang);
        let Some(pattern) = bundle.get_message(key).and_then(|m| m.value()) else {
            return format!("⟦{key}⟧");
        };
        let mut fluent_args = FluentArgs::new();
        for (name, value) in args {
            match value {
                Arg::Str(text) => fluent_args.set(*name, FluentValue::from(*text)),
                Arg::Int(n) => fluent_args.set(*name, FluentValue::from(*n)),
            }
        }
        let mut errors = Vec::new();
        let text = bundle.format_pattern(pattern, Some(&fluent_args), &mut errors);
        text.into_owned()
    }
}

/// Test de parité EF-33 : clés de `keys::ALL` sans message dans la langue.
pub fn missing_keys(lang: Lang) -> Vec<&'static str> {
    let Ok(catalog) = Catalog::new(lang) else {
        return keys::ALL.to_vec();
    };
    let bundle = catalog.shared.bundle(lang);
    keys::ALL
        .iter()
        .copied()
        .filter(|key| !bundle.get_message(key).is_some_and(|m| m.value().is_some()))
        .collect()
}
