//! Événements : registre, ordonnanceur, journal, changements primitifs (ADR-0005). Sans GPU.
#![forbid(unsafe_code)]
#![allow(
    dead_code,
    unused_variables,
    unreachable_code,
    clippy::diverging_sub_expression
)] // squelette L0 : corps `unimplemented!()`, à retirer par le lot propriétaire

pub mod change;
pub mod envelope;
pub mod error;
pub mod log;
pub mod registry;
pub mod report;
pub mod scheduler;

pub use change::{Change, EventOutcome};
pub use envelope::{EventEnvelope, EventKind, EventOrigin};
pub use error::EventError;
pub use log::EventLog;
pub use registry::{EventContext, EventRegistry, EventType, Registries, StateLookup};
pub use report::Report;

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
