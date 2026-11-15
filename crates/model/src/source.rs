//! Table des sources (ENF-12, ADR-0012), lot P7. Le contenu vient de `data/sources.json` (chargé et validé par `data`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::ids::SourceId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub id: SourceId,
    pub citation: String,
    pub url: String,
    pub retrieved_utc: String,
    pub licence: String,
}

#[derive(Debug, Clone, Default)]
pub struct SourceTable {
    sources: BTreeMap<SourceId, Source>,
}

impl SourceTable {
    /// Construit la table ; un identifiant en double est refusé (il est rendu en erreur).
    pub fn from_sources(sources: impl IntoIterator<Item = Source>) -> Result<Self, SourceId> {
        let mut table = BTreeMap::new();
        for source in sources {
            let id = source.id;
            if table.insert(id, source).is_some() {
                return Err(id);
            }
        }
        Ok(Self { sources: table })
    }

    pub fn get(&self, id: SourceId) -> Option<&Source> {
        self.sources.get(&id)
    }

    /// Ordre croissant de `SourceId`.
    pub fn iter(&self) -> impl Iterator<Item = &Source> {
        self.sources.values()
    }

    pub fn len(&self) -> usize {
        self.sources.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sources.is_empty()
    }
}
