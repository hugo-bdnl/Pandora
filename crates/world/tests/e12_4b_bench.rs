//! Lot 4b d'E1.2 : banc physique long du monde du PRODUIT (sous-systèmes, 26 corps massifs, sans masses-tests) contre Horizons.
//!
//! Tests `#[ignore]` : mesures manuelles, de 1 à 5 minutes chacune. Commande (depuis la racine, une seule commande cargo à la fois) :
//!
//! ```text
//! CARGO_BUILD_JOBS=6 PANDORA_REQUIRE_TEXTURES=1 cargo nextest run -p pandora-world --locked --run-ignored ignored-only \
//!     --no-capture -E 'binary_id(=pandora-world::e12_4b_bench)'
//! ```
//!
//! | Test | CA | Mesure | Tolérances |
//! |---|---|---|---|
//! | `cell_*` (4 T0) | CA-102, CA-103 | à + 1, + 10, + 100 ans (cellules exigées de D70, `validation.md`), aux deux nœuds de la grille quotidienne qui encadrent l'horizon : corps du global et barycentres de système (position barycentrique), décalage planétocentrique des planètes, lunes planétocentriques, Lune géocentrique | `TOL-01` à `TOL-06`, `TOL-62`, `TOL-63` (alerte et exigence D103), `TOL-74` |
//! | `ca104_dump_trajectories` | CA-104 | trajectoire Pandora (positions et vitesses) aux instants de `measurements/q4-e1.2/windows.csv`, vidée en CSV pour `tools/event_bench` (même module de détection que sur Horizons) | n/a (les instants et leurs écarts sont calculés par `python -m event_bench`) |
//!
//! Sortie des `cell_*` : lignes `B4B,t0,horizon,jour,genre,corps,TOL,écart_km,seuil_km,exigence_km` (`-` : pas de valeur) ; le
//! rapport (`tools/event_bench/cells_report.py`) retient le pire des deux nœuds. Un dépassement d'un seuil FERME (`TOL-01` à
//! `TOL-06`, `TOL-62`, `TOL-74`, exigence D103 de `TOL-63`) échoue le test APRÈS avoir imprimé toutes les lignes ; un dépassement d'un
//! seuil d'ALERTE de `TOL-63` est imprimé `B4B-C7,...` et n'échoue pas (écart présenté, règle C7 de la spec 004 § 10).
//!
//! Aucun fichier du dépôt n'est écrit par défaut : `ca104_dump_trajectories` écrit sous `PANDORA_4B_OUT` (obligatoire).

mod e12_1d_common;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use e12_1d_common::real;
use pandora_data::{DataRoot, DataSet, InitialConditions};
use pandora_model::ObjectId;
use pandora_model::galactic::solar_system_origin;
use pandora_sim::constants::DAY_S;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{SolarBuild, World, WorldConfig};

const JULIAN_YEAR_DAYS: f64 = 365.25;
/// Première et dernière dates de `data/ephemeris` : 1976-01-01 et 2076-12-31 00:00 TDB (validation.md, plage de T0).
const FIRST_EPOCH_TDB_S: f64 = -757_425_600.0;
const LAST_EPOCH_TDB_S: f64 = 2_429_870_400.0;
const KM: f64 = 1000.0;

/// Monde du produit à `t0` (sous-systèmes, sans masses-tests) : même construction que `e12_1d_common::product_world`.
fn world_at(root: &DataRoot, ds: &DataSet, t0: f64, threads: usize) -> World {
    let build = SolarBuild {
        root,
        ds,
        test_masses: None,
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads,
        },
    };
    let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
    World::new_solar(registries, &build, t0, &mut |_| {}).expect("monde")
}

fn km(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d: [f64; 3] = std::array::from_fn(|c| a[c] - b[c]);
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() / KM
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|c| a[c] - b[c])
}

/// Un état du monde (Pandora) et des données (Horizons) à un nœud de la grille.
struct Node<'a> {
    world: &'a World,
    t: f64,
    reference: InitialConditions,
}

impl Node<'_> {
    fn sim(&self, id: ObjectId) -> [f64; 3] {
        self.world
            .local_state_of(id, self.t)
            .expect("état")
            .position_m
    }

    fn data(&self, id: ObjectId) -> [f64; 3] {
        self.reference
            .objects
            .iter()
            .find(|(o, _)| o.id == id)
            .expect("objet du jeu de données")
            .1
            .position_m
    }
}

/// Seuils de la colonne `h` (0 : + 1 an, 1 : + 10 ans, 2 : + 100 ans) des tableaux de `tolerances.md`.
type Columns = [Option<f64>; 3];

fn all3(a: f64, b: f64, c: f64) -> Columns {
    [Some(a), Some(b), Some(c)]
}

/// `TOL-01` à `TOL-06` : corps du global hors systèmes (colonnes + 1 / + 10 / + 100 ans, km).
fn tol_global(name: &str) -> Option<(&'static str, Columns)> {
    Some(match name {
        "Sun" => ("TOL-06", all3(1.0, 3.0, 100.0)),
        "Mercury" | "Venus" | "Earth" | "Mars" => ("TOL-01", all3(1.0, 10.0, 100.0)),
        "Moon" => ("TOL-04", all3(60.0, 600.0, 5000.0)),
        "Ceres" | "Pallas" | "Vesta" => ("TOL-05", all3(3.0, 60.0, 6000.0)),
        _ => return None,
    })
}

/// `TOL-02` (Jupiter, Saturne, Uranus) et `TOL-03` (Neptune, Pluton) : barycentre de système.
fn tol_barycentre(system: &str) -> (&'static str, Columns) {
    match system {
        "Jupiter" | "Saturn" | "Uranus" => ("TOL-02", all3(1.0, 50.0, 500.0)),
        "Neptune" | "Pluto" => ("TOL-03", all3(1.0, 50.0, 3000.0)),
        other => panic!("système sans TOL-02 ni TOL-03 : {other}"),
    }
}

/// `TOL-62` : décalage planétocentrique de la planète, + 1 / + 10 ans (pas de colonne à + 100 ans : information).
fn tol_62(system: &str) -> Columns {
    let (a, b) = match system {
        "Jupiter" => (0.1, 0.1),
        "Saturn" => (15.0, 16.0),
        "Uranus" => (0.2, 1.0),
        "Neptune" => (0.1, 0.2),
        "Pluto" => (1.0, 5.0),
        other => panic!("système sans TOL-62 : {other}"),
    };
    [Some(a), Some(b), None]
}

/// `TOL-63` : (seuil d'alerte + 1 an, + 10 ans ; exigence D103 des galiléennes, km).
fn tol_63(moon: &str) -> (Columns, Option<f64>) {
    let (a, b, req) = match moon {
        "Io" => (20.0, 30.0, Some(2000.0)),
        "Europa" => (10.0, 60.0, Some(1600.0)),
        "Ganymede" => (6.0, 45.0, Some(1300.0)),
        "Callisto" => (30.0, 300.0, Some(950.0)),
        "Titan" => (500.0, 5000.0, None),
        "Triton" => (25.0, 220.0, None),
        "Charon" => (7.0, 70.0, None),
        "Miranda" => (40.0, 400.0, None),
        "Ariel" => (25.0, 210.0, None),
        "Umbriel" => (20.0, 190.0, None),
        "Titania" => (26.0, 260.0, None),
        "Oberon" => (2.0, 15.0, None),
        other => panic!("lune sans TOL-63 : {other}"),
    };
    ([Some(a), Some(b), None], req)
}

/// `TOL-74` : Lune géocentrique, 12 km / 50 km / 1 200 km.
const TOL_74: Columns = [Some(12.0), Some(50.0), Some(1200.0)];

/// Une mesure imprimée et, si elle dépasse un seuil ferme, une ligne d'échec.
struct Printer {
    label: &'static str,
    failures: Vec<String>,
}

impl Printer {
    #[allow(clippy::too_many_arguments)]
    fn row(
        &mut self,
        horizon: usize,
        day: u64,
        kind: &str,
        name: &str,
        tol: &str,
        err_km: f64,
        limit: Option<f64>,
        requirement: Option<f64>,
        hard: bool,
    ) {
        let h = ["1 an", "10 ans", "100 ans"][horizon];
        let fmt = |v: Option<f64>| v.map_or("-".to_string(), |x| x.to_string());
        println!(
            "B4B,{},{h},{day},{kind},{name},{tol},{err_km:.6},{},{}",
            self.label,
            fmt(limit),
            fmt(requirement)
        );
        if let Some(limit) = limit
            && err_km > limit
        {
            if hard {
                self.failures.push(format!(
                    "{} + {h} (jour {day}) {kind} {name} {tol} : {err_km:.4} km > {limit} km",
                    self.label
                ));
            } else {
                println!(
                    "B4B-C7,{},{h},{day},{kind},{name},{tol},{err_km:.6},{limit},{}",
                    self.label,
                    fmt(requirement)
                );
            }
        }
        if let Some(req) = requirement
            && err_km > req
        {
            self.failures.push(format!(
                "{} + {h} (jour {day}) {kind} {name} exigence D103 : {err_km:.4} km > {req} km",
                self.label
            ));
        }
    }
}

/// Barycentre `Somme mu r / mu_S` d'un système (GM du magasin), planète d'abord.
fn barycentre(
    at: &dyn Fn(ObjectId) -> [f64; 3],
    ds: &DataSet,
    planet: ObjectId,
    members: &[ObjectId],
) -> [f64; 3] {
    let gm = |id: ObjectId| {
        ds.bodies
            .iter()
            .find(|b| b.id == id)
            .expect("corps")
            .gm_m3_per_s2
            .value_si
    };
    let ids: Vec<ObjectId> = std::iter::once(planet)
        .chain(members.iter().copied())
        .collect();
    let mu_s: f64 = ids.iter().map(|id| gm(*id)).sum();
    let mut b = [0.0; 3];
    for id in &ids {
        let r = at(*id);
        for c in 0..3 {
            b[c] += gm(*id) * r[c];
        }
    }
    b.map(|x| x / mu_s)
}

/// Mesure complète à un nœud : CA-102 (corps du global, barycentres, planètes) et CA-103 (lunes, Lune).
fn measure(node: &Node<'_>, ds: &DataSet, horizon: usize, day: u64, p: &mut Printer) {
    let in_system: Vec<ObjectId> = ds
        .systems
        .iter()
        .filter(|s| !s.members.is_empty())
        .flat_map(|s| std::iter::once(s.planet).chain(s.members.iter().copied()))
        .collect();
    for b in ds.bodies.iter().filter(|b| !in_system.contains(&b.id)) {
        let Some((tol, cols)) = tol_global(&b.name) else {
            continue; // corps du global sans seuil de CA-102 (aucun dans la scène d'E1.2)
        };
        let d = km(node.sim(b.id), node.data(b.id));
        p.row(
            horizon,
            day,
            "global",
            &b.name,
            tol,
            d,
            cols[horizon],
            None,
            true,
        );
    }
    for system in ds.systems.iter().filter(|s| !s.members.is_empty()) {
        let sim_at = |id: ObjectId| node.sim(id);
        let sim = barycentre(&sim_at, ds, system.planet, &system.members);
        let reference = node
            .reference
            .systems
            .iter()
            .find(|s| s.barycentre_horizons_id == system.barycentre_horizons_id)
            .expect("barycentre de référence")
            .barycentre
            .position_m;
        let (tol, cols) = tol_barycentre(&system.name);
        p.row(
            horizon,
            day,
            "barycentre",
            &system.name,
            tol,
            km(sim, reference),
            cols[horizon],
            None,
            true,
        );
        let (sim_w, ref_w) = (
            sub(node.sim(system.planet), sim),
            sub(node.data(system.planet), reference),
        );
        p.row(
            horizon,
            day,
            "planete",
            &system.name,
            "TOL-62",
            km(sim_w, ref_w),
            tol_62(&system.name)[horizon],
            None,
            true,
        );
        for m in &system.members {
            let moon = ds.bodies.iter().find(|b| b.id == *m).expect("lune");
            let rel = |at: &dyn Fn(ObjectId) -> [f64; 3]| sub(at(*m), at(system.planet));
            let d = km(rel(&|id| node.sim(id)), rel(&|id| node.data(id)));
            let (alert, requirement) = tol_63(&moon.name);
            p.row(
                horizon,
                day,
                "lune",
                &moon.name,
                "TOL-63",
                d,
                alert[horizon],
                requirement,
                false,
            );
        }
    }
    let find = |name: &str| ds.bodies.iter().find(|b| b.name == name).expect("corps").id;
    let (earth, moon) = (find("Earth"), find("Moon"));
    let geo = |at: &dyn Fn(ObjectId) -> [f64; 3]| sub(at(moon), at(earth));
    let d = km(geo(&|id| node.sim(id)), geo(&|id| node.data(id)));
    p.row(
        horizon,
        day,
        "lune-geo",
        "Moon",
        "TOL-74",
        d,
        TOL_74[horizon],
        None,
        true,
    );
}

/// Cellules exigées de D70 (`validation.md`) : + 1 an, + 10 ans, + 100 ans, chacune aux deux nœuds qui encadrent l'horizon
/// (+ 100 ans = 36 525 j est un nœud) ; un nœud au-delà de 2076-12-31 est hors plage (non mesuré).
fn run_cell(label: &'static str, t0: f64, threads: usize) {
    let (root, ds) = real();
    let mut world = world_at(&root, &ds, t0, threads);
    let mut p = Printer {
        label,
        failures: Vec::new(),
    };
    let required: [(usize, f64); 3] = [(0, 1.0), (1, 10.0), (2, 100.0)];
    for (horizon, years) in required {
        let exact = years * JULIAN_YEAR_DAYS;
        let mut days = vec![exact.floor() as u64];
        if exact.fract() != 0.0 {
            days.push(exact.ceil() as u64);
        }
        for d in days {
            let t = t0 + d as f64 * DAY_S;
            if t > LAST_EPOCH_TDB_S {
                println!(
                    "B4B-HORS-PLAGE,{label},{h},{d}",
                    h = ["1 an", "10 ans", "100 ans"][horizon]
                );
                continue;
            }
            world.advance_to(t).expect("avance");
            let reference =
                pandora_world::solar_initial_conditions(&root, &ds, None, t, 1, &mut |_| {})
                    .expect("états du jeu de données au nœud");
            assert_eq!(
                reference.grid_epoch_tdb_s, t,
                "{label} : jour {d} est un nœud"
            );
            let node = Node {
                world: &world,
                t,
                reference,
            };
            measure(&node, &ds, horizon, d, &mut p);
        }
    }
    println!("B4B-FIN,{label},{} dépassements fermes", p.failures.len());
    assert!(p.failures.is_empty(), "{:#?}", p.failures);
}

#[test]
#[ignore = "banc long 4b (CA-102, CA-103) : 100 ans, voir l'en-tête du fichier"]
fn cell_1976_01_01() {
    run_cell("1976-01-01", FIRST_EPOCH_TDB_S, 2);
}

#[test]
#[ignore = "banc long 4b (CA-102, CA-103) : 100 ans, voir l'en-tête du fichier"]
fn cell_1976_07_01() {
    run_cell("1976-07-01", FIRST_EPOCH_TDB_S + 182.0 * DAY_S, 2);
}

#[test]
#[ignore = "banc long 4b (CA-102, CA-103) : 10 ans, voir l'en-tête du fichier"]
fn cell_2026_01_01() {
    run_cell("2026-01-01", e12_1d_common::T0_TDB_S, 2);
}

#[test]
#[ignore = "banc long 4b (CA-102, CA-103) : 1 an, voir l'en-tête du fichier"]
fn cell_2076_01_01() {
    run_cell("2076-01-01", FIRST_EPOCH_TDB_S + 36_525.0 * DAY_S, 2);
}

/// Diagnostic (hors critère) : le même contrôle de + 10 ans depuis 1976-01-01 sur le chemin d'AVANT le lot 1d (un seul bloc de
/// 26 corps, `World::new_solar_single_block`), pour dire si l'écart du Soleil (TOL-06) vient du découpage en sous-systèmes ou du
/// modèle commun. Lignes `B4B,1976-01-01-bloc-unique,...` ; aucun seuil ne fait échouer ce test.
#[test]
#[ignore = "diagnostic 4b : 10 ans en un bloc de 26 corps, voir l'en-tête du fichier"]
fn diag_single_block_1976_ten_years() {
    let (root, ds) = real();
    let build = SolarBuild {
        root: &root,
        ds: &ds,
        test_masses: None,
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads: 2,
        },
    };
    let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
    let mut world =
        World::new_solar_single_block(registries, &build, FIRST_EPOCH_TDB_S, &mut |_| {})
            .expect("monde en un bloc");
    let mut p = Printer {
        label: "1976-01-01-bloc-unique",
        failures: Vec::new(),
    };
    for d in [3652_u64, 3653] {
        let t = FIRST_EPOCH_TDB_S + d as f64 * DAY_S;
        world.advance_to(t).expect("avance");
        let reference =
            pandora_world::solar_initial_conditions(&root, &ds, None, t, 1, &mut |_| {})
                .expect("états du jeu de données au nœud");
        let node = Node {
            world: &world,
            t,
            reference,
        };
        measure(&node, &ds, 1, d, &mut p);
    }
    println!("B4B-FIN,1976-01-01-bloc-unique,diagnostic sans verdict");
}

// --- CA-104 : trajectoire Pandora aux instants des fenêtres -------------------------------------------------------------------

/// Les corps lus, dans l'ordre des colonnes du CSV commun de `tools/event_bench/track.py`.
const DUMPED: [&str; 8] = [
    "Sun", "Earth", "Moon", "Jupiter", "Io", "Europa", "Ganymede", "Callisto",
];

struct WindowSpec {
    name: String,
    group: String,
    start_tdb_s: f64,
    stop_tdb_s: f64,
    step_s: f64,
}

impl WindowSpec {
    fn bodies(&self) -> &'static [&'static str] {
        if self.group == "earth" {
            &DUMPED[..3]
        } else {
            &[
                DUMPED[0], DUMPED[3], DUMPED[4], DUMPED[5], DUMPED[6], DUMPED[7],
            ]
        }
    }

    fn samples(&self) -> usize {
        ((self.stop_tdb_s - self.start_tdb_s) / self.step_s).round() as usize + 1
    }
}

fn windows_csv_path() -> PathBuf {
    std::env::var_os("PANDORA_4B_WINDOWS").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../measurements/q4-e1.2/windows.csv"),
        PathBuf::from,
    )
}

fn read_windows(path: &Path) -> Vec<WindowSpec> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path:?} : {e}"));
    let mut lines = text.lines();
    assert_eq!(
        lines.next(),
        Some("name,group,start_tdb_s,stop_tdb_s,step_s"),
        "en-tête de windows.csv"
    );
    lines
        .map(|l| {
            let f: Vec<&str> = l.split(',').collect();
            assert_eq!(f.len(), 5, "ligne de windows.csv : {l}");
            WindowSpec {
                name: f[0].to_string(),
                group: f[1].to_string(),
                start_tdb_s: f[2].parse().expect("début"),
                stop_tdb_s: f[3].parse().expect("fin"),
                step_s: f[4].parse().expect("pas"),
            }
        })
        .collect()
}

type Sample = (f64, [f64; 3], [f64; 3]);

fn read_state(world: &World, id: ObjectId, t: f64) -> Sample {
    let s = world.local_state_of(id, t).expect("état lisible à t");
    (t, s.position_m, s.velocity_m_per_s)
}

#[test]
#[ignore = "CA-104 : 11,5 ans de monde et ~4 500 avances de 2 min à 30 min ; PANDORA_4B_OUT obligatoire"]
fn ca104_dump_trajectories() {
    let out = PathBuf::from(
        std::env::var_os("PANDORA_4B_OUT")
            .expect("PANDORA_4B_OUT : dossier de sortie des CSV (hors dépôt ou dossier de mesure)"),
    );
    std::fs::create_dir_all(&out).expect("dossier de sortie");
    let (root, ds) = real();
    let windows = read_windows(&windows_csv_path());
    let id_of = |name: &str| ds.bodies.iter().find(|b| b.name == name).expect("corps").id;
    let ids: Vec<ObjectId> = DUMPED.iter().map(|n| id_of(n)).collect();
    // Tous les instants demandés, triés : le monde n'avance que vers l'avant, chaque instant est lu une fois.
    let mut times: Vec<(f64, usize)> = Vec::new();
    for (w, spec) in windows.iter().enumerate() {
        for k in 0..spec.samples() {
            times.push((spec.start_tdb_s + k as f64 * spec.step_s, w));
        }
    }
    times.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut world = world_at(&root, &ds, e12_1d_common::T0_TDB_S, 6);
    let mut tracks: Vec<Vec<Vec<Sample>>> = windows
        .iter()
        .map(|w| vec![Vec::with_capacity(w.samples()); w.bodies().len()])
        .collect();
    let started = std::time::Instant::now();
    let mut last_t = f64::NEG_INFINITY;
    let mut by_time: Vec<(f64, Vec<Sample>)> = Vec::new();
    for (t, w) in &times {
        if *t != last_t {
            world
                .advance_to(*t)
                .unwrap_or_else(|e| panic!("avance à {t} : {e}"));
            by_time.push((
                *t,
                ids.iter().map(|id| read_state(&world, *id, *t)).collect(),
            ));
            last_t = *t;
        }
        let cache = &by_time.last().expect("instant lu").1;
        for (b, name) in windows[*w].bodies().iter().enumerate() {
            let k = DUMPED.iter().position(|n| n == name).expect("corps lu");
            tracks[*w][b].push(cache[k]);
        }
    }
    println!(
        "B4B-DUMP : {} instants, {} fenêtres, {:.0} s",
        times.len(),
        windows.len(),
        started.elapsed().as_secs_f64()
    );
    for (w, spec) in windows.iter().enumerate() {
        let mut csv = format!(
            "# Pandora : monde du produit (sous-systèmes, sans masses-tests), T0 2026-01-01 00:00 TDB, fenêtre {} ({}), pas {} s\n\
             # trajectoire échantillonnée par advance_to puis local_state_of à chaque instant ; repère barycentrique ICRF, m et m/s\n\
             body,t_tdb_s,x_m,y_m,z_m,vx_mps,vy_mps,vz_mps\n",
            spec.name, spec.group, spec.step_s
        );
        for (b, name) in spec.bodies().iter().enumerate() {
            for (t, p, v) in &tracks[w][b] {
                csv.push_str(&format!(
                    "{name},{t:?},{:?},{:?},{:?},{:?},{:?},{:?}\n",
                    p[0], p[1], p[2], v[0], v[1], v[2]
                ));
            }
        }
        std::fs::write(out.join(format!("{}.csv", spec.name)), csv).expect("écriture du CSV");
    }
    // Contrôle d'indépendance à la cadence : un monde neuf avance par UN saut jusqu'à deux instants de la trajectoire
    // échantillonnée ; les positions doivent être celles de l'échantillonnage à ~ la précision de l'intégrateur.
    let mut world_b = world_at(&root, &ds, e12_1d_common::T0_TDB_S, 6);
    // 2036-02-11 22:14:00 TDB (fenêtre lunaire de 2036) et 2037-06-13 00:00:00 TDB (fenêtre de Callisto).
    let mut worst_all: f64 = 0.0;
    for (label, t) in [
        ("2036-02-11 22:14", 1_139_652_840.0),
        ("2037-06-13 00:00", 1_181_736_000.0),
    ] {
        world_b.advance_to(t).expect("saut");
        let row = by_time
            .iter()
            .find(|(tt, _)| *tt == t)
            .unwrap_or_else(|| panic!("{label} n'est pas un instant échantillonné"));
        let mut worst: f64 = 0.0;
        for (k, id) in ids.iter().enumerate() {
            worst = worst.max(distance_m(read_state(&world_b, *id, t).1, row.1[k].1));
        }
        println!(
            "B4B-CADENCE,{label},{t:?},écart maximal entre saut unique et échantillonnage {worst:.6e} m (8 corps)"
        );
        worst_all = worst_all.max(worst);
    }
    assert!(
        worst_all < 100.0,
        "la cadence d'échantillonnage change la trajectoire de {worst_all} m (> 100 m)"
    );
}

fn distance_m(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3)
        .map(|c| (a[c] - b[c]) * (a[c] - b[c]))
        .sum::<f64>()
        .sqrt()
}
