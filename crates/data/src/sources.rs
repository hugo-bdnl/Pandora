//! Chargement de `data/sources.json` (ENF-12, ADR-0012), lot P2.
//!
//! Format : tableau d'objets `{ id, key, citation, url, retrieved_utc, licence }`. `key` est un nom lisible, unique,
//! réservé aux outils de génération de `tools/data/` ; le produit ne l'utilise pas (`model::Source` n'en a pas).

use std::collections::BTreeSet;

use pandora_model::{FileDigest, Source, SourceId, SourceTable};
use serde::Deserialize;

use crate::error::DataError;
use crate::root::DataRoot;

pub const SOURCES_PATH: &str = "data/sources.json";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    id: u32,
    key: String,
    citation: String,
    url: String,
    retrieved_utc: String,
    licence: String,
}

/// Date `AAAA-MM-JJ` (forme seule : la date est celle d'une consultation, pas un instant physique).
pub(crate) fn is_iso_date(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

/// Table des sources, validée : non vide, identifiants et clés uniques, champs non vides, dates `AAAA-MM-JJ`.
pub fn load_sources(root: &DataRoot) -> Result<(SourceTable, FileDigest), DataError> {
    let (bytes, digest) = root.read(SOURCES_PATH)?;
    let entries: Vec<Entry> = crate::root::parse_json(SOURCES_PATH, &bytes)?;
    if entries.is_empty() {
        return Err(DataError::MissingSource {
            path: SOURCES_PATH.to_owned(),
        });
    }
    let mut keys = BTreeSet::new();
    for e in &entries {
        for (name, value) in [
            ("key", &e.key),
            ("citation", &e.citation),
            ("url", &e.url),
            ("licence", &e.licence),
        ] {
            if value.trim().is_empty() {
                return Err(DataError::schema(
                    SOURCES_PATH,
                    format!("source {} : champ « {name} » vide", e.id),
                ));
            }
        }
        if !is_iso_date(&e.retrieved_utc) {
            return Err(DataError::schema(
                SOURCES_PATH,
                format!(
                    "source {} : retrieved_utc « {} » n'est pas AAAA-MM-JJ",
                    e.id, e.retrieved_utc
                ),
            ));
        }
        if !keys.insert(e.key.clone()) {
            return Err(DataError::schema(
                SOURCES_PATH,
                format!("clé « {} » en double", e.key),
            ));
        }
    }
    let table = SourceTable::from_sources(entries.into_iter().map(|e| Source {
        id: SourceId(e.id),
        citation: e.citation,
        url: e.url,
        retrieved_utc: e.retrieved_utc,
        licence: e.licence,
    }))
    .map_err(|id| DataError::schema(SOURCES_PATH, format!("identifiant {} en double", id.0)))?;
    Ok((table, digest))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::root::test_support::root_with;

    fn entry(id: u32, key: &str) -> String {
        format!(
            r#"{{"id":{id},"key":"{key}","citation":"c","url":"https://x","retrieved_utc":"2026-10-20","licence":"l"}}"#
        )
    }

    #[test]
    fn a_valid_table_loads_with_its_digest() {
        let text = format!("[{},{}]", entry(1, "a"), entry(7, "b"));
        let root = root_with("sources-ok", &[(SOURCES_PATH, &text)]);
        let (table, digest) = load_sources(&root).unwrap();
        assert_eq!(table.len(), 2);
        assert_eq!(table.get(SourceId(7)).unwrap().url, "https://x");
        assert_eq!(digest.path, SOURCES_PATH);
    }

    #[test]
    fn an_empty_table_is_refused_as_missing_source() {
        let root = root_with("sources-empty", &[(SOURCES_PATH, "[]")]);
        assert!(matches!(
            load_sources(&root),
            Err(DataError::MissingSource { .. })
        ));
    }

    #[test]
    fn duplicates_empty_fields_and_bad_dates_are_schema_errors() {
        let cases = [
            format!("[{},{}]", entry(1, "a"), entry(1, "b")),
            format!("[{},{}]", entry(1, "a"), entry(2, "a")),
            format!("[{}]", entry(1, "a").replace("\"c\"", "\" \"")),
            format!("[{}]", entry(1, "a").replace("2026-10-20", "20 octobre")),
            "not json".to_owned(),
        ];
        for (i, text) in cases.iter().enumerate() {
            let root = root_with(&format!("sources-bad{i}"), &[(SOURCES_PATH, text)]);
            assert!(
                matches!(load_sources(&root), Err(DataError::Schema { .. })),
                "cas {i}"
            );
        }
    }

    #[test]
    fn iso_date_shape() {
        assert!(is_iso_date("2026-10-27"));
        assert!(!is_iso_date("2026-1-27"));
        assert!(!is_iso_date("2026/10/27"));
    }
}
