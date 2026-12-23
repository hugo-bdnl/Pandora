//! Lot 1b-1 d'E2.1 : placement (CA-173, TOL-83) et orientation (CA-172, TOL-84), creation-astres.md §§ 4 et 5.

mod e21_support;

use e21_support::*;
use pandora_content::creator::{
    Centre, CentreKind, OrbitElements, PlaneBasis, ReferencePlane, default_plane, orbit_basis,
    orbit_from_state, pole_after_obliquity_change, pole_from_obliquity,
    prime_meridian_after_period_change, prime_meridian_at_creation, reference_basis,
    state_from_orbit,
};
use pandora_model::StateVector;
use pandora_sim::IauPole;
use pandora_sim::det_math::{atan2, cos, sin};

const TAU: f64 = std::f64::consts::TAU;
const TOL_83_FACTOR: f64 = 20.0;
const TOL_84_A_DEG: f64 = 2.0e-6;
const TOL_84_B_DEG: f64 = 1.0e-9;
const TOL_84_CD_DEG: f64 = 1.0e-6;

fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn angle(d: f64) -> f64 {
    (d - TAU * (d / TAU).round()).abs()
}

fn ulp(x: f64) -> f64 {
    let x = x.abs();
    f64::from_bits(x.to_bits() + 1) - x
}

#[test]
fn elements_round_trip_tol_83_ca_173() {
    let at = |p: [f64; 3], v: [f64; 3], gm: f64| Centre {
        position_m: p,
        velocity_m_per_s: v,
        gm_m3_per_s2: gm,
    };
    let far = [9.9e14 * 0.6, -9.9e14 * 0.64, 9.9e14 * 0.48];
    let pair = |o: [f64; 3]| {
        Centre::pair(
            &at([o[0] + 0.1 * AU, o[1], o[2]], [0.0, 2.0e4, 0.0], MSUN),
            &at(
                [o[0] - 0.1 * AU, o[1], o[2]],
                [0.0, -2.0e4, 1.0e2],
                0.3 * MSUN,
            ),
        )
    };
    let centres = [
        ("Soleil", at([0.0; 3], [0.0; 3], MSUN)),
        (
            "Terre",
            at([1.0e11, 1.1e11, 4.0e10], [-2.3e4, 1.8e4, 7.0e3], MEARTH),
        ),
        ("paire", pair([0.0; 3])),
        ("Soleil lointain", at(far, [6.0e3, 1.0e3, -2.0e3], MSUN)),
        ("Terre lointaine", at(far, [-2.3e4, 1.8e4, 7.0e3], MEARTH)),
        ("paire lointaine", pair(far)),
    ];
    let planes = [
        reference_basis(ReferencePlane::Icrf, None).1,
        reference_basis(ReferencePlane::EclipticJ2000, None).1,
        reference_basis(ReferencePlane::CenterEquator, Some((0.7, 0.4))).1,
    ];
    let (mut worst, mut cases) = (0.0_f64, 0_u32);
    for (name, centre) in &centres {
        // Autour d'une planète, des orbites de lune ; ailleurs, de 0,05 à 30 au.
        let axes: &[f64] = if centre.gm_m3_per_s2 < 1.0e16 {
            &[2.0e7, 3.8e8]
        } else {
            &[0.05 * AU, AU, 30.0 * AU]
        };
        for plane in &planes {
            for &a in axes {
                for e in [0.0, 0.05, 0.6, 0.95] {
                    for i in [0.0, 1.2, 2.9] {
                        for (node, argp, anomaly) in
                            [(0.0, 0.0, 0.0), (2.1, 4.0, 1.0), (5.5, 0.3, 3.1)]
                        {
                            let el = OrbitElements {
                                semi_major_axis_m: a,
                                eccentricity: e,
                                inclination_rad: i,
                                ascending_node_rad: node,
                                arg_periapsis_rad: argp,
                                mean_anomaly_rad: anomaly,
                            };
                            let gm_new = MEARTH;
                            let state =
                                state_from_orbit(centre, gm_new, plane, &el, 8.0e8).expect("état");
                            let back = orbit_from_state(centre, gm_new, plane, &state, 8.0e8)
                                .expect("relecture");
                            let mu = centre.gm_m3_per_s2 + gm_new;
                            let q = a * (1.0 - e);
                            let va = (mu / a * (1.0 - e) / (1.0 + e)).sqrt();
                            let eta = 4.0 * f64::EPSILON
                                + ulp(norm(centre.position_m).max(q)) / q
                                + ulp(norm(centre.velocity_m_per_s).max(va)) / va;
                            let d_node = back.ascending_node_rad - node;
                            let d_argp = back.arg_periapsis_rad - argp;
                            let d_anomaly = back.mean_anomaly_rad - anomaly;
                            let mut errors = vec![
                                (1.0 - e) * (back.semi_major_axis_m - a).abs() / a,
                                (back.eccentricity - e).abs(),
                                (back.inclination_rad - i).abs(),
                            ];
                            if i == 0.0 {
                                // CRA § 4 : Ω n'a pas de sens à i = 0, comparer Ω + ω + M (ou Ω + ω si e > 0,1).
                                if e <= 0.1 {
                                    errors.push((1.0 - e) * angle(d_node + d_argp + d_anomaly));
                                } else {
                                    errors.push(e * angle(d_node + d_argp));
                                    errors.push(e * (1.0 - e) * angle(d_anomaly));
                                }
                            } else {
                                errors.push(sin(i) * angle(d_node));
                                if e <= 0.1 {
                                    errors.push(sin(i) * (1.0 - e) * angle(d_argp + d_anomaly));
                                } else {
                                    errors.push(e * angle(d_argp));
                                    errors.push(e * (1.0 - e) * angle(d_anomaly));
                                }
                            }
                            let ratio = errors.iter().fold(0.0_f64, |m, x| m.max(*x)) / eta;
                            worst = worst.max(ratio);
                            cases += 1;
                            assert!(
                                ratio <= TOL_83_FACTOR,
                                "{name} a={a} e={e} i={i} : {ratio} eta {errors:?}"
                            );
                        }
                    }
                }
            }
        }
    }
    println!("TOL-83 : pire {worst:.2} eta (<= {TOL_83_FACTOR}), {cases} cas");
}

#[test]
fn a_pair_centre_is_the_barycentre() {
    let a = Centre {
        position_m: [3.0, 0.0, 0.0],
        velocity_m_per_s: [0.0, 4.0, 0.0],
        gm_m3_per_s2: 1.0,
    };
    let b = Centre {
        position_m: [-1.0, 0.0, 0.0],
        velocity_m_per_s: [0.0, 0.0, 0.0],
        gm_m3_per_s2: 3.0,
    };
    let c = Centre::pair(&a, &b);
    assert_eq!(
        (c.position_m, c.velocity_m_per_s, c.gm_m3_per_s2),
        ([0.0; 3], [0.0, 1.0, 0.0], 4.0)
    );
}

#[test]
fn placement_refuses_unbound_and_out_of_range_orbits() {
    let centre = Centre {
        position_m: [0.0; 3],
        velocity_m_per_s: [0.0; 3],
        gm_m3_per_s2: MSUN,
    };
    let plane = reference_basis(ReferencePlane::Icrf, None).1;
    let try_orbit = |el: OrbitElements| state_from_orbit(&centre, MEARTH, &plane, &el, 0.0).is_ok();
    assert!(try_orbit(orbit(AU, 0.0, 180.0, 0.0)));
    for bad in [
        orbit(AU, 1.0, 0.0, 0.0),
        orbit(AU, -0.1, 0.0, 0.0),
        orbit(0.0, 0.0, 0.0, 0.0),
        orbit(-AU, 0.0, 0.0, 0.0),
        orbit(AU, 0.0, 181.0, 0.0),
        orbit(AU, 0.0, -1.0, 0.0),
        orbit(f64::NAN, 0.0, 0.0, 0.0),
        orbit(AU, 0.0, 0.0, f64::INFINITY),
        // |r_c| + a (1 + e) > 1e15 m : apoastre au-delà, même si le corps démarre au périastre.
        orbit(6.0e14, 0.7, 0.0, 0.0),
    ] {
        assert!(!try_orbit(bad), "{bad:?}");
    }
}

#[test]
fn default_planes_follow_g_5() {
    use ReferencePlane::{CenterEquator, EclipticJ2000};
    assert_eq!(default_plane(CentreKind::Star, true), EclipticJ2000);
    assert_eq!(default_plane(CentreKind::Pair, false), EclipticJ2000);
    assert_eq!(default_plane(CentreKind::Body, true), CenterEquator);
    assert_eq!(default_plane(CentreKind::Body, false), EclipticJ2000);
    // Centre sans pôle : écliptique, et c'est ce plan qui est rendu pour être écrit.
    assert_eq!(reference_basis(CenterEquator, None).0, EclipticJ2000);
    // Équateur du centre : normale = pôle, origine = nœud (−sin α0, cos α0, 0).
    let (alpha, delta) = (0.7, 0.4);
    let basis: PlaneBasis = reference_basis(CenterEquator, Some((alpha, delta))).1;
    let z = [cos(delta) * cos(alpha), cos(delta) * sin(alpha), sin(delta)];
    for c in 0..3 {
        assert!((basis.z[c] - z[c]).abs() <= 1.0e-15);
        assert!((basis.x[c] - [-sin(alpha), cos(alpha), 0.0][c]).abs() <= 1.0e-15);
    }
    // Écliptique : 84 381,448″ autour de x.
    let eps = 84_381.448 / 3600.0 * DEG;
    let ecl = reference_basis(EclipticJ2000, None).1;
    assert_eq!(ecl.x, [1.0, 0.0, 0.0]);
    assert!((ecl.z[1] + sin(eps)).abs() <= 1.0e-15 && (ecl.z[2] - cos(eps)).abs() <= 1.0e-15);
}

#[test]
fn pole_table_tol_84_a() {
    let ecl = reference_basis(ReferencePlane::EclipticJ2000, None).1;
    // (ε ; i ; Ω en degrés) -> (α0, δ0 en degrés). α n'est pas comparé au pôle céleste.
    let mut worst = 0.0_f64;
    for (obliquity, i, node, alpha, delta) in [
        (0.0, 0.0, 0.0, Some(270.0), 66.560_709),
        (84_381.448 / 3600.0, 0.0, 0.0, None, 90.0),
        (97.77, 0.0, 0.0, Some(90.0), 15.669_291),
        (30.0, 10.0, 50.0, Some(213.296_891), 71.732_049),
        (180.0, 0.0, 0.0, Some(90.0), -66.560_709),
    ] {
        let pole = pole_from_obliquity(&orbit_basis(&ecl, i * DEG, node * DEG), obliquity * DEG);
        assert!((0.0..TAU).contains(&pole.alpha0_rad), "{}", pole.alpha0_rad);
        let d_delta = (pole.delta0_rad / DEG - delta).abs();
        let d_alpha = alpha.map_or(0.0, |a: f64| angle(pole.alpha0_rad - a * DEG) / DEG);
        worst = worst.max(d_delta).max(d_alpha);
        assert!(
            d_delta <= TOL_84_A_DEG && d_alpha <= TOL_84_A_DEG,
            "ε={obliquity} : {d_alpha} {d_delta}"
        );
    }
    println!("TOL-84 (a) : pire {worst:e}° (<= {TOL_84_A_DEG:e}°)");
}

#[test]
fn axis_to_orbit_normal_angle_is_the_obliquity_tol_84_b() {
    let mut worst = 0.0_f64;
    for plane in [ReferencePlane::Icrf, ReferencePlane::EclipticJ2000] {
        let plane = reference_basis(plane, None).1;
        for obliquity in [0.0, 1.0e-6, 23.44, 90.0, 97.77, 179.0, 180.0] {
            for (i, node) in [(0.0, 0.0), (10.0, 50.0), (135.0, 300.0)] {
                let basis = orbit_basis(&plane, i * DEG, node * DEG);
                let pole = pole_from_obliquity(&basis, obliquity * DEG);
                let k = [
                    cos(pole.delta0_rad) * cos(pole.alpha0_rad),
                    cos(pole.delta0_rad) * sin(pole.alpha0_rad),
                    sin(pole.delta0_rad),
                ];
                let h = basis.normal;
                let cross = [
                    k[1] * h[2] - k[2] * h[1],
                    k[2] * h[0] - k[0] * h[2],
                    k[0] * h[1] - k[1] * h[0],
                ];
                let measured = atan2(norm(cross), k[0] * h[0] + k[1] * h[1] + k[2] * h[2]) / DEG;
                worst = worst.max((measured - obliquity).abs());
            }
        }
    }
    println!("TOL-84 (b) : pire {worst:e}° (<= {TOL_84_B_DEG:e}°)");
    assert!(worst <= TOL_84_B_DEG);
}

fn model(w0: f64, period_s: f64) -> IauPole {
    IauPole::uniform_rotation(1.0, 0.5, w0, period_s).expect("pôle")
}

/// Écart en degrés entre deux angles en degrés.
fn d_deg(a: f64, b: f64) -> f64 {
    let d = a - b;
    (d - 360.0 * (d / 360.0).round()).abs()
}

#[test]
fn prime_meridian_advance_and_period_change_tol_84_cd_ca_172() {
    let (mut worst_c, mut worst_d) = (0.0_f64, 0.0_f64);
    // t_e en 2026 et changement en 2076 (P = 2 h : Ẇ d ~ 1e8 degrés).
    for period in [2.0 * 3600.0, 24.0 * 3600.0] {
        for t_e in [8.3e8, -3.0e8] {
            let w0 = prime_meridian_at_creation(period, t_e);
            assert!((0.0..TAU).contains(&w0));
            let spin = model(w0, period);
            let w = |m: &IauPole, t: f64| m.prime_meridian_deg(t).expect("W");
            // Méridien origine au nœud à t_e.
            worst_c = worst_c.max(d_deg(w(&spin, t_e), 0.0));
            for t in [t_e, 2.4e9] {
                worst_c = worst_c.max(d_deg(w(&spin, t + period), w(&spin, t)));
                worst_c = worst_c.max(d_deg(w(&spin, t + 0.25 * period), w(&spin, t) + 90.0));
            }
            for new_period in [2.0 * 3600.0, 9.924_92 * 3600.0, 25.379_995 * 86_400.0] {
                let t_m = 2.4e9;
                let w1 =
                    prime_meridian_after_period_change(w0, period, new_period, t_m).expect("W0'");
                assert!((0.0..TAU).contains(&w1));
                worst_d = worst_d.max(d_deg(w(&model(w1, new_period), t_m), w(&spin, t_m)));
            }
        }
    }
    println!("TOL-84 (c) : {worst_c:e}°, (d) : {worst_d:e}° (<= {TOL_84_CD_DEG:e}°)");
    assert!(worst_c <= TOL_84_CD_DEG && worst_d <= TOL_84_CD_DEG);
}

#[test]
fn obliquity_change_uses_the_osculating_orbit_or_the_plane() {
    let plane = reference_basis(ReferencePlane::EclipticJ2000, None).1;
    let centre = Centre {
        position_m: [1.0e9, 2.0e9, 0.0],
        velocity_m_per_s: [10.0, 0.0, 0.0],
        gm_m3_per_s2: MSUN,
    };
    let same = |a: pandora_content::creator::PoleRadec, b: pandora_content::creator::PoleRadec| {
        angle(a.alpha0_rad - b.alpha0_rad) <= 1.0e-12
            && (a.delta0_rad - b.delta0_rad).abs() <= 1.0e-12
    };
    let el = orbit(AU, 0.2, 10.0, 40.0);
    let el = OrbitElements {
        ascending_node_rad: 50.0 * DEG,
        ..el
    };
    let state = state_from_orbit(&centre, MEARTH, &plane, &el, 0.0).expect("état");
    let expected = pole_from_obliquity(&orbit_basis(&plane, 10.0 * DEG, 50.0 * DEG), 30.0 * DEG);
    assert!(same(
        pole_after_obliquity_change(&plane, Some(&centre), MEARTH, &state, 30.0 * DEG),
        expected
    ));
    // Orbite dans le plan : Ω n'a pas de sens, l'origine du plan est reprise (et non un azimut dû à l'arrondi).
    let flat =
        state_from_orbit(&centre, MEARTH, &plane, &orbit(AU, 0.0, 0.0, 77.0), 0.0).expect("état");
    let flat_pole = pole_from_obliquity(&orbit_basis(&plane, 0.0, 0.0), 30.0 * DEG);
    assert!(same(
        pole_after_obliquity_change(&plane, Some(&centre), MEARTH, &flat, 30.0 * DEG),
        flat_pole
    ));
    // Centre disparu ou orbite non liée : plan de référence.
    assert!(same(
        pole_after_obliquity_change(&plane, None, MEARTH, &state, 30.0 * DEG),
        flat_pole
    ));
    let gone = StateVector {
        velocity_m_per_s: [1.0e6, 0.0, 0.0],
        ..state
    };
    assert!(same(
        pole_after_obliquity_change(&plane, Some(&centre), MEARTH, &gone, 30.0 * DEG),
        flat_pole
    ));
}
