//! Lot 1d d'E1.2 : niveau `Analytic` d'un membre de sous-système (ADR-0029 § 1, `lunes-et-aplatissement.md` § 8), région seule.
//!
//! | Test | Critère |
//! |---|---|
//! | `tol_73_a_the_barycentre_stays_on_its_conic_to_8_ulp` | TOL-73 (a) : `|Somme mu_k r_k / mu_S - r_B|` <= 8 ulp(`|r_B|`) à tout instant |
//! | `tol_73_b_the_anchor_roundtrip_is_within_tol_41` | TOL-73 (b) : états à l'ancre contre les états donnés, bornes de TOL-41 avec `a` planétocentrique |
//! | `tol_73_c_a_moon_returns_after_whole_periods_within_tol_42` | TOL-73 (c) : propagation de la conique planétocentrique, borne de TOL-42 |
//! | `a_two_body_system_is_exact` | Pluton-Charon : un seul membre, problème à deux corps, centre de masse sur sa conique |
//! | `an_unbound_moon_is_refused_and_a_moon_of_its_planet_is_not_the_suns` | orbite non liée refusée ; le primaire d'une lune est sa planète |
//! | `a_change_re_anchors_keeping_the_absolute_states` | `SetState`, `RemoveObject` : ré-ancrage tout ou rien, indices décalés |

use pandora_events::Change;
use pandora_model::StateVector;
use pandora_sim::{ConicElements, elements_from_state, state_from_elements};
use pandora_world::region::{AnalyticGroup, AnalyticRegion, RegionPropagator};

const GM_SUN: f64 = 1.327_124_400_18e20;
const GM_PLANET: f64 = 1.266_865_34e17;
const GM_MOONS: [f64; 3] = [5.959_916e12, 3.202_739e12, 9.887_834e12];
const T0: f64 = 8.2e8;

fn ulp(x: f64) -> f64 {
    let x = x.abs();
    f64::from_bits(x.to_bits() + 1) - x
}

fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn el(a: f64, e: f64, i: f64, node: f64, arg: f64, m0: f64, mu: f64) -> ConicElements {
    ConicElements {
        a_m: a,
        e,
        i_rad: i,
        raan_rad: node,
        arg_periapsis_rad: arg,
        mean_anomaly_at_epoch_rad: m0,
        epoch_tdb_s: T0,
        mu_m3_per_s2: mu,
    }
}

/// Un Soleil (indice 0), la planète (1) et trois lunes (2 à 4) : états ABSOLUS construits par les formules de § 8 depuis des
/// coniques données (barycentre héliocentrique, lunes planétocentriques).
struct Scene {
    gm: Vec<f64>,
    states: Vec<StateVector>,
    barycentre: ConicElements,
    moons: Vec<ConicElements>,
}

fn scene() -> Scene {
    let mu_s = GM_PLANET + GM_MOONS.iter().sum::<f64>();
    let barycentre = el(7.78e11, 0.048, 0.0227, 1.75, 0.25, 0.4, GM_SUN + mu_s);
    let moons = vec![
        el(
            4.217e8,
            0.004,
            0.0004,
            0.5,
            1.0,
            0.3,
            GM_PLANET + GM_MOONS[0],
        ),
        el(
            6.711e8,
            0.009,
            0.0079,
            2.0,
            0.5,
            2.0,
            GM_PLANET + GM_MOONS[1],
        ),
        el(
            1.0704e9,
            0.0013,
            0.0033,
            1.2,
            4.0,
            5.0,
            GM_PLANET + GM_MOONS[2],
        ),
    ];
    let (rb, vb) = state_from_elements(&barycentre, T0).expect("barycentre");
    let d: Vec<([f64; 3], [f64; 3])> = moons
        .iter()
        .map(|m| state_from_elements(m, T0).expect("lune"))
        .collect();
    let (mut rho_p, mut drho_p) = ([0.0; 3], [0.0; 3]);
    for (k, (r, v)) in d.iter().enumerate() {
        for c in 0..3 {
            rho_p[c] -= GM_MOONS[k] / mu_s * r[c];
            drho_p[c] -= GM_MOONS[k] / mu_s * v[c];
        }
    }
    let planet = StateVector {
        position_m: add(rb, rho_p),
        velocity_m_per_s: add(vb, drho_p),
    };
    let mut states = vec![
        StateVector {
            position_m: [0.0; 3],
            velocity_m_per_s: [3.0, -2.0, 1.0],
        },
        planet,
    ];
    for (r, v) in &d {
        states.push(StateVector {
            position_m: add(planet.position_m, *r),
            velocity_m_per_s: add(planet.velocity_m_per_s, *v),
        });
    }
    let mut gm = vec![GM_SUN, GM_PLANET];
    gm.extend(GM_MOONS);
    Scene {
        gm,
        states,
        barycentre,
        moons,
    }
}

fn region_of(s: &Scene) -> AnalyticRegion {
    AnalyticRegion::with_groups(
        T0,
        0,
        s.gm.clone(),
        s.states.clone(),
        &[AnalyticGroup {
            planet: 1,
            moons: vec![2, 3, 4],
            residual_gm_m3_per_s2: 0.0,
        }],
    )
    .expect("région analytique")
}

#[test]
fn tol_73_a_the_barycentre_stays_on_its_conic_to_8_ulp() {
    let s = scene();
    let region = region_of(&s);
    let mu_s: f64 = s.gm[1..].iter().sum();
    let mut worst = 0.0_f64;
    for days in [0.0, 1.0, 11.86 * 365.25, 3.0e3, 12.0e3] {
        let t = T0 + days * 86_400.0;
        let b = region.barycentre_state(0, t).expect("barycentre");
        let mut sum = [0.0_f64; 3];
        for k in 1..5 {
            let r = region.state(k, t).expect("état").position_m;
            for (acc, x) in sum.iter_mut().zip(r) {
                *acc += s.gm[k] * x;
            }
        }
        for (c, total) in sum.iter().enumerate() {
            let diff = (total / mu_s - b.position_m[c]).abs();
            let bound = 8.0 * ulp(norm(b.position_m));
            worst = worst.max(diff / ulp(norm(b.position_m)));
            assert!(
                diff <= bound,
                "t = +{days} j, composante {c} : {diff:e} m > {bound:e} m"
            );
        }
    }
    println!("TOL-73 (a) : pire écart du barycentre : {worst:.2} ulp (borne : 8)");
}

/// Borne de TOL-41 : `20 eps a (1 + 0,05 / (1 - e))`.
fn tol_41_m(el: &ConicElements) -> f64 {
    20.0 * f64::EPSILON * el.a_m * (1.0 + 0.05 / (1.0 - el.e))
}

#[test]
fn tol_73_b_the_anchor_roundtrip_is_within_tol_41() {
    let s = scene();
    let region = region_of(&s);
    // L'état d'une lune est `B + rho_P + d_m` : deux additions de plus que la conique planétocentrique seule (arrondi de la
    // position absolue, une demi-unité en dernière place par addition, ici bornée à 4 ulp), et la conique du barycentre.
    let mut worst = 0.0_f64;
    for k in 1..5 {
        let got = region.state(k, T0).expect("état");
        let want = s.states[k];
        let dr = norm(sub(got.position_m, want.position_m));
        let mut bound = tol_41_m(&s.barycentre) + 4.0 * ulp(norm(want.position_m));
        if k > 1 {
            bound += tol_41_m(&s.moons[k - 2]);
        }
        worst = worst.max(dr / bound);
        assert!(dr <= bound, "objet {k} : {dr:e} m > {bound:e} m");
        // Vitesses relatives au Soleil : la région remplace celle du primaire par celle du barycentre de la région (reflet
        // ignoré, documenté), ce qui décale toutes les vitesses absolues de la même quantité.
        let (got_v, want_v) = (
            sub(
                got.velocity_m_per_s,
                region.state(0, T0).expect("Soleil").velocity_m_per_s,
            ),
            sub(want.velocity_m_per_s, s.states[0].velocity_m_per_s),
        );
        let dv = norm(sub(got_v, want_v));
        assert!(dv <= 1.0e-9 * norm(want_v), "objet {k} : dv = {dv:e}");
    }
    println!("TOL-73 (b) : pire |dr| / borne = {worst:.3}");
}

#[test]
fn tol_73_c_a_moon_returns_after_whole_periods_within_tol_42() {
    let s = scene();
    let region = region_of(&s);
    for (k, gm_moon) in GM_MOONS.iter().enumerate() {
        // Éléments que la région tire des états absolus donnés (même appel que son ancrage) : la période est la leur, pas celle
        // des éléments de construction de la scène (le bruit d'arrondi des positions absolues, ~10^-13 a, change `a`).
        let (rel_p, rel_v) = (
            sub(s.states[k + 2].position_m, s.states[1].position_m),
            sub(
                s.states[k + 2].velocity_m_per_s,
                s.states[1].velocity_m_per_s,
            ),
        );
        let m = elements_from_state(rel_p, rel_v, GM_PLANET + gm_moon, T0).expect("lune liée");
        let period = std::f64::consts::TAU * (m.a_m * m.a_m * m.a_m / m.mu_m3_per_s2).sqrt();
        for n in [1.0_f64, 100.0, 1.0e4] {
            let t = T0 + n * period;
            // Position planétocentrique : la différence de deux lectures absolues (arrondi du barycentre compris).
            let rel = |at: f64| {
                sub(
                    region.state(k + 2, at).expect("lune").position_m,
                    region.state(1, at).expect("planète").position_m,
                )
            };
            let (after, before) = (rel(t), rel(T0));
            let dr = norm(sub(after, before)) / m.a_m;
            let rounding =
                16.0 * ulp(norm(region.state(1, t).expect("planète").position_m)) / m.a_m;
            let bound = 20.0 * f64::EPSILON * (1.0 + 0.05 / (1.0 - m.e))
                + 8.0 * std::f64::consts::PI * f64::EPSILON * n
                + rounding;
            println!("TOL-73 (c) lune {k}, N = {n} : {dr:.3e} (borne {bound:.3e})");
            assert!(dr <= bound, "lune {k}, N = {n} : {dr:e} > {bound:e}");
        }
    }
}

#[test]
fn a_two_body_system_is_exact() {
    // Pluton-Charon : un seul membre. `rho_P = -(mu_m / mu_S) d` : le centre de masse reste sur sa conique.
    let (gm_planet, gm_moon) = (8.696e11, 1.058e11);
    let mu_s = gm_planet + gm_moon;
    let barycentre = el(5.9e12, 0.25, 0.3, 1.0, 2.0, 1.0, GM_SUN + mu_s);
    let moon = el(1.9591e7, 0.0, 0.0, 0.0, 0.0, 0.7, gm_planet + gm_moon);
    let (rb, vb) = state_from_elements(&barycentre, T0).expect("barycentre");
    let (d, dv) = state_from_elements(&moon, T0).expect("lune");
    let planet = StateVector {
        position_m: std::array::from_fn(|c| rb[c] - gm_moon / mu_s * d[c]),
        velocity_m_per_s: std::array::from_fn(|c| vb[c] - gm_moon / mu_s * dv[c]),
    };
    let charon = StateVector {
        position_m: add(planet.position_m, d),
        velocity_m_per_s: add(planet.velocity_m_per_s, dv),
    };
    let sun = StateVector {
        position_m: [0.0; 3],
        velocity_m_per_s: [0.0; 3],
    };
    let region = AnalyticRegion::with_groups(
        T0,
        0,
        vec![GM_SUN, gm_planet, gm_moon],
        vec![sun, planet, charon],
        &[AnalyticGroup {
            planet: 1,
            moons: vec![2],
            residual_gm_m3_per_s2: 0.0,
        }],
    )
    .expect("région");
    let t = T0 + 3.0e7;
    let (p, c) = (region.state(1, t).unwrap(), region.state(2, t).unwrap());
    let centre: [f64; 3] =
        std::array::from_fn(|k| (gm_planet * p.position_m[k] + gm_moon * c.position_m[k]) / mu_s);
    let on_conic = region.barycentre_state(0, t).unwrap().position_m;
    assert!(norm(sub(centre, on_conic)) <= 8.0 * ulp(norm(on_conic)));
    let separation = norm(sub(c.position_m, p.position_m));
    assert!(
        (separation - 1.9591e7).abs() <= 1.0e-6 * 1.9591e7,
        "{separation}"
    );
}

#[test]
fn an_unbound_moon_is_refused_and_a_moon_of_its_planet_is_not_the_suns() {
    let s = scene();
    // Le primaire d'une lune est sa planète : sans le système, l'orbite d'Io autour du Soleil est non liée à la vitesse de
    // Jupiter ajoutée (état refusé), avec le système elle est acceptée.
    let flat = AnalyticRegion::with_masses(T0, 0, s.gm.clone(), s.states.clone());
    let grouped = AnalyticRegion::with_groups(
        T0,
        0,
        s.gm.clone(),
        s.states.clone(),
        &[AnalyticGroup {
            planet: 1,
            moons: vec![2, 3, 4],
            residual_gm_m3_per_s2: 0.0,
        }],
    );
    assert!(grouped.is_ok());
    // Une lune lancée à 1,5 fois la vitesse de libération de sa planète n'est liée à aucun primaire : refusée.
    let mut fast = s.states.clone();
    let rel = sub(fast[2].velocity_m_per_s, fast[1].velocity_m_per_s);
    fast[2].velocity_m_per_s = add(fast[1].velocity_m_per_s, rel.map(|v| v * 3.0));
    let refused = AnalyticRegion::with_groups(
        T0,
        0,
        s.gm.clone(),
        fast,
        &[AnalyticGroup {
            planet: 1,
            moons: vec![2, 3, 4],
            residual_gm_m3_per_s2: 0.0,
        }],
    );
    assert!(refused.is_err(), "orbite non liée acceptée");
    println!(
        "sans système, l'état des lunes est lu comme celui d'orbiteurs du Soleil : {}",
        if flat.is_ok() { "accepté" } else { "refusé" }
    );
}

#[test]
fn a_change_re_anchors_keeping_the_absolute_states() {
    let s = scene();
    let mut region = region_of(&s);
    // Au seul instant du ré-ancrage (l'état absolu y est conservé) : la dynamique des objets restants change ensuite.
    let t = T0;
    let before: Vec<StateVector> = (0..5).map(|k| region.state(k, t).expect("état")).collect();
    // `RemoveObject` d'une lune : les indices suivants reculent, les autres états absolus restent.
    region
        .apply(
            &Change::RemoveObject {
                id: pandora_model::ObjectId(1),
            },
            Some(3),
        )
        .expect("retrait");
    region.advance_to(t).expect("avance");
    let after_remove: Vec<StateVector> = [0, 1, 2, 3]
        .iter()
        .map(|k| region.state(*k, t).expect("état"))
        .collect();
    let slack = |x: f64| 8.0 * ulp(x.abs().max(1.0));
    // Sans la lune 3, l'état absolu des objets 0, 1, 2 est conservé (le barycentre est recalculé : quelques ulp), la lune 4
    // est devenue l'indice 3.
    for (k, old) in [(0, 0), (1, 1), (2, 2), (3, 4)] {
        let (a, b) = (after_remove[k], before[old]);
        let dr = norm(sub(a.position_m, b.position_m));
        assert!(
            dr <= 1.0e-3 + slack(norm(b.position_m)),
            "objet {old} : {dr:e}"
        );
    }
    // `SetState` d'une lune : l'état donné est repris à l'instant courant.
    let moved = StateVector {
        position_m: add(after_remove[2].position_m, [1.0e3, 0.0, 0.0]),
        velocity_m_per_s: after_remove[2].velocity_m_per_s,
    };
    region
        .apply(
            &Change::SetState {
                id: pandora_model::ObjectId(1),
                state: moved,
            },
            Some(2),
        )
        .expect("état");
    let read = region.state(2, t).expect("état");
    assert!(norm(sub(read.position_m, moved.position_m)) <= 1.0e-3 + slack(norm(moved.position_m)));
}

/// Lot 4b (`lunes-et-aplatissement.md` § 8) : la conique du barycentre porte `GM_primaire + mu_S + delta_B` ; celles des lunes ne
/// changent pas. Le barycentre part de son état et suit la conique de ce GM, pas celle de `GM_primaire + mu_S`.
#[test]
fn the_barycentre_conic_carries_the_residual_and_the_moons_do_not() {
    let s = scene();
    let delta = 2.258_557e9; // Jupiter, m^3/s^2
    let with = AnalyticRegion::with_groups(
        T0,
        0,
        s.gm.clone(),
        s.states.clone(),
        &[AnalyticGroup {
            planet: 1,
            moons: vec![2, 3, 4],
            residual_gm_m3_per_s2: delta,
        }],
    )
    .expect("région avec résidu");
    let without = region_of(&s);
    let mu_s = GM_PLANET + GM_MOONS.iter().sum::<f64>();
    // Le primaire (mouvement rectiligne) est le même des deux côtés : seule la différence des deux coniques du barycentre est
    // comparée, à celle des deux coniques de Kepler de GM `GM_primaire + mu_S + delta_B` et `GM_primaire + mu_S`.
    let b0 = without.barycentre_state(0, T0).expect("barycentre");
    // Vitesse du primaire de la région : celle du centre de masse `Somme GM v / Somme GM` (documentée de `with_masses`).
    let total: f64 = s.gm.iter().sum();
    let primary_v: [f64; 3] = std::array::from_fn(|c| {
        s.gm.iter()
            .zip(&s.states)
            .map(|(g, st)| g * st.velocity_m_per_s[c])
            .sum::<f64>()
            / total
    });
    let rel0 = (b0.position_m, sub(b0.velocity_m_per_s, primary_v));
    let t = T0 + 4.0e8;
    let kepler = |mu: f64| {
        let el = elements_from_state(rel0.0, rel0.1, mu, T0).expect("éléments");
        state_from_elements(&el, t).expect("état").0
    };
    let shift = sub(
        with.barycentre_state(0, t).expect("barycentre").position_m,
        without
            .barycentre_state(0, t)
            .expect("barycentre")
            .position_m,
    );
    let want = sub(kepler(GM_SUN + mu_s + delta), kepler(GM_SUN + mu_s));
    assert!(
        norm(want) > 1.0,
        "le résidu doit changer la conique : {:e} m",
        norm(want)
    );
    assert!(
        norm(sub(shift, want)) < 1.0e-2 * norm(want),
        "décalage {:e} m contre {:e} m",
        norm(shift),
        norm(want)
    );
    // Les lunes : même position relative à la planète avec ou sans résidu.
    for k in 2..5 {
        let rel = |r: &AnalyticRegion| {
            sub(
                r.state(k, t).expect("lune").position_m,
                r.state(1, t).expect("planète").position_m,
            )
        };
        assert!(norm(sub(rel(&with), rel(&without))) < 1.0e-3, "lune {k}");
    }
}
