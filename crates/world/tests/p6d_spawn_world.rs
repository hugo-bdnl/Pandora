//! Lot P6d2, tests f3, f4 et f5 du plan, et les garanties du branchement de la visée dans le monde (ADR-0005,
//! ADR-0021 règles 5 et 6, ADR-0023 point 5).
//!
//! | Test | Preuve |
//! |---|---|
//! | `f3_massive_spawns_join_the_field_and_the_star_carries_its_ef19_warning` | planète, seconde étoile, astéroïde 1e17 kg : appliqués, corps massifs, champ cohérent, avertissement EF-19 |
//! | `f4_cancelling_an_aimed_spawn_after_the_impact_removes_the_impact` | `Cancel` après l'impact : impact retiré, hachage D7 et objets égaux à la référence sans le tir |
//! | `f5_a_rewind_and_a_second_advance_give_the_same_state_and_the_same_impact` | retour arrière avant l'apparition puis ré-avance : même état initial du projectile, même `t_c`, même hachage |
//! | `g1_*` | visée refusée (sous la libération mutuelle ; rétropropagation par la Terre) : `Skipped` avec motif, monde intact au bit près |
//! | `g2_*` | état de visée et `t_c` identiques à 1, 2, 3 et 6 fils et à toute cadence d'`advance_to` |
//! | `g3_*` | projectile massif `mu_p > 1e-4 mu_T` : appliqué avec `spawn-aim-massive-projectile-approximate` |

mod p5a_common;
mod p6d_common;

use std::time::Instant;

use p5a_common::{Fixture, kind, t};
use p6d_common::*;
use pandora_model::ObjectId;
use pandora_sim::constants::DAY_S;
use pandora_world::{EventStatus, World};
use serde_json::json;

/// Vitesse d'impact du tir dont la rétropropagation traverse la Terre : assez grande pour que, dans le repère de la
/// Lune (la Terre s'y déplace d'environ 1 km/s), la Terre n'ait pas quitté la droite Terre-Lune pendant la traversée
/// (3,8e8 m / 4e5 m/s = 960 s, soit 1e6 m de dérive pour un rayon terrestre de 6,4e6 m).
const THROUGH_EARTH_SPEED_M_PER_S: f64 = 4.0e5;

/// Corps créé : premier identifiant d'exécution.
const SPAWNED: ObjectId = ObjectId(OBJECT_PLACEHOLDER);

fn earth_shot(fx: &Fixture, t_e: f64) -> Shot {
    let w = world(fx, 1);
    let earth = id_of(&w, "Earth");
    let mass_kg = sphere_mass_kg(10.0, 3000.0);
    Shot {
        target: earth,
        t_e,
        speed_m_per_s: 2.0 * mutual_escape_m_per_s(&w, earth, 10.0, 0.0),
        direction: [0.3, -0.5, 0.8],
        impact_parameter: 0.5,
        azimuth_rad: 1.0,
        radius_m: 10.0,
        mass_kg,
        lead_s: LEAD_S,
    }
}

fn warnings_of(
    report: &pandora_world::AdvanceReport,
    event: pandora_model::EventId,
) -> Vec<String> {
    report
        .reports
        .iter()
        .filter(|(id, _)| *id == event)
        .flat_map(|(_, r)| r.warnings.iter().map(|k| k.0.to_string()))
        .collect()
}

#[test]
fn f3_massive_spawns_join_the_field_and_the_star_carries_its_ef19_warning() {
    let fx = Fixture::load();
    let mut w = world(&fx, 2);
    let spawn = |w: &mut World,
                 day: f64,
                 kind_name: &str,
                 mass_kg: f64,
                 radius_m: f64,
                 at: [f64; 3]| {
        let payload = json!({
            "object": OBJECT_PLACEHOLDER, "kind": kind_name, "name": format!("Créé {kind_name}"), "region": 0,
            "mass_kg": mass_kg, "radius_m": radius_m,
            "trajectory": { "frame": "barycentric",
                "state": { "position_m": at, "velocity_m_per_s": [0.0, 0.0, 0.0] } },
        });
        w.submit(kind("spawn-body"), t(day), payload)
            .expect("saisie")
    };
    // Planète de la masse de Jupiter, étoile de 40 masses solaires (hors 0,179 à 31 M_sun : EF-19), astéroïde 1e17 kg.
    let planet = spawn(
        &mut w,
        1.0,
        "planet",
        1.898e27,
        6.9911e7,
        [-1.0e13, 2.0e12, 0.0],
    );
    let star = spawn(
        &mut w,
        2.0,
        "star",
        40.0 * 1.988_92e30,
        1.0e10,
        [7.5e13, 0.0, 0.0],
    );
    let rock = spawn(
        &mut w,
        3.0,
        "asteroid",
        1.0e17,
        2.0e4,
        [5.0e12, 5.0e12, 1.0e12],
    );
    let report = w.advance_to(t(10.0)).expect("avance");
    let mut categories = Vec::new();
    for (name, event) in [("planet", planet), ("star", star), ("asteroid", rock)] {
        assert_eq!(w.event_status(event), Some(EventStatus::Applied), "{name}");
    }
    for (offset, expected) in [(0_u64, "planet"), (1, "star"), (2, "asteroid")] {
        let id = ObjectId(OBJECT_PLACEHOLDER + offset);
        categories.push(w.objects().get(id).expect("objet créé").category.0.clone());
        assert_eq!(categories[offset as usize], expected);
    }
    w.check_field_consistency().expect("champ massif cohérent");
    let star_warnings = warnings_of(&report, star);
    println!("F3 catégories {categories:?}, avertissements de l'étoile : {star_warnings:?}");
    assert!(
        star_warnings
            .iter()
            .any(|k| k == "event-warning-star-mass-range"),
        "{star_warnings:?}"
    );
    let rock_warnings = warnings_of(&report, rock);
    assert!(
        !rock_warnings
            .iter()
            .any(|k| k == "event-warning-star-mass-range" || k == "event-warning-nonstellar-giant"),
        "astéroïde : aucun avertissement EF-19, {rock_warnings:?}"
    );
}

#[test]
fn f4_cancelling_an_aimed_spawn_after_the_impact_removes_the_impact() {
    let fx = Fixture::load();
    let shot = earth_shot(&fx, t(5.0));
    let end = shot.t_i() + TAIL_S;
    let mut w = world(&fx, 2);
    let spawn = w
        .submit(kind("spawn-body"), shot.t_e, shot.payload())
        .expect("saisie");
    w.advance_to(end).expect("avance");
    assert!(matches!(outcome_of(&w, spawn), Outcome::Impact { .. }));
    assert_eq!(impacts(&w).len(), 1);
    w.cancel(spawn).expect("annulation");
    assert!(impacts(&w).is_empty(), "impact retiré avec sa cause (D54)");
    assert!(w.objects().get(SPAWNED).is_none());
    let mut reference = world(&fx, 2);
    reference.advance_to(w.time_tdb_s()).expect("référence");
    assert_eq!(w.time_tdb_s().to_bits(), reference.time_tdb_s().to_bits());
    assert_eq!(
        w.state_hash(),
        reference.state_hash(),
        "hachage = référence sans le tir"
    );
    let all = |w: &World| w.objects().iter().cloned().collect::<Vec<_>>();
    assert_eq!(all(&w), all(&reference));
    println!("F4 annulation après impact : hachage égal à la référence sans le tir");
}

#[test]
fn f5_a_rewind_and_a_second_advance_give_the_same_state_and_the_same_impact() {
    let fx = Fixture::load();
    let shot = earth_shot(&fx, t(5.0));
    let end = shot.t_i() + TAIL_S;
    let mut w = world(&fx, 2);
    let spawn = w
        .submit(kind("spawn-body"), shot.t_e, shot.payload())
        .expect("saisie");
    w.advance_to(shot.t_e).expect("avance jusqu'à t_e");
    let created_a = local_bits(&w, SPAWNED);
    w.advance_to(end).expect("avance");
    let first = outcome_of(&w, spawn);
    assert!(matches!(first, Outcome::Impact { .. }), "{first:?}");
    w.rewind_to(t(2.0))
        .expect("retour arrière avant l'apparition");
    assert!(
        w.objects().get(SPAWNED).is_none(),
        "corps créé retiré par le retour arrière"
    );
    assert!(
        impacts(&w).is_empty(),
        "impact retiré par le retour arrière"
    );
    let begun = Instant::now();
    w.advance_to(shot.t_e).expect("ré-avance jusqu'à t_e");
    let created_b = local_bits(&w, SPAWNED);
    w.advance_to(end).expect("ré-avance");
    let replay_s = begun.elapsed().as_secs_f64();
    assert_eq!(created_a, created_b, "état initial du projectile");
    assert_eq!(outcome_of(&w, spawn), first, "même impact (t_c et hachage)");
    println!(
        "F5 retour arrière puis ré-avance : même état et même impact ; ré-avance jusqu'à t_i, visée comprise : {replay_s:.3} s"
    );
}

/// Un tir refusé par la visée : `Skipped` avec son motif, le monde est celui d'avant l'événement, au bit près.
fn assert_skipped_and_intact(fx: &Fixture, shot: &Shot, expected_text: &[&str]) {
    let end = shot.t_i() + TAIL_S;
    let mut w = world(fx, 2);
    let spawn = w
        .submit(kind("spawn-body"), shot.t_e, shot.payload())
        .expect("la visée n'est pas jugée à la saisie");
    let report = w.advance_to(end).expect("la simulation ne s'arrête pas");
    let Some(EventStatus::Skipped(reason)) = w.event_status(spawn) else {
        panic!("événement non ignoré : {:?}", w.event_status(spawn));
    };
    println!("G1 motif : {} {:?}", reason.key, reason.args);
    assert_eq!(reason.key, "event-aim-failed");
    let text = reason
        .args
        .iter()
        .map(|(_, v)| v.as_str())
        .collect::<String>();
    assert!(
        expected_text.iter().any(|e| text.contains(e)),
        "motif inattendu : {text}"
    );
    assert!(report.skipped.iter().any(|(id, _)| *id == spawn));
    assert!(
        w.event_log().get(spawn).is_some(),
        "l'événement reste au journal"
    );
    assert!(w.objects().get(SPAWNED).is_none(), "aucun corps créé");
    assert!(impacts(&w).is_empty());
    let mut reference = world(fx, 2);
    reference.advance_to(end).expect("référence");
    assert_eq!(
        w.state_hash(),
        reference.state_hash(),
        "monde intact au bit près"
    );
}

#[test]
fn g1_an_aim_below_the_mutual_escape_speed_is_skipped_with_its_reason_and_the_world_is_intact() {
    let fx = Fixture::load();
    let mut shot = earth_shot(&fx, t(5.0));
    shot.speed_m_per_s *= 0.999 / 2.0; // 0,999 v_lib
    assert_skipped_and_intact(&fx, &shot, &["libération"]);
}

#[test]
fn g1_a_back_propagation_through_the_earth_is_skipped_with_its_reason_and_the_world_is_intact() {
    let fx = Fixture::load();
    let t_e = t(5.0);
    let mut probe = world(&fx, 1);
    let t_i = t_e + LEAD_S;
    probe.advance_to(t_i).expect("sonde");
    let (moon, earth) = (id_of(&probe, "Moon"), id_of(&probe, "Earth"));
    let (m, e) = (
        probe.local_state_of(moon, t_i).expect("Lune"),
        probe.local_state_of(earth, t_i).expect("Terre"),
    );
    let toward_moon: [f64; 3] = std::array::from_fn(|k| m.position_m[k] - e.position_m[k]);
    let shot = Shot {
        target: moon,
        t_e,
        speed_m_per_s: THROUGH_EARTH_SPEED_M_PER_S,
        direction: toward_moon,
        impact_parameter: 0.0,
        azimuth_rad: 0.0,
        radius_m: 10.0,
        mass_kg: sphere_mass_kg(10.0, 3000.0),
        lead_s: LEAD_S,
    };
    assert_skipped_and_intact(&fx, &shot, &["touche d'abord"]);
}

/// État initial du projectile et issue d'un tir : `threads` fils, avance par tranches de `slice_s`.
fn trace(fx: &Fixture, shot: &Shot, threads: usize, slice_s: Option<f64>) -> (Vec<u64>, Outcome) {
    let mut w = world(fx, threads);
    let spawn = w
        .submit(kind("spawn-body"), shot.t_e, shot.payload())
        .expect("saisie");
    advance(&mut w, shot.t_e, slice_s);
    assert_eq!(w.event_status(spawn), Some(EventStatus::Applied));
    let created = local_bits(&w, SPAWNED);
    advance(&mut w, shot.t_i() + TAIL_S, slice_s);
    (created, outcome_of(&w, spawn))
}

#[test]
fn g2_the_aimed_state_and_the_impact_do_not_depend_on_threads_or_cadence() {
    let fx = Fixture::load();
    let shot = earth_shot(&fx, t(5.0));
    let reference = trace(&fx, &shot, 1, None);
    assert!(
        matches!(reference.1, Outcome::Impact { .. }),
        "{:?}",
        reference.1
    );
    for threads in [1, 2, 3, 6] {
        for slice in [None, Some(DAY_S), Some(0.37 * DAY_S), Some(3600.0)] {
            assert_eq!(
                trace(&fx, &shot, threads, slice),
                reference,
                "{threads} fils, tranches {slice:?}"
            );
        }
    }
    println!("G2 état de visée, t_c et hachage identiques : 4 nombres de fils x 4 cadences");
}

#[test]
fn g3_a_massive_projectile_above_the_ratio_is_applied_with_the_approximation_warning() {
    let fx = Fixture::load();
    let shot_of = |mass_kg: f64| {
        let w = world(&fx, 1);
        let moon = id_of(&w, "Moon");
        Shot {
            target: moon,
            t_e: t(5.0),
            speed_m_per_s: 2.0e4,
            direction: [0.0, 0.6, 0.8],
            impact_parameter: 0.3,
            azimuth_rad: 0.5,
            radius_m: 3.0e4,
            mass_kg,
            lead_s: LEAD_S,
        }
    };
    let run = |mass_kg: f64| {
        let shot = shot_of(mass_kg);
        let mut w = world(&fx, 2);
        let mut payload = shot.payload();
        payload["kind"] = json!("asteroid");
        let spawn = w
            .submit(kind("spawn-body"), shot.t_e, payload)
            .expect("saisie");
        let report = w.advance_to(shot.t_e).expect("avance");
        (w.event_status(spawn), warnings_of(&report, spawn))
    };
    // 1e20 kg : mu_p = 6,7e9 = 1,4e-3 mu_Lune > 1e-4 mu_Lune. 1e17 kg : 1,4e-6 mu_Lune.
    let (status, warnings) = run(1.0e20);
    println!("G3 1e20 kg : {status:?}, {warnings:?}");
    assert_eq!(status, Some(EventStatus::Applied));
    assert!(
        warnings
            .iter()
            .any(|k| k == "spawn-aim-massive-projectile-approximate")
    );
    let (status, warnings) = run(1.0e17);
    assert_eq!(status, Some(EventStatus::Applied));
    assert!(
        !warnings
            .iter()
            .any(|k| k == "spawn-aim-massive-projectile-approximate")
    );
}
