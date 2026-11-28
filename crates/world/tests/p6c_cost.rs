//! Lot P6c2 (correctifs de coût de la revue) : mémoire du balayage en avance (MJ2) et remise en état sans copie (MJ1),
//! au niveau monde.
//!
//! | Test | Preuve |
//! |---|---|
//! | `mj2_a_long_single_advance_keeps_a_fixed_number_of_blocks` | 4 ans d'un seul tenant sans contact : blocs retenus <= `MAX_BLOCKS`, jamais ~45 |
//! | `mj2_a_contact_beyond_three_blocks_gives_the_bits_of_one_day_slices` | contact à ~335 j (> 3 blocs), 1 an d'un seul tenant : même hachage, même journal, même `t_c` qu'en tranches de 1 j ; blocs <= `MAX_BLOCKS` |
//! | `mj2_a_rewind_after_a_long_advance_replays_with_the_same_bounded_blocks` | `rewind_to` (un `advance_to` d'un seul tenant) : mêmes bits qu'avant le retour, blocs bornés |
//!
//! `MAX_BLOCKS` : fenêtre de balayage de `retained_spans` = 3 blocs de 32 j ; le bloc de l'instant du monde, les trois
//! suivants et celui qui contient la fin de la fenêtre au plus, soit 5 (mesuré : 3 ; avant le correctif 46, 11 et 18 selon le
//! test, voir `measurements/p6/p6c2-cost-fixes.md`).
#![allow(clippy::cast_precision_loss)]

mod p6c_common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use p6c_common::*;
use pandora_data::InitialConditions;
use pandora_events::Change;
use pandora_model::galactic::solar_system_origin;
use pandora_model::{Fidelity, ModelId, Object, StateVector, Unit};
use pandora_sim::Contact;
use pandora_sim::constants::{AU_M, DAY_S, GM_SUN_M3_PER_S2, JULIAN_YEAR_S};
use pandora_sim::det_math::{cos, sin};
use pandora_sim::testmass::TestMassProps;
use pandora_world::region::{MassiveApplied, MassiveEdit};
use pandora_world::world::{RegionBuild, WorldConfig, solar_nbody_region};
use pandora_world::{
    ContactResolution, Occurrence, PropagatorSnapshot, RegionPropagator, World, WorldError,
};

/// Borne fixe des blocs retenus : `retained_spans` (3) + le bloc de l'instant + celui de la fin de la fenêtre.
const MAX_BLOCKS: usize = 5;

/// Délègue tout à la région N-corps et relève le plus grand nombre de blocs retenus vu après chaque appel qui balaie.
struct Spy {
    inner: Box<dyn RegionPropagator>,
    peak: Arc<AtomicUsize>,
}

impl Spy {
    fn note(&self) {
        self.peak
            .fetch_max(self.inner.retained_blocks(), Ordering::SeqCst);
    }
}

impl RegionPropagator for Spy {
    fn fidelity(&self) -> Fidelity {
        self.inner.fidelity()
    }
    fn model(&self) -> ModelId {
        self.inner.model()
    }
    fn time_tdb_s(&self) -> f64 {
        self.inner.time_tdb_s()
    }
    fn advance_to(&mut self, t_tdb_s: f64) -> Result<Vec<Contact>, WorldError> {
        let out = self.inner.advance_to(t_tdb_s);
        self.note();
        out
    }
    fn state(&self, local: usize, t_tdb_s: f64) -> Result<StateVector, WorldError> {
        self.inner.state(local, t_tdb_s)
    }
    fn apply(&mut self, change: &Change, local: Option<usize>) -> Result<(), WorldError> {
        self.inner.apply(change, local)
    }
    fn apply_massive(
        &mut self,
        t_e_tdb_s: f64,
        edits: &[MassiveEdit],
    ) -> Result<MassiveApplied, WorldError> {
        self.inner.apply_massive(t_e_tdb_s, edits)
    }
    fn exact_states_at(&mut self, t_e_tdb_s: f64) -> Result<Vec<StateVector>, WorldError> {
        self.inner.exact_states_at(t_e_tdb_s)
    }
    fn snapshot(&self) -> Box<dyn PropagatorSnapshot> {
        self.inner.snapshot()
    }
    fn restore(&mut self, s: &dyn PropagatorSnapshot) -> Result<(), WorldError> {
        self.inner.restore(s)
    }
    fn can_restore(&self, s: &dyn PropagatorSnapshot) -> Result<(), WorldError> {
        self.inner.can_restore(s)
    }
    fn occurrences_until(&mut self, t_tdb_s: f64) -> Result<Vec<Occurrence>, WorldError> {
        let out = self.inner.occurrences_until(t_tdb_s);
        self.note();
        out
    }
    fn resolve_contact(&mut self, t_c_tdb_s: f64) -> Result<ContactResolution, WorldError> {
        self.inner.resolve_contact(t_c_tdb_s)
    }
    fn set_contact_props(&mut self, local: usize, props: TestMassProps) -> Result<(), WorldError> {
        self.inner.set_contact_props(local, props)
    }
    fn hash_into(&self, h: &mut sha2::Sha256) {
        self.inner.hash_into(h);
    }
    fn field_report(&self) -> Option<pandora_world::region::FieldReport> {
        self.inner.field_report()
    }
    fn earliest_readable_tdb_s(&self) -> Option<f64> {
        self.inner.earliest_readable_tdb_s()
    }
    fn primary_local(&self) -> Option<usize> {
        self.inner.primary_local()
    }
    fn sweep_window_s(&self) -> Option<f64> {
        self.inner.sweep_window_s()
    }
    fn retained_blocks(&self) -> usize {
        self.inner.retained_blocks()
    }
}

fn spy_world(objects: Vec<(Object, StateVector)>) -> (World, Arc<AtomicUsize>) {
    let peak = Arc::new(AtomicUsize::new(0));
    let shared = Arc::clone(&peak);
    let init = InitialConditions {
        t0_tdb_s: 0.0,
        grid_epoch_tdb_s: 0.0,
        objects,
        systems: Vec::new(),
        oblate: Vec::new(),
        digests: Vec::new(),
    };
    let world = World::new_with_factory(
        categories(),
        init,
        solar_system_origin(),
        WorldConfig {
            snapshot_policy: pandora_world::snapshots::SnapshotPolicy::default(),
            threads: 1,
        },
        move |build: &RegionBuild| {
            Ok(Box::new(Spy {
                inner: solar_nbody_region(build, 1)?,
                peak: shared,
            }) as Box<dyn RegionPropagator>)
        },
    )
    .expect("monde")
    .with_registries(Arc::new(pandora_content::builtin().expect("registres")));
    (world, peak)
}

/// Masse-test en chute presque radiale vers le Soleil depuis `r_m` (apoapside, vitesse tangentielle), périhélie `q_m` :
/// la moitié de la période d'une ellipse de demi-grand axe `(r + q) / 2` sépare le départ du contact.
fn far_sun_fall(id: u64, props: &[(&str, f64, Unit)], r_m: f64, q_m: f64) -> (Object, StateVector) {
    let k = q_m / r_m;
    let v_t = (2.0 * k * GM_SUN_M3_PER_S2 / ((1.0 + k) * r_m)).sqrt();
    let p = 2.0;
    (
        object(id, "test_mass", None, props),
        st(
            [r_m * cos(p), r_m * sin(p), 0.0],
            [-v_t * sin(p), v_t * cos(p), 0.0],
        ),
    )
}

fn quiet_scene() -> Vec<(Object, StateVector)> {
    let mut objs = solar_scene();
    // Orbite elliptique entre 0,5 et 2 au, rayon nul : aucun contact possible.
    objs.push(far_sun_fall(100, &[], 2.0 * AU_M, 0.5 * AU_M));
    objs
}

fn strike_scene() -> Vec<(Object, StateVector)> {
    let mut objs = solar_scene();
    let props = [("mass", 5.0e8, Unit::Kg), ("radius", 50.0, Unit::M)];
    objs.push(far_sun_fall(100, &props, 3.0 * AU_M, 1.0e8));
    objs
}

fn hex(h: &[u8; 32]) -> String {
    h.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn mj2_a_long_single_advance_keeps_a_fixed_number_of_blocks() {
    let (mut w, peak) = spy_world(quiet_scene());
    let years = 4.0;
    w.advance_to(years * JULIAN_YEAR_S).unwrap();
    let blocks = years * JULIAN_YEAR_S / (32.0 * DAY_S);
    let seen = peak.load(Ordering::SeqCst);
    println!(
        "MESURE mj2 : {years} ans d'un seul tenant = {blocks:.1} blocs de 32 j, blocs retenus au plus : {seen} (borne {MAX_BLOCKS})"
    );
    assert!(blocks >= 40.0, "l'avance doit couvrir au moins 40 blocs");
    assert!(seen > 0, "le compteur doit avoir observé des blocs");
    assert!(
        seen <= MAX_BLOCKS,
        "{seen} blocs retenus (borne {MAX_BLOCKS})"
    );
    assert!(simulation_events(&w).is_empty(), "aucun contact attendu");
}

#[test]
fn mj2_a_contact_beyond_three_blocks_gives_the_bits_of_one_day_slices() {
    let (mut whole, peak) = spy_world(strike_scene());
    whole.advance_to(JULIAN_YEAR_S).unwrap();
    let mut sliced = spy_world(strike_scene()).0;
    let mut t = 0.0;
    while t < JULIAN_YEAR_S {
        t = (t + DAY_S).min(JULIAN_YEAR_S);
        sliced.advance_to(t).unwrap();
    }
    let events = simulation_events(&whole);
    assert_eq!(events.len(), 1, "un seul impact au journal");
    let t_c = events[0].epoch_tdb_s;
    println!(
        "MESURE mj2 : impact à {:.3} j ({:.1} blocs), blocs retenus au plus {}, hachage {}",
        t_c / DAY_S,
        t_c / (32.0 * DAY_S),
        peak.load(Ordering::SeqCst),
        hex(&whole.state_hash())
    );
    assert!(t_c > 3.0 * 32.0 * DAY_S, "contact à plus de 3 blocs");
    assert!(peak.load(Ordering::SeqCst) <= MAX_BLOCKS);
    assert_eq!(whole.state_hash(), sliced.state_hash(), "même hachage");
    let sig = |w: &World| {
        simulation_events(w)
            .iter()
            .map(signature)
            .collect::<Vec<_>>()
    };
    assert_eq!(sig(&whole), sig(&sliced), "même impact, même instant");
    assert_eq!(whole.time_tdb_s().to_bits(), sliced.time_tdb_s().to_bits());
}

#[test]
fn mj2_a_rewind_after_a_long_advance_replays_with_the_same_bounded_blocks() {
    let (mut w, peak) = spy_world(quiet_scene());
    w.advance_to(2.0 * JULIAN_YEAR_S).unwrap();
    let target = 1.5 * JULIAN_YEAR_S;
    let reference = {
        let mut r = spy_world(quiet_scene()).0;
        r.advance_to(target).unwrap();
        r.state_hash()
    };
    peak.store(0, Ordering::SeqCst);
    w.rewind_to(target).unwrap();
    println!(
        "MESURE mj2 : retour à 1,5 an, blocs retenus au plus {}",
        peak.load(Ordering::SeqCst)
    );
    assert_eq!(
        w.state_hash(),
        reference,
        "bits d'un monde jamais allé plus loin"
    );
    assert!(peak.load(Ordering::SeqCst) <= MAX_BLOCKS);
}
