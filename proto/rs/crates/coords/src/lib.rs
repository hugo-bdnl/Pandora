//! Coordonnées hiérarchiques (spec F3). Squelette L0 : API vide, à remplir en G2.
#![forbid(unsafe_code)]
#![allow(clippy::disallowed_methods)]

pub mod universe_pos;

pub use universe_pos::{CELL_SIZE_M, PositionError, UniversePos};
