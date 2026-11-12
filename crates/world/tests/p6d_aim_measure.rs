//! Lot P6d2, mesures (`#[ignore]`) : tenue de `TOL-24` par cible sur la scène réelle à 14 corps, et coût d'un tir visé.
//!
//! - `measure_tol_24_per_target` : `PANDORA_AIM_SHOTS` tirs par cible (défaut 150), cibles Lune, Terre, Mars, Jupiter ;
//!   durée `t_i - t_e` tirée dans [10 j ; 1 année julienne], paramètre d'impact dans {0 ; 0,5 ; 0,9}, vitesse de
//!   `v_min` à 3 `v_lib` (`v_min` = 1,5 `v_lib` pour la Lune, 1,0001 `v_lib` pour les autres : bord du domaine de
//!   `TOL-24`, modele-dynamique.md § Domaine du tir visé), direction uniforme. Les refus de la visée sont comptés et
//!   leurs motifs consignés ; seul un tir ACCEPTÉ sans impact sur la cible, ou à plus de `TOL-24`, échoue.
//! - `measure_aim_cost` : durée de l'application d'un `spawn-body` visé (le bac à sable), pour 10 j, 100 j et un an.
//!
//! `cargo nextest run -p pandora-world --locked --release --run-ignored ignored-only -E 'test(measure_)' --no-capture`

mod p5a_common;
mod p6d_common;

use std::time::Instant;

use p5a_common::{Fixture, kind, t, t0};
use p6d_common::*;
use pandora_sim::constants::{DAY_S, JULIAN_YEAR_S};

/// Graine consignée de la mesure par cible.
const SEED_MEASURE: u64 = 0x5EED_0F23_00A4;
const IMPACT_PARAMETERS: [f64; 3] = [0.0, 0.5, 0.9];
const COST_RUNS: usize = 5;

fn env_usize(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

#[test]
#[ignore = "mesure : TOL-24 par cible, voir l'en-tête du fichier"]
fn measure_tol_24_per_target() {
    let fx = Fixture::load();
    let probe = world(&fx, 1);
    let shots = env_usize("PANDORA_AIM_SHOTS", 150);
    let mut rng = Lcg::new(SEED_MEASURE);
    println!(
        "MESURE graine {SEED_MEASURE:#x}, {shots} tirs par cible, scène à 14 corps, rayon 10 m, jeu bare"
    );
    for name in ["Moon", "Earth", "Mars", "Jupiter"] {
        let target = id_of(&probe, name);
        let v_min = if name == "Moon" { 1.5 } else { 1.0001 };
        let v_lib = mutual_escape_m_per_s(&probe, target, 10.0, 0.0);
        let (mut accepted, mut refused, mut worst_s) = (0_usize, Vec::new(), 0.0_f64);
        for _ in 0..shots {
            let shot = Shot {
                target,
                t_e: t0() + rng.range(0.0, 300.0) * DAY_S,
                speed_m_per_s: rng.range(v_min, 3.0) * v_lib,
                direction: rng.direction(),
                impact_parameter: IMPACT_PARAMETERS[(rng.unit() * 3.0) as usize % 3],
                azimuth_rad: rng.range(0.0, 2.0 * std::f64::consts::PI),
                radius_m: 10.0,
                mass_kg: sphere_mass_kg(10.0, 3000.0),
                lead_s: rng.range(10.0 * DAY_S, JULIAN_YEAR_S),
            };
            match run_shot(&fx, &shot, 2, None) {
                Outcome::Skipped { key, reason } => {
                    assert_eq!(key, "event-aim-failed", "{reason}");
                    refused.push(reason);
                }
                Outcome::NoImpact => panic!("{name} : tir accepté sans impact, {shot:?}"),
                Outcome::Impact {
                    t_c, target: hit, ..
                } => {
                    assert_eq!(
                        hit, target.0,
                        "{name} : impact sur un autre corps, {shot:?}"
                    );
                    let dt = (t_c - shot.t_i()).abs();
                    assert!(dt <= TOL_24_S, "{name} : TOL-24, dt = {dt} s, {shot:?}");
                    worst_s = worst_s.max(dt);
                    accepted += 1;
                }
            }
        }
        println!(
            "MESURE {name} : {accepted} acceptés, {} refusés, pire |t_c - t_i| = {worst_s:.4} s (TOL-24 : {TOL_24_S} s)",
            refused.len()
        );
        for reason in &refused {
            println!("MESURE {name} refus : {reason}");
        }
    }
}

#[test]
#[ignore = "mesure : coût d'un tir visé, voir l'en-tête du fichier"]
fn measure_aim_cost() {
    let fx = Fixture::load();
    let probe = world(&fx, 1);
    let moon = id_of(&probe, "Moon");
    for lead_days in [10.0, 100.0, JULIAN_YEAR_S / DAY_S] {
        let mut seconds = Vec::new();
        for run in 0..COST_RUNS {
            let shot = Shot {
                target: moon,
                t_e: t(30.0),
                speed_m_per_s: 2.0e4,
                direction: [0.3 + 0.1 * run as f64, -0.5, 0.8],
                impact_parameter: 0.5,
                azimuth_rad: 1.0,
                radius_m: 10.0,
                mass_kg: sphere_mass_kg(10.0, 3000.0),
                lead_s: lead_days * DAY_S,
            };
            let mut w = world(&fx, 6);
            let spawn = w
                .submit(kind("spawn-body"), shot.t_e, shot.payload())
                .expect("saisie");
            w.advance_to(shot.t_e - 1.0).expect("avance");
            let begun = Instant::now();
            w.advance_to(shot.t_e).expect("application");
            seconds.push(begun.elapsed().as_secs_f64());
            assert_eq!(
                w.event_status(spawn),
                Some(pandora_world::EventStatus::Applied)
            );
        }
        seconds.sort_by(f64::total_cmp);
        println!(
            "MESURE coût d'un tir visé de {lead_days:.2} j : médiane {:.4} s, minimum {:.4} s, maximum {:.4} s ({COST_RUNS} tirs, 6 fils)",
            seconds[COST_RUNS / 2],
            seconds[0],
            seconds[COST_RUNS - 1]
        );
    }
}
