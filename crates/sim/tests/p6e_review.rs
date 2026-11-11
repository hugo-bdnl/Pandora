//! Corrections de la revue du sous-lot P6e1 et P6c1 côté propagateur : examens de Roche armés dans les snapshots (M4)
//! et propriétés de contact appliquées à l'instant de l'événement (M2).
//!
//! | Test | Critère |
//! |---|---|
//! | m4 `m4_*` | g9 avec un snapshot puis `restore` ou `rewind_to` entre l'armement et la production de l'anneau : une entrée à `t_e`, comme sans snapshot |
//! | m2 `m2_*` | propriétés posées à `t_e` < temps validé : contact calculé avec le nouveau rayon, trajectoires égales bit à bit à celles d'un témoin sans propriétés, rejeu identique |
//!
//! Valeurs : celles de `p6e_tidal.rs` (GM Terre 3,986 004 355 07e14 m^3/s^2, rayon 6371,0084 km, DE440 / constantes.md)
//! et celles de `p6b_support` (GM Lune 4,902 800 118e12 m^3/s^2, rayon 1737,4 km).

mod common;
mod p3_harness;
mod p6b_support;

use p6b_support::*;
use pandora_sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2;
use pandora_sim::testmass::{TestMassField, TestMassProps};
use pandora_sim::tidal::fluid_roche_limit_m;
use pandora_sim::{TestMassPropagator, TestMassSnapshot};

const EARTH_GM: f64 = 3.986_004_355_07e14;
const EARTH_RADIUS_M: f64 = 6.371_008_4e6;
const PARTICLE_RADIUS_M: f64 = 1.0e3;
const PARTICLE_DENSITY_KG_PER_M3: f64 = 3000.0;

fn particle_mu() -> f64 {
    let mass_kg = 4.0 / 3.0
        * std::f64::consts::PI
        * (PARTICLE_RADIUS_M * PARTICLE_RADIUS_M * PARTICLE_RADIUS_M)
        * PARTICLE_DENSITY_KG_PER_M3;
    GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * mass_kg
}

fn earth() -> Body {
    Body {
        gm: EARTH_GM,
        radius_m: EARTH_RADIUS_M,
        position_m: [0.0; 3],
    }
}

/// Scène de g9 jusqu'à l'armement : une particule en orbite circulaire à 1,5 `a_fluide` de la Terre, GM de la Terre
/// multiplié par 8 à `t_e` (champ reconstruit, anneau vide), examen armé sur le corps 0. Rend le propagateur et `t_e`.
fn armed_scene() -> (TestMassPropagator, f64) {
    let a = fluid_roche_limit_m(PARTICLE_RADIUS_M, EARTH_GM, particle_mu());
    let r = 1.5 * a;
    let circular = (EARTH_GM / r).sqrt();
    let particle = Particle {
        x: [r, 0.0, 0.0],
        v: [0.0, circular, 0.0],
        props: TestMassProps {
            radius_m: PARTICLE_RADIUS_M,
            gm_m3_per_s2: particle_mu(),
        },
    };
    let mut prop = propagator(&[earth()], Some(0), &[particle], 1);
    prop.advance_validated_to(BLOCK_S).expect("bloc");
    let t_e = prop.validated_time_tdb_s();
    prop.reanchor(t_e).expect("ré-ancrage");
    let bigger = TestMassField {
        gm_m3_per_s2: vec![8.0 * EARTH_GM],
        radius_m: vec![EARTH_RADIUS_M],
        primary: Some(0),
        solar_1pn: false,
    };
    prop.rebuild_for_field(bigger, BLOCK_S).expect("champ");
    prop.arm_tidal_check(t_e, None, Some(&[0]))
        .expect("armement");
    assert!(prop.tidal_entries().is_empty(), "anneau vide : en attente");
    (prop, t_e)
}

fn feed_ring_and_examine(prop: &mut TestMassPropagator, t_e: f64) {
    let body = Body {
        gm: 8.0 * EARTH_GM,
        ..earth()
    };
    for k in 1..RING_STEPS {
        prop.push_polynomial(&ring_polynomial(&[body], k))
            .expect("anneau");
    }
    prop.propagate_exact_to(t_e).expect("examen à l'instant");
}

#[test]
fn m4_the_armed_check_survives_a_snapshot_and_a_restore() {
    let (mut prop, t_e) = armed_scene();
    let snapshot: TestMassSnapshot = prop.snapshot();
    prop.restore(&snapshot);
    feed_ring_and_examine(&mut prop, t_e);
    let entries = prop.tidal_entries();
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(entries[0].t_tdb_s, t_e);
}

#[test]
fn m4_the_armed_check_survives_a_snapshot_and_a_rewind() {
    let (mut prop, t_e) = armed_scene();
    let snapshot = prop.snapshot();
    prop.rewind_to(&snapshot);
    feed_ring_and_examine(&mut prop, t_e);
    let entries = prop.tidal_entries();
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(entries[0].t_tdb_s, t_e);
}

// ---------------------------------------------------------------------------------------------------------
// m2

fn graze_population(radius_m: f64) -> Vec<Particle> {
    let (x0, v0) = inbound(2.0e8, 2.5e6, 20.0e3);
    let (x1, v1) = inbound(2.0e8, 9.0e6, 20.0e3);
    let hit = TestMassProps {
        radius_m,
        gm_m3_per_s2: 0.0,
    };
    vec![
        Particle {
            x: x0,
            v: v0,
            props: hit,
        },
        Particle {
            x: x1,
            v: v1,
            props: TestMassProps::default(),
        },
    ]
}

#[test]
fn m2_props_posed_at_t_e_before_the_validated_time_equal_props_posed_at_the_start() {
    let bodies = [moon_at_origin()];
    let hit = TestMassProps {
        radius_m: 1.5e6,
        gm_m3_per_s2: 0.0,
    };
    // Référence : propriétés dès le début. Témoin : aucune propriété.
    let mut reference = propagator(&bodies, None, &graze_population(1.5e6), 1);
    reference.advance_validated_to(BLOCK_S).expect("bloc");
    let mut witness = propagator(&bodies, None, &graze_population(0.0), 1);
    witness.advance_validated_to(BLOCK_S).expect("bloc");
    assert_eq!(reference.contacts().len(), 1);
    assert!(witness.contacts().is_empty());
    // Posées à t_e = 1000 s dans le bloc déjà validé.
    let t_e = 1000.0;
    let mut late = propagator(&bodies, None, &graze_population(0.0), 1);
    late.advance_validated_to(BLOCK_S).expect("bloc");
    late.set_particle_props_at(0, t_e, hit).expect("propriétés");
    late.set_particle_props_at(
        1,
        t_e,
        TestMassProps {
            radius_m: 10.0,
            gm_m3_per_s2: 0.0,
        },
    )
    .expect("propriétés");
    let ((late_contacts, late_states), (ref_contacts, ref_states), (_, witness_states)) =
        (outcome(&late), outcome(&reference), outcome(&witness));
    assert_eq!(late_contacts, ref_contacts);
    assert_eq!(late_states[0], ref_states[0], "contact : même état gelé");
    assert_eq!(
        late_states[1], witness_states[1],
        "sans contact : bits du témoin"
    );
    // Rejeu : snapshot du bloc (événements compris), propagateur neuf, même résultat.
    let snapshot = late.snapshot_at(t_e).expect("snapshot");
    let mut replayed = propagator(&bodies, None, &graze_population(0.0), 1);
    replayed.restore(&snapshot);
    fill_ring(&mut replayed, &bodies);
    replayed.propagate_exact_to(BLOCK_S).expect("rejeu");
    assert_eq!(outcome(&replayed), outcome(&late));
    // rewind_to sur le propagateur vivant.
    late.rewind_to(&snapshot);
    late.propagate_exact_to(BLOCK_S).expect("re-propagation");
    assert_eq!(outcome(&late), outcome(&replayed));
    // Avant t_e ou après le temps validé : refusé.
    assert!(late.set_particle_props_at(0, 2.0 * BLOCK_S, hit).is_err());
}
