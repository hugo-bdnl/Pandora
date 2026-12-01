//! Lot P5d, étape S3 (plan-p5d.md § S3 ; ADR-0013 points 3 à 5, ADR-0021, ADR-0022 ; ENF-22, CA-51 volet événement) :
//! l'événement `set-fidelity` appliqué par le monde, à l'instant exact, journalisé, rejouable, annulable.
//!
//! | Test | Critère (plan § S3) |
//! |---|---|
//! | `c1_fictitious_system_jumps_are_zero_toward_nbody_and_within_a_metre_toward_analytic` | 1 (CA-51, ENF-22) |
//! | `c1_the_solar_stand_in_is_bit_identical_with_or_without_the_fictitious_event` | 1 (indépendance des régions) |
//! | `c2_the_solar_region_jumps_at_most_tol_41_and_returns_bit_for_bit_from_frozen` | 2 (TOL-41, recopie, champ cohérent) |
//! | `c3_cancel_of_each_transition_gives_the_reference_hash_at_1_2_3_and_6_threads` | 3 (EF-15, ADR-0021 preuves 1, 3, 11) |
//! | `c3_rewind_and_replay_gives_the_direct_hash_at_1_2_3_and_6_threads` | 3 (trois allers-retours) |
//! | `c4_the_level_is_published_from_te_and_the_old_one_before` | 4 (`FrameState::fidelity_by_region`, `regions()`) |
//! | `c5_a_new_region_is_readable_only_from_te` | 5 (`earliest_readable_tdb_s`) |
//! | `c6_a_confirmed_jump_after_a_level_change_is_the_single_constructor_world` | 6 (ADR-0020, D57) |
//! | `c7_two_ten_year_runs_with_level_changes_rewind_and_cancel_have_the_same_hash` | 7 (ENF-08) |
//!
//! Critères 8 et 9, région reconstruite et rapport : `p5d_fidelity_refusals.rs`.

mod p5a_common;
mod p5d_fidelity_common;
mod support;

use p5a_common::{Fixture, advance_sliced, anchor_only, default_policy, t, t0, tm_ids};
use p5d_fidelity_common::*;
use pandora_events::EventLog;
use pandora_model::{EventId, Fidelity, RegionId, StateVector};
use pandora_sim::elements_from_state;
use pandora_world::EventStatus;
use pandora_world::region::RegionPropagator;
use std::time::Instant;

// ---------------------------------------------------------------------------------------------------- critère 1

#[test]
fn c1_fictitious_system_jumps_are_zero_toward_nbody_and_within_a_metre_toward_analytic() {
    let (solar, fict) = (solar_like(), fictitious());
    let t_e = 3.0e6;
    // Analytique -> N-corps : recopie, saut nul bit à bit.
    let mut reference = world_of(&[(&solar, Fidelity::NBody), (&fict, Fidelity::Analytic)], 2);
    let mut w = world_of(&[(&solar, Fidelity::NBody), (&fict, Fidelity::Analytic)], 2);
    let e = submit_level(&mut w, 1, Fidelity::NBody, t_e);
    reference.advance_to(t_e).unwrap();
    w.advance_to(t_e).unwrap();
    assert_eq!(status(&w, e), EventStatus::Applied);
    assert_eq!(w.regions()[1].fidelity, Fidelity::NBody);
    assert_eq!(w.time_tdb_s(), t_e);
    for body in &fict.bodies {
        let (before, after) = (
            reference.local_state_of(body.id, t_e).unwrap(),
            w.local_state_of(body.id, t_e).unwrap(),
        );
        assert_eq!(bits(&before), bits(&after), "objet {}", body.id.0);
    }
    // N-corps -> analytique : saut <= 1 m (ENF-22), contre la coupe exacte d'une région identique.
    let mut standalone = standalone_nbody(&build_of(&fict));
    standalone.advance_to(t_e).unwrap();
    let exact = standalone.exact_states_at(t_e).unwrap();
    let mut w = world_of(&[(&solar, Fidelity::NBody), (&fict, Fidelity::NBody)], 2);
    let e = submit_level(&mut w, 1, Fidelity::Analytic, t_e);
    w.advance_to(t_e).unwrap();
    assert_eq!(status(&w, e), EventStatus::Applied);
    let mut worst = 0.0_f64;
    for (body, exact) in fict.bodies.iter().zip(&exact) {
        let after = w.local_state_of(body.id, t_e).unwrap();
        for k in 0..3 {
            worst = worst.max((after.position_m[k] - exact.position_m[k]).abs());
        }
    }
    println!(
        "CA-51 : saut N-corps -> analytique du système fictif : {worst:e} m (ENF-22 : <= 1 m)"
    );
    assert!(worst <= ENF_22_JUMP_M, "saut {worst} m");
}

#[test]
fn c1_the_solar_stand_in_is_bit_identical_with_or_without_the_fictitious_event() {
    let (solar, fict) = (solar_like(), fictitious());
    for (from, to) in [
        (Fidelity::NBody, Fidelity::Analytic),
        (Fidelity::NBody, Fidelity::Frozen),
        (Fidelity::Analytic, Fidelity::NBody),
        (Fidelity::Frozen, Fidelity::NBody),
        (Fidelity::Analytic, Fidelity::Frozen),
    ] {
        let mut without = world_of(&[(&solar, Fidelity::NBody), (&fict, from)], 2);
        let mut with = world_of(&[(&solar, Fidelity::NBody), (&fict, from)], 2);
        submit_level(&mut with, 1, to, 3.0e6);
        for at in [2.0e6, 3.0e6, 9.0e6] {
            without.advance_to(at).unwrap();
            with.advance_to(at).unwrap();
            assert_eq!(
                without.region_hash(RegionId(0)),
                with.region_hash(RegionId(0)),
                "{from:?} -> {to:?} à {at}"
            );
            for body in &solar.bodies {
                let (a, b) = (
                    without.local_state_of(body.id, at).unwrap(),
                    with.local_state_of(body.id, at).unwrap(),
                );
                assert_eq!(
                    bits(&a),
                    bits(&b),
                    "{from:?} -> {to:?}, objet {}",
                    body.id.0
                );
            }
        }
        assert_ne!(
            without.state_hash(),
            with.state_hash(),
            "{from:?} -> {to:?} : la région fictive change"
        );
        assert_eq!(with.regions()[1].fidelity, to);
    }
}

// ---------------------------------------------------------------------------------------------------- critère 2

#[test]
fn c2_the_solar_region_jumps_at_most_tol_41_and_returns_bit_for_bit_from_frozen() {
    // 26 corps (lot 1d d'E1.2) : le niveau analytique d'un membre est celui de § 8 (primaire d'une lune = sa planète).
    let fx = Fixture::load();
    let mut w = real_world(&fx, 2, default_policy());
    let (t_analytic, t_frozen, t_nbody) = (t(40.0), t(60.0), t(80.0));
    let (e1, e2, e3) = (
        submit_level(&mut w, 0, Fidelity::Analytic, t_analytic),
        submit_level(&mut w, 0, Fidelity::Frozen, t_frozen),
        submit_level(&mut w, 0, Fidelity::NBody, t_nbody),
    );
    // Référence : un monde identique dont la région est figée à `t_e` (le figé est la recopie des états EXACTS de la coupe à
    // `t_e`, les mêmes que ceux dont naît la région analytique : même coupe, même trajectoire).
    let init_build = p5a_common::region_build(&fx, t0());
    let mut reference = real_world(&fx, 2, default_policy());
    submit_level(&mut reference, 0, Fidelity::Frozen, t_analytic);
    reference.advance_to(t_analytic).unwrap();
    let exact: Vec<StateVector> = init_build
        .bodies
        .iter()
        .map(|b| reference.local_state_of(b.id, t_analytic).unwrap())
        .collect();
    // N-corps -> analytique : saut de chaque objet <= TOL-41 (TOL-73 (b) pour un membre de système).
    let report = w.advance_to(t_analytic).unwrap();
    assert_eq!(status(&w, e1), EventStatus::Applied, "{:?}", report.skipped);
    assert_eq!(w.regions()[0].fidelity, Fidelity::Analytic);
    let primary = &exact[0];
    let gm: Vec<f64> = init_build.bodies.iter().map(|b| b.gm_m3_per_s2).collect();
    let (mut worst_ratio, mut worst_dv, mut worst_primary_dv) = (0.0_f64, 0.0_f64, 0.0_f64);
    for (i, body) in init_build.bodies.iter().enumerate() {
        let after = w.local_state_of(body.id, t_analytic).unwrap();
        let before = exact[i];
        if i == 0 {
            // Le primaire garde sa position ; sa vitesse devient celle du barycentre de la région (reflet ignoré).
            assert_eq!(bits(&after)[..3], bits(&before)[..3], "primaire : position");
            worst_primary_dv = norm(sub(after.velocity_m_per_s, before.velocity_m_per_s));
            continue;
        }
        let after_primary = w
            .local_state_of(init_build.bodies[0].id, t_analytic)
            .unwrap();
        let rel_v = sub(before.velocity_m_per_s, primary.velocity_m_per_s);
        let el = |parent: &StateVector, mu: f64| {
            elements_from_state(
                sub(before.position_m, parent.position_m),
                sub(before.velocity_m_per_s, parent.velocity_m_per_s),
                mu,
                t_analytic,
            )
            .expect("orbite liée")
        };
        let bound = match fx.ds.systems.iter().find_map(|s| {
            let k = s.members.iter().position(|m| *m == body.id);
            (s.planet == body.id || k.is_some()).then_some((s, k))
        }) {
            None => {
                let e = el(primary, gm[0] + body.gm_m3_per_s2);
                tol_41_m(e.a_m, e.e)
            }
            Some((system, moon)) => {
                // Membre d'un système (physique § 8) : la conique du barycentre autour du Soleil, plus pour une lune la conique
                // planétocentrique, plus l'arrondi des additions `r_B + rho_P + d` de la lecture absolue (<= 4 ulp de |r|).
                let index = |id| init_build.bodies.iter().position(|b| b.id == id).unwrap();
                let members: Vec<usize> = std::iter::once(index(system.planet))
                    .chain(system.members.iter().map(|m| index(*m)))
                    .collect();
                let mu_s: f64 = members.iter().map(|k| gm[*k]).sum();
                let centre = |c: usize, velocity: bool| {
                    members
                        .iter()
                        .map(|k| {
                            gm[*k]
                                * if velocity {
                                    exact[*k].velocity_m_per_s[c]
                                } else {
                                    exact[*k].position_m[c]
                                }
                        })
                        .sum::<f64>()
                        / mu_s
                };
                let b = StateVector {
                    position_m: [0, 1, 2].map(|c| centre(c, false)),
                    velocity_m_per_s: [0, 1, 2].map(|c| centre(c, true)),
                };
                let e_b = elements_from_state(
                    sub(b.position_m, primary.position_m),
                    sub(b.velocity_m_per_s, primary.velocity_m_per_s),
                    gm[0] + mu_s,
                    t_analytic,
                )
                .expect("barycentre lié");
                let mut bound = tol_41_m(e_b.a_m, e_b.e) + 4.0 * ulp(norm(before.position_m));
                if let Some(k) = moon {
                    let planet = &exact[members[0]];
                    let e_m = elements_from_state(
                        sub(before.position_m, planet.position_m),
                        sub(before.velocity_m_per_s, planet.velocity_m_per_s),
                        gm[members[0]] + gm[members[k + 1]],
                        t_analytic,
                    )
                    .expect("lune liée");
                    bound += tol_41_m(e_m.a_m, e_m.e);
                }
                bound
            }
        };
        let dr = norm(sub(after.position_m, before.position_m));
        assert!(
            dr <= bound,
            "objet {} : {dr:e} m > TOL-41 {bound:e} m",
            body.id.0
        );
        worst_ratio = worst_ratio.max(dr / bound);
        let dv = norm(sub(
            sub(after.velocity_m_per_s, after_primary.velocity_m_per_s),
            rel_v,
        )) / norm(rel_v);
        assert!(dv <= 1.0e-9, "objet {} : |dv|/|v| = {dv:e}", body.id.0);
        worst_dv = worst_dv.max(dv);
    }
    println!(
        "région solaire à 26 corps, N-corps -> analytique : pire |dr| / borne TOL-41 = {worst_ratio:.3}, pire |dv|/|v| relatif =          {worst_dv:.2e}, vitesse du primaire ramenée au barycentre : {worst_primary_dv:.2} m/s (reflet ignoré, documenté)"
    );
    // Analytique -> figé : recopie exacte de l'état à `t_e`.
    let analytic_states: Vec<StateVector> = init_build
        .bodies
        .iter()
        .map(|b| w.local_state_of(b.id, t_frozen).unwrap())
        .collect();
    w.advance_to(t_frozen).unwrap();
    assert_eq!(status(&w, e2), EventStatus::Applied);
    assert_eq!(w.regions()[0].fidelity, Fidelity::Frozen);
    for (b, expected) in init_build.bodies.iter().zip(&analytic_states) {
        let got = w.local_state_of(b.id, t_frozen).unwrap();
        assert_eq!(
            bits(&got),
            bits(expected),
            "analytique -> figé, objet {}",
            b.id.0
        );
    }
    // Figé -> N-corps : recopie, champ cohérent. Un corps hors système est repris bit à bit ; un membre de système (lot 1d : la
    // région renaît en sous-systèmes, état `r_B + rho` avec `rho = r - r_B`) à quelques ulp près (TOL-69 : une soustraction et
    // une addition arrondies, bornées ici à 4 ulp de `|r|` et de `|v|` augmentées de celles du barycentre).
    let frozen_states: Vec<StateVector> = init_build
        .bodies
        .iter()
        .map(|b| w.local_state_of(b.id, t(70.0)).unwrap())
        .collect();
    w.advance_to(t_nbody).unwrap();
    assert_eq!(status(&w, e3), EventStatus::Applied);
    assert_eq!(w.regions()[0].fidelity, Fidelity::NBody);
    assert_eq!(
        w.live_subsystems(RegionId(0)),
        Some(
            fx.ds
                .systems
                .iter()
                .filter(|s| !s.members.is_empty())
                .count()
        ),
        "les systèmes sont reformés à la naissance de la région N-corps"
    );
    let mut worst_ulps = 0.0_f64;
    for (b, expected) in init_build.bodies.iter().zip(&frozen_states) {
        let got = w.local_state_of(b.id, t_nbody).unwrap();
        let in_system = fx
            .ds
            .systems
            .iter()
            .any(|s| !s.members.is_empty() && (s.planet == b.id || s.members.contains(&b.id)));
        if !in_system {
            assert_eq!(
                bits(&got),
                bits(expected),
                "figé -> N-corps, objet {}",
                b.id.0
            );
            continue;
        }
        let (dr, dv) = (
            norm(sub(got.position_m, expected.position_m)),
            norm(sub(got.velocity_m_per_s, expected.velocity_m_per_s)),
        );
        let (ur, uv) = (
            ulp(norm(expected.position_m)),
            ulp(norm(expected.velocity_m_per_s)),
        );
        worst_ulps = worst_ulps.max(dr / ur).max(dv / uv);
        assert!(
            dr <= 8.0 * ur,
            "figé -> N-corps, objet {} : {dr:e} m = {} ulp",
            b.id.0,
            dr / ur
        );
        assert!(
            dv <= 8.0 * uv,
            "figé -> N-corps, objet {} : {dv:e} m/s = {} ulp",
            b.id.0,
            dv / uv
        );
    }
    println!("figé -> N-corps : pire écart d'un membre de système {worst_ulps:.2} ulp");
    w.check_field_consistency().unwrap();
    // Le monde continue : les masses-tests bougent de nouveau.
    let tm = tm_ids(&w)[0];
    let before = w.local_state_of(tm, t_nbody).unwrap();
    w.advance_to(t(120.0)).unwrap();
    assert_ne!(
        bits(&w.local_state_of(tm, t(120.0)).unwrap()),
        bits(&before)
    );
    w.check_field_consistency().unwrap();
}

// ---------------------------------------------------------------------------------------------------- critère 3

#[test]
fn c3_cancel_of_each_transition_gives_the_reference_hash_at_1_2_3_and_6_threads() {
    // 26 corps (lot 1d d'E1.2) : le niveau analytique d'un membre est celui de § 8 (primaire d'une lune = sa planète).
    let fx = Fixture::load();
    let mut direct_hash = None;
    for threads in [1, 2, 3, 6] {
        let mut direct = real_world(&fx, threads, default_policy());
        three_transitions(&mut direct);
        direct.advance_to(t(100.0)).unwrap();
        // Les hachages ne dépendent pas du nombre de fils (D5).
        let digest = direct.state_hash();
        assert_eq!(*direct_hash.get_or_insert(digest), digest, "{threads} fils");
        for (policy_name, policy) in [("défaut", default_policy()), ("ancre seule", anchor_only())]
        {
            for victim in 0..3 {
                let mut w = real_world(&fx, threads, policy);
                let ids = three_transitions(&mut w);
                w.advance_to(t(100.0)).unwrap();
                assert!(
                    ids.iter().all(|e| status(&w, *e) == EventStatus::Applied),
                    "les trois transitions sont appliquées"
                );
                // Référence : monde neuf, même journal privé de l'événement annulé (mêmes enveloppes).
                let log: EventLog = w.event_log().without(ids[victim]);
                let mut reference = real_world(&fx, threads, default_policy())
                    .with_event_log(log)
                    .expect("journal de référence");
                reference.advance_to(t(100.0)).unwrap();
                w.cancel(ids[victim]).unwrap();
                assert_eq!(
                    w.state_hash(),
                    reference.state_hash(),
                    "{threads} fils, {policy_name}, annulation de la transition {victim}"
                );
                assert_eq!(w.event_log(), reference.event_log());
                w.check_field_consistency().unwrap();
            }
        }
        // Une seule transition annulée = monde qui n'a jamais eu l'événement.
        for level in [Fidelity::Analytic, Fidelity::Frozen] {
            let mut w = real_world(&fx, threads, default_policy());
            let e = submit_level(&mut w, 0, level, t(40.0));
            w.advance_to(t(90.0)).unwrap();
            assert_eq!(w.regions()[0].fidelity, level);
            w.cancel(e).unwrap();
            let mut plain = real_world(&fx, threads, default_policy());
            plain.advance_to(t(90.0)).unwrap();
            assert_eq!(
                w.state_hash(),
                plain.state_hash(),
                "{threads} fils : {level:?} annulé = jamais eu lieu"
            );
            assert_eq!(w.regions()[0].fidelity, Fidelity::NBody);
            w.check_field_consistency().unwrap();
        }
    }
}

#[test]
fn c3_rewind_and_replay_gives_the_direct_hash_at_1_2_3_and_6_threads() {
    // 26 corps (lot 1d d'E1.2) : le niveau analytique d'un membre est celui de § 8 (primaire d'une lune = sa planète).
    let fx = Fixture::load();
    for threads in [1, 2, 3, 6] {
        let mut w = real_world(&fx, threads, default_policy());
        three_transitions(&mut w);
        advance_sliced(&mut w, t(100.0), 8.0, 0.05);
        let direct = w.state_hash();
        // Trois allers-retours : avant la première transition, entre deux, après la deuxième, puis à `t_e` exact.
        for back in [30.0, 50.0, 70.0, 40.0, 60.0, 80.0] {
            w.rewind_to(t(back)).unwrap();
            w.check_field_consistency().unwrap();
            let expected = [
                (30.0, Fidelity::NBody),
                (40.0, Fidelity::Analytic),
                (50.0, Fidelity::Analytic),
                (60.0, Fidelity::Frozen),
                (70.0, Fidelity::Frozen),
                (80.0, Fidelity::NBody),
            ]
            .into_iter()
            .find(|(d, _)| *d == back)
            .map(|(_, l)| l)
            .unwrap();
            assert_eq!(
                w.regions()[0].fidelity,
                expected,
                "{threads} fils : niveau à +{back} j (l'état à t_e est APRÈS l'événement)"
            );
            w.advance_to(t(100.0)).unwrap();
            assert_eq!(
                w.state_hash(),
                direct,
                "{threads} fils : retour à +{back} j puis rejeu"
            );
        }
    }
}

// ---------------------------------------------------------------------------------------------------- critère 4

#[test]
fn c4_the_level_is_published_from_te_and_the_old_one_before() {
    let (solar, fict) = (solar_like(), fictitious());
    let mut w = world_of(&[(&solar, Fidelity::NBody), (&fict, Fidelity::NBody)], 2);
    let t_e = 3.0e6;
    submit_level(&mut w, 1, Fidelity::Analytic, t_e);
    let mut frame = empty_frame();
    for (at, expected) in [(1.0e6, Fidelity::NBody), (2.999e6, Fidelity::NBody)] {
        w.advance_to(at).unwrap();
        w.publish(at, &mut frame).unwrap();
        assert_eq!(
            frame.fidelity_by_region,
            [(RegionId(0), Fidelity::NBody), (RegionId(1), expected)],
            "avant t_e, à {at}"
        );
        assert_eq!(w.regions()[1].fidelity, expected);
    }
    w.advance_to(t_e).unwrap();
    w.publish(t_e, &mut frame).unwrap();
    assert_eq!(
        frame.fidelity_by_region,
        [
            (RegionId(0), Fidelity::NBody),
            (RegionId(1), Fidelity::Analytic)
        ],
        "dès t_e"
    );
    assert_eq!(w.regions()[1].fidelity, Fidelity::Analytic);
    // Rewind avant l'événement : l'ancien niveau est de nouveau celui du monde.
    w.rewind_to(2.0e6).unwrap();
    assert_eq!(w.regions()[1].fidelity, Fidelity::NBody);
    w.publish(2.0e6, &mut frame).unwrap();
    assert_eq!(frame.fidelity_by_region[1], (RegionId(1), Fidelity::NBody));
}

// ---------------------------------------------------------------------------------------------------- critère 5

#[test]
fn c5_a_new_region_is_readable_only_from_te() {
    let fict = fictitious();
    for from in [Fidelity::NBody, Fidelity::Analytic, Fidelity::Frozen] {
        for to in [Fidelity::NBody, Fidelity::Analytic, Fidelity::Frozen]
            .into_iter()
            .filter(|l| *l != from)
        {
            let mut w = world_of(&[(&fict, from)], 2);
            let t_e = 3.0e6;
            submit_level(&mut w, 1, to, t_e);
            w.advance_to(t_e).unwrap();
            assert_eq!(
                w.earliest_readable_tdb_s(),
                Some(t_e),
                "{from:?} -> {to:?} : lisible dès t_e seulement"
            );
            // Le lecteur à t < t_e ne lit pas le nouveau modèle : la borne reste t_e après avance, retour et rejeu.
            w.advance_to(4.0e6).unwrap();
            let kept = w.earliest_readable_tdb_s().unwrap();
            assert!(kept >= t_e, "{from:?} -> {to:?} : {kept}");
            if to != Fidelity::NBody {
                assert_eq!(
                    kept, t_e,
                    "{from:?} -> {to:?} : borne portée par le snapshot"
                );
            }
            w.rewind_to(3.5e6).unwrap();
            let after_rewind = w.earliest_readable_tdb_s().unwrap();
            assert!(after_rewind >= t_e, "{from:?} -> {to:?} : {after_rewind}");
            // Le niveau change le hachage de la région, mais pas la borne de lecture (hors hachage).
            assert_eq!(w.regions()[0].fidelity, to);
            // M1 : lecture avant `t_e` refusée comme pour une région N-corps hors anneau, au retour et au rejeu aussi.
            assert_unreadable_before(&w, &fict, t_e, &format!("{from:?} -> {to:?}"));
            assert_readable_from(&w, &fict, t_e, &format!("{from:?} -> {to:?}"));
            w.advance_to(4.0e6).unwrap();
            assert_unreadable_before(&w, &fict, t_e, &format!("{from:?} -> {to:?} rejeu"));
            assert_readable_from(&w, &fict, t_e, &format!("{from:?} -> {to:?} rejeu"));
        }
    }
}

/// M1, monde à deux régions : avant `t_e`, les objets de la région changée sont omis (raison `OutOfRange`), ceux de
/// l'autre région sont publiés ; même comportement pour les trois niveaux d'arrivée.
#[test]
fn c5_publish_before_te_omits_the_new_region_for_every_level() {
    let (solar, fict) = (solar_like(), fictitious());
    let (t_e, before) = (3.0e6, 3.0e6 - 86_400.0);
    for to in [Fidelity::NBody, Fidelity::Analytic, Fidelity::Frozen] {
        let from = if to == Fidelity::NBody {
            Fidelity::Analytic
        } else {
            Fidelity::NBody
        };
        let mut w = world_of(&[(&solar, Fidelity::NBody), (&fict, from)], 2);
        submit_level(&mut w, 1, to, t_e);
        w.advance_to(4.0e6).unwrap();
        let mut frame = empty_frame();
        let omitted = w.publish_reporting(before, &mut frame).unwrap();
        let ids: Vec<_> = omitted.iter().map(|(id, _)| *id).collect();
        let expected: Vec<_> = fict.bodies.iter().map(|b| b.id).collect();
        assert_eq!(ids, expected, "{to:?} : objets omis");
        for (_, e) in &omitted {
            assert_eq!(
                format!("{e:?}"),
                format!("{:?}", pandora_world::WorldError::OutOfRange(before)),
                "{to:?}"
            );
        }
        assert!(
            frame.objects.len() + frame.test_mass_positions.len() > 0
                && frame.objects.iter().all(|o| !expected.contains(&o.id)),
            "{to:?} : région solaire publiée seule"
        );
        let omitted = w.publish_reporting(t_e, &mut frame).unwrap();
        assert!(omitted.is_empty(), "{to:?} : lisible dès t_e : {omitted:?}");
    }
}

/// Aucun objet de la région n'est lisible à `t_e - 1 j` : `state` échoue (`OutOfRange`) et `publish` rend la même
/// erreur que pour une région N-corps hors anneau (tous les objets omis, aucune image).
fn assert_unreadable_before(w: &pandora_world::World, sys: &Sys, t_e: f64, label: &str) {
    let before = t_e - 86_400.0;
    for body in &sys.bodies {
        assert!(
            w.local_state_of(body.id, before).is_none(),
            "{label} : objet {} lu avant t_e",
            body.id.0
        );
    }
    let mut frame = empty_frame();
    let err = w.publish(before, &mut frame).unwrap_err();
    assert_eq!(
        format!("{err:?}"),
        format!("{:?}", pandora_world::WorldError::OutOfRange(before)),
        "{label}"
    );
}

fn assert_readable_from(w: &pandora_world::World, sys: &Sys, t_e: f64, label: &str) {
    for at in [t_e, t_e + 1.0e5, 3.9e6] {
        for body in &sys.bodies {
            assert!(
                w.local_state_of(body.id, at).is_some(),
                "{label} : objet {} illisible à {at}",
                body.id.0
            );
        }
    }
}

// ---------------------------------------------------------------------------------------------------- critère 6

#[test]
fn c6_a_confirmed_jump_after_a_level_change_is_the_single_constructor_world() {
    // 26 corps (lot 1d d'E1.2) : le niveau analytique d'un membre est celui de § 8 (primaire d'une lune = sa planète).
    let fx = Fixture::load();
    for level in [Fidelity::Analytic, Fidelity::Frozen] {
        let mut w = real_world(&fx, 2, default_policy());
        let e = submit_level(&mut w, 0, level, t(20.0));
        w.advance_to(t(60.0)).unwrap();
        assert_eq!(status(&w, e), EventStatus::Applied);
        assert_eq!(w.regions()[0].fidelity, level);
        let target = t(100.0);
        let loss = w.jump_to_confirmed(&fx.root, &fx.ds, target).unwrap();
        assert_eq!(loss.applied_events, 1, "{level:?}");
        let constructed = p5a_common::new_world_at(&fx, target, 2, default_policy());
        assert_eq!(w.regions()[0].fidelity, Fidelity::NBody, "{level:?}");
        assert_eq!(
            w.state_hash(),
            constructed.state_hash(),
            "{level:?} : hachage du monde du constructeur unique"
        );
        assert!(w.event_log().is_empty());
        w.check_field_consistency().unwrap();
    }
}

// ---------------------------------------------------------------------------------------------------- critère 7

/// Dix ans : cinq changements de niveau, un retour en arrière et l'annulation d'un événement appliqué.
fn ten_year_run(fx: &Fixture, threads: usize) -> ([u8; 32], Vec<&'static str>) {
    let mut w = real_world(fx, threads, default_policy());
    let days = [
        (100.0, Fidelity::Analytic),
        (400.0, Fidelity::NBody),
        (800.0, Fidelity::Frozen),
        (1500.0, Fidelity::NBody),
        (2500.0, Fidelity::Analytic),
    ];
    let ids: Vec<EventId> = days
        .iter()
        .map(|(d, level)| submit_level(&mut w, 0, *level, t(*d)))
        .collect();
    advance_sliced(&mut w, t(3000.0), 32.0, 0.05);
    w.rewind_to(t(1200.0)).unwrap();
    advance_sliced(&mut w, t(3000.0), 32.0, 0.05);
    w.cancel(ids[2]).unwrap();
    advance_sliced(&mut w, t(10.0 * 365.25), 32.0, 0.05);
    assert_eq!(w.time_tdb_s(), t(3652.5));
    let levels = ids
        .iter()
        .map(|e| match w.event_status(*e) {
            Some(EventStatus::Applied) => "appliqué",
            Some(EventStatus::Skipped(r)) if r.key == "world-fidelity-unchanged" => "ignoré",
            Some(EventStatus::Skipped(_)) => "ignoré pour une autre raison",
            Some(EventStatus::Pending) => "en attente",
            None => "annulé",
        })
        .collect();
    (w.state_hash(), levels)
}

#[test]
fn c7_two_ten_year_runs_with_level_changes_rewind_and_cancel_have_the_same_hash() {
    // 26 corps (lot 1d d'E1.2) : le niveau analytique d'un membre est celui de § 8 (primaire d'une lune = sa planète).
    let fx = Fixture::load();
    let started = Instant::now();
    let (first, statuses) = ten_year_run(&fx, 2);
    let (second, _) = ten_year_run(&fx, 2);
    let (third, _) = ten_year_run(&fx, 3);
    println!(
        "ENF-08 : 3 exécutions de 10 ans en {:.1} s ; statuts : {statuses:?}",
        started.elapsed().as_secs_f64()
    );
    // Scénario voulu : 100 j analytique et 400 j N-corps appliqués ; 800 j figé annulé ; 1500 j N-corps ignoré (la
    // région est déjà N-corps une fois l'événement figé annulé) ; 2500 j analytique appliqué.
    assert_eq!(
        statuses,
        ["appliqué", "appliqué", "annulé", "ignoré", "appliqué"]
    );
    assert_eq!(first, second, "deux exécutions, même hachage");
    assert_eq!(first, third, "2 et 3 fils, même hachage");
}
