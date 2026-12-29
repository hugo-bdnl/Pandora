//! Localisation des données, chargement validé (ADR-0004), conditions initiales, catalogue d'étoiles. Sans GPU.
//!
//! Lot P2 : `root`, `sources`, `bodies`, `ephemeris`, `initial`, `testmasses`, `error`, `calendar`. Le catalogue
//! d'étoiles (`stars`) est celui du lot R3. Aucun accès réseau : les fichiers de `data/` sont produits au build par
//! `tools/data/` (ADR-0004).
//!
//! Lot 1a d'E1.2 : `solar_bodies` fusionne `bodies.json` et `subsystems.json` en 26 corps massifs et 6 barycentres de système
//! sans objet ; `initial_conditions` rend l'état `B + rho` des planètes au corps et des lunes ; `load_e11_scene` garde la
//! scène d'E1.1 (14 corps) pour les bancs de non-régression.
#![forbid(unsafe_code)]

pub mod bodies;
pub mod calendar;
pub mod ephemeris;
pub mod error;
pub mod initial;
pub mod oblate;
pub mod root;
pub mod solar_bodies;
pub mod sources;
pub mod stars;
pub mod subsystem_bodies;
pub mod subsystems;
pub mod testmasses;
pub mod visitors;

pub use bodies::BodyRecord;
pub use error::DataError;
pub use initial::{
    FIRST_RUNTIME_OBJECT_ID, InitialConditions, SystemInitial, T0_MAX_TDB_S, T0_MIN_TDB_S,
    initial_conditions,
};
pub use oblate::OblateBody;
pub use root::{DataRoot, DataSet, load, load_e11_scene, locate_root};
pub use solar_bodies::SystemBarycentre;
pub use stars::{STAR_EPOCH_TDB_S, StarCatalog, StarColor, StarRecord};
