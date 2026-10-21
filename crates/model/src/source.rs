//! Table des sources (ENF-12, ADR-0012), lot P7.
#![expect(
    unused_variables,
    dead_code,
    unreachable_code,
    clippy::diverging_sub_expression
)]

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
    pub fn get(&self, id: SourceId) -> Option<&Source> {
        unimplemented!("lot P7")
    }

    pub fn iter(&self) -> impl Iterator<Item = &Source> {
        let it: std::iter::Empty<&Source> = unimplemented!("lot P7");
        it
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
