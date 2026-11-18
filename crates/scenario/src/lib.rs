//! Format de scénario JSON versionné, import / export (ADR-0014). Sans GPU.
#![forbid(unsafe_code)]

pub mod digest_hex;
pub mod error;
mod events_check;
pub mod format;
pub mod migrate;
pub mod parse;
pub mod save;
pub mod validate;
pub mod write;

pub use error::{ExportError, ImportError};
pub use format::{
    CURRENT_VERSION, FORMAT_ID, ImportLimits, ImportWarning, MAX_BYTES, MAX_DIGESTS, MAX_EVENTS,
    MAX_GENERATORS, MAX_REGIONS, MAX_TEXT_CHARS, MAX_USER_IDENTIFIER, QUATERNION_NORM_TOLERANCE,
    Scenario, Settings, TestMassSetName, ViewState,
};
pub use parse::{parse, read_file};
pub use validate::check_identifier;
pub use write::{to_bytes, write_file};
