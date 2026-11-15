//! Lot P6b, suite : non-régression (b8), propriétés et drapeau de contact (b10), débit (b11). Voir `p6b_contacts.rs`
//! pour la table complète des critères et les valeurs de référence.
//!
//! | Test | Critère |
//! |---|---|
//! | b8 `b8_*` | scène `bench` sans limiteur : hachage et nombre de pas de CA-23 ; scène R1 avec limiteur sur 10 ans : identique au sans-limiteur |
//! | b10 `b10_*` | propriétés et drapeau de contact : `snapshot_at`, `restore`, `rewind_to`, rejeu d'événements, `span_start_snapshot`, `reanchor`, `rebuild_for_field` |
//!
//! b11 (débit de 10^4 masses-tests, 1 an, 1 et 6 fils, avant et après) : mesure `cost_per_simulated_year` de
//! `p3_testmass_perf.rs` (`#[ignore]`, release), lancée sur le commit d'avant P6b puis sur celui-ci ;
//! résultats dans `measurements/p6/p6b-throughput.md`.

mod common;
mod p3_harness;
mod p6b_support;

use p6b_support::*;
use pandora_sim::constants::JULIAN_YEAR_S;
use pandora_sim::testmass::TestMassProps;
use pandora_sim::{ForceKernel, ForceModel, Ias15, Ias15Config, Integrator};

// b8

const BENCH_10Y_SHA256: &str = "fbee5e40c0ba0c514e1382747748cc144411675a3c7e42ff96c0f11af08bd577";
const BENCH_10Y_STEPS: u64 = 2869;

fn integrate(
    scene: &common::Scene,
    kernel: ForceKernel,
    limiter: bool,
    years: f64,
) -> (String, u64) {
    let mut it = Ias15::new(Ias15Config {
        encounter_limiter: limiter,
        ..Ias15Config::default()
    })
    .expect("configuration");
    it.reset(
        &scene.state,
        ForceModel {
            kernel,
            solar_1pn: true,
        },
    )
    .expect("reset");
    it.advance_past(scene.epoch_tdb_s + years * JULIAN_YEAR_S)
        .expect("avance");
    (common::hash_hex(&it.state()), it.accepted_step_count())
}

#[test]
fn b8_the_bench_scene_without_the_limiter_keeps_the_ca23_hash_and_step_count() {
    // measurements/ca23/summary.md : per-target, 1 fil, eps 1e-9, 1PN, 10 ans.
    let (sha, steps) = integrate(&common::bench_scene(), ForceKernel::PerTarget, false, 10.0);
    assert_eq!((sha.as_str(), steps), (BENCH_10Y_SHA256, BENCH_10Y_STEPS));
}

#[test]
fn b8_the_limiter_changes_nothing_on_the_14_body_scene_over_10_years() {
    let scene = common::r1_scene();
    let off = integrate(&scene, ForceKernel::Pairwise, false, 10.0);
    let on = integrate(&scene, ForceKernel::Pairwise, true, 10.0);
    assert_eq!(on, off);
}

// ---------------------------------------------------------------------------------------------------------
// b10

fn props(radius_m: f64, gm: f64) -> TestMassProps {
    TestMassProps {
        radius_m,
        gm_m3_per_s2: gm,
    }
}

/// Population : une particule qui touche la Lune dans le bloc 1, une qui passe, deux avec des propriétés.
fn b10_population() -> Vec<Particle> {
    let speed = 20.0e3;
    let r_cap = capture_radius_m(MOON_GM, MOON_RADIUS_M, speed);
    let (x0, v0) = inbound(2.0e8, 0.2 * r_cap, speed);
    let (x1, v1) = inbound(2.0e8, 3.0 * r_cap, speed);
    vec![
        Particle {
            x: x0,
            v: v0,
            props: props(10.0, 1.0e3),
        },
        Particle {
            x: x1,
            v: v1,
            props: props(0.0, 5.0e3),
        },
        Particle {
            x: [4.0e8, 1.0e8, 0.0],
            v: [-1.0e3, 0.0, 0.0],
            props: TestMassProps::default(),
        },
    ]
}

#[test]
fn b10_properties_and_contact_flags_survive_snapshot_restore_rewind_and_event_replay() {
    let bodies = [moon_at_origin()];
    let mut live = propagator(&bodies, None, &b10_population(), 1);
    live.advance_validated_to(BLOCK_S).expect("bloc 1");
    live.advance_validated_to(2.0 * BLOCK_S).expect("bloc 2");
    assert_eq!(live.contacts().len(), 1);
    // Événements du bloc 2 : ajout avec propriétés, changement de propriétés.
    let t_e = 1.5 * BLOCK_S;
    live.add_particle_with(
        t_e,
        [3.0e8, 2.0e7, 0.0],
        [-500.0, 0.0, 0.0],
        props(7.0, 3.0e3),
    )
    .expect("ajout");
    live.set_particle_props(1, props(42.0, 9.0e3))
        .expect("propriétés");
    let final_outcome = outcome(&live);
    let final_props: Vec<_> = (0..live.len()).map(|i| live.particle_props(i)).collect();
    assert_eq!(final_props[1], props(42.0, 9.0e3));
    assert_eq!(final_props[3], props(7.0, 3.0e3));

    // snapshot_at + restore dans un propagateur neuf : l'état de début de bloc et les événements rejoués.
    let snapshot = live.snapshot_at(t_e).expect("snapshot");
    let mut restored = propagator(&bodies, None, &b10_population(), 1);
    restored.restore(&snapshot);
    fill_ring(&mut restored, &bodies);
    restored.propagate_exact_to(2.0 * BLOCK_S).expect("rejeu");
    assert_eq!(outcome(&restored), final_outcome);
    assert_eq!(
        (0..restored.len())
            .map(|i| restored.particle_props(i))
            .collect::<Vec<_>>(),
        final_props
    );

    // rewind_to sur le propagateur vivant : mêmes bits après re-propagation.
    live.rewind_to(&snapshot);
    live.propagate_exact_to(2.0 * BLOCK_S)
        .expect("re-propagation");
    assert_eq!(outcome(&live), final_outcome);

    // span_start_snapshot : à la fin du dernier bloc, c'est le début de ce bloc (snapshot_at rendrait l'état présent).
    let by_end = live
        .span_start_snapshot(2.0 * BLOCK_S)
        .expect("début du span");
    assert_eq!(by_end.time_tdb_s(), BLOCK_S);
    let inside = live.span_start_snapshot(t_e).expect("début du span");
    assert_eq!(inside.time_tdb_s(), BLOCK_S);
    assert!(live.span_start_snapshot(3.0 * BLOCK_S).is_err());
}

#[test]
fn b10_the_contact_flag_is_cleared_and_properties_kept_by_rebuild_for_field() {
    use pandora_sim::testmass::TestMassField;
    let bodies = [moon_at_origin()];
    let mut prop = propagator(&bodies, None, &b10_population(), 1);
    prop.advance_validated_to(BLOCK_S).expect("bloc");
    assert_eq!(prop.contacts().len(), 1);
    let contact_before = prop.contacts()[0];
    prop.reanchor(BLOCK_S).expect("ré-ancrage");
    // La date absolue du contact est la même après le ré-ancrage de la grille (à l'arrondi de `t_g + t_rel` près :
    // quelques ulp de 3e6 s, bien sous CONTACT_TIME_TOLERANCE_S).
    let c = prop.contacts()[0];
    assert!(c.t_tdb_s < BLOCK_S);
    assert!(
        (c.t_tdb_s - contact_before.t_tdb_s).abs() <= 1.0e-9,
        "{} contre {}",
        c.t_tdb_s,
        contact_before.t_tdb_s
    );
    assert_eq!(
        (c.body, c.particle),
        (contact_before.body, contact_before.particle)
    );
    let field = TestMassField {
        gm_m3_per_s2: vec![MOON_GM],
        radius_m: vec![MOON_RADIUS_M],
        primary: None,
        solar_1pn: false,
    };
    prop.rebuild_for_field(field, BLOCK_S)
        .expect("reconstruction");
    assert!(prop.contacts().is_empty());
    assert_eq!(prop.particle_props(0), props(10.0, 1.0e3));
}

#[test]
fn m1_a_frozen_particle_refuses_a_backward_propagation_to_before_its_contact() {
    let bodies = [moon_at_origin()];
    let mut prop = propagator(&bodies, None, &b10_population(), 1);
    prop.advance_validated_to(BLOCK_S).expect("bloc");
    let c = prop.contacts()[0];
    let state_before = outcome(&prop);
    // Reculer avant le contact : erreur typée, rien n'est modifié.
    let err = prop
        .propagate_back_to(c.t_tdb_s - 100.0)
        .expect_err("recul avant le contact");
    assert!(matches!(err, pandora_sim::SimError::Invalid(_)), "{err:?}");
    assert_eq!(outcome(&prop), state_before);
    assert_eq!(prop.validated_time_tdb_s(), BLOCK_S);
    // Reculer sans passer avant le contact reste permis : la particule gelée est inchangée.
    prop.propagate_back_to(c.t_tdb_s + 100.0)
        .expect("recul après le contact");
    assert_eq!(prop.contacts(), vec![c]);
}
