//! Sous-systèmes planétocentriques (ADR-0029 § 1 à 3) : une planète et ses lunes intégrées par leur propre IAS15, en
//! repère barycentrique du système, forcées EN SENS UNIQUE par la sortie dense (polynômes) de l'intégration globale, qui ne
//! porte que le barycentre du système (`docs/physics/lunes-et-aplatissement.md` § 3).
//!
//! Lot 1c d'E1.2 : promu du banc B0 (lot 0d, verdict PASS, D120). Le branchement dans la région du monde (hiérarchie,
//! dissolution, codec, masses-tests P-B) est au lot 1d, pas ici.
//!
//! - [`system`] : [`SubsystemSpec`], construction validée (barycentre, `rho`, GM, J2/J4, `ΔJ_n`, pôle) ;
//! - [`integrator`] : [`SubsystemIntegrator`], pas forcé, lecture des états `rho` et absolus `r_B + rho` ;
//! - [`set`] : [`SubsystemSet`], tous les systèmes, avance en parallèle sans réduction (D4), hachage D7 ;
//! - [`model`], [`terms`], [`pole`] : forces internes (zonal de production, figure, 1PN de la planète) et pôle ;
//! - [`tide`] : marée externe lue sur l'anneau du global ;
//! - [`block`] : intégration d'un seul bloc (référence de B0-3, côté massif d'un système dissous, B0-6).

pub mod block;
pub mod contact;
pub mod hierarchy;
pub mod integrator;
pub mod model;
pub mod pole;
pub mod set;
pub mod system;
pub mod terms;
pub mod tide;

pub use block::{BlockIntegrator, BlockSystem};
pub use contact::{ContactWatch, MemberContact, earliest_member_contact, encounter_limit_s};
pub use hierarchy::{
    BreakMotif, HILL_FRACTION, HierarchyBreak, HierarchyWatch, OtherBreaks, couple_break,
    first_break, intrudes_hill_sphere,
};
pub use integrator::{
    AbsoluteStates, RhoStates, SubsystemInit, SubsystemIntegrator, SubsystemSnapshot,
    ring_member_rho_at, ring_rho_at,
};
pub use model::SystemModel;
pub use pole::PoleModel;
pub use set::SubsystemSet;
pub use system::SubsystemSpec;
pub use tide::{TideCache, TideField};
