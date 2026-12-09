//! Lot P6c1 (suite de `p6c_region.rs`) : ajout massif (c6, c7), `restore` avec survenues en attente (c8), masse-test
//! ajoutée avec rayon (c11) et contact infirmé (c12), dans la région N-corps seule. Scène et mesures : `p6c_region_common`.

mod p6c_region_common;
mod support;

use p6c_region_common::*;
// ---------------------------------------------------------------------------------------------------------
// c6, c7

const T_E_S: f64 = 12.3 * DAY_S;

fn massive_cut_reference(sc: &Scene) -> (State, Vec<StateVector>) {
    let mut r = region(&sc.build(), 1);
    r.advance_to(T_E_S).unwrap();
    r.hard_sync(T_E_S, false).unwrap();
    let tms = (0..sc.bodies.len())
        .map(|l| r.state(l, T_E_S).unwrap())
        .collect();
    (r.massive().state(), tms)
}

#[test]
fn c6_an_added_star_joins_the_massive_state_without_touching_the_primary() {
    let mut sc = scene([0.0; 3], true);
    sc.add_quiet_tm(10);
    let (cut, tms) = massive_cut_reference(&sc);
    let mut r = region(&sc.build(), 1);
    r.advance_to(T_E_S).unwrap();
    let before = sc.bodies.len();
    let star = BodyState {
        position_m: circular(&sc.sun, GM_SUN_M3_PER_S2, 5.0 * AU_M, 1.0).position_m,
        velocity_m_per_s: circular(&sc.sun, GM_SUN_M3_PER_S2, 5.0 * AU_M, 1.0).velocity_m_per_s,
        gm_m3_per_s2: 0.2 * GM_SUN_M3_PER_S2,
        radius_m: R_SUN_M,
    };
    let applied = r
        .apply_massive(T_E_S, &[MassiveEdit::Add { body: star.clone() }])
        .unwrap();
    assert_eq!(applied.added_locals, vec![before]);
    assert_eq!(applied.bodies_after.len(), 4);
    assert_eq!(applied.primary_after, Some(0));
    assert!(
        applied.changed_after.is_empty(),
        "un corps ajouté n'est pas « changé »"
    );
    assert!(applied.removed_locals.is_empty() && !applied.primary_removed);
    let added = r.state(before, T_E_S).unwrap();
    assert_eq!(added.position_m, star.position_m);
    assert_eq!(added.velocity_m_per_s, star.velocity_m_per_s);
    for (local, expected) in tms.iter().enumerate().take(before) {
        assert_eq!(
            bits(&r.state(local, T_E_S).unwrap()),
            bits(expected),
            "le corps {local} n'est pas touché"
        );
    }
    let state_now = r.massive().state();
    assert_eq!(state_now.bodies.len(), 4);
    for (i, b) in cut.bodies.iter().enumerate() {
        assert_eq!(state_now.bodies[i].position_m, b.position_m);
    }
    // Champ : trois copies égales, primaire inchangé, 1PN sur le seul primaire, dt_max de la règle D61.
    let report = r.field_report().unwrap();
    assert_eq!(report.state, report.table);
    assert_eq!(report.state, report.template);
    assert_eq!(report.state.len(), 4);
    assert_eq!(report.primary, Some(0));
    assert!(report.table_1pn && report.forces_1pn);
    assert_eq!(
        r.dt_max_s(),
        test_mass_dt_max_s(&applied.bodies_after, Some(0))
    );
    // La suite est celle d'un intégrateur indépendant reparti de l'état après l'ajout.
    r.advance_to(T_E_S + 20.0 * DAY_S).unwrap();
    let mut independent = integrator();
    independent
        .reset(
            &State {
                t_tdb_s: T_E_S,
                bodies: applied.bodies_after.clone(),
            },
            forces(),
        )
        .unwrap();
    while independent.time_tdb_s() < r.massive().time_tdb_s() {
        step_natural(&mut independent).unwrap();
    }
    assert_eq!(independent.time_tdb_s(), r.massive().time_tdb_s());
    assert_eq!(independent.state(), r.massive().state());
}

#[test]
fn c7_an_added_body_overlapping_another_gives_a_contact_at_the_event_instant() {
    let mut sc = scene([0.0; 3], true);
    sc.add_quiet_tm(10);
    let mut r = region(&sc.build(), 1);
    r.advance_to(T_E_S).unwrap();
    let before = sc.bodies.len();
    let earth = r.state(1, T_E_S).unwrap();
    let intruder = BodyState {
        position_m: add(earth.position_m, [3.0e6, 0.0, 0.0]),
        velocity_m_per_s: add(earth.velocity_m_per_s, [0.0, 0.0, 10.0]),
        gm_m3_per_s2: 0.01 * GM_EARTH,
        radius_m: 1.0e7,
    };
    r.apply_massive(T_E_S, &[MassiveEdit::Add { body: intruder }])
        .expect("aucun refus de recouvrement");
    let occ = r.occurrences_until(T_E_S + DAY_S).unwrap();
    assert_eq!(occ.len(), 1, "{occ:?}");
    let c = contact_of(&occ[0]);
    assert_eq!(c.t_tdb_s, T_E_S, "contact à l'instant de l'événement");
    assert_eq!((c.a, c.b), (1, before));
    let res = r.resolve_contact(T_E_S).unwrap();
    assert_eq!(res.iterations, 1);
    assert_eq!(res.contacts, vec![c]);
}

// ---------------------------------------------------------------------------------------------------------
// c8

#[test]
fn c8_restoring_a_snapshot_taken_with_pending_contacts_replays_the_same_occurrences() {
    let mut sc = scene([0.0; 3], true);
    sc.add_intruder(3);
    sc.add_moon_strike(10, MOON_STRIKE_DISTANCE_M, 0.0);
    let mut fresh = region_with_props(&sc, 1);
    let expected = fresh.occurrences_until(10.0 * DAY_S).unwrap();
    assert_eq!(expected.len(), 2);
    let mut r = region_with_props(&sc, 1);
    let first = r.occurrences_until(10.0 * DAY_S).unwrap();
    assert_eq!(first, expected);
    let snapshot = r.snapshot();
    let hash_before = digest(&r);
    r.restore(&*snapshot).unwrap();
    assert_eq!(digest(&r), hash_before);
    assert_eq!(r.occurrences_until(10.0 * DAY_S).unwrap(), expected);
    // Même chose depuis un snapshot pris plus tôt, sans contact encore connu.
    let mut early = region_with_props(&sc, 1);
    let snap_early = early.snapshot();
    early.occurrences_until(10.0 * DAY_S).unwrap();
    early.restore(&*snap_early).unwrap();
    assert_eq!(early.occurrences_until(10.0 * DAY_S).unwrap(), expected);
}

// ---------------------------------------------------------------------------------------------------------
// c11

#[test]
fn c11_an_added_test_mass_carries_its_radius_into_the_contact_detection() {
    let mut sc = scene([0.0; 3], true);
    sc.add_quiet_tm(10);
    let mut r = region(&sc.build(), 1);
    r.advance_to(T_E_S).unwrap();
    let moon_now = r.state(sc.local_of(2), T_E_S).unwrap();
    // À 500 m au-dessus de la surface : hors de la Lune pour un point, dans sa sphère pour une masse-test de 1 km.
    let s = StateVector {
        position_m: add(moon_now.position_m, [0.0, 0.0, R_MOON_M + 500.0]),
        velocity_m_per_s: moon_now.velocity_m_per_s,
    };
    let before = sc.bodies.len();
    let obj = object(50, "speck", "poussière", 0, 0.0, TM_RADIUS_M);
    r.apply(
        &Change::AddObject {
            object: obj,
            state: Some(s),
        },
        None,
    )
    .unwrap();
    let occ = r.occurrences_until(T_E_S + DAY_S).unwrap();
    assert_eq!(occ.len(), 1, "{occ:?}");
    let c = contact_of(&occ[0]);
    assert_eq!((c.t_tdb_s, c.a, c.b), (T_E_S, sc.local_of(2), before));
    // `set_contact_props` sur un corps massif est refusé.
    assert!(
        r.set_contact_props(
            1,
            TestMassProps {
                radius_m: 1.0,
                gm_m3_per_s2: 0.0
            }
        )
        .is_err()
    );
}

// ---------------------------------------------------------------------------------------------------------
// c12 (ajout du lot : contact disparu)

#[test]
fn c12_a_contact_that_is_not_there_disappears_and_the_region_restarts_from_the_cut() {
    let mut sc = scene([0.0; 3], true);
    sc.add_moon_strike(10, MOON_STRIKE_DISTANCE_M, 0.0);
    let mut r = region_with_props(&sc, 1);
    let (moon, tm) = (sc.local_of(2), sc.local_of(10));
    let occ = r.occurrences_until(DAY_S).unwrap();
    let c = contact_of(&occ[0]);
    // Demander la résolution à mi-chemin : la coupe n'y trouve rien, le contact « disparaît » (ADR-0023 point 2).
    let t_cut = 0.5 * c.t_tdb_s;
    let res = r.resolve_contact(t_cut).unwrap();
    assert_eq!(res.iterations, 1);
    assert_eq!(res.t_tdb_s, t_cut);
    assert!(res.contacts.is_empty(), "{res:?}");
    assert_eq!(r.time_tdb_s(), t_cut);
    // La particule n'est plus gelée : la région retrouve le même contact, à la précision de la reprise.
    let again = r.occurrences_until(DAY_S).unwrap();
    assert_eq!(again.len(), 1, "{again:?}");
    let c2 = contact_of(&again[0]);
    assert_eq!((c2.a, c2.b), (moon, tm));
    let dt = (c2.t_tdb_s - c.t_tdb_s).abs();
    let bound = TOL_35_M / MOON_STRIKE_SPEED_M_PER_S;
    println!(
        "c12 : contact avant la coupe {:.6} s, après {:.6} s, |écart| = {dt:.3e} s (borne {bound} s)",
        c.t_tdb_s, c2.t_tdb_s
    );
    assert!(dt <= bound);
    let res = r.resolve_contact(c2.t_tdb_s).unwrap();
    assert_eq!(res.contacts.len(), 1);
}

/// Audit 2026-12-08 (1) : le nombre de corps massifs d'une région est plafonné ; un ajout au-delà est refusé avant toute
/// coupe (région inchangée), un ajout qui atteint le plafond passe.
#[test]
fn c13_adding_bodies_beyond_the_per_region_cap_is_refused_and_changes_nothing() {
    use pandora_sim::codec::MAX_MASSIVE_BODIES;
    let mut sc = scene([0.0; 3], true);
    sc.add_quiet_tm(10);
    let mut r = region(&sc.build(), 1);
    r.advance_to(T_E_S).unwrap();
    let massive_before = r.massive().state().bodies.len();
    let body = |k: usize| BodyState {
        position_m: [1.0e12 + 1.0e9 * k as f64, 0.0, 0.0],
        velocity_m_per_s: [0.0, 1.0e3, 0.0],
        gm_m3_per_s2: 1.0e10,
        radius_m: 1.0,
    };
    let adds = |n: usize| {
        (0..n)
            .map(|k| MassiveEdit::Add { body: body(k) })
            .collect::<Vec<_>>()
    };
    let state_before = r.massive().state();
    let err = r
        .apply_massive(T_E_S, &adds(MAX_MASSIVE_BODIES - massive_before + 1))
        .expect_err("un corps de trop");
    assert!(format!("{err:?}").contains("au plus"), "{err:?}");
    assert_eq!(r.massive().state(), state_before, "région inchangée");
    r.apply_massive(T_E_S, &adds(MAX_MASSIVE_BODIES - massive_before))
        .expect("au plafond");
}
