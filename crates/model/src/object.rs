//! Objets (lot P7).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::ids::{CategoryId, ObjectId, PropertyKey, RegionId};
use crate::provenance::Provenance;
use crate::quantity::Quantity;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicsRole {
    Massive,
    TestMass,
    Static,
}

#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum RenderHint {
    Sphere {
        texture: Option<String>,
    },
    /// Sphère à surface générée (ADR-0032 point 5) : les entrées du générateur que la teinte unie ne porte pas. La
    /// composition et l'albédo sont lus à part (`UniformTint`), et la teinte unie reste l'aspect d'attente ou de repli.
    GeneratedSurface {
        generator: String,
        version: u32,
        seed: u64,
        /// Température figée à la création (K).
        temperature_k: f64,
    },
    Point,
    Marker,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Object {
    pub id: ObjectId,
    pub category: CategoryId,
    pub name: String,
    pub horizons_id: Option<String>,
    pub region: RegionId,
    pub provenance: Provenance,
    /// Provenance de l'état à l'ancre : `Real` (éphémérides), `Derived` (état propagé depuis une époque stockée, ADR-0020), `Created` (apparition), `Modified { original:
    /// Original::State à t_e }` après `Change::SetState`.
    pub state_provenance: Provenance,
    pub properties: BTreeMap<PropertyKey, Quantity>,
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
