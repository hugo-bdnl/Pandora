//! Types d'événements livrés ; une ligne d'enregistrement par type dans `builtin.rs` (chaîne P7, P5, P6).

pub mod create;
pub mod create_system;
pub mod disruption;
pub mod impact;
pub mod long_advance;
pub mod mass_laws;
pub mod modify;
mod modify_creator;
pub mod remove;
pub mod set_fidelity;
pub mod spawn;
pub mod supernova;
mod supernova_record;
pub mod tidal_warning;

pub use create::CreateBody;
pub use create_system::{CreateSystem, NewSystem, PosedSystem, evaluate_new_system};
pub use disruption::{Disruption, TidalRules};
pub use impact::Impact;
pub use long_advance::LongAdvance;
pub use mass_laws::RadiusLaw;
pub use modify::ModifyBody;
pub use remove::RemoveBody;
pub use set_fidelity::SetFidelity;
pub use spawn::SpawnBody;
pub use supernova::Supernova;
pub use tidal_warning::TidalWarning;

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
