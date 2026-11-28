//! Lot 1c d'E1.2 : les 5 systèmes de la scène E1.2 forcés par le global à 14 corps (26 corps massifs repliés en 14 avec
//! les barycentres), CA-105 (volet `sim`), CA-115 (TOL-79) et contrôle de précision contre Horizons (TOL-63).
//!
//! Données : `data/` (voir `e12_1c_support/scene.rs`). Tests longs : `#[ignore]`, à lancer en `--release` :
//!
//! ```text
//! cargo nextest run -p pandora-sim --locked --release --run-ignored ignored-only --no-capture e12_1c_scene
//! ```
//!
//! | Test | Critère |
//! |---|---|
//! | `ca105_hash_is_identical_for_1_2_3_and_6_threads_at_one_year` | CA-105, ADR-0029 § 3 : hachage D7 global + sous-systèmes |
//! | `ca105_hash_is_identical_for_1_2_3_and_6_threads_at_100_years` | idem à + 100 ans (`#[ignore]`) |
//! | `ca105_global_is_bit_identical_with_and_without_subsystems` | garde de non-régression du montage (sens unique garanti par le type), 1 an |
//! | `ca105_global_is_bit_identical_with_and_without_subsystems_at_100_years` | idem à + 100 ans (`#[ignore]`) |
//! | `ca105_each_system_is_independent_of_the_others` | un système seul ou avec les 4 autres : mêmes bits |
//! | `tol_63_moons_at_one_year_against_horizons` | TOL-63 (alerte, + 1 an), planétocentrique, grille `ephemeris-subsystems` |
//! | `tol_63_moons_at_ten_years_against_horizons` | TOL-63 (alerte, + 10 ans) |
//! | `ca115_forced_barycentre_invariant_over_ten_years` | TOL-79, `|Σ μ_k ρ_k|/μ_S <= 1e-2 m` à chaque pas global, 10 ans |
//! | `ca115_isolated_systems_conserve_energy_and_angular_momentum_over_100_years` | TOL-79, `1e-13`, 100 ans, 5 systèmes (25 s) |
//! | `throughput_forced_subsystems_against_the_26_body_block` | débit, informatif (`#[ignore]`) |

mod common;
mod e12_1c_support;

use std::time::Instant;

use e12_1c_support::scene::{
    DAY_S, JULIAN_YEAR_DAYS, Montage, Scene, SceneSystem, T0_TDB_S, grid_epoch_tdb_s, load_scene,
    reference_rho,
};
use e12_1c_support::{fixed_pole, static_global_ring};
use pandora_sim::integrator::Integrator;
use pandora_sim::subsystem::{
    BlockIntegrator, BlockSystem, SubsystemIntegrator, SystemModel, TideField,
};
use pandora_sim::{BodyState, ForceKernel, ForceModel, State};

const YEAR_S: f64 = JULIAN_YEAR_DAYS * DAY_S;
const KM: f64 = 1000.0;

fn hash_with(scene: &Scene, threads: usize, years: f64) -> String {
    let mut m = Montage::new(scene, true, threads, false);
    m.advance_to(T0_TDB_S + years * YEAR_S);
    m.full_hash()
}

fn check_threads(scene: &Scene, years: f64) {
    let reference = hash_with(scene, 1, years);
    for threads in [2, 3, 6] {
        assert_eq!(
            hash_with(scene, threads, years),
            reference,
            "{threads} fils, {years} ans"
        );
    }
}

#[test]
fn ca105_hash_is_identical_for_1_2_3_and_6_threads_at_one_year() {
    check_threads(&load_scene(), 1.0);
}

#[test]
#[ignore = "long : 4 exécutions de 100 ans ; --release"]
fn ca105_hash_is_identical_for_1_2_3_and_6_threads_at_100_years() {
    check_threads(&load_scene(), 100.0);
}

/// GARDE DE NON-RÉGRESSION DU MONTAGE, pas une preuve du sens unique : le sens unique est garanti par le type (`&TideField`
/// donne une lecture seule de l'anneau global, aucune écriture possible). Ce test échoue si le montage de test (ou un futur
/// appelant copié de lui) fait dépendre le global des sous-systèmes. La preuve au niveau de `NBodyRegion` est au lot 1d.
fn check_one_way(scene: &Scene, years: f64) {
    let t_end = T0_TDB_S + years * YEAR_S;
    let mut with = Montage::new(scene, true, 1, false);
    let mut without = Montage::new(scene, false, 1, false);
    with.advance_to(t_end);
    without.advance_to(t_end);
    // Même nombre de pas ET mêmes bits : le global ne lit jamais un sous-système. Les deux montages poussent le même
    // nombre de pas globaux (le global avec sous-systèmes peut en produire un de plus pour les couvrir) ; on compare
    // donc les états à pas global égal en rejouant le plus court jusqu'au même nombre de pas.
    while without.global_steps < with.global_steps {
        without.advance_to(without.global.time_tdb_s() + 1.0);
    }
    assert_eq!(with.global_steps, without.global_steps);
    assert_eq!(with.global_hash(), without.global_hash(), "{years} ans");
}

#[test]
fn ca105_global_is_bit_identical_with_and_without_subsystems() {
    check_one_way(&load_scene(), 1.0);
}

#[test]
#[ignore = "long : 100 ans ; --release"]
fn ca105_global_is_bit_identical_with_and_without_subsystems_at_100_years() {
    check_one_way(&load_scene(), 100.0);
}

#[test]
fn ca105_each_system_is_independent_of_the_others() {
    let scene = load_scene();
    let t_end = T0_TDB_S + 0.25 * YEAR_S;
    let mut all = Montage::new(&scene, true, 3, false);
    // Sans libération : chaque système seul repart de T0 dans le même anneau global.
    all.prune_rings = false;
    all.advance_to(t_end);
    let together: Vec<_> = all
        .set
        .as_ref()
        .unwrap()
        .systems()
        .iter()
        .map(|s| {
            let mut h = sha2_of(s);
            h.push_str(&s.accepted_step_count().to_string());
            h
        })
        .collect();
    // Chaque système seul, dans le même champ global : avancé jusqu'au même nombre de pas.
    for (k, expected) in together.iter().enumerate() {
        let init = scene.systems[k].spec.clone().into_init().unwrap();
        let mut alone = SubsystemIntegrator::new(&init, false).unwrap();
        let steps = all.set.as_ref().unwrap().systems()[k].accepted_step_count();
        let tide = all.tide();
        while alone.accepted_step_count() < steps {
            alone.step(&tide).unwrap();
        }
        let mut h = sha2_of(&alone);
        h.push_str(&alone.accepted_step_count().to_string());
        assert_eq!(&h, expected, "système {}", scene.systems[k].name);
    }
}

fn sha2_of(s: &SubsystemIntegrator) -> String {
    let (pos, vel) = s.current_state();
    let mut out = format!("{:x}", s.time_tdb_s().to_bits());
    for (p, v) in pos.iter().zip(&vel) {
        for c in 0..3 {
            out.push_str(&format!(":{:x}:{:x}", p[c].to_bits(), v[c].to_bits()));
        }
    }
    out
}

/// TOL-63 (alerte, km) + 1 an / + 10 ans par numéro NAIF. `None` : Obéron, dont l'alerte (2 / 15) est dépassée à B0
/// (hypothèse Puck, tolerances.md TOL-63) : « seuil inchangé, dépassement présenté (C7) » ; pas d'assertion.
fn tol_63_alert_km(naif: &str) -> (&'static str, Option<[f64; 2]>) {
    match naif {
        "501" => ("Io", Some([20.0, 30.0])),
        "502" => ("Europe", Some([10.0, 60.0])),
        "503" => ("Ganymède", Some([6.0, 45.0])),
        "504" => ("Callisto", Some([30.0, 300.0])),
        "606" => ("Titan", Some([500.0, 5000.0])),
        "801" => ("Triton", Some([25.0, 220.0])),
        "901" => ("Charon", Some([7.0, 70.0])),
        "705" => ("Miranda", Some([40.0, 400.0])),
        "701" => ("Ariel", Some([25.0, 210.0])),
        "702" => ("Umbriel", Some([20.0, 190.0])),
        "703" => ("Titania", Some([26.0, 260.0])),
        "704" => ("Obéron", None),
        other => panic!("lune {other} sans ligne TOL-63"),
    }
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

fn check_tol_63(years: u32, horizon_index: usize) {
    let scene = load_scene();
    // 1 janvier de l'année T0 + `years` (2026 + n) : jour 0 du fichier de cette année.
    let year = 2026 + years as i32;
    let t_ref = grid_epoch_tdb_s(year, 0);
    let mut m = Montage::new(&scene, true, 6, true);
    m.advance_to(t_ref);
    let set = m.set.as_ref().unwrap();
    let mut failures = Vec::new();
    for (sys, integrator) in scene.systems.iter().zip(set.systems()) {
        let (rho, _) = integrator.rho_at(t_ref).expect("lecture de rho");
        let reference = reference_rho(year, 0, sys);
        for (k, id) in sys.member_ids.iter().enumerate() {
            let (name, alert) = tol_63_alert_km(id);
            // Vecteur planétocentrique : membre moins planète effective.
            let sim_rel: [f64; 3] = std::array::from_fn(|c| rho[k + 1][c] - rho[0][c]);
            let ref_rel: [f64; 3] =
                std::array::from_fn(|c| reference[k + 1].0[c] - reference[0].0[c]);
            let err_km = dist(sim_rel, ref_rel) / KM;
            let verdict = match alert {
                Some(a) if err_km <= a[horizon_index] => "PASS",
                Some(_) => "DÉPASSÉ",
                None => "présenté (C7)",
            };
            println!(
                "TOL63 + {years} an(s) {name:10} {err_km:10.3} km  alerte {:?}  {verdict}",
                alert.map(|a| a[horizon_index])
            );
            if verdict == "DÉPASSÉ" {
                failures.push((name, err_km));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "alertes TOL-63 dépassées : {failures:?}"
    );
}

#[test]
fn tol_63_moons_at_one_year_against_horizons() {
    check_tol_63(1, 0);
}

#[test]
fn tol_63_moons_at_ten_years_against_horizons() {
    check_tol_63(10, 1);
}

#[test]
fn ca115_forced_barycentre_invariant_over_ten_years() {
    // TOL-79 : `|Σ μ_k ρ_k| / μ_S <= 1e-2 m`, 10 ans, forçage actif, relevé après chaque pas global.
    let scene = load_scene();
    let mut m = Montage::new(&scene, true, 6, false);
    let started = Instant::now();
    m.advance_to(T0_TDB_S + 10.0 * YEAR_S);
    let worst = m.worst_barycentre_offset_m.clone();
    for (s, w) in scene.systems.iter().zip(&worst) {
        println!("TOL79 forcé 10 ans {:8} {w:.3e} m (seuil 1 m)", s.name);
    }
    println!(
        "TOL79 forcé : {} pas globaux, {:.1} s",
        m.global_steps,
        started.elapsed().as_secs_f64()
    );
    assert!(worst.iter().all(|w| *w <= 1e-2), "{worst:?}");
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Énergie (cinétique, Newton par paires, potentiels zonal et de figure) et moment cinétique selon le pôle.
fn invariants(it: &SubsystemIntegrator, model: &SystemModel, pole: [f64; 3]) -> (f64, f64, f64) {
    let (pos, vel) = it.current_state();
    let gm = it.gm();
    let mut e = 0.0;
    let mut l = [0.0; 3];
    for i in 0..gm.len() {
        e += 0.5 * gm[i] * dot(vel[i], vel[i]);
        l[0] += gm[i] * (pos[i][1] * vel[i][2] - pos[i][2] * vel[i][1]);
        l[1] += gm[i] * (pos[i][2] * vel[i][0] - pos[i][0] * vel[i][2]);
        l[2] += gm[i] * (pos[i][0] * vel[i][1] - pos[i][1] * vel[i][0]);
        for k in i + 1..gm.len() {
            let d = [
                pos[k][0] - pos[i][0],
                pos[k][1] - pos[i][1],
                pos[k][2] - pos[i][2],
            ];
            e -= gm[i] * gm[k] / dot(d, d).sqrt();
        }
    }
    let r_ref2 = model.r_ref_m * model.r_ref_m;
    for i in 1..gm.len() {
        let r = [
            pos[i][0] - pos[0][0],
            pos[i][1] - pos[0][1],
            pos[i][2] - pos[0][2],
        ];
        let rn = dot(r, r).sqrt();
        let z = dot(r, pole) / rn;
        let p2 = 0.5 * (3.0 * z * z - 1.0);
        let p4 = (35.0 * z * z * z * z - 30.0 * z * z + 3.0) / 8.0;
        // Potentiel perturbateur `+ mu J_n R^n P_n / r^(n+1)` ; a = -grad (lunes § 3.3) ; GM de la planète SEULE.
        let phi = model.mu_planet_alone_m3_per_s2
            * (model.j2_members * r_ref2 * p2 / (rn * rn * rn)
                + model.j4_members * r_ref2 * r_ref2 * p4 / (rn * rn * rn * rn * rn));
        e += gm[i] * phi;
        // Figure : `phi = - mu_P K / r^3` (§ 3.4).
        e -= gm[i] * model.mu_planet_alone_m3_per_s2 * model.figure_k_m2[i] / (rn * rn * rn);
    }
    (e, dot(l, pole), dot(l, l).sqrt())
}

fn isolated_run(sys: &SceneSystem, years: f64) -> (f64, f64, f64, f64) {
    // Pôle fixe à T0, sans 1PN, sans forçage (global de GM nuls) : TOL-79.
    let mut spec = sys.spec.clone();
    let (ra, dec) = spec.pole.angles_deg(T0_TDB_S);
    spec.pole = fixed_pole(ra, dec);
    spec.planet_1pn = false;
    // Le global de ce test a 2 corps : le barycentre est le corps 1.
    spec.barycentre = 1;
    let pole = spec.pole.direction_at(T0_TDB_S);
    let init = spec.into_init().unwrap();
    let model = init.model.clone();
    let mut it = SubsystemIntegrator::new(&init, false).unwrap();
    let span = years * YEAR_S;
    let ring = static_global_ring(
        T0_TDB_S,
        span + 100.0 * DAY_S,
        [[0.0; 3], [7.8e11, 0.0, 0.0]],
    );
    let gm = [0.0, 0.0];
    let tide = TideField {
        ring: &ring,
        ring_origin_tdb_s: T0_TDB_S,
        global_gm_m3_per_s2: &gm,
        barycentre: 1,
        primary_1pn: None,
    };
    let (e0, lk0, l0) = invariants(&it, &model, pole);
    let (mut worst_e, mut worst_l) = (0.0_f64, 0.0_f64);
    let mut next_sample = T0_TDB_S;
    while it.time_tdb_s() < T0_TDB_S + span {
        it.step(&tide).unwrap();
        // Échantillon tous les 30 jours : l'invariant est une propriété du modèle, pas du pas.
        if it.time_tdb_s() >= next_sample {
            let (e, lk, _) = invariants(&it, &model, pole);
            worst_e = worst_e.max(((e - e0) / e0).abs());
            worst_l = worst_l.max(((lk - lk0) / l0).abs());
            next_sample += 30.0 * DAY_S;
        }
    }
    let (e, lk, _) = invariants(&it, &model, pole);
    worst_e = worst_e.max(((e - e0) / e0).abs());
    worst_l = worst_l.max(((lk - lk0) / l0).abs());
    (
        worst_e,
        worst_l,
        ((lk - lk0) / lk0).abs(),
        it.accepted_step_count() as f64,
    )
}

#[test]
fn ca115_isolated_systems_conserve_energy_and_angular_momentum_over_100_years() {
    let scene = load_scene();
    for sys in &scene.systems {
        let started = Instant::now();
        let (e, l, l_rel_lk, steps) = isolated_run(sys, 100.0);
        println!(
            "TOL79 isolé 100 ans {:8} |dE/E0| {e:.3e} (seuil 1e-13)  |dLk|/|L0| {l:.3e} (seuil 1e-13)  |dLk|/|Lk0| {l_rel_lk:.3e}  {steps} pas  {:.1} s",
            sys.name,
            started.elapsed().as_secs_f64()
        );
        assert!(e <= 1e-13 && l <= 1e-13, "{}: {e:e} {l:e}", sys.name);
    }
}

/// Le bloc de 26 corps : les barycentres deviennent les planètes (même indice), les lunes sont ajoutées en fin d'état
/// dans l'ordre `(système, membre)` (ADR-0029 § 4), états absolus `r_B + rho`.
fn block_of(scene: &Scene) -> BlockIntegrator {
    let mut bodies: Vec<BodyState> = scene.global.bodies.clone();
    let mut systems = Vec::new();
    let mut moons = Vec::new();
    for sys in &scene.systems {
        let init = sys.spec.clone().into_init().unwrap();
        let b = scene.global.bodies[sys.global_index].clone();
        let mut members = vec![sys.global_index];
        for k in 0..init.gm_m3_per_s2.len() {
            let state = BodyState {
                position_m: std::array::from_fn(|c| b.position_m[c] + init.rho_m[k][c]),
                velocity_m_per_s: std::array::from_fn(|c| {
                    b.velocity_m_per_s[c] + init.drho_m_per_s[k][c]
                }),
                gm_m3_per_s2: init.gm_m3_per_s2[k],
                radius_m: 0.0,
            };
            if k == 0 {
                bodies[sys.global_index] = BodyState {
                    radius_m: b.radius_m,
                    ..state
                };
            } else {
                moons.push((members.len(), state));
                members.push(usize::MAX);
            }
        }
        systems.push((init.model.clone(), members));
    }
    // Indices des lunes : à la suite de l'état, dans l'ordre `(système, membre)`.
    let mut next = bodies.len();
    let mut block_systems = Vec::new();
    let mut moon_iter = moons.into_iter();
    for (model, members) in systems {
        let mut idx = vec![members[0]];
        for _ in 1..members.len() {
            let (_, state) = moon_iter.next().unwrap();
            bodies.push(state);
            idx.push(next);
            next += 1;
        }
        block_systems.push(BlockSystem {
            model,
            members: idx,
        });
    }
    assert_eq!(bodies.len(), 26, "26 corps massifs");
    let state = State {
        t_tdb_s: T0_TDB_S,
        bodies,
    };
    let forces = ForceModel {
        kernel: ForceKernel::Pairwise,
        solar_1pn: true,
    };
    BlockIntegrator::new(
        &state,
        forces,
        block_systems,
        pandora_sim::constants::DEFAULT_EPS,
    )
    .unwrap()
}

#[test]
#[ignore = "mesure de débit, informatif ; --release, machine au repos"]
fn throughput_forced_subsystems_against_the_26_body_block() {
    let scene = load_scene();
    let years = 1.0;
    let (mut forced_s, mut block_s, mut global_s) = (Vec::new(), Vec::new(), Vec::new());
    // Tours alternés : le bruit de la machine se répartit entre les méthodes.
    for round in 0..3 {
        let t = Instant::now();
        let mut m = Montage::new(&scene, true, 1, false);
        m.advance_to(T0_TDB_S + years * YEAR_S);
        forced_s.push(t.elapsed().as_secs_f64() / years);
        let t = Instant::now();
        let mut b = block_of(&scene);
        b.advance_past(T0_TDB_S + years * YEAR_S).unwrap();
        block_s.push(t.elapsed().as_secs_f64() / years);
        let t = Instant::now();
        let mut g = Montage::new(&scene, false, 1, false);
        g.advance_to(T0_TDB_S + years * YEAR_S);
        global_s.push(t.elapsed().as_secs_f64() / years);
        let t = Instant::now();
        let mut m6 = Montage::new(&scene, true, 6, false);
        m6.advance_to(T0_TDB_S + years * YEAR_S);
        println!(
            "tour {round} : forcé 1 fil {:.3} s/an, forcé 6 fils {:.3} s/an, bloc 26 corps {:.3} s/an, global seul {:.3} s/an ; pas globaux {}, pas du bloc {}",
            forced_s[round],
            t.elapsed().as_secs_f64() / years,
            block_s[round],
            global_s[round],
            m.global_steps,
            b.accepted_step_count()
        );
    }
    let med = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    let (f, b, g) = (med(&mut forced_s), med(&mut block_s), med(&mut global_s));
    println!(
        "médiane : forcé 1 fil {f:.3} s/an ({:.2} an/s), bloc {b:.3} s/an ({:.2} an/s), global seul {g:.3} s/an ; bloc / forcé {:.2}, forcé / global seul {:.1}",
        1.0 / f,
        1.0 / b,
        b / f,
        f / g
    );
}
