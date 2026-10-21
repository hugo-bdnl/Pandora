//! Journal d'événements trié par `(epoch_tdb_s, seq)` (lot P5).
#![expect(
    unused_variables,
    dead_code,
    unreachable_code,
    clippy::diverging_sub_expression
)]

use std::sync::Arc;

use pandora_model::EventId;

use crate::envelope::EventEnvelope;
use crate::error::EventError;

#[derive(Debug, Clone)]
pub struct EventLog {
    events: Arc<Vec<EventEnvelope>>,
}

impl EventLog {
    pub fn empty() -> Self {
        unimplemented!("lot P5")
    }

    /// `id` ou `seq` en double : erreur.
    pub fn with(&self, e: EventEnvelope) -> Result<Self, EventError> {
        unimplemented!("lot P5")
    }

    pub fn without(&self, id: EventId) -> Self {
        unimplemented!("lot P5")
    }

    pub fn iter(&self) -> impl Iterator<Item = &EventEnvelope> {
        let it: std::iter::Empty<&EventEnvelope> = unimplemented!("lot P5");
        it
    }

    pub fn due_in(&self, from_tdb_s: f64, to_tdb_s: f64) -> impl Iterator<Item = &EventEnvelope> {
        let it: std::iter::Empty<&EventEnvelope> = unimplemented!("lot P5");
        it
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
