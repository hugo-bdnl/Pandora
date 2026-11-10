//! Masses-tests en pas découplés (ADR-0009), lot P3.
//!
//! - [`blocks`] : grille dyadique des sous-pas (§ 2.3) ;
//! - [`ring`] : anneau des polynômes des pas massifs (§ 2.2) ;
//! - [`encounter`] : limiteur de rencontre généralisé (§ 2.5) ;
//! - [`particle`] : IAS15 mono-particule sur la grille, tables de nœuds partagées, sortie dense ;
//! - [`propagator`] : blocs, fragments, synchronisations, snapshots.
//!
//! Document de référence : `docs/physics/masses-tests-pas-decouples.md`.

pub mod blocks;
pub mod dt_max;
pub mod encounter;
pub mod particle;
pub mod propagator;
pub mod ring;

pub use dt_max::test_mass_dt_max_s;
pub use particle::{ParticleState, ShardStats};
pub use propagator::{
    TestMassConfig, TestMassField, TestMassPropagator, TestMassSet, TestMassSnapshot,
};
pub use ring::PolynomialRing;
