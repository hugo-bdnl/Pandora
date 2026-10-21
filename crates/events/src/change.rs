//! Primitives fermées appliquées par le noyau ; tout type d'événement s'y ramène (ENF-09), lot P5.

use pandora_model::{Fidelity, Object, ObjectId, PropertyKey, Quantity, RegionId, StateVector};

use crate::report::Report;

#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    AddObject {
        object: Object,
        state: Option<StateVector>,
    },
    RemoveObject {
        id: ObjectId,
    },
    SetProperty {
        id: ObjectId,
        key: PropertyKey,
        quantity: Quantity,
    },
    /// Le noyau écrit aussi `state_provenance = Modified { event, Original::State à t_e }`.
    SetState {
        id: ObjectId,
        state: StateVector,
    },
    SetFidelity {
        region: RegionId,
        level: Fidelity,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct EventOutcome {
    pub changes: Vec<Change>,
    pub report: Option<Report>,
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
