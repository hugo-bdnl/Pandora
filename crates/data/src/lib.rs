//! Localisation des données, chargement validé (ADR-0004), conditions initiales, catalogue d'étoiles. Sans GPU.
//!
//! Lot P2 : `root`, `sources`, `bodies`, `ephemeris`, `initial`, `testmasses`, `error`, `calendar`. Le catalogue
//! d'étoiles (`stars`) est celui du lot R3. Aucun accès réseau : les fichiers de `data/` sont produits au build par
//! `tools/data/` (ADR-0004).
#![forbid(unsafe_code)]

pub mod bodies;
pub mod calendar;
pub mod ephemeris;
pub mod error;
pub mod initial;
pub mod root;
pub mod sources;
pub mod stars;
pub mod subsystem_bodies;
pub mod subsystems;
pub mod testmasses;

pub use bodies::BodyRecord;
pub use error::DataError;
pub use initial::{
    FIRST_RUNTIME_OBJECT_ID, InitialConditions, T0_MAX_TDB_S, T0_MIN_TDB_S, initial_conditions,
};
pub use root::{DataRoot, DataSet, load, locate_root};
pub use stars::{STAR_EPOCH_TDB_S, StarCatalog, StarColor, StarRecord};
