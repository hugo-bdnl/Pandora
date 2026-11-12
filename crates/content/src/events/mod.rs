//! Types d'événements livrés ; une ligne d'enregistrement par type dans `builtin.rs` (chaîne P7, P5, P6).

pub mod impact;
pub mod mass_laws;
pub mod modify;
pub mod remove;
pub mod set_fidelity;
pub mod spawn;
pub mod tidal_warning;

pub use impact::Impact;
pub use mass_laws::RadiusLaw;
pub use modify::ModifyBody;
pub use remove::RemoveBody;
pub use set_fidelity::SetFidelity;
pub use spawn::SpawnBody;
pub use tidal_warning::TidalWarning;

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
