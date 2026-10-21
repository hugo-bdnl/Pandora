//! Format de scénario JSON versionné, import / export (ADR-0014). Sans GPU.
#![forbid(unsafe_code)]
#![allow(
    dead_code,
    unused_variables,
    unreachable_code,
    clippy::diverging_sub_expression
)] // squelette L0 : corps `unimplemented!()`, à retirer par le lot propriétaire

pub mod error;
pub mod format;
pub mod migrate;
pub mod parse;
pub mod validate;
pub mod write;

pub use error::{ExportError, ImportError};
pub use format::{
    CURRENT_VERSION, FORMAT_ID, ImportLimits, ImportWarning, MAX_BYTES, Scenario, Settings,
    ViewState,
};
pub use parse::{parse, read_file};
pub use write::write_file;

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
