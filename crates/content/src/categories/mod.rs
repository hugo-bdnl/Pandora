//! Catégories livrées (ADR-0011) ; une ligne d'enregistrement par catégorie dans `builtin.rs` (chaîne P7, P5, P6).

pub mod asteroid;
pub mod dwarf_planet;
pub mod moon;
pub mod planet;
pub mod spawned;
pub mod star;
pub mod test_mass;

pub use asteroid::Asteroid;
pub use dwarf_planet::DwarfPlanet;
pub use moon::Moon;
pub use planet::Planet;
pub use spawned::Spawned;
pub use star::Star;
pub use test_mass::TestMass;

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
