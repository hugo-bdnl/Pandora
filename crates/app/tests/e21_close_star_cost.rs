//! Débit avec une étoile créée près du système solaire (spec 005 § 5 P4, CA-194) : mesure (monde sans rendu) contre
//! estimation affichée. Mesure consignée, sans seuil ; `#[ignore]` : profil release, machine au repos. L'estimation sur le
//! monde du produit est, elle, comparée à chaque passe aux mesures de evenements-corps-massifs.md § 6.4.
//!
//! `PANDORA_E21_CASES` : "p+2" planète et étoile à 2 au, "2" étoile seule, "p" planète seule, suffixe "n" sans
//! masses-tests. `PANDORA_E21_DAYS`, `PANDORA_E21_SLICE` (jours), `PANDORA_E21_BUDGET` (s par cas).

#![allow(clippy::disallowed_methods)] // hors chemin déterministe (clippy.toml)

mod support;

use std::sync::Arc;
use std::time::Instant;

use pandora_content::creator::{SystemBody, ThroughputInput, estimate_years_per_s};
use pandora_data::FIRST_RUNTIME_OBJECT_ID;
use pandora_data::testmasses::{TestMassSet, load_index_of};
use pandora_events::EventKind;
use pandora_model::{ObjectId, PropertyKey, keys};
use pandora_sim::constants::{AU_M, DAY_S, JULIAN_YEAR_S};
use pandora_world::{SnapshotPolicy, SolarBuild, World, WorldConfig};
use serde_json::json;
use support::{Fixture, T0_TDB_S};

fn env_or(name: &str, default: f64) -> f64 {
    std::env::var(name)
        .ok()
        .map(|v| v.parse().expect("nombre"))
        .unwrap_or(default)
}

fn world(fx: &Fixture, test_masses: bool) -> World {
    let index = test_masses.then(|| {
        Arc::new(load_index_of(&fx.root, &fx.data.sources, TestMassSet::Full).expect("jeu complet"))
    });
    let build = SolarBuild {
        root: &fx.root,
        ds: &fx.data,
        test_masses: index,
        origin: pandora_model::galactic::solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads: std::thread::available_parallelism().map_or(1, usize::from),
        },
    };
    World::new_solar(Arc::clone(&fx.registries), &build, T0_TDB_S, &mut |_| {}).expect("monde")
}

fn create(world: &mut World, planet: bool, star_au: Option<f64>) {
    let orbit = |a_au: f64, e: f64| {
        json!({
            "frame": "orbital", "center": { "body": 0 }, "plane": "ecliptic_j2000",
            "elements": {
                "semi_major_axis_m": a_au * AU_M, "eccentricity": e, "inclination_rad": 0.0,
                "ascending_node_rad": 0.0, "arg_periapsis_rad": 0.0, "mean_anomaly_rad": 0.0,
            },
        })
    };
    let t = world.time_tdb_s();
    if planet {
        world
            .submit(
                EventKind("create-body".to_owned()),
                t,
                json!({
                    "object": 0, "region": 0, "name": "P", "body": "planet", "mass_kg": 5.9722e24,
                    "ice_fraction": 0.0, "gas_fraction": 0.0, "trajectory": orbit(2.5, 0.4),
                }),
            )
            .expect("planète");
        world.advance_to(t).expect("pose");
    }
    if let Some(a) = star_au {
        world
            .submit(
                EventKind("create-body".to_owned()),
                t,
                json!({
                    "object": 0, "region": 0, "name": "S", "body": "star", "mass_solar": 1.0,
                    "trajectory": orbit(a, 0.0),
                }),
            )
            .expect("étoile");
        world.advance_to(t).expect("pose");
    }
}

/// Débit que le formulaire afficherait : le bloc global est les 14 corps du produit (lunes à part) et les astres créés.
fn estimate(world: &World, test_masses: bool) -> f64 {
    let t = world.time_tdb_s();
    let system: Vec<SystemBody> = world
        .objects()
        .iter()
        .filter(|o| o.id.0 < 14 || o.id.0 >= FIRST_RUNTIME_OBJECT_ID)
        .map(|o| {
            let value = |key: &str| {
                o.properties
                    .get(&PropertyKey::new(key))
                    .map_or(0.0, |q| q.value_si)
            };
            SystemBody {
                id: o.id,
                gm_m3_per_s2: value(keys::GM),
                radius_m: value(keys::RADIUS),
                state: world.local_state_of(o.id, t).expect("état"),
                changed: o.id.0 >= FIRST_RUNTIME_OBJECT_ID,
                centre: None,
            }
        })
        .collect();
    let added_bodies = system.iter().filter(|b| b.changed).count();
    estimate_years_per_s(&ThroughputInput {
        system: &system,
        primary: Some(ObjectId(0)),
        added_bodies,
        test_masses: if test_masses { 10_000 } else { 0 },
    })
}

/// Avance de `days` jours par tranches de `slice_days`, au plus `budget_s` secondes de calcul.
fn run(world: &mut World, name: &str, days: f64, slice_days: f64, budget_s: f64) {
    let t0 = world.time_tdb_s();
    let events0 = world.event_log().len();
    let start = Instant::now();
    let mut done = 0.0;
    while done < days && start.elapsed().as_secs_f64() < budget_s {
        done = (done + slice_days).min(days);
        let begun = Instant::now();
        world.advance_to(t0 + done * DAY_S).expect("avance");
        if std::env::var_os("PANDORA_E21_TRACE").is_some() {
            println!(
                "TRACE {name} day={done} wall={:.3} events={}",
                begun.elapsed().as_secs_f64(),
                world.event_log().len() - events0
            );
        }
    }
    let wall = start.elapsed().as_secs_f64();
    let years = done * DAY_S / JULIAN_YEAR_S;
    println!(
        "E21STAR {name} days={done} wall_s={wall:.2} s_per_year={:.2} years_per_s={:.6} events={}",
        wall / years,
        years / wall,
        world.event_log().len() - events0
    );
}

#[test]
#[ignore = "mesure : profil release"]
fn e21_close_star_cost() {
    let fx = Fixture::load();
    let days = env_or("PANDORA_E21_DAYS", 64.0);
    let slice = env_or("PANDORA_E21_SLICE", 8.0);
    let budget = env_or("PANDORA_E21_BUDGET", 30.0);
    let cases = std::env::var("PANDORA_E21_CASES").unwrap_or_else(|_| "p+2,2,p,none".to_owned());
    for case in cases.split(',') {
        // "p+2" planète et étoile à 2 au ; "2" étoile seule ; "p" planète seule ; suffixe "n" : sans masses-tests.
        let (spec, masses) = match case.strip_suffix('n') {
            Some(s) if s != "no" => (s, false),
            _ => (case, true),
        };
        let planet = spec.starts_with('p');
        let star = spec
            .trim_start_matches('p')
            .trim_start_matches('+')
            .parse::<f64>()
            .ok();
        let mut w = world(&fx, masses);
        create(&mut w, planet, star);
        println!(
            "E21STAR {case} estimate_years_per_s={:.6}",
            estimate(&w, masses)
        );
        run(&mut w, case, days, slice, budget);
        if let Ok(dir) = std::env::var("PANDORA_E21_DUMP") {
            let mut out = String::new();
            for object in w.objects().iter() {
                if let Some(state) = w.state_of(object.id) {
                    let x = state.local.position_m;
                    out += &format!("{} {:e} {:e} {:e}\n", object.id.0, x[0], x[1], x[2]);
                }
            }
            std::fs::write(format!("{dir}/{case}.txt"), out).expect("écriture");
        }
    }
}

/// Estimation affichée sur le monde du produit contre les débits de la première année du § 6.4 (règle D165, 10^4
/// masses-tests, 2026-12-24), à un facteur 1,5.
#[test]
fn the_estimate_is_within_a_factor_of_one_and_a_half_of_the_measures_of_d165() {
    let fx = Fixture::load();
    let mut worst = 1.0_f64;
    for (star_au, planet, measured) in [
        (2.0, false, 0.049),
        (2.0, true, 0.047),
        (5.0, false, 0.147),
        (5.0, true, 0.169),
        (10.0, false, 0.82),
        (10.0, true, 0.73),
        (30.0, false, 1.09),
        (30.0, true, 1.02),
    ] {
        let mut w = world(&fx, false);
        create(&mut w, planet, Some(star_au));
        let got = estimate(&w, true);
        let factor = (got / measured).max(measured / got);
        worst = worst.max(factor);
        println!(
            "E21STAR étoile {star_au} au, planète {planet} : estimé {got:.4} an/s, mesuré {measured}, facteur {factor:.3}"
        );
    }
    assert!(worst <= 1.5, "pire facteur {worst}");
}
