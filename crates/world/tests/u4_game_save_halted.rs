//! Revue U4, point 2 (ADR-0027 point 4) : un hôte arrêté sur une erreur `Fatal` refuse l'enregistrement d'une partie.
//!
//! | Test | Preuve |
//! |---|---|
//! | `a_halted_host_refuses_to_save_and_writes_no_file` | un propagateur de région qui échoue 5 000 s après le départ arrête l'hôte (`Fatal`) ; `SaveGame` donne `Rejected` de clé `world-save-halted` et n'écrit aucun fichier |
//! | `a_running_host_still_saves` | témoin : sans échec, le même `SaveGame` écrit la partie (le refus vient bien de l'arrêt) |

mod p8b_common;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use p8b_common::{Env, registries, t0};
use pandora_events::Change;
use pandora_model::{Fidelity, ModelId, StateVector};
use pandora_sim::Contact;
use pandora_sim::testmass::TestMassProps;
use pandora_world::host::{HostCommand, HostHandle, HostNotice, ScenarioConfig, spawn};
use pandora_world::region::{MassiveApplied, MassiveEdit};
use pandora_world::world::{RegionBuild, solar_nbody_region};
use pandora_world::{
    ContactResolution, Occurrence, PropagatorSnapshot, RegionPropagator, World, WorldError,
    solar_initial_conditions,
};

/// Durée après le départ au-delà de laquelle le propagateur de test échoue, s.
const LIMIT_TDB_S: f64 = 5_000.0;
const TIMEOUT: Duration = Duration::from_secs(60);

/// Délègue tout au propagateur N-corps, sauf `advance_to` au-delà de `limit_tdb_s` (erreur numérique simulée).
struct Failing {
    inner: Box<dyn RegionPropagator>,
    limit_tdb_s: f64,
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
        if t_tdb_s > self.limit_tdb_s {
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

/// Monde du système solaire réel (provenance complète) dont la région échoue au-delà de `limit_tdb_s`.
fn failing_world(env: &Env, limit_tdb_s: f64) -> World {
    let build = env.build(1, pandora_world::snapshots::SnapshotPolicy::default());
    let init = solar_initial_conditions(
        build.root,
        build.ds,
        build.test_masses.as_deref(),
        t0(),
        1,
        &mut |_| {},
    )
    .expect("conditions initiales");
    World::new_with_factory(
        pandora_content::builtin().expect("registres").categories,
        init,
        build.origin,
        build.cfg.clone(),
        move |build: &RegionBuild| {
            Ok(Box::new(Failing {
                inner: solar_nbody_region(build, 1)?,
                limit_tdb_s,
            }) as Box<dyn RegionPropagator>)
        },
    )
    .expect("monde")
    .with_registries(registries())
}

fn start(world: World, env: Env) -> HostHandle {
    let host = spawn(world, env.root, Arc::new(env.ds)).expect("hôte");
    host.set_scenario_config(ScenarioConfig {
        app_version: "0.0.0-test".to_owned(),
        build_id: "test-build".to_owned(),
        ..ScenarioConfig::default()
    });
    host
}

fn wait_for(host: &HostHandle, seen: &mut Vec<HostNotice>, pred: &dyn Fn(&HostNotice) -> bool) {
    let begun = Instant::now();
    while begun.elapsed() < TIMEOUT {
        seen.extend(host.notices());
        if seen.iter().any(pred) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("notice attendue absente : {seen:?}");
}

fn temp_path(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pandora-u4-save-halted-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dossier temporaire");
    dir.join(name)
}

#[test]
fn a_halted_host_refuses_to_save_and_writes_no_file() {
    let env = Env::load();
    let host = start(failing_world(&env, t0() + LIMIT_TDB_S), env);
    let mut seen = Vec::new();
    host.send(HostCommand::SetWarp(40_000.0)).unwrap();
    wait_for(&host, &mut seen, &|n| matches!(n, HostNotice::Fatal { .. }));
    let path = temp_path("halted.pandora-save");
    let _ = std::fs::remove_file(&path);
    host.send(HostCommand::SaveGame {
        path: path.clone(),
        view: None,
    })
    .unwrap();
    wait_for(&host, &mut seen, &|n| {
        matches!(n, HostNotice::Rejected { .. } | HostNotice::GameSaved(_))
    });
    let outcome = seen
        .iter()
        .find(|n| matches!(n, HostNotice::Rejected { .. } | HostNotice::GameSaved(_)))
        .expect("issue");
    match outcome {
        HostNotice::Rejected { key, .. } => assert_eq!(&*key.0, "world-save-halted"),
        other => panic!("refus attendu : {other:?}"),
    }
    assert!(!path.exists(), "aucun fichier écrit");
    host.stop().unwrap();
}

#[test]
fn a_running_host_still_saves() {
    let env = Env::load();
    let host = start(env.world(1), env);
    let mut seen = Vec::new();
    host.send(HostCommand::Pause(true)).unwrap();
    let path = temp_path("running.pandora-save");
    let _ = std::fs::remove_file(&path);
    host.send(HostCommand::SaveGame {
        path: path.clone(),
        view: None,
    })
    .unwrap();
    wait_for(&host, &mut seen, &|n| {
        matches!(n, HostNotice::Rejected { .. } | HostNotice::GameSaved(_))
    });
    assert!(
        seen.iter().any(|n| matches!(n, HostNotice::GameSaved(_))),
        "{seen:?}"
    );
    assert!(path.exists(), "fichier écrit");
    let _ = std::fs::remove_file(&path);
    host.stop().unwrap();
}
