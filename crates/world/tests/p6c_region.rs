//! Lot P6c1 : survenues, résolution d'un contact (règle 5) et ajout massif dans la région N-corps seule
//! (plan-p6.md § P6c1 ; ADR-0009 règle 5 ; ADR-0023 points 1 à 3 ; modele-dynamique.md § Détection de collision continue
//! et § Confirmation d'un contact après la coupe ; `TOL-54`).
//!
//! | Test | Critère |
//! |---|---|
//! | c1 `c1_*` | masse-test sur la Lune (`b` = 0 ; 0,5 ; 0,9 `R_cap`), chute dans le Soleil (périhélie 0 ; 0,5 ; 0,9 `R☉`) : instant inchangé par `occurrences_until`, confirmé en une itération, `|d_coupe - d_dense|` <= `TOL-54` |
//! | c10 `c10_*` | paire massive (GM 0,1 GM_Terre sur la Terre), puis scène translatée de 6 000 au : une itération à l'origine ; à 6 000 au `iterations < MAX` et décalage d'instant encadré, `TOL-54` |
//! | c2 `c2_*` | contact antérieur trouvé sur les polynômes coupés : reprise, contact le plus précoce retenu, `iterations` = 2 |
//! | c3 `c3_*` | contact massif–massif : production arrêtée, masses-tests synchronisées à `t_cm`, lecture avant `t_cm` |
//! | c4 `c4_*` | contact masse-test antérieur au contact massif du même bloc : résolu d'abord |
//! | c5 `c5_*` | tranches de 1 j, 32 j, 1 an et 1, 2, 3, 6 fragments : instant, paire et `region_hash` bit à bit |
//! | c6 `c6_*` | `MassiveEdit::Add` : seconde étoile, primaire inchangé, 1PN, `dt_max` D61, cohérence du champ |
//! | c7 `c7_*` | `Add` en recouvrement : survenue de contact à `t_e` |
//! | c8 `c8_*` | `restore` d'un snapshot pris avec un contact en attente, puis même avance : même survenue |
//! | c11 `c11_*` | `AddObject` avec rayon : contact à la création ; `set_contact_props` |
//!
//! La scène est Soleil (primaire, 1PN) + Terre + Lune (+ corps de passage, + masses-tests), circulaires, à `t0 = 0`.
//! Valeurs : GM Soleil `GM_SUN_M3_PER_S2` ; GM Terre 3,986 004 355 07e14 et GM Lune 4,902 800 118e12 m^3/s^2
//! (constantes.md § masses, DE440) ; rayons Terre 6 371 008,4 m, Lune 1 737 400 m, Soleil 6,957e8 m (constantes.md §
//! rayons, R☉ᴺ IAU 2015 B3). Les distances de départ, vitesses d'approche et phases sont des paramètres de scène.

mod p6c_region_common;
mod support;

use p6c_region_common::*;
// ---------------------------------------------------------------------------------------------------------
// c1

#[test]
fn c1_a_test_mass_hitting_the_moon_is_resolved_in_one_iteration() {
    let r_sum = R_MOON_M + TM_RADIUS_M;
    let v_esc2 = 2.0 * GM_MOON / r_sum;
    let r_cap =
        r_sum * (1.0 + v_esc2 / (MOON_STRIKE_SPEED_M_PER_S * MOON_STRIKE_SPEED_M_PER_S)).sqrt();
    for fraction in [0.0, 0.5, 0.9] {
        let mut sc = scene([0.0; 3], true);
        sc.add_moon_strike(10, MOON_STRIKE_DISTANCE_M, fraction * r_cap);
        let mut r = region_with_props(&sc, 1);
        let expected = (sc.local_of(2), sc.local_of(10));
        check_one_iteration(
            &format!("c1 Lune b = {fraction} R_cap"),
            &mut r,
            expected,
            r_sum,
        );
    }
}

#[test]
fn c1_a_test_mass_falling_into_the_sun_is_resolved_in_one_iteration() {
    for fraction in [0.0, 0.5, 0.9] {
        let mut sc = scene([0.0; 3], true);
        sc.add_sun_fall(10, fraction * R_SUN_M);
        let mut r = region_with_props(&sc, 1);
        let expected = (0, sc.local_of(10));
        check_one_iteration(
            &format!("c1 Soleil q = {fraction} R☉"),
            &mut r,
            expected,
            R_SUN_M + TM_RADIUS_M,
        );
    }
}

// ---------------------------------------------------------------------------------------------------------
// c10

#[test]
fn c10_a_massive_pair_is_confirmed_in_one_iteration_at_the_origin_and_within_the_rule_5_bounds_far_from_it()
 {
    for (label, shift) in [
        ("origine", [0.0; 3]),
        ("6 000 au", [6000.0 * AU_M, 0.0, 0.0]),
    ] {
        let mut sc = scene(shift, false);
        sc.add_intruder(2);
        let mut r = region(&sc.build(), 1);
        // À 6 000 au l'ulp des positions (0,125 m) vaut 1e-5 s de course à 10 km/s, plus que `CONTACT_TIME_TOLERANCE_S` :
        // la règle 5 peut reprendre sur ce même contact ; le critère est celui de modele-dynamique.md (révision du
        // 2026-11-11), pas un nombre d'itérations.
        check_resolution(
            &format!("c10 paire massive, scène à {label}"),
            &mut r,
            (1, 2),
            R_EARTH_M + INTRUDER_RADIUS_M,
            shift[0] != 0.0,
        );
    }
}

// ---------------------------------------------------------------------------------------------------------
// c2

#[test]
fn c2_an_earlier_contact_found_on_the_cut_polynomials_is_retained() {
    let mut sc = scene([0.0; 3], true);
    sc.add_moon_strike(10, 2.0 * MOON_STRIKE_DISTANCE_M, 0.0);
    sc.add_moon_strike(11, 0.5 * MOON_STRIKE_DISTANCE_M, 0.0);
    let mut r = region_with_props(&sc, 1);
    let (late, early) = (sc.local_of(10), sc.local_of(11));
    let occ = r.occurrences_until(DAY_S).unwrap();
    assert_eq!(occ.len(), 2, "{occ:?}");
    let (first, second) = (contact_of(&occ[0]), contact_of(&occ[1]));
    assert_eq!((first.b, second.b), (early, late), "tri par instant");
    // On demande exprès la résolution du contact TARDIF : la coupe y trouve l'autre, antérieur de plus de 1e-6 s.
    let res = r.resolve_contact(second.t_tdb_s).unwrap();
    println!(
        "c2 : demandé {:.6} s, retenu {:.6} s, itérations = {}",
        second.t_tdb_s, res.t_tdb_s, res.iterations
    );
    assert_eq!(res.iterations, 2);
    assert!((res.t_tdb_s - first.t_tdb_s).abs() <= 2.0 * CONTACT_TIME_TOLERANCE_S);
    assert_eq!(res.contacts.len(), 1);
    assert_eq!((res.contacts[0].a, res.contacts[0].b), (first.a, first.b));
    assert_eq!(r.time_tdb_s(), res.t_tdb_s);
}

// ---------------------------------------------------------------------------------------------------------
// c3, c4

#[test]
fn c3_a_massive_contact_stops_the_production_and_synchronises_the_test_masses() {
    let sc = intruder_scene();
    let mut r = region(&sc.build(), 1);
    let occ = r.occurrences_until(10.0 * DAY_S).unwrap();
    assert_eq!(occ.len(), 1, "{occ:?}");
    let c = contact_of(&occ[0]);
    assert_eq!((c.a, c.b), (1, 2));
    let produced_until = r.massive().time_tdb_s();
    assert!(produced_until >= c.t_tdb_s);
    assert_eq!(r.propagator().validated_time_tdb_s(), c.t_tdb_s);
    // Une seconde demande, plus lointaine : même survenue, aucun pas massif de plus.
    let again = r.occurrences_until(20.0 * DAY_S).unwrap();
    assert_eq!(again, occ);
    assert_eq!(r.massive().time_tdb_s(), produced_until);
    // Lecture avant le contact : massif et masse-test.
    for local in 0..sc.bodies.len() {
        r.state(local, 0.5 * c.t_tdb_s).expect("lecture avant t_cm");
    }
    // Contrat : le monde résout d'abord, demander au-delà est une erreur.
    assert!(r.advance_to(c.t_tdb_s + 1.0).is_err());
    r.advance_to(c.t_tdb_s).expect("jusqu'au contact");
}

#[test]
fn c4_a_test_mass_contact_before_the_massive_contact_of_the_same_block_is_resolved_first() {
    let mut sc = scene([0.0; 3], true);
    sc.add_intruder(3);
    sc.add_moon_strike(10, MOON_STRIKE_DISTANCE_M, 0.0);
    let mut r = region_with_props(&sc, 1);
    let (moon, tm) = (sc.local_of(2), sc.local_of(10));
    let occ = r.occurrences_until(10.0 * DAY_S).unwrap();
    assert_eq!(occ.len(), 2, "{occ:?}");
    let (first, second) = (contact_of(&occ[0]), contact_of(&occ[1]));
    assert_eq!((first.a, first.b), (moon, tm), "masse-test d'abord");
    assert_eq!((second.a, second.b), (1, sc.local_of(3)));
    assert!(first.t_tdb_s < second.t_tdb_s);
    let res = r.resolve_contact(first.t_tdb_s).unwrap();
    assert_eq!(res.iterations, 1);
    assert_eq!((res.contacts[0].a, res.contacts[0].b), (moon, tm));
    // La masse-test est consommée (le monde la retire) ; le contact massif est redétecté après la coupe.
    r.apply(&Change::RemoveObject { id: ObjectId(10) }, Some(tm))
        .unwrap();
    let after = r.occurrences_until(10.0 * DAY_S).unwrap();
    assert_eq!(after.len(), 1, "{after:?}");
    let redetected = contact_of(&after[0]);
    assert_eq!((redetected.a, redetected.b), (1, sc.local_of(3)));
    let dt = (redetected.t_tdb_s - second.t_tdb_s).abs();
    let bound = TOL_35_M / INTRUDER_SPEED_M_PER_S;
    println!(
        "c4 : contact massif avant {:.6} s, après la coupe {:.6} s, |écart| = {dt:.3e} s (borne {bound} s)",
        second.t_tdb_s, redetected.t_tdb_s
    );
    assert!(dt <= bound);
    let res = r.resolve_contact(redetected.t_tdb_s).unwrap();
    assert_eq!(res.iterations, 1);
    assert_eq!(r.time_tdb_s(), res.t_tdb_s);
}

// ---------------------------------------------------------------------------------------------------------
// c5

/// Première survenue d'un balayage par tranches de `slice_s` : la région avance (`advance_to`) tant qu'il n'y en a pas.
fn first_occurrence(r: &mut NBodyRegion<Ias15>, slice_s: f64) -> Contact {
    let mut t = 0.0;
    while t < SWEEP_END_S {
        let target = (t + slice_s).min(SWEEP_END_S);
        let occ = r.occurrences_until(target).unwrap();
        if let Some(o) = occ.first() {
            return contact_of(o);
        }
        r.advance_to(target).unwrap();
        t = target;
    }
    panic!("aucune survenue");
}

type Outcome = (u64, usize, usize, [u8; 32], u32);

fn sweep_outcome(sc: &Scene, slice_s: f64, shards: usize) -> Outcome {
    let mut r = region_with_props(sc, shards);
    let c = first_occurrence(&mut r, slice_s);
    let res = r.resolve_contact(c.t_tdb_s).unwrap();
    (
        res.t_tdb_s.to_bits(),
        res.contacts[0].a,
        res.contacts[0].b,
        digest(&r),
        res.iterations,
    )
}

fn check_cadence(name: &str, sc: &Scene) {
    let reference = sweep_outcome(sc, DAY_S, 1);
    println!(
        "{name} : t_c = {} s, paire ({}, {})",
        f64::from_bits(reference.0),
        reference.1,
        reference.2
    );
    for (slice, shards) in [
        (32.0 * DAY_S, 1),
        (JULIAN_YEAR_S, 1),
        (32.0 * DAY_S, 2),
        (32.0 * DAY_S, 3),
        (32.0 * DAY_S, 6),
    ] {
        assert_eq!(
            sweep_outcome(sc, slice, shards),
            reference,
            "{name} : tranche {slice} s, {shards} fragments"
        );
    }
}

#[test]
fn c5_the_sun_fall_is_bit_identical_for_every_slice_and_shard_count() {
    let mut sc = scene([0.0; 3], true);
    sc.add_sun_fall(10, 0.5 * R_SUN_M);
    check_cadence("c5 chute dans le Soleil (64 j)", &sc);
}

#[test]
fn c5_the_massive_pair_is_bit_identical_for_every_slice_and_shard_count() {
    let sc = intruder_scene();
    check_cadence("c5 paire massive", &sc);
}
