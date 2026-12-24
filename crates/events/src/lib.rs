//! Événements : registre, ordonnanceur, journal, changements primitifs (ADR-0005). Sans GPU.
#![forbid(unsafe_code)]

pub mod aim;
pub mod change;
pub mod envelope;
pub mod error;
pub mod log;
pub mod registry;
pub mod report;
pub mod scheduler;

pub use aim::AimQuery;
pub use change::{Change, EventOutcome, MAX_CREATED_REGIONS};
pub use envelope::{EventEnvelope, EventKind, EventOrigin};
pub use error::EventError;
pub use log::{EventKey, EventLog};
pub use registry::{EventContext, EventRegistry, EventType, Registries, StateLookup};
pub use report::Report;
pub use scheduler::next_due;
