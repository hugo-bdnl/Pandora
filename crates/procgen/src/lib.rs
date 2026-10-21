//! Générateur procédural déterministe (ENF-23, spec 002 § 2.3), test seulement en E1.1.
#![forbid(unsafe_code)]
#![allow(
    dead_code,
    unused_variables,
    unreachable_code,
    clippy::diverging_sub_expression
)] // squelette L0 : corps `unimplemented!()`, à retirer par le lot propriétaire

pub mod generator;
pub mod hash;
pub mod order;

pub use generator::{GalaxyObject, generate, generate_table};
pub use hash::params_hash;
pub use order::VisitOrder;

/// Identifiant enregistré dans les scénarios.
pub const GENERATOR_ID: &str = "procgen-test";
/// Version du générateur enregistrée dans les scénarios (lot P1 : à confirmer avec les valeurs de référence).
pub const GENERATOR_VERSION: u32 = 1;

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
