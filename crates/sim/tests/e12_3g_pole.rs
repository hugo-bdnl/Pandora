//! Lot 3g d'E1.2 (D136, CA-128) : méridien origine `W` du modèle de pôle IAU et rotation « repère sphère -> ICRF »
//! (`docs/physics/orientation-corps.md` § 2, `TOL-80` (c)).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `a_pole_without_w_has_no_orientation` | sans `W` : `None` (le zonal, la collision et le codec ne le portent pas) |
//! | `w_is_polynomial_plus_periodic_terms_reduced_modulo_360` | `W = w0 + w1 d + w2 d^2 + somme P sin(theta)` à la main |
//! | `the_orientation_axis_is_the_zonal_pole` | `q * Y = direction_at(t)` à 1e-15 près, pôle de la Terre au-delà de 90 degrés compris |
//! | `the_prime_meridian_leaves_the_node_at_w_zero` | `W = 0` : longitude 0 au noeud ascendant `alpha0 + 90`, l'est vers `-Z` |
//! | `w_models_are_validated` | valeur non finie, indice hors de la table |
//! | `the_pole_of_a_model_with_w_equals_the_pole_of_the_same_model_without_w_bit_for_bit` | la physique ne change pas |

use pandora_sim::det_math::{atan2, sin};
use pandora_sim::{IauPole, PoleAngle};

const DAY_S: f64 = 86_400.0;

fn rotate(q: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    // v' = v + 2 w (u x v) + 2 u x (u x v), u = (x, y, z)
    let u = [q[0], q[1], q[2]];
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let t = cross(u, v).map(|c| 2.0 * c);
    let ut = cross(u, t);
    [0, 1, 2].map(|k| v[k] + q[3] * t[k] + ut[k])
}

fn angle_between(a: [f64; 3], b: [f64; 3]) -> f64 {
    let cross = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    let sin_angle = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
    let cos = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    atan2(sin_angle, cos)
}

/// Terre de `pck00011` (`BODY399_*`) : pôle séculaire seul, `W = 190,147 + 360,9856235 d`.
fn earth() -> IauPole {
    IauPole::new(
        [0.0, -0.641, 0.0],
        [90.0, -0.557, 0.0],
        vec![],
        vec![],
        vec![],
    )
    .unwrap()
    .with_prime_meridian([190.147, 360.985_623_5, 0.0], vec![])
    .unwrap()
}

/// Un modèle à angle périodique : `theta = 30 + 1000 T`, `alpha0 = 10 + 2 sin theta`, `delta0 = 50 + 3 cos theta`,
/// `W = 5 + 100 d + 1e-3 d^2 + 4 sin theta`.
fn periodic() -> IauPole {
    IauPole::new(
        [10.0, 0.0, 0.0],
        [50.0, 0.0, 0.0],
        vec![PoleAngle {
            phase_deg: 30.0,
            rate_deg_per_cy: 1000.0,
            accel_deg_per_cy2: 0.0,
        }],
        vec![(0, 2.0)],
        vec![(0, 3.0)],
    )
    .unwrap()
    .with_prime_meridian([5.0, 100.0, 1.0e-3], vec![(0, 4.0)])
    .unwrap()
}

#[test]
fn a_pole_without_w_has_no_orientation() {
    let pole = IauPole::new([0.0; 3], [90.0, 0.0, 0.0], vec![], vec![], vec![]).unwrap();
    assert!(!pole.has_prime_meridian());
    assert_eq!(pole.prime_meridian_deg(1.0e8), None);
    assert_eq!(pole.orientation_xyzw(1.0e8), None);
    assert!(earth().has_prime_meridian());
}

#[test]
fn w_is_polynomial_plus_periodic_terms_reduced_modulo_360() {
    let pole = periodic();
    for t in [-3.0e9, -1.0, 0.0, 8.36e8, 2.4e9] {
        let d = t / DAY_S;
        let cy = t / (36_525.0 * DAY_S);
        let theta = (30.0 + 1000.0 * cy).to_radians();
        let expected = (5.0 + 100.0 * d + 1.0e-3 * d * d + 4.0 * sin(theta)).rem_euclid(360.0);
        let got = pole.prime_meridian_deg(t).unwrap();
        assert!((0.0..360.0).contains(&got), "{got}");
        // Les sinus de la std et de libm diffèrent de 1 ulp ; `W` perd ~1e-7 degré sur 1e9 s : marge 1e-6.
        let gap = (got - expected + 180.0).rem_euclid(360.0) - 180.0;
        assert!(gap.abs() < 1.0e-6, "t = {t} : {got} contre {expected}");
    }
}

#[test]
fn the_orientation_axis_is_the_zonal_pole() {
    for pole in [earth(), periodic()] {
        // 1900 (delta0 de la Terre > 90 degrés avant 2000), J2000, 2026, 2300.
        for t in [-3.15e9, 0.0, 8.36e8, 9.5e9] {
            let q = pole.orientation_xyzw(t).unwrap();
            let norm = q.iter().map(|c| c * c).sum::<f64>().sqrt();
            assert!(
                (norm - 1.0).abs() < 1.0e-15,
                "quaternion non unitaire : {norm}"
            );
            let axis = rotate(q, [0.0, 1.0, 0.0]);
            let zonal = pole.direction_at(t);
            assert!(
                angle_between(axis, zonal) <= 1.0e-12,
                "t = {t} : {axis:?} contre {zonal:?}"
            );
        }
    }
}

#[test]
fn the_prime_meridian_leaves_the_node_at_w_zero() {
    // Pôle sur +Z (alpha0 = 0, delta0 = 90) et W = 0 : le noeud ascendant est à alpha0 + 90 = +Y ICRF, longitude 0 = +X sphère.
    let pole = IauPole::new([0.0; 3], [90.0, 0.0, 0.0], vec![], vec![], vec![])
        .unwrap()
        .with_prime_meridian([0.0; 3], vec![])
        .unwrap();
    let q = pole.orientation_xyzw(0.0).unwrap();
    let lon0 = rotate(q, [1.0, 0.0, 0.0]);
    assert!(angle_between(lon0, [0.0, 1.0, 0.0]) < 1.0e-14, "{lon0:?}");
    // Longitude est croissante vers -Z sphère : à l'est du méridien 0 d'un pôle +Z, on va de +Y vers -X.
    let east = rotate(q, [0.0, 0.0, -1.0]);
    assert!(angle_between(east, [-1.0, 0.0, 0.0]) < 1.0e-14, "{east:?}");
    // W = 90 : la longitude 0 passe à -X ... c'est le méridien 90 qui est au noeud : lon 0 tourne de +90 vers l'est.
    let turned = IauPole::new([0.0; 3], [90.0, 0.0, 0.0], vec![], vec![], vec![])
        .unwrap()
        .with_prime_meridian([90.0, 0.0, 0.0], vec![])
        .unwrap();
    let lon0 = rotate(turned.orientation_xyzw(0.0).unwrap(), [1.0, 0.0, 0.0]);
    assert!(angle_between(lon0, [-1.0, 0.0, 0.0]) < 1.0e-14, "{lon0:?}");
}

#[test]
fn w_models_are_validated() {
    let base = || IauPole::new([0.0; 3], [90.0, 0.0, 0.0], vec![], vec![], vec![]).unwrap();
    assert!(
        base()
            .with_prime_meridian([f64::NAN, 0.0, 0.0], vec![])
            .is_err()
    );
    assert!(
        base()
            .with_prime_meridian([0.0, f64::INFINITY, 0.0], vec![])
            .is_err()
    );
    assert!(
        base()
            .with_prime_meridian([0.0; 3], vec![(0, 1.0)])
            .is_err()
    );
    let one_angle = IauPole::new(
        [0.0; 3],
        [90.0, 0.0, 0.0],
        vec![PoleAngle {
            phase_deg: 0.0,
            rate_deg_per_cy: 1.0,
            accel_deg_per_cy2: 0.0,
        }],
        vec![],
        vec![],
    )
    .unwrap();
    assert!(
        one_angle
            .clone()
            .with_prime_meridian([0.0; 3], vec![(0, f64::NAN)])
            .is_err()
    );
    assert!(
        one_angle
            .clone()
            .with_prime_meridian([0.0; 3], vec![(1, 1.0)])
            .is_err()
    );
    assert!(
        one_angle
            .with_prime_meridian([0.0; 3], vec![(0, 1.0)])
            .is_ok()
    );
}

#[test]
fn the_pole_of_a_model_with_w_equals_the_pole_of_the_same_model_without_w_bit_for_bit() {
    let with = periodic();
    let without = IauPole::new(
        [10.0, 0.0, 0.0],
        [50.0, 0.0, 0.0],
        vec![PoleAngle {
            phase_deg: 30.0,
            rate_deg_per_cy: 1000.0,
            accel_deg_per_cy2: 0.0,
        }],
        vec![(0, 2.0)],
        vec![(0, 3.0)],
    )
    .unwrap();
    for t in [-3.0e9, 0.0, 8.36e8, 2.4e9] {
        assert_eq!(with.angles_deg(t), without.angles_deg(t));
        assert_eq!(with.direction_at(t), without.direction_at(t));
    }
}
