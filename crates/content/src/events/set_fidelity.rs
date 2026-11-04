//! Événement `SetFidelity` (lot P7).
#![expect(unused_variables)]

use pandora_events::{EventContext, EventError, EventKind, EventOutcome, EventType};

#[derive(Debug, Clone, Copy, Default)]
pub struct SetFidelity;

impl EventType for SetFidelity {
    fn kind(&self) -> EventKind {
        unimplemented!("lot P7")
    }

    fn schema_version(&self) -> u32 {
        unimplemented!("lot P7")
    }

    fn validate(
        &self,
        payload: &serde_json::Value,
        ctx: &EventContext<'_>,
    ) -> Result<(), EventError> {
        unimplemented!("lot P7")
    }

    fn apply(
        &self,
        payload: &serde_json::Value,
        ctx: &EventContext<'_>,
    ) -> Result<EventOutcome, EventError> {
        unimplemented!("lot P7")
    }

    fn created_object_ids(&self, payload: &serde_json::Value) -> Vec<u64> {
        Vec::new()
    }

    fn migrate(
        &self,
        from_version: u32,
        payload: serde_json::Value,
    ) -> Result<serde_json::Value, EventError> {
        unimplemented!("lot P7")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
