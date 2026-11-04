//! Lot CA-26 (décision owner D59, R1) : la borne de `TOL-39` des tests intègre le retard de dégazage `DT`
//! (`docs/physics/arbitrage-ca26-fermeture.md` § 2.3, cas de 7P).
//!
//! Tests de la formule partagée `tol39_common` (`tolerances.md` `TOL-39`) : sans retard, la formule historique à
//! l'identique ; avec retard, une borne jamais plus serrée ; le cas de 7P (écart de 9,4 km, dégazage retardé) passe.

mod tol39_common;

use pandora_data::testmasses::{GravityLaw, NonGravitational};
use pandora_sim::constants::{AU_M, DAY_S};

/// Paramètres de 7P dans `data/testmasses/full/index.json` (en-tête Horizons de la solution `JPL#K...`, extrait le
/// 2026-10-28) : `DT` = +149,7535 j.
fn seven_p() -> NonGravitational {
    NonGravitational {
        amrat_m2_per_kg: 0.0,
        a1_au_per_d2: 6.374_707_445_502e-11,
        a2_au_per_d2: -5.155_154_503_882e-12,
        a3_au_per_d2: -1.019_115_559_757e-10,
        dt_d: Some(149.7535),
        law: Some(GravityLaw {
            aln: 0.111_262_042_6,
            nk: 4.6142,
            nm: 2.15,
            nn: 5.093,
            r0_au: 2.808,
        }),
    }
}

/// `1 km + 3 x 1/2 |A| ALN (r/R0)^-NM dt²`, écrit sans passer par le module testé.
fn historical_bound_m(n: &NonGravitational, r_au: f64, dt_d: f64) -> f64 {
    let a = (n.a1_au_per_d2 * n.a1_au_per_d2
        + n.a2_au_per_d2 * n.a2_au_per_d2
        + n.a3_au_per_d2 * n.a3_au_per_d2)
        .sqrt();
    let law = n.law.unwrap();
    1000.0
        + 1.5
            * a
            * law.aln
            * pandora_sim::det_math::pow(r_au / law.r0_au, -law.nm)
            * dt_d
            * dt_d
            * AU_M
}

#[test]
fn without_delay_the_bound_is_the_historical_formula() {
    let n = seven_p();
    for (r_au, dt_d) in [(0.84, 32.0), (2.07, 32.0), (1.5, 365.0)] {
        let got = tol39_common::bound_m(&n, r_au * AU_M, dt_d).unwrap();
        let want = historical_bound_m(&n, r_au, dt_d);
        assert!(
            (got - want).abs() <= 1e-9 * want,
            "r {r_au} au, {dt_d} j : {got} m contre {want} m"
        );
    }
}

#[test]
fn the_effective_r_min_is_the_smaller_of_the_two_and_never_tightens_the_bound() {
    let n = seven_p();
    let own = 2.07 * AU_M;
    assert_eq!(tol39_common::effective_r_min_m(own, None), own);
    assert_eq!(
        tol39_common::effective_r_min_m(own, Some(0.84 * AU_M)),
        0.84 * AU_M
    );
    // Un retard qui éloigne le Soleil ne resserre jamais la borne.
    assert_eq!(tol39_common::effective_r_min_m(own, Some(5.0 * AU_M)), own);
    let plain = tol39_common::bound_m(&n, own, 32.0).unwrap();
    let delayed = tol39_common::bound_m(
        &n,
        tol39_common::effective_r_min_m(own, Some(0.84 * AU_M)),
        32.0,
    )
    .unwrap();
    assert!(delayed > plain);
}

#[test]
fn seven_p_passes_once_the_outgassing_delay_is_counted() {
    // Arbitrage § 2.3 : à r = 2,07 au après le périhélie, l'écart mesuré est de 9,4 km ; la borne sans retard
    // (2,07 au) est de l'ordre de 2,5 km (faux échec), celle avec r(t - DT) = 0,84 au dépasse 19 km (l'arbitrage
    // donne 19,6 à 41,9 km selon l'intervalle).
    let n = seven_p();
    let gap_m = 9.4e3;
    let without = tol39_common::bound_m(&n, 2.07 * AU_M, 32.0).unwrap();
    assert!(
        without < gap_m,
        "sans retard : {without} m, faux échec attendu"
    );
    let r_eff = tol39_common::effective_r_min_m(2.07 * AU_M, Some(0.84 * AU_M));
    let with = tol39_common::bound_m(&n, r_eff, 32.0).unwrap();
    assert!(
        (19.0e3..=45.0e3).contains(&with),
        "avec retard : {with} m, attendu de l'ordre de 20 à 42 km"
    );
    assert!(gap_m <= with);
}

#[test]
fn amrat_and_a_missing_law_are_refused_not_ignored() {
    let mut n = seven_p();
    n.amrat_m2_per_kg = 1e-4;
    assert!(tol39_common::bound_m(&n, AU_M, 32.0).is_err());
    let mut n = seven_p();
    n.law = None;
    assert!(tol39_common::bound_m(&n, AU_M, 32.0).is_err());
}

#[test]
fn the_delay_comes_from_the_index_and_zero_means_none() {
    let mut n = seven_p();
    assert_eq!(tol39_common::delay_d(&n), Some(149.7535));
    n.dt_d = Some(0.0);
    assert_eq!(tol39_common::delay_d(&n), None);
    n.dt_d = None;
    assert_eq!(tol39_common::delay_d(&n), None);
}

#[test]
fn the_delayed_window_reads_the_overlapping_intervals_of_the_same_object() {
    // Chaîne de 32 j : [0,32], [32,64], ... ; r_min décroissant puis croissant, minimum dans [96,128].
    let chain: Vec<(f64, f64, f64)> = (0..10)
        .map(|k| {
            let r_au = [3.0, 2.5, 2.0, 0.9, 1.4, 2.0, 2.5, 3.0, 3.2, 3.4][k];
            (
                f64::from(k as u32) * 32.0 * DAY_S,
                f64::from(k as u32 + 1) * 32.0 * DAY_S,
                r_au * AU_M,
            )
        })
        .collect();
    // Intervalle [224, 256] (k = 7), DT = +100 j : fenêtre [124, 156] -> intervalles [96,128], [128,160].
    let got = tol39_common::delayed_r_min_m(100.0, 224.0 * DAY_S, 256.0 * DAY_S, &chain);
    assert_eq!(got, Some(0.9 * AU_M));
    // DT négatif (avance) : fenêtre [224+150, ...] hors chaîne -> aucun intervalle.
    assert_eq!(
        tol39_common::delayed_r_min_m(-150.0, 224.0 * DAY_S, 256.0 * DAY_S, &chain),
        None
    );
    // DT nul : pas de fenêtre retardée.
    assert_eq!(
        tol39_common::delayed_r_min_m(0.0, 224.0 * DAY_S, 256.0 * DAY_S, &chain),
        None
    );
    // Bord de la plage : fenêtre avant le premier intervalle.
    assert_eq!(
        tol39_common::delayed_r_min_m(149.0, 0.0, 32.0 * DAY_S, &chain),
        None
    );
    // Un intervalle qui ne fait que toucher la fenêtre n'y contribue pas.
    assert_eq!(
        tol39_common::delayed_r_min_m(32.0, 128.0 * DAY_S, 160.0 * DAY_S, &chain),
        Some(0.9 * AU_M)
    );
}

const MU_SUN: f64 = 1.327_124_400_41e20;

#[test]
fn the_conic_keeps_a_circular_orbit_circular_and_reaches_aphelion_at_half_a_period() {
    let r = AU_M;
    let v = (MU_SUN / r).sqrt();
    let period = 2.0 * std::f64::consts::PI * ((r * r * r) / MU_SUN).sqrt();
    for dt in [-0.3 * period, 0.1 * period, 2.7 * period] {
        let got = tol39_common::conic_r_m(MU_SUN, [r, 0.0, 0.0], [0.0, v, 0.0], dt);
        assert!((got - r).abs() < 1e-6 * r, "{dt} s : {got}");
    }
    // e = 0,5 depuis le périhélie q = a (1 - e) : à P/2, r = a (1 + e).
    let (a, e) = (2.0 * AU_M, 0.5);
    let q = a * (1.0 - e);
    let vq = (MU_SUN * (1.0 + e) / q).sqrt();
    let p = 2.0 * std::f64::consts::PI * ((a * a * a) / MU_SUN).sqrt();
    let aphelion = tol39_common::conic_r_m(MU_SUN, [q, 0.0, 0.0], [0.0, vq, 0.0], 0.5 * p);
    assert!((aphelion - a * (1.0 + e)).abs() < 1e-7 * a, "{aphelion}");
    // Même chose en arrière : la trajectoire est symétrique autour du périhélie.
    let back = tol39_common::conic_r_m(MU_SUN, [q, 0.0, 0.0], [0.0, vq, 0.0], -0.5 * p);
    assert!((back - aphelion).abs() < 1e-7 * a);
}

#[test]
fn the_conic_conserves_energy_on_a_hyperbola() {
    let r0 = [1.0 * AU_M, 0.0, 0.0];
    let v0 = [0.0, 1.5 * (MU_SUN / AU_M).sqrt(), 0.0];
    let energy = |r: f64, v2: f64| 0.5 * v2 - MU_SUN / r;
    let e0 = energy(AU_M, v0[1] * v0[1]);
    assert!(e0 > 0.0, "hyperbole");
    // r(t) croît de part et d'autre du périhélie et reste cohérent avec l'énergie : v² = 2 (E + mu/r) borne r.
    let mut previous = tol39_common::conic_r_m(MU_SUN, r0, v0, 0.0);
    for k in 1..=10 {
        let r = tol39_common::conic_r_m(MU_SUN, r0, v0, f64::from(k) * 30.0 * DAY_S);
        assert!(r > previous);
        assert!(2.0 * (e0 + MU_SUN / r) > 0.0);
        previous = r;
    }
}

#[test]
fn the_conic_r_min_samples_the_window_and_includes_both_ends() {
    let r = AU_M;
    let v = (MU_SUN / r).sqrt();
    let got = tol39_common::conic_r_min_m(
        MU_SUN,
        [r, 0.0, 0.0],
        [0.0, v, 0.0],
        0.0,
        -100.0 * DAY_S,
        -90.0 * DAY_S,
    );
    assert!((got - r).abs() < 1e-6 * r);
    // Excentrique : la fenêtre contenant le périhélie en donne la distance (échantillon 6 h : tolérance de 1 %).
    let (q, vq) = (0.3 * AU_M, (MU_SUN * 1.5 / (0.3 * AU_M)).sqrt());
    let got = tol39_common::conic_r_min_m(
        MU_SUN,
        [q, 0.0, 0.0],
        [0.0, vq, 0.0],
        0.0,
        -20.0 * DAY_S,
        20.0 * DAY_S,
    );
    assert!((got - q).abs() < 0.01 * q, "{got}");
}

#[test]
fn a_window_is_covered_only_when_neighbours_fill_it_without_gap() {
    let chain: Vec<(f64, f64, f64)> = (0..4)
        .map(|k| {
            (
                f64::from(k) * 32.0 * DAY_S,
                f64::from(k + 1) * 32.0 * DAY_S,
                AU_M,
            )
        })
        .collect();
    // [64, 96] retardé de 32 j : fenêtre [32, 64], couverte.
    assert!(tol39_common::window_covered(
        32.0,
        64.0 * DAY_S,
        96.0 * DAY_S,
        &chain
    ));
    // [0, 32] retardé de 32 j : fenêtre [-32, 0], hors plage.
    assert!(!tol39_common::window_covered(
        32.0,
        0.0,
        32.0 * DAY_S,
        &chain
    ));
    // [96, 128] retardé de 10 j : fenêtre [86, 118], dépasse la fin de la chaîne (128 incluse : couverte).
    assert!(tol39_common::window_covered(
        10.0,
        96.0 * DAY_S,
        128.0 * DAY_S,
        &chain
    ));
    // [96, 128] retardé de -10 j : fenêtre [106, 138], dépasse la fin.
    assert!(!tol39_common::window_covered(
        -10.0,
        96.0 * DAY_S,
        128.0 * DAY_S,
        &chain
    ));
    // Un trou dans la chaîne.
    let holey = vec![chain[0], chain[2]];
    assert!(!tol39_common::window_covered(
        0.0 + 1.0,
        33.0 * DAY_S,
        63.0 * DAY_S,
        &holey
    ));
}

/// Distance exacte à `dt` d'un état képlérien elliptique `(a, e, anomalie vraie initiale)`, par l'équation de Kepler.
fn kepler_exact_r(mu: f64, a: f64, e: f64, nu0: f64, dt: f64) -> f64 {
    let ecc_of = |nu: f64| {
        2.0 * pandora_sim::det_math::atan2(
            (1.0 - e).sqrt() * det_sin(nu / 2.0),
            (1.0 + e).sqrt() * det_cos(nu / 2.0),
        )
    };
    let e0 = ecc_of(nu0);
    let m0 = e0 - e * det_sin(e0);
    let n = (mu / (a * a * a)).sqrt();
    let m = m0 + n * dt;
    let mut ecc = m;
    for _ in 0..100 {
        ecc -= (ecc - e * det_sin(ecc) - m) / (1.0 - e * det_cos(ecc));
    }
    a * (1.0 - e * det_cos(ecc))
}

fn det_sin(x: f64) -> f64 {
    pandora_sim::det_math::sin(x)
}

fn det_cos(x: f64) -> f64 {
    pandora_sim::det_math::cos(x)
}

#[test]
fn the_conic_matches_exact_kepler_when_the_radial_velocity_is_not_zero_in_both_time_directions() {
    // Orbite de type comète : a = 3 au, e = 0,7, départ à l'anomalie vraie 100 deg (r.v != 0, r et v non orthogonaux).
    let (a, e) = (3.0 * AU_M, 0.7);
    let nu0 = 100.0_f64.to_radians();
    let p = a * (1.0 - e * e);
    let r = p / (1.0 + e * det_cos(nu0));
    let r0 = [r * det_cos(nu0), r * det_sin(nu0), 0.0];
    let vf = (MU_SUN / p).sqrt();
    let v0 = [-vf * det_sin(nu0), vf * (e + det_cos(nu0)), 0.0];
    let rv = r0[0] * v0[0] + r0[1] * v0[1];
    assert!(rv.abs() > 1e-3 * r * vf, "r.v doit être non nul : {rv}");
    let period = 2.0 * std::f64::consts::PI * (a * a * a / MU_SUN).sqrt();
    for fraction in [-1.7, -0.6, -0.1, 0.05, 0.3, 0.9, 1.7] {
        let dt = fraction * period;
        let got = tol39_common::conic_r_m(MU_SUN, r0, v0, dt);
        let want = kepler_exact_r(MU_SUN, a, e, nu0, dt);
        assert!(
            (got - want).abs() < 1e-7 * a,
            "dt = {fraction} P : {got} m contre {want} m (Kepler exact)"
        );
    }
}
