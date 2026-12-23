//! Générateur procédural déterministe (ENF-23, spec 002 § 2.3), test seulement en E1.1 (aucun objet de `procgen`
//! dans le rendu produit, CA-64). Lot P1, porté du prototype (`feat/proto-departage`) avec ses valeurs de référence.
#![forbid(unsafe_code)]

pub mod generator;
pub mod hash;
pub mod order;
pub mod surface;

pub use generator::{GalaxyObject, generate, generate_table};
pub use hash::params_hash;
pub use order::VisitOrder;

/// Identifiant enregistré dans les scénarios.
pub const GENERATOR_ID: &str = "procgen-test";
/// Version du générateur enregistrée dans les scénarios et passée à [`generate`]. Elle est épinglée par la valeur de
/// référence `reference_values::generator_version_is_pinned_by_its_reference_hash` : changer l'algorithme impose
/// d'incrémenter cette constante ET de régénérer les références avec `tests/reference/ref_procgen.py`.
pub const GENERATOR_VERSION: u32 = 1;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_constants_are_stable() {
        assert_eq!(GENERATOR_ID, "procgen-test");
        assert_eq!(GENERATOR_VERSION, 1);
    }
}
