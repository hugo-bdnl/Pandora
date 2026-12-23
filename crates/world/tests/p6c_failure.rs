//! Lot P6c2 (suivi) : remise en état exacte du monde après un échec pendant `advance_to`.
//!
//! Déclencheur : un propagateur de région qui délègue au vrai propagateur N-corps et refuse `advance_to` au-delà d'une
//! limite (erreur numérique d'un propagateur). La limite est choisie après l'impact (`t_c` ~ 9 560 s) : l'événement
//! `impact` est déjà au journal, appliqué, et la fusion faite quand l'échec survient.
//!
//! | Test | Preuve |
//! |---|---|
//! | `a_failure_during_advance_restores_the_world_exactly` | hachage, journal, statuts, instant, curseur, objets égaux à l'état d'avant ; puis l'avance réussie donne les bits d'un monde sans échec |
//! | `a_failure_after_creations_restores_the_creations_too` | m3 : la table des créations (objet -> événement créateur) revient à l'état d'avant, celles de l'avance en échec disparaissent |
//! | `a_failure_in_an_advance_without_event_or_contact_leaves_the_world_unchanged` | MJ1 : sans événement ni contact l'avance ne copie rien ; l'échec laisse hachage, journal, statuts, instant, curseur et snapshots comme avant, même après une validation en avance de la région |

mod p6c_common;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use p6c_common::*;
use pandora_data::InitialConditions;
use pandora_events::Change;
use pandora_model::galactic::solar_system_origin;
use pandora_model::{Fidelity, ModelId, StateVector, Unit};
use pandora_sim::Contact;
use pandora_sim::constants::{AU_M, DAY_S, GM_SUN_M3_PER_S2};
use pandora_sim::testmass::TestMassProps;
use pandora_world::region::{MassiveApplied, MassiveEdit};
use pandora_world::world::{RegionBuild, WorldConfig, solar_nbody_region};
use pandora_world::{
    ContactResolution, Occurrence, PropagatorSnapshot, RegionPropagator, World, WorldError,
};

/// Délègue tout au propagateur N-corps, sauf `advance_to` au-delà de `limit_bits` (bits d'un `f64`, modifiable).
struct Failing {
    inner: Box<dyn RegionPropagator>,
    limit_bits: Arc<AtomicU64>,
    /// Échoue APRÈS avoir validé en avance (comme un propagateur qui échoue au milieu d'un bloc).
    validate_first: bool,
}

impl RegionPropagator for Failing {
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
        if t_tdb_s > f64::from_bits(self.limit_bits.load(Ordering::SeqCst)) {
            if self.validate_first {
                self.inner.occurrences_until(t_tdb_s)?;
            }
            return Err(WorldError::OutOfRange(t_tdb_s));
        }
        self.inner.advance_to(t_tdb_s)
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
        self.inner.occurrences_until(t_tdb_s)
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
}

fn scene() -> Vec<(pandora_model::Object, StateVector)> {
    let mut objs = solar_scene();
    let strike = moon_strike(
        &objs,
        100,
        &[("mass", 5.0e8, Unit::Kg), ("radius", 50.0, Unit::M)],
        0.0,
    );
    objs.push(strike);
    objs
}

fn failing_world(limit_s: f64) -> (World, Arc<AtomicU64>) {
    failing_world_of(scene(), limit_s, false)
}

fn failing_world_of(
    objects: Vec<(pandora_model::Object, StateVector)>,
    limit_s: f64,
    validate_first: bool,
) -> (World, Arc<AtomicU64>) {
    let limit = Arc::new(AtomicU64::new(limit_s.to_bits()));
    let shared = Arc::clone(&limit);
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
            Ok(Box::new(Failing {
                inner: solar_nbody_region(build, 1)?,
                limit_bits: shared,
                validate_first,
            }) as Box<dyn RegionPropagator>)
        },
    )
    .expect("monde")
    .with_registries(Arc::new(pandora_content::builtin().expect("registres")));
    (world, limit)
}

type Observed = (
    [u8; 32],
    Vec<pandora_events::EventEnvelope>,
    Vec<(pandora_model::EventId, pandora_world::EventStatus)>,
    u64,
    Option<pandora_events::EventKey>,
    Vec<pandora_model::Object>,
);

fn observed(w: &World) -> Observed {
    (
        w.state_hash(),
        w.event_log().iter().cloned().collect(),
        w.event_statuses().into_iter().collect(),
        w.time_tdb_s().to_bits(),
        w.applied_cursor(),
        w.objects().iter().cloned().collect(),
    )
}

#[test]
fn a_failure_during_advance_restores_the_world_exactly() {
    let (mut w, limit) = failing_world(5.0e4);
    // Un état d'avant non trivial : une cause utilisateur déjà appliquée, puis un début d'avance sans échec.
    w.submit(
        kind("modify-body"),
        100.0,
        serde_json::json!({ "object": EARTH, "properties": [{ "key": "radius", "value_si": 6.0e6, "unit": "M" }] }),
    )
    .unwrap();
    w.advance_to(3000.0).unwrap();
    let before = observed(&w);
    // L'avance passe l'impact (t_c ~ 9 560 s : événement `impact` appliqué, fusion faite) puis échoue à 1 jour.
    let err = w.advance_to(DAY_S).unwrap_err();
    println!("échec : {err:?}");
    assert!(matches!(err, WorldError::OutOfRange(_)));
    assert!(
        observed(&w) == before,
        "monde, journal et statuts comme avant"
    );
    assert!(simulation_events(&w).is_empty(), "aucun impact au journal");
    w.check_field_consistency().unwrap();
    // Le monde reste utilisable : la limite levée, l'avance donne les bits d'un monde qui n'a jamais échoué.
    limit.store(f64::INFINITY.to_bits(), Ordering::SeqCst);
    w.advance_to(DAY_S).unwrap();
    let (mut clean, _) = failing_world(f64::INFINITY);
    clean
        .submit(
            kind("modify-body"),
            100.0,
            serde_json::json!({ "object": EARTH, "properties": [{ "key": "radius", "value_si": 6.0e6, "unit": "M" }] }),
        )
        .unwrap();
    clean.advance_to(3000.0).unwrap();
    clean.advance_to(DAY_S).unwrap();
    assert_eq!(w.state_hash(), clean.state_hash());
    let sig = |w: &World| {
        simulation_events(w)
            .iter()
            .map(signature)
            .collect::<Vec<_>>()
    };
    assert_eq!(sig(&w), sig(&clean));
    assert_eq!(sig(&w).len(), 1);
}

/// Un `spawn-body` de météore sur une orbite à 3 au (aucun contact), au monde `w`, à `epoch_s`.
fn spawn_meteor(w: &mut World, id: u64, epoch_s: f64) -> pandora_model::EventId {
    let sun = state_in(&scene(), SUN);
    let orbit = circular(&sun, GM_SUN_M3_PER_S2, 3.0 * AU_M, 2.0 + id as f64);
    let payload = serde_json::json!({
        "object": id, "kind": "meteor", "name": "Meteor", "region": 0,
        "mass_kg": 5.0e8, "radius_m": 10.0,
        "trajectory": { "frame": "barycentric",
            "state": { "position_m": orbit.position_m, "velocity_m_per_s": orbit.velocity_m_per_s } },
    });
    w.submit(kind("spawn-body"), epoch_s, payload).unwrap()
}

/// m3 : une création d'avant l'avance garde son entrée dans la table des créations (l'objet reste absent des images
/// antérieures à sa création) ; celle de l'avance en échec disparaît avec l'objet.
#[test]
fn a_failure_after_creations_restores_the_creations_too() {
    let (mut w, limit) = failing_world(5.0e4);
    let (first, second) = (1u64 << 32, (1u64 << 32) + 1);
    spawn_meteor(&mut w, first, 100.0);
    spawn_meteor(&mut w, second, 4000.0);
    w.advance_to(3000.0).unwrap();
    let id = |n: u64| pandora_model::ObjectId(n);
    assert!(w.objects().get(id(first)).is_some());
    assert!(w.state_at(id(first), 50.0).is_none(), "créé après 50 s");
    assert!(w.state_at(id(first), 2000.0).is_some());
    let before = observed(&w);
    // L'avance passe la seconde création (4 000 s) et l'impact (~9 560 s), puis échoue à 1 jour.
    assert!(w.advance_to(DAY_S).is_err());
    assert!(observed(&w) == before, "état d'avant, créations comprises");
    assert!(w.objects().get(id(second)).is_none(), "création annulée");
    assert!(
        w.state_at(id(first), 50.0).is_none(),
        "entrée de la première création conservée"
    );
    assert!(w.state_at(id(first), 2000.0).is_some());
    // La ré-avance recrée la seconde et sa table : créée après 3 500 s, lisible après l impact (l anneau est coupé à 9 560 s).
    limit.store(f64::INFINITY.to_bits(), Ordering::SeqCst);
    w.advance_to(DAY_S).unwrap();
    assert!(w.state_at(id(second), 3500.0).is_none());
    assert!(w.state_at(id(second), 20_000.0).is_some());
}

/// Audit 2026-12-08 (4) : un `rebuild` raté (rejeu arrêté) laisse la table des créations comme avant l'appel ; sinon
/// l'objet est publié avant sa création.
#[test]
fn a_failed_rebuild_restores_the_creations() {
    let (mut w, _limit) = failing_world(f64::INFINITY);
    let first = 1u64 << 32;
    let id = pandora_model::ObjectId(first);
    let created = spawn_meteor(&mut w, first, 100.0);
    w.advance_to(3000.0).unwrap();
    assert!(w.state_at(id, 50.0).is_none(), "créé après 50 s");
    let before = observed(&w);
    // Annulation de la création, rejeu arrêté après la première tranche.
    let err = w
        .cancel_with_progress(created, &mut |_| pandora_world::ReplaySlice {
            compute_s: 0.0,
            stop: true,
        })
        .unwrap_err();
    assert!(matches!(err, WorldError::ReplayStopped), "{err:?}");
    assert!(observed(&w) == before, "état d'avant");
    assert!(
        w.state_at(id, 50.0).is_none(),
        "entrée de la création conservée : l'objet reste absent avant sa création"
    );
    assert!(w.state_at(id, 2000.0).is_some());
}

/// MJ1 : une avance sans événement, sans contact et dans une fenêtre ne copie pas le monde. Son échec, même après une
/// validation en avance de la région (un cache), laisse le monde comme avant : instant, hachage, journal, statuts,
/// curseur, snapshots ; la ré-avance donne les bits d'un monde qui n'a jamais échoué.
#[test]
fn a_failure_in_an_advance_without_event_or_contact_leaves_the_world_unchanged() {
    let mut objs = solar_scene();
    objs.push(sun_fall(100, &[], 0.5 * AU_M));
    let limit_s = 20.0 * DAY_S;
    let (mut w, limit) = failing_world_of(objs.clone(), limit_s, true);
    w.advance_to(10.0 * DAY_S).unwrap();
    let before = observed(&w);
    let snapshots = w.snapshot_times_tdb_s();
    // 50 j : franchit une frontière de bloc (32 j), la région valide le bloc suivant puis l'engagement échoue.
    let err = w.advance_to(50.0 * DAY_S).unwrap_err();
    assert!(matches!(err, WorldError::OutOfRange(_)), "{err:?}");
    assert!(
        observed(&w) == before,
        "monde, journal et statuts comme avant"
    );
    assert_eq!(w.snapshot_times_tdb_s(), snapshots, "aucun snapshot ajouté");
    assert!(simulation_events(&w).is_empty());
    w.check_field_consistency().unwrap();
    limit.store(f64::INFINITY.to_bits(), Ordering::SeqCst);
    w.advance_to(50.0 * DAY_S).unwrap();
    let (mut clean, _) = failing_world_of(objs, f64::INFINITY, false);
    clean.advance_to(10.0 * DAY_S).unwrap();
    clean.advance_to(50.0 * DAY_S).unwrap();
    assert_eq!(w.state_hash(), clean.state_hash());
}
