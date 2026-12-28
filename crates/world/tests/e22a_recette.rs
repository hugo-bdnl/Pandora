//! Lot A1.6 d'E2.2a : recette de l'avance longue, par l'hôte du produit (`HostCommand::AdvanceTo`, lunes gardées).
//!
//! | Test | CA |
//! |---|---|
//! | `ca225_the_product_advance_stays_within_tol_97_of_de441` | 225 à + 600 et + 1 000 ans, départs 1976 et 2026 |
//! | `ca226_ten_thousand_years_by_the_host` (lent, seul) | 226 : date, bits à 1 et 6 fils, mémoire, attente |
//! | `ca226_the_announced_wait_for_a_thousand_years` (lent, seul) | 226 : attente |
//! | `ca226_the_announced_wait_for_two_hundred_years_with_moons` (lent, seul) | 226 : attente |
//! | `ca227_a_game_saved_in_12000_continues_bit_for_bit` (lent) | 227 |
//!
//! Le + 10 000 ans de CA-225 part de l'an −24, hors de la plage de départ du produit (`TOL-97` : « dans le banc
//! seulement ») : `measurements/e22a-avance/LECTURE.md`.
//!
//! Variables d'environnement, pour les relevés (les tests courants lisent l'échantillon de 18 astéroïdes) :
//! `PANDORA_E22A_SET=full` (10 000 astéroïdes, `data/testmasses/full/`), `PANDORA_E22A_THREADS` (6 par défaut),
//! `PANDORA_E22A_OUT` (CA-225 : états écrits), `PANDORA_E22A_LONG=1` (CA-225 : ajoute + 8 000 ans, information),
//! `PANDORA_E22A_SAVE_OUT` (CA-227 : partie gardée pour la version d'E2.1).

mod p8b_common;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use p8b_common::*;
use pandora_data::testmasses::{TestMassSet, load_index_of};
use pandora_data::{calendar, load};
use pandora_model::StateVector;
use pandora_scenario::save::read_save;
use pandora_sim::constants::JULIAN_YEAR_S;
use pandora_world::host::{HostCommand, HostHandle, HostNotice, ScenarioConfig, spawn};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::time::T0_MIN_TDB_S;
use pandora_world::{LONG_ADVANCE_KIND, World};

const TIMEOUT: Duration = Duration::from_secs(3600);
const MEMORY_LIMIT_BYTES: u64 = 4_000_000_000;

fn setting(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn threads() -> usize {
    setting("PANDORA_E22A_THREADS").map_or(6, |v| v.parse().expect("PANDORA_E22A_THREADS"))
}

fn env() -> Env {
    let mut env = Env::load();
    if setting("PANDORA_E22A_SET").as_deref() == Some("full") {
        let index =
            load_index_of(&env.root, &env.ds.sources, TestMassSet::Full).expect("jeu complet");
        env.index = Arc::new(index);
    }
    env
}

/// L'hôte du produit sur `world`, en pause et revenu à la date exacte du monde.
///
/// L'horloge court entre le démarrage de l'hôte et la pause (quelques centaines de microsecondes) : sans le retour arrière,
/// chaque exécution partirait d'un instant différent, inscrit au journal par `long-advance`, et les hachages de deux
/// exécutions différeraient quel que soit le nombre de fils.
fn host_on(world: World, env: &Env) -> HostHandle {
    let start_tdb_s = world.time_tdb_s();
    let data = Arc::new(load(&env.root).expect("données"));
    let host = spawn(world, env.root.clone(), data).expect("hôte");
    host.set_scenario_config(ScenarioConfig {
        build_id: "test-build".to_owned(),
        ..ScenarioConfig::default()
    });
    host.send(HostCommand::Pause(true)).unwrap();
    host.send(HostCommand::Rewind(start_tdb_s)).unwrap();
    let begun = Instant::now();
    while !(host.clock().is_paused()
        && host.time_tdb_s() == start_tdb_s
        && host.present_tdb_s().0 == start_tdb_s)
    {
        assert!(begun.elapsed() < TIMEOUT, "départ de l'hôte");
        std::thread::sleep(Duration::from_millis(30));
    }
    host.notices();
    host
}

/// Attend la première notice qui répond à `pred`.
fn wait_for(host: &HostHandle, pred: impl Fn(&HostNotice) -> bool) -> Vec<HostNotice> {
    let begun = Instant::now();
    let mut seen = Vec::new();
    loop {
        seen.extend(host.notices());
        if seen.iter().any(&pred) {
            return seen;
        }
        assert!(
            !seen
                .iter()
                .any(|n| matches!(n, HostNotice::Rejected { .. } | HostNotice::Fatal { .. })),
            "refus : {seen:?}"
        );
        assert!(begun.elapsed() < TIMEOUT, "attente : {seen:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Avance comme le produit et rend la durée mesurée, s. La date demandée doit être atteinte.
fn advance(host: &HostHandle, target: f64, follow_moons: bool) -> f64 {
    let begun = Instant::now();
    host.send(HostCommand::AdvanceTo {
        t_tdb_s: target,
        follow_moons,
    })
    .unwrap();
    wait_for(
        host,
        |n| matches!(n, HostNotice::Progress { replay_fraction } if *replay_fraction >= 1.0),
    );
    let elapsed = begun.elapsed().as_secs_f64();
    assert_eq!(host.time_tdb_s(), target, "date demandée atteinte");
    assert_eq!(host.present_tdb_s().0, target, "date présentée");
    assert!(host.advance_status().is_none());
    elapsed
}

/// L'attente telle que l'écran l'annonce (`HostHandle::estimate_advance_s`).
fn announced(host: &HostHandle, target: f64, follow_moons: bool) -> f64 {
    host.estimate_advance_s(target, follow_moons)
        .recv_timeout(TIMEOUT)
        .expect("fil d'estimation")
        .expect("estimation")
}

fn within_factor_of_two(what: &str, estimate_s: f64, measured_s: f64) {
    assert!(
        estimate_s <= 2.0 * measured_s && measured_s <= 2.0 * estimate_s,
        "{what} : annoncé {estimate_s:.1} s, mesuré {measured_s:.1} s"
    );
}

/// Sauvegarde par l'hôte vers `path`.
fn save(host: &HostHandle, path: PathBuf) {
    host.send(HostCommand::SaveGame { path, view: None })
        .unwrap();
    wait_for(host, |n| matches!(n, HostNotice::GameSaved(_)));
}

// ------------------------------------------------------------------------------------------------------------ CA-225

/// `TOL-97` (a), `docs/physics/tolerances.md`, km : position relative au Soleil (Lune : à la Terre) à + 600 et + 1 000 ans.
const TOL_97_A_KM: [(&str, f64, f64); 10] = [
    ("199", 1_000.0, 1_500.0),
    ("299", 1_000.0, 1_500.0),
    ("399", 1_000.0, 1_500.0),
    ("4", 1_000.0, 1_500.0),
    ("5", 2_500.0, 3_500.0),
    ("6", 2_500.0, 3_500.0),
    ("7", 2_500.0, 3_500.0),
    ("8", 15_000.0, 25_000.0),
    ("9", 25_000.0, 35_000.0),
    ("301", 5_000.0, 10_000.0),
];
/// `TOL-97` (b) : dérive du barycentre, km par an, et écart entre l'erreur du Soleil et celle du barycentre, km.
const TOL_97_B_KM_PER_YEAR: f64 = 0.8;
const TOL_97_B_SUN_KM: f64 = 5.0;

/// (départ, corps Horizons, années) -> (GM, position m), DE441.
fn reference() -> BTreeMap<(i32, String, u32), (f64, [f64; 3])> {
    include_str!("fixtures/e22a/de441_advance.csv")
        .lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with("depart"))
        .map(|l| {
            let f: Vec<&str> = l.split(';').collect();
            let x = |i: usize| f[i].parse::<f64>().expect("nombre");
            (
                (
                    f[0].parse().expect("départ"),
                    f[1].to_owned(),
                    f[2].parse().expect("années"),
                ),
                (x(3), [x(4), x(5), x(6)]),
            )
        })
        .collect()
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// Les onze corps de la référence dans `w` : Soleil, Mercure, Vénus, Terre, Lune, puis les barycentres de 4 à 9 (celui du
/// système de lunes s'il y en a un, sinon la planète).
fn states_of(w: &World) -> BTreeMap<String, StateVector> {
    let offsets = w.moon_offsets();
    let mut out = BTreeMap::new();
    for key in [
        "10", "199", "299", "399", "301", "4", "5", "6", "7", "8", "9",
    ] {
        let ids: Vec<String> = match key {
            "4" | "5" | "6" | "7" | "8" => vec![key.to_owned(), format!("{key}99")],
            "9" => vec![key.to_owned(), "999".to_owned()],
            _ => vec![key.to_owned()],
        };
        let object = w
            .objects()
            .iter()
            .find(|o| o.horizons_id.as_ref().is_some_and(|h| ids.contains(h)))
            .unwrap_or_else(|| panic!("corps {key}"))
            .id;
        let state = offsets
            .iter()
            .find(|(planet, _)| *planet == object)
            .map_or_else(
                || w.local_state_of(object, w.time_tdb_s()).expect("état"),
                |(_, o)| o.barycentre,
            );
        out.insert(key.to_owned(), state);
    }
    out
}

/// Vérifie `TOL-97` (a) et (b) à `years` et rend les dépassements.
fn check_against_de441(
    start: i32,
    years: u32,
    states: &BTreeMap<String, StateVector>,
) -> Vec<String> {
    let reference = reference();
    let want = |body: &str| reference[&(start, body.to_owned(), years)];
    let got = |body: &str| states[body].position_m;
    let mut failures = Vec::new();
    for (body, at_600, at_1000) in TOL_97_A_KM {
        let limit_km = match years {
            600 => at_600,
            1_000 => at_1000,
            _ => f64::INFINITY,
        };
        let centre = if body == "301" { "399" } else { "10" };
        let error_km = norm(sub(
            sub(got(body), got(centre)),
            sub(want(body).1, want(centre).1),
        )) / 1e3;
        println!(
            "CA-225 (a) départ {start} + {years} ans, corps {body} : {error_km:.1} km (seuil {limit_km})"
        );
        if error_km > limit_km {
            failures.push(format!("(a) {start} + {years}, {body} : {error_km:.1} km"));
        }
    }
    let barycentre = |position: &dyn Fn(&str) -> [f64; 3]| {
        let total: f64 = states.keys().map(|b| want(b).0).sum();
        [0, 1, 2].map(|c| {
            states
                .keys()
                .map(|b| want(b).0 * position(b)[c])
                .sum::<f64>()
                / total
        })
    };
    let error = sub(barycentre(&got), barycentre(&|b| want(b).1));
    let rate = norm(error) / 1e3 / f64::from(years);
    let sun = norm(sub(sub(got("10"), want("10").1), error)) / 1e3;
    println!(
        "CA-225 (b) départ {start} + {years} ans : {rate:.3} km/an, Soleil moins barycentre {sun:.2} km"
    );
    if years <= 1_000 && (rate > TOL_97_B_KM_PER_YEAR || sun > TOL_97_B_SUN_KM) {
        failures.push(format!(
            "(b) {start} + {years} : {rate:.3} km/an, {sun:.2} km"
        ));
    }
    failures
}

#[test]
fn ca225_the_product_advance_stays_within_tol_97_of_de441() {
    let env = env();
    let long = setting("PANDORA_E22A_LONG").is_some();
    let mut failures = Vec::new();
    let mut csv = String::from("depart;corps;annees;x_m;y_m;z_m;vx_m_s;vy_m_s;vz_m_s\n");
    for (start, t0_tdb_s) in [(1976, T0_MIN_TDB_S), (2026, t0())] {
        let host = host_on(env.world_at(t0_tdb_s, threads()), &env);
        let mut all_years = vec![600_u32, 1_000];
        if long && start == 1976 {
            all_years.push(8_000);
        }
        for years in all_years {
            let elapsed = advance(&host, t0_tdb_s + f64::from(years) * JULIAN_YEAR_S, false);
            // L'état du produit, relu par sa propre sauvegarde (mêmes bits).
            let file = TempFile::new(&format!("ca225-{start}-{years}"));
            save(&host, file.0.clone());
            let game = read_save(&file.0).expect("lecture");
            let build = env.build(threads(), SnapshotPolicy::default());
            let w = World::from_game(registries(), &build, &game, &[])
                .expect("relecture")
                .0;
            assert_eq!(w.state_hash(), host.state_hash());
            let states = states_of(&w);
            println!("CA-225 départ {start} + {years} ans : avance en {elapsed:.1} s");
            for (body, s) in &states {
                let v: Vec<String> = s
                    .position_m
                    .iter()
                    .chain(&s.velocity_m_per_s)
                    .map(|x| format!("{x:?}"))
                    .collect();
                csv.push_str(&format!("{start};{body};{years};{}\n", v.join(";")));
            }
            failures.extend(check_against_de441(start, years, &states));
        }
    }
    if let Some(out) = setting("PANDORA_E22A_OUT") {
        std::fs::write(out, csv).expect("écriture des états");
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

// ------------------------------------------------------------------------------------------------------------ CA-226

/// Pic de mémoire vive du processus depuis son départ, octets.
fn peak_memory_bytes() -> u64 {
    if cfg!(windows) {
        let query = format!("(Get-Process -Id {}).PeakWorkingSet64", std::process::id());
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &query])
            .output()
            .expect("powershell");
        String::from_utf8_lossy(&out.stdout)
            .trim()
            .parse()
            .expect("pic de mémoire")
    } else {
        let status = std::fs::read_to_string("/proc/self/status").expect("/proc/self/status");
        let kib: u64 = status
            .lines()
            .find_map(|l| l.strip_prefix("VmHWM:"))
            .and_then(|l| l.split_whitespace().next())
            .and_then(|v| v.parse().ok())
            .expect("VmHWM");
        kib * 1024
    }
}

#[test]
fn ca226_ten_thousand_years_by_the_host() {
    let env = env();
    let target = t0() + 10_000.0 * JULIAN_YEAR_S;
    let run = |threads: usize| {
        let host = host_on(env.world(threads), &env);
        let estimate = announced(&host, target, false);
        let measured = advance(&host, target, false);
        let log = host.event_log();
        assert_eq!(
            log.iter().filter(|e| e.kind.0 == LONG_ADVANCE_KIND).count(),
            1
        );
        println!(
            "CA-226 10000 ans, {threads} fils, {} astéroïdes : annoncé {estimate:.1} s, mesuré {measured:.1} s, \
             rapport {:.2}, pic {} octets",
            env.index.entries.len(),
            measured / estimate,
            peak_memory_bytes()
        );
        assert_eq!(
            log.iter().next().unwrap().epoch_tdb_s,
            t0(),
            "même départ à chaque exécution"
        );
        (host.state_hash(), estimate, measured)
    };
    let (six, estimate, measured) = run(6);
    let (one, _, _) = run(1);
    assert_eq!(six, one, "mêmes bits à 1 et 6 fils");
    let peak = peak_memory_bytes();
    assert!(peak <= MEMORY_LIMIT_BYTES, "{peak} octets");
    within_factor_of_two("10000 ans", estimate, measured);
}

/// L'attente annoncée (demandée trois fois, comme un formulaire rouvert), puis la durée mesurée.
fn announced_against_measured(years: f64, follow_moons: bool) {
    let env = env();
    let host = host_on(env.world(threads()), &env);
    let target = host.present_tdb_s().0 + years * JULIAN_YEAR_S;
    let estimates: Vec<f64> = (0..3)
        .map(|_| announced(&host, target, follow_moons))
        .collect();
    let measured = advance(&host, target, follow_moons);
    println!(
        "CA-226 {years} ans, lunes suivies {follow_moons}, {} fils, {} astéroïdes : annoncé {estimates:.1?} s, \
         mesuré {measured:.1} s, pic {} octets",
        threads(),
        env.index.entries.len(),
        peak_memory_bytes()
    );
    for estimate in estimates {
        within_factor_of_two(&format!("{years} ans"), estimate, measured);
    }
}

#[test]
fn ca226_the_announced_wait_for_a_thousand_years() {
    announced_against_measured(1_000.0, false);
}

#[test]
fn ca226_the_announced_wait_for_two_hundred_years_with_moons() {
    announced_against_measured(200.0, true);
}

// ------------------------------------------------------------------------------------------------------------ CA-227

#[test]
fn ca227_a_game_saved_in_12000_continues_bit_for_bit() {
    let env = env();
    let target = calendar::jan_1_tdb_s(12_000);
    let kept = setting("PANDORA_E22A_SAVE_OUT").map(PathBuf::from);
    let temp = TempFile::new("ca227");
    let path = kept.unwrap_or_else(|| temp.0.clone());

    let continuous = host_on(env.world(threads()), &env);
    advance(&continuous, target, false);
    let saved_hash = continuous.state_hash();
    save(&continuous, path.clone());

    let loaded = host_on(env.world(threads()), &env);
    loaded.send(HostCommand::LoadGame(path)).unwrap();
    wait_for(&loaded, |n| matches!(n, HostNotice::GameLoaded(_)));
    assert_eq!(loaded.present_tdb_s().0, target);
    assert_eq!(loaded.state_hash(), saved_hash, "à la relecture");

    let next = calendar::jan_1_tdb_s(12_001);
    advance(&continuous, next, false);
    advance(&loaded, next, false);
    assert_ne!(continuous.state_hash(), saved_hash, "une année a passé");
    assert_eq!(loaded.state_hash(), continuous.state_hash(), "un an après");
    println!(
        "CA-227 : hachages égaux en 12 001, {} astéroïdes",
        env.index.entries.len()
    );
}
