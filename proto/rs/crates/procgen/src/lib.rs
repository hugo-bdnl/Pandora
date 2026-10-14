//! Générateur procédural déterministe (spec § 2.3). Squelette L0 : API vides, à remplir par P1.
#![forbid(unsafe_code)]

pub mod generator;
pub mod hash;
pub mod order;

pub use generator::{GalaxyObject, generate};
pub use hash::params_hash;
pub use order::VisitOrder;
