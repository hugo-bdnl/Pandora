//! Localisation des données, chargement validé (ADR-0004), conditions initiales, catalogue d'étoiles. Sans GPU.
#![forbid(unsafe_code)]
#![allow(
    dead_code,
    unused_variables,
    unreachable_code,
    clippy::diverging_sub_expression
)] // squelette L0 : corps `unimplemented!()`, à retirer par le lot propriétaire

pub mod bodies;
pub mod ephemeris;
pub mod error;
pub mod initial;
pub mod root;
pub mod sources;
pub mod stars;
pub mod testmasses;

pub use bodies::BodyRecord;
pub use error::DataError;
pub use initial::{
    FIRST_RUNTIME_OBJECT_ID, InitialConditions, T0_MAX_TDB_S, T0_MIN_TDB_S, initial_conditions,
};
pub use root::{DataRoot, DataSet, load, locate_root};
pub use stars::{STAR_EPOCH_TDB_S, StarCatalog, StarColor, StarRecord};

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
