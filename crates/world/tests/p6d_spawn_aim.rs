//! Lot P6d2, tests f1 et f2 du plan (EF-23, EF-24, CA-43, CA-44) : tirs visés de bout en bout sur la scène de
//! référence à 14 corps (monde réel, `spawn-body` visé, détection et fusion du monde).
//!
//! | Test | Preuve |
//! |---|---|
//! | `f1_twenty_aimed_shots_hit_their_target_within_tol_24` | 20 tirs (Lune, Terre, Mars, Jupiter ; 5 chacun) : 100 % d'impacts sur la cible, `|t_c - t_i|` <= `TOL-24` ; pire écart par cible |
//! | `f2_one_hundred_meteors_on_the_moon_are_all_detected_bit_for_bit_across_cadences` | 100 météores (R = 10 m, rho 3000, 20 km/s) vers la Lune : 100 % détectés ; `t_c` et hachage égaux bit à bit, avance d'un trait et par tranches |
//!
//! Générateurs : graines `SEED_F1` et `SEED_F2` (MMIX, voir `p6d_common`). Un tirage refusé par la visée
//! (`event-aim-failed`) est consigné puis remplacé par le suivant : seuls les tirs ACCEPTÉS entrent dans le critère
//! (modele-dynamique.md § Domaine du tir visé). `TOL-24` : 10 s (tolerances.md).

mod p5a_common;
mod p6d_common;

use p5a_common::{Fixture, t0};
use p6d_common::*;
use pandora_sim::constants::DAY_S;

/// Graine de f1 et de f2, consignées (ne pas changer sans consigner la nouvelle valeur au journal de mesures).
const SEED_F1: u64 = 0x5EED_0F23_0001;
const SEED_F2: u64 = 0x5EED_0F24_0002;
/// Tirs par cible (EF-23 : 20 tirs, 4 cibles).
const SHOTS_PER_TARGET: usize = 5;
/// Garde-fou : tirages par cible, refus compris.
const DRAWS_PER_TARGET_MAX: usize = 40;
/// Étalement de `t_e` après T0 (phases orbitales variées), jours.
const T_E_SPREAD_DAYS: f64 = 300.0;
/// Tirs de f2 (EF-24).
const F2_SHOTS: usize = 100;
/// Vitesse d'impact de f2, rayon et masse volumique du météore (plan P6d2, f2).
const F2_SPEED_M_PER_S: f64 = 2.0e4;
const F2_RADIUS_M: f64 = 10.0;
const F2_DENSITY_KG_PER_M3: f64 = 3000.0;
/// Tranche d'avance de la seconde exécution de f2.
const F2_SLICE_S: f64 = DAY_S;

/// Facteur sur `v_lib` : `[1,5 ; 8,4]` pour la Lune (satellite d'un corps non primaire), `[1,05 ; 6]` pour une cible
/// en orbite autour du primaire : le domaine de `TOL-24` (modele-dynamique.md § Domaine du tir visé).
fn speed_factor_range(is_moon: bool) -> (f64, f64) {
    if is_moon { (1.5, 8.4) } else { (1.05, 6.0) }
}

fn draw_shot(
    rng: &mut Lcg,
    w: &pandora_world::World,
    target: pandora_model::ObjectId,
    is_moon: bool,
) -> Shot {
    let (lo, hi) = speed_factor_range(is_moon);
    let radius_m = 10.0;
    let mass_kg = sphere_mass_kg(radius_m, F2_DENSITY_KG_PER_M3);
    let v_lib = mutual_escape_m_per_s(w, target, radius_m, 0.0);
    Shot {
        target,
        t_e: t0() + rng.range(0.0, T_E_SPREAD_DAYS) * DAY_S,
        speed_m_per_s: rng.range(lo, hi) * v_lib,
        direction: rng.direction(),
        impact_parameter: rng.range(0.0, 0.9),
        azimuth_rad: rng.range(0.0, 2.0 * std::f64::consts::PI),
        radius_m,
        mass_kg,
        lead_s: LEAD_S,
    }
}

#[test]
fn f1_twenty_aimed_shots_hit_their_target_within_tol_24() {
    let fx = Fixture::load();
    let probe = world(&fx, 1);
    let mut rng = Lcg::new(SEED_F1);
    let mut accepted = 0;
    let mut refused = Vec::new();
    println!("F1 graine {SEED_F1:#x}");
    for name in ["Moon", "Earth", "Mars", "Jupiter"] {
        let target = id_of(&probe, name);
        let (mut ok, mut draws, mut worst_s) = (0, 0, 0.0_f64);
        while ok < SHOTS_PER_TARGET {
            draws += 1;
            assert!(
                draws <= DRAWS_PER_TARGET_MAX,
                "{name} : {DRAWS_PER_TARGET_MAX} tirages sans {SHOTS_PER_TARGET} tirs acceptés"
            );
            let shot = draw_shot(&mut rng, &probe, target, name == "Moon");
            match run_shot(&fx, &shot, 2, None) {
                Outcome::Skipped { key, reason } => {
                    assert_eq!(key, "event-aim-failed", "{name} : {reason}");
                    println!("F1 {name} tirage {draws} refusé : {reason}");
                    refused.push((name, reason));
                }
                Outcome::NoImpact => panic!("{name} : tir accepté sans impact, {shot:?}"),
                Outcome::Impact {
                    t_c,
                    target: hit,
                    projectile,
                    ..
                } => {
                    assert_eq!(
                        hit, target.0,
                        "{name} : impact sur un autre corps, {shot:?}"
                    );
                    assert_eq!(projectile, pandora_data::FIRST_RUNTIME_OBJECT_ID);
                    let dt = t_c - shot.t_i();
                    println!(
                        "F1 {name} tir {ok} : v = {:.3} v_lib, b = {:.3}, dt = {dt:+.4} s",
                        shot.speed_m_per_s / mutual_escape_m_per_s(&probe, target, 10.0, 0.0),
                        shot.impact_parameter
                    );
                    assert!(dt.abs() <= TOL_24_S, "{name} : TOL-24, dt = {dt} s");
                    worst_s = worst_s.max(dt.abs());
                    ok += 1;
                    accepted += 1;
                }
            }
        }
        println!(
            "F1 {name} : pire |t_c - t_i| = {worst_s:.4} s (TOL-24 : {TOL_24_S} s), {draws} tirages"
        );
    }
    println!(
        "F1 tirs acceptés {accepted}/20, refus consignés {}",
        refused.len()
    );
    assert_eq!(accepted, 4 * SHOTS_PER_TARGET);
}

#[test]
fn f2_one_hundred_meteors_on_the_moon_are_all_detected_bit_for_bit_across_cadences() {
    let fx = Fixture::load();
    let probe = world(&fx, 1);
    let moon = id_of(&probe, "Moon");
    let mass_kg = sphere_mass_kg(F2_RADIUS_M, F2_DENSITY_KG_PER_M3);
    let mut rng = Lcg::new(SEED_F2);
    let (mut detected, mut refused, mut worst_s) = (0, 0, 0.0_f64);
    println!("F2 graine {SEED_F2:#x}");
    while detected < F2_SHOTS {
        let shot = Shot {
            target: moon,
            t_e: t0() + rng.range(0.0, T_E_SPREAD_DAYS) * DAY_S,
            speed_m_per_s: F2_SPEED_M_PER_S,
            direction: rng.direction(),
            impact_parameter: rng.range(0.0, 0.9),
            azimuth_rad: rng.range(0.0, 2.0 * std::f64::consts::PI),
            radius_m: F2_RADIUS_M,
            mass_kg,
            lead_s: LEAD_S,
        };
        let free = run_shot(&fx, &shot, 1, None);
        if let Outcome::Skipped { key, reason } = &free {
            assert_eq!(key, "event-aim-failed", "{reason}");
            println!("F2 tirage refusé : {reason}");
            refused += 1;
            assert!(refused < 40, "trop de refus");
            continue;
        }
        let sliced = run_shot(&fx, &shot, 1, Some(F2_SLICE_S));
        let Outcome::Impact { t_c, target, .. } = free else {
            panic!("tir accepté sans impact : {shot:?}");
        };
        assert_eq!(target, moon.0, "impact sur un autre corps");
        assert_eq!(
            free, sliced,
            "avance d'un trait et par tranches : même issue"
        );
        let dt = t_c - shot.t_i();
        assert!(dt.abs() <= TOL_24_S, "TOL-24, dt = {dt} s");
        worst_s = worst_s.max(dt.abs());
        detected += 1;
    }
    println!(
        "F2 {detected}/{F2_SHOTS} impacts détectés, {refused} refus consignés, pire |t_c - t_i| = {worst_s:.4} s, \
         t_c et hachage égaux bit à bit (un trait / tranches de {F2_SLICE_S} s)"
    );
}
