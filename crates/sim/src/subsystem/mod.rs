//! Sous-systèmes planétocentriques (ADR-0029 § 1 à 3) : PROTOTYPE du banc d'entrée B0 (lot 0d de la spec 004).
//!
//! Ce module n'est pas le code de production des lots 1b et 1c : il porte ce qu'il faut pour mesurer B0-1 à B0-7
//! (`measurements/b0/README.md`) et sera repris ou réécrit après le verdict de B0 (CA-97). Le comportement existant de
//! `sim` n'est pas modifié (le crochet `ExtraForce` d'`ias15_core` est inactif sans lui, bit à bit).
//!
//! - [`pole`] : pôle IAU 2015 des cinq planètes ; [`terms`] : zonal J2/J4, figure des Galiléennes, 1PN de la planète ;
//! - [`model`] : forces internes d'un système (termes et réactions) ; [`tide`] : marée externe lue sur l'anneau du
//!   global (couplage en sens unique) ;
//! - [`integrator`] : IAS15 d'un sous-système ; [`set`] : tous les systèmes, avance en parallèle sans réduction (D4) ;
//! - [`block`] : intégration d'un seul bloc (référence de B0-3, côté massif d'un système dissous, B0-6).

pub mod block;
pub mod integrator;
pub mod model;
pub mod pole;
pub mod set;
pub mod terms;
pub mod tide;

pub use block::{BlockIntegrator, BlockSystem};
pub use integrator::{SubsystemInit, SubsystemIntegrator};
pub use model::SystemModel;
pub use pole::PoleModel;
pub use set::SubsystemSet;
pub use tide::{TideCache, TideField};
