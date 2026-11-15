//! Erreur des données (lot P2). Textes : `crates/i18n/locales/{en,fr}/errors-data.ftl`, clés : `i18n::keys::data`.

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum DataError {
    /// Aucun dossier ne contient `data/sources.json`.
    RootNotFound,
    /// Lecture impossible (fichier absent, droits). `path` est relatif à la racine.
    Io { path: String, message: String },
    /// Fichier lu mais invalide (JSON, format, valeur non finie, incohérence). `path` est relatif à la racine.
    Schema { path: String, message: String },
    /// Date hors de la plage de T0 (D42 : 1976-01-01 à 2076-12-31 TDB) ou non finie.
    OutOfRange { t_tdb_s: f64 },
    /// L'empreinte SHA-256 du fichier diffère de celle de l'index (ADR-0019 : pas de mélange entre générations ni entre
    /// échantillon et jeu complet). `path` est relatif à la racine, empreintes en hexadécimal.
    DigestMismatch {
        path: String,
        expected: String,
        actual: String,
    },
    /// Le fichier ne cite aucune source, ou une source absente de `data/sources.json` (ENF-12).
    MissingSource { path: String },
}

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for DataError {}

impl DataError {
    /// Clé i18n du message (`i18n::keys::data`).
    pub fn message_key(&self) -> &'static str {
        match self {
            Self::RootNotFound => "data-root-not-found",
            Self::Io { .. } => "data-io",
            Self::Schema { .. } => "data-schema",
            Self::OutOfRange { .. } => "data-out-of-range",
            Self::MissingSource { .. } => "data-missing-source",
            Self::DigestMismatch { .. } => "data-digest-mismatch",
        }
    }

    /// Arguments du message : `path`, `message`, `t_tdb_s`, `expected`, `actual`.
    pub fn message_args(&self) -> Vec<(String, String)> {
        let pair = |k: &str, v: &str| (k.to_owned(), v.to_owned());
        match self {
            Self::RootNotFound => Vec::new(),
            Self::Io { path, message } | Self::Schema { path, message } => {
                vec![pair("path", path), pair("message", message)]
            }
            Self::OutOfRange { t_tdb_s } => vec![pair("t_tdb_s", &t_tdb_s.to_string())],
            Self::MissingSource { path } => vec![pair("path", path)],
            Self::DigestMismatch {
                path,
                expected,
                actual,
            } => vec![
                pair("path", path),
                pair("expected", expected),
                pair("actual", actual),
            ],
        }
    }

    pub(crate) fn schema(path: &str, message: impl Into<String>) -> Self {
        Self::Schema {
            path: path.to_owned(),
            message: message.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_variant_has_a_distinct_data_key_and_its_arguments() {
        let all = [
            DataError::RootNotFound,
            DataError::Io {
                path: "a".into(),
                message: "m".into(),
            },
            DataError::schema("b", "oups"),
            DataError::OutOfRange { t_tdb_s: 1.5 },
            DataError::MissingSource { path: "c".into() },
            DataError::DigestMismatch {
                path: "d".into(),
                expected: "e".into(),
                actual: "f".into(),
            },
        ];
        let keys: Vec<_> = all.iter().map(DataError::message_key).collect();
        let mut sorted = keys.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), 6);
        assert!(keys.iter().all(|k| k.starts_with("data-")));
        assert!(all[0].message_args().is_empty());
        assert_eq!(
            all[2].message_args(),
            vec![
                ("path".into(), "b".into()),
                ("message".into(), "oups".into())
            ]
        );
        assert_eq!(
            all[3].message_args(),
            vec![("t_tdb_s".to_owned(), "1.5".to_owned())]
        );
        assert_eq!(all[5].message_args().len(), 3);
    }
}
