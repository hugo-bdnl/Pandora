//! Rendu wgpu (spec F1, F4 à F8, F12). Squelette L0 : modules et sous-dossiers déclarés, contenu vide.
//!
//! Propriétaires (spec § 3.1) : `planet/`, `atmosphere/`, `tonemap/` = G3 ; `stars/`, `galaxy/` = G4 ;
//! `hal_trap.rs` = GT (seul fichier autorisé à contenir `unsafe`) ; le reste = G1/G2/G5.
#![deny(unsafe_code)]
#![allow(clippy::disallowed_methods)]

pub mod assets;
pub mod atmosphere;
pub mod blit;
pub mod depth;
pub mod device;
pub mod frame_graph;
pub mod galaxy;
pub mod geometry;
#[allow(unsafe_code)]
pub mod hal_trap;
pub mod pass;
pub mod planet;
pub mod stars;
pub mod timestamps;
pub mod tonemap;
pub mod validation;
