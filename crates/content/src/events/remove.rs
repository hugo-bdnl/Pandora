//! Événement `RemoveBody` (lot P5).
#![expect(unused_variables)]

use pandora_events::{EventContext, EventError, EventKind, EventOutcome, EventType};

#[derive(Debug, Clone, Copy, Default)]
pub struct RemoveBody;

impl EventType for RemoveBody {
    fn kind(&self) -> EventKind {
        unimplemented!("lot P5")
    }

    fn schema_version(&self) -> u32 {
        unimplemented!("lot P5")
    }

    fn validate(
        &self,
        payload: &serde_json::Value,
        ctx: &EventContext<'_>,
    ) -> Result<(), EventError> {
        unimplemented!("lot P5")
    }

    fn apply(
        &self,
        payload: &serde_json::Value,
        ctx: &EventContext<'_>,
    ) -> Result<EventOutcome, EventError> {
        unimplemented!("lot P5")
    }

    fn migrate(
        &self,
        from_version: u32,
        payload: serde_json::Value,
    ) -> Result<serde_json::Value, EventError> {
        unimplemented!("lot P5")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
