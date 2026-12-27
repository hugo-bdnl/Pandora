//! Lot A1.1 d'E2.2a : les deux plages de dates (ADR-0033 § 2 et vérifications 2 à 4, 12, 14, 15).
//!
//! | Test | CA |
//! |---|---|
//! | `ca214_the_clock_runs_through_the_end_of_2076` | 214 |
//! | `ca214_the_clock_stops_dead_at_the_end_of_the_simulation` | 214 |
//! | `ca214_an_event_at_the_bound_is_saved_and_reread_the_next_instant_is_refused` | 214 |
//! | `ca214_a_game_whose_origin_is_outside_the_start_range_is_refused` | 214 |
//! | `ca214_a_game_whose_anchor_is_after_its_origin_or_before_1976_is_refused` | 214 |
//! | `ca214_the_host_imports_a_scenario_with_an_event_after_2076` | 214 |
//! | `ca213_the_earth_of_the_product_data_follows_the_precession` | 213 |
//! | `ca214_dates_round_trip_to_the_second_from_1976_to_12077` | 214 |
//! | `a_game_saved_after_2076_resumes_like_the_uninterrupted_one` | ADR vérification 12 |
//! | `ca215_shots_on_the_moon_and_on_io_in_12076_are_confirmed` | 215 |
//!
//! Les mondes « datés » (`World::new_solar_relabelled`) portent les états du 2026-01-01 à une date lointaine : atteindre
//! 12076 en calculant, lunes comprises, prendrait environ une heure.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use pandora_data::{DataRoot, DataSet, T0_MAX_TDB_S, T0_MIN_TDB_S, load, locate_root};
use pandora_events::{EventKind, EventOrigin};
use pandora_model::ObjectId;
use pandora_model::galactic::solar_system_origin;
use pandora_scenario::{ImportError, ViewState, write_file};
use pandora_world::orientation::orientation_pole;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::time::{SIM_MAX_TDB_S, UtcDateTime, tdb_s_to_utc, utc_to_tdb_s};
use pandora_world::{
    GameMeta, HostCommand, HostHandle, HostNotice, ScenarioMeta, SolarBuild, World, WorldConfig,
    WorldError, spawn,
};
use serde_json::json;

const DAY_S: f64 = 86_400.0;
const T_2026: f64 = 820_497_600.0;
const EARTH: ObjectId = ObjectId(3);
const MOON: ObjectId = ObjectId(4);
const JUPITER: ObjectId = ObjectId(6);
const IO: ObjectId = ObjectId(14);

struct Fixture {
    root: DataRoot,
    ds: Arc<DataSet>,
}

impl Fixture {
    fn load() -> Self {
        let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let root = locate_root(Some(&dir), Path::new(".")).expect("racine des données");
        let ds = Arc::new(load(&root).expect("chargement"));
        Self { root, ds }
    }

    fn build(&self) -> SolarBuild<'_> {
        SolarBuild {
            root: &self.root,
            ds: &self.ds,
            test_masses: None,
            origin: solar_system_origin(),
            cfg: WorldConfig {
                snapshot_policy: SnapshotPolicy::default(),
                threads: 2,
            },
        }
    }

    fn registries() -> Arc<pandora_events::Registries> {
        Arc::new(pandora_content::builtin().expect("registres"))
    }

    fn world(&self, t0_tdb_s: f64) -> World {
        World::new_solar(Self::registries(), &self.build(), t0_tdb_s, &mut |_| {}).expect("monde")
    }

    fn dated(&self, epoch_tdb_s: f64) -> World {
        World::new_solar_relabelled(Self::registries(), &self.build(), T_2026, epoch_tdb_s)
            .expect("monde daté")
    }

    fn reload(&self, world: &World) -> Result<World, WorldError> {
        let file = world.to_game(&meta()).expect("partie");
        World::from_game(Self::registries(), &self.build(), &file, &[]).map(|(w, warnings)| {
            assert!(warnings.is_empty(), "{warnings:?}");
            w
        })
    }

    fn host(&self, world: World) -> HostHandle {
        spawn(world, self.root.clone(), Arc::clone(&self.ds)).expect("hôte")
    }
}

fn meta() -> GameMeta {
    GameMeta {
        app_version: "e22".to_owned(),
        build_id: String::new(),
        settings: pandora_scenario::Settings {
            solar_1pn: true,
            warp_s_per_s: 1.0,
            paused: true,
        },
        view: None::<ViewState>,
    }
}

fn date(year: i32, month: u8, day: u8) -> f64 {
    utc_to_tdb_s(&UtcDateTime {
        year,
        month,
        day,
        hour: 0,
        minute: 0,
        second: 0.0,
    })
    .expect("date")
}

/// Fait tourner l'hôte jusqu'à ce que `done` soit vrai ; aucune notice ne doit sortir.
fn run_until(host: &HostHandle, what: &str, mut done: impl FnMut(&HostHandle) -> bool) {
    let begun = Instant::now();
    while !done(host) {
        assert!(begun.elapsed() < Duration::from_secs(50), "{what}");
        let notices: Vec<HostNotice> = host.notices();
        assert!(notices.is_empty(), "{what} : {notices:?}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn ca214_the_clock_runs_through_the_end_of_2076() {
    let fx = Fixture::load();
    let host = fx.host(fx.world(date(2076, 12, 30)));
    host.send(HostCommand::SetWarp(DAY_S)).expect("vitesse");
    let target = date(2077, 1, 2);
    run_until(&host, "passage de 2076", |h| {
        assert!(!h.clock().is_paused(), "pause à {}", h.time_tdb_s());
        h.present_tdb_s().0 >= target && h.time_tdb_s() >= target
    });
    println!(
        "CA-214 : présent {:.0} s après T0_MAX, sans pause ni message",
        host.present_tdb_s().0 - T0_MAX_TDB_S
    );
    host.stop().expect("arrêt");
}

#[test]
fn ca214_the_clock_stops_dead_at_the_end_of_the_simulation() {
    let fx = Fixture::load();
    let host = fx.host(fx.dated(SIM_MAX_TDB_S - 2.0 * DAY_S));
    host.send(HostCommand::SetWarp(DAY_S)).expect("vitesse");
    run_until(&host, "fin de la simulation", |h| h.clock().is_paused());
    assert_eq!(host.present_tdb_s().0.to_bits(), SIM_MAX_TDB_S.to_bits());
    assert_eq!(host.time_tdb_s().to_bits(), SIM_MAX_TDB_S.to_bits());
    println!("CA-214 : arrêt à {SIM_MAX_TDB_S} s, au bit près");
    host.stop().expect("arrêt");
}

#[test]
fn ca214_an_event_at_the_bound_is_saved_and_reread_the_next_instant_is_refused() {
    let fx = Fixture::load();
    let mut world = fx.dated(SIM_MAX_TDB_S - DAY_S);
    let mass = |w: &mut World, t: f64| {
        w.submit(
            EventKind("modify-body".to_owned()),
            t,
            json!({ "object": MOON.0, "properties": [
                { "key": "mass", "value_si": 7.0e22, "unit": "Kg" } ] }),
        )
    };
    let refused = SIM_MAX_TDB_S.next_up();
    assert!(matches!(
        mass(&mut world, refused),
        Err(WorldError::OutOfRange(t)) if t == refused
    ));
    mass(&mut world, SIM_MAX_TDB_S).expect("événement à la borne");
    assert!(matches!(
        world.advance_to(refused),
        Err(WorldError::OutOfRange(_))
    ));
    let loaded = fx.reload(&world).expect("relu");
    assert_eq!(loaded.event_log().iter().count(), 1);
    assert_eq!(loaded.state_hash(), world.state_hash());
    world.advance_to(SIM_MAX_TDB_S).expect("jusqu'à la borne");
    let at_bound = fx.reload(&world).expect("relu à la borne");
    assert_eq!(at_bound.state_hash(), world.state_hash());
    println!("CA-214 : événement à SIM_MAX accepté, enregistré, relu ; l'instant suivant refusé");
}

#[test]
fn ca214_a_game_whose_origin_is_outside_the_start_range_is_refused() {
    let fx = Fixture::load();
    for t0 in [T0_MAX_TDB_S + 1.0, T0_MIN_TDB_S - 1.0] {
        let mut init =
            pandora_data::initial_conditions(&fx.root, &fx.ds, T_2026).expect("conditions");
        init.t0_tdb_s = t0;
        init.grid_epoch_tdb_s = t0;
        let world = World::new(
            Fixture::registries(),
            init,
            solar_system_origin(),
            fx.build().cfg,
        )
        .expect("monde");
        assert!(matches!(
            fx.reload(&world),
            Err(WorldError::Scenario(ImportError::EpochOutOfRange(t))) if t == t0
        ));
    }
}

#[test]
fn ca214_dates_round_trip_to_the_second_from_1976_to_12077() {
    let mut count = 0;
    let mut worst = 0.0_f64;
    for year in (1976..=12_077)
        .step_by(7)
        .chain([2076, 2077, 9999, 10_000, 12_077])
    {
        for (month, day, hour) in [(1, 1, 0), (2, 28, 12), (3, 16, 0), (12, 31, 23)] {
            if year == 12_077 && month > 3 {
                continue;
            }
            let utc = UtcDateTime {
                year,
                month,
                day,
                hour,
                minute: 59,
                second: 30.0,
            };
            let back = tdb_s_to_utc(utc_to_tdb_s(&utc).expect("TDB")).expect("UTC");
            assert_eq!(
                (back.year, back.month, back.day, back.hour, back.minute),
                (year, month, day, hour, 59)
            );
            worst = worst.max((back.second - 30.0).abs());
            count += 1;
        }
    }
    println!("CA-214 : {count} dates, pire écart {worst:.2e} s (exact à la seconde : < 0,5 s)");
    assert!(worst < 0.5);
}

#[test]
fn a_game_saved_after_2076_resumes_like_the_uninterrupted_one() {
    let fx = Fixture::load();
    // Réel : parti en 2076, 2077 atteint en calculant. Daté : 12 000, où le pôle de la Terre est à 14° du pôle linéaire.
    let mut crossing = fx.world(date(2076, 12, 25));
    crossing.advance_to(date(2077, 1, 25)).expect("avance");
    for mut world in [crossing, fx.dated(date(12_000, 1, 1))] {
        let t = world.time_tdb_s();
        let mut loaded = fx.reload(&world).expect("relu");
        assert_eq!(loaded.state_hash(), world.state_hash(), "à la charge");
        let pole = world.zonal_pole(EARTH, t).expect("pôle").expect("Terre");
        assert_eq!(loaded.zonal_pole(EARTH, t).expect("pôle"), Some(pole));
        world.advance_to(t + 60.0 * DAY_S).expect("suite");
        loaded.advance_to(t + 60.0 * DAY_S).expect("suite relue");
        assert_eq!(loaded.state_hash(), world.state_hash(), "après la suite");
    }
}

/// Vitesse d'approche : la plus forte que cite l'ADR-0033 § 6 (1,2 m parcourus pendant le pas de 61 µs d'un `f64`).
const CLOSING_M_PER_S: f64 = 4.0e4;
const START_DISTANCE_M: f64 = 2.0e7;

#[test]
fn ca215_shots_on_the_moon_and_on_io_in_12076_are_confirmed() {
    let fx = Fixture::load();
    let t_e = date(12_076, 1, 1);
    let mut world = fx.dated(t_e);
    for (k, (target, behind)) in [(MOON, EARTH), (IO, JUPITER)].into_iter().enumerate() {
        let state = world.local_state_of(target, t_e).expect("cible");
        let center = world.local_state_of(behind, t_e).expect("planète");
        let radial: [f64; 3] = std::array::from_fn(|c| state.position_m[c] - center.position_m[c]);
        let norm = radial.iter().map(|v| v * v).sum::<f64>().sqrt();
        let u = radial.map(|v| v / norm);
        let position: [f64; 3] =
            std::array::from_fn(|c| state.position_m[c] + START_DISTANCE_M * u[c]);
        let velocity: [f64; 3] =
            std::array::from_fn(|c| state.velocity_m_per_s[c] - CLOSING_M_PER_S * u[c]);
        world
            .submit(
                EventKind("spawn-body".to_owned()),
                t_e,
                json!({
                    "object": pandora_data::FIRST_RUNTIME_OBJECT_ID + k as u64, "kind": "meteor",
                    "name": "Tir", "region": 0, "mass_kg": 1.0e6, "radius_m": 10.0,
                    "trajectory": { "frame": "barycentric",
                        "state": { "position_m": position, "velocity_m_per_s": velocity } },
                }),
            )
            .expect("tir");
    }
    let nudges = pandora_world::contact_nudges();
    world.advance_to(t_e + 3600.0).expect("aucune erreur");
    println!(
        "CA-215 : reprises à l'instant suivant : {} ; pas d'un f64 à cette date : {:.1} µs",
        pandora_world::contact_nudges() - nudges,
        (t_e.next_up() - t_e) * 1.0e6
    );
    let hits: Vec<(u64, f64)> = world
        .event_log()
        .iter()
        .filter(|e| e.origin == EventOrigin::Simulation && e.kind.0 == "impact")
        .map(|e| {
            (
                e.payload["target"].as_u64().expect("cible"),
                e.epoch_tdb_s - t_e,
            )
        })
        .collect();
    assert_eq!(hits.len(), 2, "{hits:?}");
    for (target, radius_m) in [(MOON, 1.7374e6), (IO, 1.8215e6)] {
        let (_, dt) = *hits.iter().find(|h| h.0 == target.0).expect("impact");
        let expected = (START_DISTANCE_M - radius_m) / CLOSING_M_PER_S;
        println!(
            "CA-215 : contact sur {} à t_e + {dt:.3} s (ligne droite {expected:.1} s)",
            target.0
        );
        assert!((dt - expected).abs() < 10.0, "{dt} contre {expected}");
    }
}

#[test]
fn ca214_a_game_whose_anchor_is_after_its_origin_or_before_1976_is_refused() {
    let fx = Fixture::load();
    let mut world = fx.world(T_2026);
    world.advance_to(T_2026 + DAY_S).expect("avance");
    let file = world.to_game(&meta()).expect("partie");
    for grid in [T_2026 + 1.0, date(5000, 1, 1), T0_MIN_TDB_S - DAY_S] {
        let mut forged = file.clone();
        forged.header.grid_epoch_tdb_s = grid;
        assert!(matches!(
            World::from_game(Fixture::registries(), &fx.build(), &forged, &[]),
            Err(WorldError::Scenario(ImportError::EpochOutOfRange(t))) if t == grid
        ));
    }
}

#[test]
fn ca214_the_host_imports_a_scenario_with_an_event_after_2076() {
    let fx = Fixture::load();
    let mut world = fx.world(T_2026);
    world
        .submit(
            EventKind("modify-body".to_owned()),
            date(2100, 1, 1),
            json!({ "object": MOON.0, "properties": [
                { "key": "mass", "value_si": 7.0e22, "unit": "Kg" } ] }),
        )
        .expect("événement");
    let scenario = world
        .to_scenario(&ScenarioMeta {
            app_version: "e22".to_owned(),
            build_id: String::new(),
            present_tdb_s: T_2026,
            settings: meta().settings,
            view: None,
        })
        .expect("scénario");
    let path = std::env::temp_dir().join(format!("pandora-e22-{}.json", std::process::id()));
    write_file(&path, &scenario).expect("écriture");
    let host = fx.host(fx.world(T_2026));
    host.send(HostCommand::Import(path.clone()))
        .expect("import");
    let begun = Instant::now();
    let mut seen = Vec::new();
    while !seen
        .iter()
        .any(|n| matches!(n, HostNotice::Imported(_) | HostNotice::Rejected { .. }))
    {
        assert!(begun.elapsed() < Duration::from_secs(50), "{seen:?}");
        seen.extend(host.notices());
        std::thread::sleep(Duration::from_millis(2));
    }
    host.stop().expect("arrêt");
    let _ = std::fs::remove_file(&path);
    assert!(
        seen.iter().any(|n| matches!(n, HostNotice::Imported(_))),
        "{seen:?}"
    );
}

#[test]
fn ca213_the_earth_of_the_product_data_follows_the_precession() {
    // Année 12 077 du tableau d'`evenements-astres.md` § 5.3 (années juliennes depuis J2000) : le pôle linéaire en est à
    // 13,8°. `subsystems.json` est la seule source : un chiffre changé ferait échouer ce test.
    const TABLE_12077: [f64; 3] = [0.239240217053, -0.635903006427, 0.733751650739];
    let fx = Fixture::load();
    let t = 10_077.0 * 365.25 * DAY_S;
    let zonal = fx
        .world(T_2026)
        .zonal_pole(EARTH, t)
        .expect("pôle")
        .expect("Terre");
    let subsystems = fx.ds.subsystems.as_ref().expect("sous-systèmes");
    let (_, data) = subsystems
        .poles()
        .into_iter()
        .find(|(id, _)| *id == "399")
        .expect("399");
    let render = orientation_pole(data).expect("rendu").direction_at(t);
    for pole in [zonal, render] {
        let worst = (0..3)
            .map(|k| (pole[k] - TABLE_12077[k]).abs())
            .fold(0.0, f64::max);
        println!("CA-213 TOL-98 (a), Terre des données : écart {worst:.2e}, tolérance 1e-11");
        assert!(worst <= 1e-11);
    }
}
