//! Provenance des valeurs (ADR-0012), lot P7.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::ids::{EventId, MessageKey, ModelId, SourceId};
use crate::quantity::{Quantity, QuantityRef};
use crate::state_vector::StateVector;

/// Valeur d'avant la modification, avec sa provenance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Original {
    Quantity(Quantity),
    State {
        state: StateVector,
        epoch_tdb_s: f64,
        provenance: Box<Provenance>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Provenance {
    Real {
        source: SourceId,
    },
    Derived {
        model: ModelId,
        inputs: Vec<QuantityRef>,
    },
    Generated {
        generator: String,
        version: u32,
        seed: u64,
    },
    Created {
        event: EventId,
    },
    Modified {
        event: EventId,
        original: Arc<Original>,
    },
    Estimated {
        model: ModelId,
    },
    Speculative {
        model: ModelId,
        reason: MessageKey,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeKind {
    Real,
    Derived,
    Generated,
    Created,
    Modified,
    Estimated,
    Speculative,
}

impl Provenance {
    /// Badge affiché (lot P7).
    pub fn badge(&self) -> BadgeKind {
        unimplemented!("lot P7")
    }

    /// Première valeur de la chaîne de modifications (lot P7).
    pub fn origin(&self) -> Option<&Original> {
        unimplemented!("lot P7")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
