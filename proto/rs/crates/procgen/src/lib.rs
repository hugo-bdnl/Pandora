//! Générateur procédural déterministe (spec 002 § 2.3).
#![forbid(unsafe_code)]

pub mod generator;
pub mod hash;
pub mod order;

pub use generator::{GalaxyObject, generate, generate_table};
pub use hash::params_hash;
pub use order::VisitOrder;
