//! Lot A1.3 d'E2.2a, suites de revue : événements, impact, erreur et mémoire pendant une avance.
//!
//! | Test | CA |
//! |---|---|
//! | `an_advance_over_an_event_and_an_impact_reports_each_once_and_rewinds` | 217, 218 |
//! | `a_failing_advance_stops_before_the_slice_and_says_so` | 218 |
//! | `an_advance_keeps_a_bounded_number_of_blocks` | ADR-0015 |

mod p8b_common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use p8b_common::{Env, kind, registries, t0};
use pandora_data::{FIRST_RUNTIME_OBJECT_ID, load};
use pandora_events::{Change, EventOrigin};
use pandora_model::{Fidelity, ModelId, ObjectId, StateVector};
use pandora_sim::Contact;
use pandora_sim::constants::{DAY_S, JULIAN_YEAR_S};
use pandora_sim::testmass::TestMassProps;
use pandora_world::host::{HostCommand, HostHandle, HostNotice, spawn};
use pandora_world::region::{FieldReport, MassiveApplied, MassiveEdit};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::world::{RegionBuild, solar_nbody_region};
use pandora_world::{
    ContactResolution, FrameState, Occurrence, PropagatorSnapshot, RegionPropagator, World,
    WorldError, solar_initial_conditions,
};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(120);
const BLOCK_S: f64 = 32.0 * DAY_S;
const EARTH: ObjectId = ObjectId(3);
const MOON: ObjectId = ObjectId(4);

fn host_on(world: World, env: &Env) -> HostHandle {
    let data = Arc::new(load(&env.root).expect("données"));
    let host = spawn(world, env.root.clone(), data).expect("hôte");
    host.send(HostCommand::Pause(true)).unwrap();
    let mut last = f64::NAN;
    loop {
        std::thread::sleep(Duration::from_millis(30));
        let time = host.time_tdb_s();
        if host.clock().is_paused() && time == last {
            return host;
        }
        last = time;
    }
}

fn wait_for(host: &HostHandle, seen: &mut Vec<HostNotice>, pred: impl Fn(&[HostNotice]) -> bool) {
    let begun = Instant::now();
    loop {
        seen.extend(host.notices());
        if pred(seen) {
            return;
        }
        assert!(begun.elapsed() < TIMEOUT, "attente : {seen:?}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn done(seen: &[HostNotice]) -> bool {
    seen.iter()
        .any(|n| matches!(n, HostNotice::Progress { replay_fraction } if *replay_fraction >= 1.0))
}

fn advance(t_tdb_s: f64) -> HostCommand {
    HostCommand::AdvanceTo {
        t_tdb_s,
        follow_moons: false,
    }
}

fn advance_in_slices(world: &mut World, target: f64) {
    while world.time_tdb_s() < target {
        world
            .advance_to(target.min(world.time_tdb_s() + BLOCK_S))
            .expect("avance");
    }
}

/// Météore à 20 000 km de la Lune à `t_e`, à 40 km/s vers elle : impact en quelques minutes.
fn shot(env: &Env, t_e: f64) -> Value {
    let mut probe = env.world(1);
    advance_in_slices(&mut probe, t_e);
    let moon = probe.local_state_of(MOON, t_e).expect("Lune");
    let earth = probe.local_state_of(EARTH, t_e).expect("Terre");
    let radial: [f64; 3] = std::array::from_fn(|c| moon.position_m[c] - earth.position_m[c]);
    let norm = radial.iter().map(|v| v * v).sum::<f64>().sqrt();
    let position: [f64; 3] = std::array::from_fn(|c| moon.position_m[c] + 2.0e7 * radial[c] / norm);
    let velocity: [f64; 3] =
        std::array::from_fn(|c| moon.velocity_m_per_s[c] - 4.0e4 * radial[c] / norm);
    json!({
        "object": FIRST_RUNTIME_OBJECT_ID + 1000, "kind": "meteor", "name": "Tir", "region": 0,
        "mass_kg": 1.0e6, "radius_m": 10.0,
        "trajectory": { "frame": "barycentric",
            "state": { "position_m": position, "velocity_m_per_s": velocity } },
    })
}

#[test]
fn an_advance_over_an_event_and_an_impact_reports_each_once_and_rewinds() {
    let env = Env::load();
    let (t_e, mid, target) = (
        t0() + 200.0 * DAY_S,
        t0() + 300.0 * DAY_S,
        t0() + 2.0 * JULIAN_YEAR_S,
    );
    let payload = shot(&env, t_e);
    let reference = |to: f64| {
        let mut world = env.world(1);
        world
            .submit(kind("spawn-body"), t_e, payload.clone())
            .expect("saisie");
        advance_in_slices(&mut world, to);
        world.state_hash()
    };

    let host = host_on(env.world(2), &env);
    host.send(HostCommand::Submit {
        kind: kind("spawn-body"),
        epoch_tdb_s: t_e,
        payload: payload.clone(),
    })
    .unwrap();
    let begun = Instant::now();
    while host.events().log.is_empty() {
        assert!(
            begun.elapsed() < TIMEOUT,
            "saisie refusée : {:?}",
            host.notices()
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    let start = host.present_tdb_s().0;
    let journal = host.events();
    let mut frame = FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    };
    assert!(host.latest_into(start, &mut frame));
    let (before_frame, before_state) = (frame.clone(), host.state_of(EARTH, start));
    host.notices();

    host.send(advance(target)).unwrap();
    let mut seen = Vec::new();
    wait_for(&host, &mut seen, |_| {
        host.advance_status()
            .is_some_and(|s| s.reached_tdb_s > t_e + DAY_S)
    });
    // CA-218 : journal, image et fiche restent ceux de la date figée.
    assert_eq!(host.events(), journal);
    assert!(host.latest_into(start, &mut frame));
    assert_eq!(frame, before_frame);
    assert_eq!(host.state_of(EARTH, start), before_state);
    assert!(before_state.is_some_and(|(_, exact)| exact));
    assert!(
        host.advance_status().is_some(),
        "contrôles faits pendant l'avance"
    );
    wait_for(&host, &mut seen, done);

    let log = host.event_log();
    let events: Vec<_> = log.iter().map(|e| (e.id, e.origin)).collect();
    assert_eq!(events.len(), 2, "{events:?}");
    for (id, origin) in events {
        let applied = seen
            .iter()
            .filter(|n| **n == HostNotice::EventApplied(id))
            .count();
        assert_eq!(applied, 1, "{id:?} : {seen:?}");
        let reports = seen
            .iter()
            .filter(|n| matches!(n, HostNotice::Report(e, _) if *e == id))
            .count();
        if origin == EventOrigin::Simulation {
            assert_eq!(reports, 1, "{seen:?}");
        } else {
            assert!(reports <= 1, "{seen:?}");
        }
    }
    assert_eq!(host.state_hash(), reference(target), "vitesse normale");

    seen.clear();
    host.send(HostCommand::Rewind(mid)).unwrap();
    wait_for(&host, &mut seen, done);
    assert_eq!(host.state_hash(), reference(mid), "retour au milieu");

    // La fin d'avance change l'horloge avant la vue : une date que la vue ne contient pas encore donne son dernier
    // instant, sans notice.
    host.notices();
    assert!(!host.latest_into(target, &mut frame));
    assert_eq!(frame.t_tdb_s, host.time_tdb_s());
    let notices = host.notices();
    assert!(notices.is_empty(), "{notices:?}");
}

/// Délègue au propagateur N-corps ; échoue au-delà de `limit_tdb_s` et relève le plus grand nombre de blocs gardés.
struct Probe {
    inner: Box<dyn RegionPropagator>,
    limit_tdb_s: f64,
    blocks: Arc<AtomicUsize>,
}

impl RegionPropagator for Probe {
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
        if t_tdb_s > self.limit_tdb_s {
            return Err(WorldError::OutOfRange(t_tdb_s));
        }
        let contacts = self.inner.advance_to(t_tdb_s);
        self.blocks
            .fetch_max(self.inner.retained_blocks(), Ordering::SeqCst);
        contacts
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
    fn field_report(&self) -> Option<FieldReport> {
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

fn probed_world(env: &Env, limit_tdb_s: f64, blocks: &Arc<AtomicUsize>) -> World {
    let build = env.build(1, SnapshotPolicy::default());
    let init = solar_initial_conditions(
        build.root,
        build.ds,
        build.test_masses.as_deref(),
        t0(),
        1,
        &mut |_| {},
    )
    .expect("conditions initiales");
    let blocks = Arc::clone(blocks);
    World::new_with_factory(
        registries().categories.clone(),
        init,
        build.origin,
        build.cfg.clone(),
        move |build: &RegionBuild| {
            Ok(Box::new(Probe {
                inner: solar_nbody_region(build, 1)?,
                limit_tdb_s,
                blocks,
            }) as Box<dyn RegionPropagator>)
        },
    )
    .expect("monde")
    .with_registries(registries())
}

#[test]
fn a_failing_advance_stops_before_the_slice_and_says_so() {
    let env = Env::load();
    let blocks = Arc::default();
    let limit = t0() + 200.0 * DAY_S;
    let host = host_on(probed_world(&env, limit, &blocks), &env);
    let mut seen = Vec::new();
    host.send(advance(t0() + JULIAN_YEAR_S)).unwrap();
    wait_for(&host, &mut seen, |s| {
        s.iter().any(|n| matches!(n, HostNotice::Fatal { .. }))
    });
    assert!(
        matches!(seen.last(), Some(HostNotice::Fatal { .. })),
        "{seen:?}"
    );
    assert!(done(&seen));
    let reached = host.time_tdb_s();
    assert!(t0() < reached && reached <= limit, "{reached}");
    assert!(host.clock().is_paused());
    assert_eq!(host.present_tdb_s().0, reached);
    assert!(host.advance_status().is_none());
    let mut reference = probed_world(&env, limit, &blocks);
    advance_in_slices(&mut reference, reached);
    assert_eq!(
        host.state_hash(),
        reference.state_hash(),
        "état d'avant la tranche"
    );
}

#[test]
fn an_advance_keeps_a_bounded_number_of_blocks() {
    let env = Env::load();
    let blocks = Arc::default();
    let host = host_on(probed_world(&env, f64::INFINITY, &blocks), &env);
    let target = t0() + 5.0 * JULIAN_YEAR_S;
    host.send(advance(target)).unwrap();
    wait_for(&host, &mut Vec::new(), done);
    assert_eq!(host.time_tdb_s(), target);
    let most = blocks.load(Ordering::SeqCst);
    println!("blocs gardés au plus : {most}");
    // Trois blocs par fenêtre (`retained_spans`), plus celui qu'un balayage épingle.
    assert!((1..=4).contains(&most), "{most}");
}
