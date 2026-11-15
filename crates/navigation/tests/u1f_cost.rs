//! U1f, protocole § 6.1 du plan U1 : coût par image de `CameraRig::update` (10 000 appels par cas, 14 cibles) et
//! coût d'une requête de recherche (1 000 requêtes sur 10 014 entrées). `#[ignore]` : mesure à lancer en release,
//! machine au repos. Écrit `measurements/u1/cost.md` et `measurements/u1/cost.csv` (médiane, p99, max).
//! Critères : p99 de `update` <= 0,3 ms (`docs/architecture/budget-performance.md` § 2.1, ligne « Navigation, vol
//! animé, picking ») ; médiane de `query` < 1 ms (une requête par frappe, pas par image).
#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests construisent des poses et des mesures

mod flight_support;
mod support;

use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::Instant;

use flight_support::*;
use glam::DVec3;
use pandora_model::ObjectId;
use pandora_navigation::search::{SearchEntry, SearchIndex};
use pandora_navigation::{CameraMode, CameraModeRequest, CameraRig, KeyState, NavInput, NavTarget};
use support::*;

/// Appels mesurés par cas (plan § 6.1).
const UPDATES_PER_CASE: usize = 10_000;
/// Appels de chauffe, non comptés (caches, prédicteur de branchement).
const WARMUP_UPDATES: usize = 1_000;
/// Cibles de la scène (plan § 6.1) : les 14 corps de `data/bodies/bodies.json`.
const TARGET_COUNT: usize = 14;
/// Images d'éphémérides précalculées (1 an simulé par seconde murale, 60 Hz), rejouées en boucle.
const SKY_FRAMES: usize = 600;
/// Requêtes de recherche et entrées de l'index (10 000 + les 14 corps).
const QUERIES: usize = 1_000;
const INDEX_ENTRIES: usize = 10_014;
/// Critères.
const UPDATE_P99_LIMIT_US: f64 = 300.0;
const QUERY_MEDIAN_LIMIT_US: f64 = 1_000.0;

/// Les 14 cibles à l'instant `t_s` : les 4 corps mobiles de `Sky` et 10 corps fixes répartis (rayons IAU, ordre de
/// grandeur suffisant pour le coût).
fn fourteen_targets(sky: &Sky, t_s: f64) -> Vec<NavTarget> {
    let mut targets = sky.targets(t_s);
    let extra_radii_m = [
        2_439_400.0,
        6_051_800.0,
        3_389_500.0,
        69_911_000.0,
        25_362_000.0,
        24_622_000.0,
        1_188_300.0,
        473_000.0,
        256_000.0,
        262_700.0,
    ];
    for (k, radius_m) in extra_radii_m.iter().enumerate() {
        let angle = 0.6 * k as f64;
        let distance_m = (1.5 + 4.0 * k as f64) * AU_M;
        let centre = distance_m * (angle.cos() * DVec3::X + angle.sin() * ecliptic_y());
        targets.push(fixed_body(
            ObjectId(4 + 10 + k as u64),
            centre,
            *radius_m,
            None,
        ));
    }
    assert_eq!(targets.len(), TARGET_COUNT);
    targets
}

#[derive(Debug)]
struct Stats {
    case: &'static str,
    n: usize,
    median_us: f64,
    p99_us: f64,
    max_us: f64,
    mean_us: f64,
}

fn stats(case: &'static str, mut samples_us: Vec<f64>) -> Stats {
    samples_us.sort_by(f64::total_cmp);
    let n = samples_us.len();
    Stats {
        case,
        n,
        median_us: samples_us[n / 2],
        p99_us: samples_us[(n * 99).div_ceil(100) - 1],
        max_us: samples_us[n - 1],
        mean_us: samples_us.iter().sum::<f64>() / n as f64,
    }
}

/// Entrée de chaque image : un geste différent selon le cas et le numéro d'image.
type InputFn = fn(usize, &mut Lcg) -> NavInput;

/// Rejoue `warmup + n` images de `rig` et chronomètre chaque `update` des `n` dernières. `on_frame` reçoit la
/// sortie de l'image (pour enchaîner les vols).
fn run_case(
    case: &'static str,
    start: &CameraRig,
    frames: &[Vec<NavTarget>],
    input_of: InputFn,
    mut on_frame: impl FnMut(&CameraRig, bool) -> Option<CameraRig>,
) -> Stats {
    let mut rig = start.clone();
    let mut rng = Lcg(0x5EED_u64);
    let mut samples_us = Vec::with_capacity(UPDATES_PER_CASE);
    for n in 0..WARMUP_UPDATES + UPDATES_PER_CASE {
        let targets = &frames[n % frames.len()];
        let input = input_of(n, &mut rng);
        let began = Instant::now();
        let (next, output) = rig.update(&input, targets, &[], FRAME_DT_S);
        let elapsed_us = began.elapsed().as_secs_f64() * 1.0e6;
        std::hint::black_box((&next, &output));
        if n >= WARMUP_UPDATES {
            samples_us.push(elapsed_us);
        }
        rig = on_frame(&next, output.arrived.is_some()).unwrap_or(next);
    }
    stats(case, samples_us)
}

fn neutral(_: usize, _: &mut Lcg) -> NavInput {
    neutral_input()
}

/// Orbite : glisser, panoramique et molette au rythme d'un usage soutenu.
fn orbit_gestures(n: usize, rng: &mut Lcg) -> NavInput {
    NavInput {
        drag_px: [rng.range(-6.0, 6.0) as f32, rng.range(-4.0, 4.0) as f32],
        pan_px: if n.is_multiple_of(7) {
            [rng.range(-3.0, 3.0) as f32, 0.0]
        } else {
            [0.0; 2]
        },
        scroll: if n.is_multiple_of(5) {
            rng.range(-1.0, 1.0) as f32
        } else {
            0.0
        },
        ..neutral_input()
    }
}

/// Libre : touches, glisser, molette, roulis, et un clic de sélection de temps en temps.
fn free_gestures(n: usize, rng: &mut Lcg) -> NavInput {
    NavInput {
        drag_px: [rng.range(-6.0, 6.0) as f32, rng.range(-4.0, 4.0) as f32],
        scroll: if n.is_multiple_of(5) {
            rng.range(-1.0, 1.0) as f32
        } else {
            0.0
        },
        keys: KeyState {
            forward: n % 300 < 150,
            back: n % 300 >= 150,
            left: n % 11 < 3,
            right: n % 13 < 3,
            up: n % 17 < 3,
            down: n % 19 < 3,
            fast: n % 400 < 200,
            roll_left: n % 23 < 4,
            roll_right: n % 29 < 4,
        },
        click_px: (n.is_multiple_of(97))
            .then(|| [rng.range(0.0, 1919.0) as f32, rng.range(0.0, 1079.0) as f32]),
        ..neutral_input()
    }
}

fn search_entries() -> Vec<SearchEntry> {
    (0..INDEX_ENTRIES as u64)
        .map(|i| SearchEntry {
            id: ObjectId(i),
            names: vec![format!("Object {i}"), format!("Objet numéro {i}")],
        })
        .collect()
}

fn query_stats() -> Stats {
    let index = SearchIndex::new(search_entries());
    let queries = ["o", "ob", "obj", "numéro 99", "zz", "9"];
    let samples_us = (0..QUERIES)
        .map(|n| {
            let began = Instant::now();
            let hits = index.query(queries[n % queries.len()]);
            let elapsed_us = began.elapsed().as_secs_f64() * 1.0e6;
            std::hint::black_box(hits);
            elapsed_us
        })
        .collect();
    stats("query", samples_us)
}

fn output_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("measurements")
        .join("u1")
}

fn write_outputs(rows: &[Stats]) {
    let dir = output_dir();
    std::fs::create_dir_all(&dir).expect("création de measurements/u1");
    let mut csv = String::from("case,n,median_us,p99_us,max_us,mean_us\n");
    let mut md = String::from(
        "# U1f, § 6.1 : coût par image (sortie de `crates/navigation/tests/u1f_cost.rs`)\n\n\
         14 cibles, 10 000 `update` par cas après 1 000 de chauffe ; recherche : 1 000 requêtes sur 10 014 entrées. \
         Durées en microsecondes.\n\n\
         | Cas | n | médiane (us) | p99 (us) | max (us) | moyenne (us) |\n|---|---|---|---|---|---|\n",
    );
    for r in rows {
        writeln!(
            csv,
            "{},{},{:.3},{:.3},{:.3},{:.3}",
            r.case, r.n, r.median_us, r.p99_us, r.max_us, r.mean_us
        )
        .expect("écriture en mémoire");
        writeln!(
            md,
            "| {} | {} | {:.3} | {:.3} | {:.3} | {:.3} |",
            r.case, r.n, r.median_us, r.p99_us, r.max_us, r.mean_us
        )
        .expect("écriture en mémoire");
    }
    std::fs::write(dir.join("cost.csv"), csv).expect("écriture de cost.csv");
    std::fs::write(dir.join("cost.md"), md).expect("écriture de cost.md");
}

#[test]
#[ignore = "mesure en release (plan U1 § 6.1)"]
fn u1f_cost_per_frame_and_per_query() {
    let sky = Sky::solar_system();
    let frames: Vec<Vec<NavTarget>> = (0..SKY_FRAMES)
        .map(|k| fourteen_targets(&sky, k as f64 / 60.0 * YEAR_S))
        .collect();
    let t0 = &frames[0];
    let earth = target_of(t0, EARTH);
    let free_start = start_rig(&earth, START_DIR, earth.radius_m + 400.0e3);
    let settle = |rig: &CameraRig, request: CameraModeRequest| {
        let (rig, _) = rig
            .with_mode(request)
            .update(&neutral_input(), t0, &[], FRAME_DT_S);
        rig
    };

    let orbit_start = settle(&free_start, CameraModeRequest::Orbit);
    assert_eq!(orbit_start.mode(), CameraMode::Orbit { target: EARTH });
    let follow_start = settle(&free_start, CameraModeRequest::Follow);
    assert_eq!(follow_start.mode(), CameraMode::Follow { target: EARTH });
    let free_far = start_rig(&earth, START_DIR, 5.0e9);

    let mut rows = Vec::new();
    rows.push(run_case(
        "orbit",
        &orbit_start,
        &frames,
        orbit_gestures,
        |_, _| None,
    ));
    rows.push(run_case(
        "follow",
        &follow_start,
        &frames,
        neutral,
        |_, _| None,
    ));
    rows.push(run_case(
        "free",
        &free_far,
        &frames,
        free_gestures,
        |_, _| None,
    ));

    // Vol : Terre -> Saturne -> Terre -> ... ; un nouveau vol est demandé à chaque arrivée. Chaque `update` est
    // chronométré, y compris celui qui résout la demande et ceux qui suivent l'arrivée.
    let mut flights = 0_usize;
    let flight_start = free_start.fly_to(SATURN);
    let flight = run_case("flight", &flight_start, &frames, neutral, |rig, arrived| {
        arrived.then(|| {
            flights += 1;
            let destination = if flights % 2 == 1 { EARTH } else { SATURN };
            rig.fly_to(destination)
        })
    });
    eprintln!("u1f flight : {flights} vols enchaînés");
    assert!(flights >= 10, "trop peu de vols enchaînés : {flights}");
    rows.push(flight);

    rows.push(query_stats());
    write_outputs(&rows);
    for r in &rows {
        eprintln!(
            "u1f {:>7} : médiane = {:8.3} us, p99 = {:8.3} us, max = {:9.3} us (n = {})",
            r.case, r.median_us, r.p99_us, r.max_us, r.n
        );
    }
    for r in rows.iter().filter(|r| r.case != "query") {
        assert!(
            r.p99_us <= UPDATE_P99_LIMIT_US,
            "{} : p99 {} us > {UPDATE_P99_LIMIT_US} us",
            r.case,
            r.p99_us
        );
    }
    let query = rows.last().expect("ligne query");
    assert!(
        query.median_us < QUERY_MEDIAN_LIMIT_US,
        "query : médiane {} us",
        query.median_us
    );
}
