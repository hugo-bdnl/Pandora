//! Lot P8b : refus et avertissements de `from_scenario`, refus d'export (plan-p8.md § P8b).
//!
//! | Test | Critère |
//! |---|---|
//! | `from_scenario_refusals` | b7 : régions, `solar_1pn`, jeu de masses-tests, `t0`, événement avant l'ancre, origine `Simulation` ; monde existant intact (ENF-19) |
//! | `digest_differences_are_warnings_not_refusals` | b8 : empreinte altérée, retirée, ajoutée : trois avertissements |
//! | `worlds_not_built_from_data_cannot_be_exported` | b9 : monde `from_parts` |
//! | `refusals_carry_i18n_keys` | clés `world-scenario-*` et celles de `ImportError` |

mod p8b_common;
mod support;

use p8b_common::*;
use pandora_events::EventOrigin;
use pandora_model::galactic::solar_system_origin;
use pandora_model::{Fidelity, FileDigest, ObjectId, ObjectStore, Region, RegionId, StateVector};
use pandora_scenario::{ImportError, ImportWarning, Scenario, TestMassSetName};
use pandora_sim::constants::DAY_S;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::world::RegionSlot;
use pandora_world::{SolarBuild, World, WorldConfig, WorldError};
use serde_json::json;

fn try_import(
    env: &Env,
    build: &SolarBuild<'_>,
    s: &Scenario,
) -> Result<(World, Vec<ImportWarning>), WorldError> {
    let _ = env;
    World::from_scenario(registries(), build, s, &mut |_| {})
}

fn base(env: &Env) -> (World, Scenario) {
    let mut a = env.world(2);
    a.submit(
        kind("modify-body"),
        t0() + 5.0 * DAY_S,
        json!({"object": 12, "properties": [{"key": "mass", "value_si": 1.0e20, "unit": "Kg"}]}),
    )
    .expect("saisie");
    advance(&mut a, t0() + 10.0 * DAY_S);
    let s = a.to_scenario(&meta(t0() + 10.0 * DAY_S)).expect("export");
    (a, s)
}

fn mismatch(e: Result<(World, Vec<ImportWarning>), WorldError>, what: &str) {
    match e {
        Err(WorldError::ScenarioMismatch { what: w }) => assert_eq!(w, what),
        other => panic!(
            "ScenarioMismatch({what}) attendu : {:?}",
            other.map(|(_, w)| w)
        ),
    }
}

#[test]
fn from_scenario_refusals() {
    let env = Env::load();
    let (a, good) = base(&env);
    let build = env.build(2, SnapshotPolicy::default());
    let (hash, log, time) = (a.state_hash(), a.event_log().clone(), a.time_tdb_s());
    assert!(
        try_import(&env, &build, &good).is_ok(),
        "le scénario de base est valide"
    );

    // Régions : niveau, origine, nombre, nom.
    let mut s = good.clone();
    s.regions[0].fidelity = Fidelity::Frozen;
    mismatch(try_import(&env, &build, &s), "regions");
    let mut s = good.clone();
    s.regions[0].origin.offset_m.x += 1.0;
    mismatch(try_import(&env, &build, &s), "regions");
    let mut s = good.clone();
    s.regions.push(Region {
        id: RegionId(1),
        name: "autre".to_owned(),
        origin: solar_system_origin(),
        fidelity: Fidelity::NBody,
        primary: None,
    });
    mismatch(try_import(&env, &build, &s), "regions");
    let mut s = good.clone();
    s.regions[0].name.push('x');
    mismatch(try_import(&env, &build, &s), "regions");
    let mut s = good.clone();
    s.regions.clear();
    mismatch(try_import(&env, &build, &s), "regions");

    // `solar_1pn` faux.
    let mut s = good.clone();
    s.settings.solar_1pn = false;
    mismatch(try_import(&env, &build, &s), "solar-1pn");

    // Jeu de masses-tests : « sample » face à un build sans index, et l'inverse, et « full » face à l'échantillon.
    let no_index = SolarBuild {
        test_masses: None,
        ..env.build(2, SnapshotPolicy::default())
    };
    mismatch(try_import(&env, &no_index, &good), "test-mass-set");
    let mut s = good.clone();
    s.test_mass_set = None;
    mismatch(try_import(&env, &build, &s), "test-mass-set");
    let mut s = good.clone();
    s.test_mass_set = Some(TestMassSetName::Full);
    mismatch(try_import(&env, &build, &s), "test-mass-set");

    // `t0` hors des données.
    let mut s = good.clone();
    s.t0_tdb_s = pandora_data::calendar::jan_1_tdb_s(2150);
    assert!(matches!(
        try_import(&env, &build, &s),
        Err(WorldError::Data(_))
    ));

    // Événement avant l'ancre.
    let mut s = good.clone();
    s.events[0].epoch_tdb_s = t0() - 1.0;
    assert!(matches!(
        try_import(&env, &build, &s),
        Err(WorldError::EventBeforeAnchor { .. })
    ));

    // Enveloppe `Simulation` construite en mémoire.
    let mut s = good.clone();
    s.events[0].origin = EventOrigin::Simulation;
    let id = s.events[0].id;
    assert!(matches!(
        try_import(&env, &build, &s),
        Err(WorldError::SimulationEventImported(e)) if e == id
    ));

    // Identifiants en double : erreur du journal.
    let mut s = good.clone();
    s.events.push(s.events[0].clone());
    assert!(matches!(
        try_import(&env, &build, &s),
        Err(WorldError::Event(_))
    ));

    // Le monde existant n'a pas bougé (ENF-19).
    assert_eq!(a.state_hash(), hash);
    assert_eq!(a.event_log(), &log);
    assert_eq!(a.time_tdb_s(), time);
}

#[test]
fn digest_differences_are_warnings_not_refusals() {
    let env = Env::load();
    let (_, good) = base(&env);
    assert!(good.data_digests.len() >= 5, "{:?}", good.data_digests);
    let mut s = good.clone();
    s.data_digests[0].sha256[0] ^= 1;
    let altered = s.data_digests[0].path.clone();
    let removed = s.data_digests.remove(1).path;
    s.data_digests.push(FileDigest {
        path: "ephemeris/9999.json".to_owned(),
        sha256: [7; 32],
    });
    let build = env.build(2, SnapshotPolicy::default());
    let (world, warnings) = try_import(&env, &build, &s).expect("monde construit");
    let mut expected = vec![altered, removed, "ephemeris/9999.json".to_owned()];
    expected.sort();
    let paths: Vec<String> = warnings
        .iter()
        .map(|w| match w {
            ImportWarning::DataDigestMismatch { path } => path.clone(),
            other => panic!("avertissement inattendu {other:?}"),
        })
        .collect();
    assert_eq!(paths, expected, "triés par chemin");
    assert_eq!(world.time_tdb_s(), t0());
    // Ordre indifférent : un fichier sans écart n'avertit pas.
    let mut s = good;
    s.data_digests.reverse();
    assert!(try_import(&env, &build, &s).expect("monde").1.is_empty());
}

#[test]
fn worlds_not_built_from_data_cannot_be_exported() {
    let reg = support::registry();
    let t = 0.0;
    let store = ObjectStore::empty()
        .with_object(support::object(1, "planet", "a", 0, 1.0e14, 1.0), &reg)
        .unwrap();
    let state = StateVector {
        position_m: [1.0e9, 0.0, 0.0],
        velocity_m_per_s: [0.0, 10.0, 0.0],
    };
    let slot = RegionSlot {
        region: Region {
            id: RegionId(0),
            name: "drift".to_owned(),
            origin: solar_system_origin(),
            fidelity: Fidelity::NBody,
            primary: None,
        },
        propagator: Box::new(support::DriftNBody::new(t, vec![state])),
        locals: vec![ObjectId(1)],
    };
    let cfg = WorldConfig {
        snapshot_policy: SnapshotPolicy::default(),
        threads: 1,
    };
    let world = World::from_parts(reg, store, vec![slot], t, cfg).expect("monde");
    let e = world.to_scenario(&meta(t)).expect_err("refusé");
    assert!(matches!(e, WorldError::ScenarioUnsupported), "{e:?}");
    assert_eq!(e.message_key(), "world-scenario-unsupported");
}

#[test]
fn refusals_carry_i18n_keys() {
    let e = WorldError::ScenarioMismatch { what: "regions" };
    assert_eq!(e.message_key(), "world-scenario-mismatch");
    assert_eq!(
        e.message_args(),
        vec![("what".to_owned(), "regions".to_owned())]
    );
    let e = WorldError::Scenario(ImportError::TooLarge);
    assert_eq!(e.message_key(), "scenario-too-large");
    let e = WorldError::Export(pandora_scenario::ExportError::NonFinite("x".to_owned()));
    assert_eq!(e.message_key(), "scenario-export-non-finite");
    assert_eq!(e.message_args(), vec![("field".to_owned(), "x".to_owned())]);
}
