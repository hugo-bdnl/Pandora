//! Masses-tests en pas découplés (ADR-0009), lot P3.
//!
//! - [`blocks`] : grille dyadique des sous-pas (§ 2.3) ;
//! - [`ring`] : anneau des polynômes des pas massifs (§ 2.2) ;
//! - [`encounter`] : limiteur de rencontre généralisé (§ 2.5) ;
//! - [`particle`] : IAS15 mono-particule sur la grille, tables de nœuds partagées, sortie dense ;
//! - [`propagator`] : blocs, fragments, synchronisations ; `propagator_events` (événements sur les masses-tests),
//!   `propagator_snapshot` (snapshots, restauration), `propagator_sample` (sortie dense), `propagator_run` (fragments) ;
//! - [`read_view`] : vue de lecture immuable partagée entre fils (ADR-0028).
//!
//! Document de référence : `docs/physics/masses-tests-pas-decouples.md`.

pub mod blocks;
pub mod contact;
pub mod dt_max;
pub mod encounter;
pub mod nongrav;
mod pair_cap;
pub mod particle;
pub mod pb;
pub mod propagator;
mod propagator_codec;
mod propagator_events;
mod propagator_props;
mod propagator_run;
mod propagator_sample;
mod propagator_snapshot;
pub mod read_view;
pub mod ring;
pub mod work_meter;

pub use contact::{ParticleContact, TestMassContact, TestMassProps};
pub use dt_max::{
    COMPANION_COST_PERIHELION_M, COMPANION_MIN_GM_M3_PER_S2, is_test_mass_dt_max_s,
    test_mass_dt_max_s,
};
pub use nongrav::{MAX_ABS_DT_D, MAX_NON_GRAVITY_FORCES, NonGravLaw, NonGravity};
pub use particle::{ParticleState, ShardStats};
pub use pb::{
    MAX_PB_BODIES, MemberOrbit, PbConfig, PbSystem, quadrupole_acceleration_delta,
    quadrupole_moments,
};
pub use propagator::{
    ResidualPoint, TestMassConfig, TestMassField, TestMassPropagator, TestMassSet,
};
pub use propagator_snapshot::TestMassSnapshot;
pub use read_view::{ParticleTail, TestMassReadView};
pub use ring::PolynomialRing;
