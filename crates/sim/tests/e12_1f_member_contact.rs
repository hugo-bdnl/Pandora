//! Lot 1f d'E1.2, passe 2 : détection des contacts internes d'un système sur le polynôme d'un pas (CA-113).
//!
//! Polynômes à mouvement rectiligne uniforme (accélération et coefficients `b` nuls) : l'instant du contact est analytique.
//!
//! | Test | Contrôle |
//! |---|---|
//! | `a_moon_reaches_the_ellipsoid_at_the_pole` | lune vers le pôle : contact quand la distance à la surface vaut `R_lune`, pas à la sphère |
//! | `a_moon_reaches_the_ellipsoid_at_the_equator` | lune vers l'équateur : `a + R_lune` |
//! | `two_moons_touch_as_spheres` | lune contre lune : `R_1 + R_2` |
//! | `a_moon_that_misses_gives_no_contact` | lune qui passe à côté : aucun contact |
//! | `without_an_ellipsoid_the_planet_is_a_sphere` | planète sans ellipsoïde (Pluton) : sphère |

use pandora_sim::StepPolynomial;
use pandora_sim::ellipsoid::Ellipsoid;
use pandora_sim::iau_pole::IauPole;
use pandora_sim::subsystem::{ContactWatch, earliest_member_contact};

const A_M: f64 = 60_268.0e3;
const C_M: f64 = 54_364.0e3;
const MOON_RADIUS_M: f64 = 2_574.76e3;
/// `TOL-24` ; l'instant du contact analytique est retrouvé bien en deçà.
const TIME_TOL_S: f64 = 1.0e-6;

/// Pôle fixe selon `+z` (`alpha0 = 0`, `delta0 = 90 deg`).
fn z_pole() -> IauPole {
    IauPole::new([0.0, 0.0, 0.0], [90.0, 0.0, 0.0], vec![], vec![], vec![]).expect("pôle")
}

/// Pas `[0, dt_s]` de membres en mouvement rectiligne uniforme : `(position, vitesse)` par membre.
fn linear_step(dt_s: f64, members: &[([f64; 3], [f64; 3])]) -> StepPolynomial {
    let mut p = StepPolynomial::zeroed(3 * members.len());
    p.t0_tdb_s = 0.0;
    p.dt_s = dt_s;
    p.t1_tdb_s = dt_s;
    for (i, (x, v)) in members.iter().enumerate() {
        p.position_m[3 * i..3 * i + 3].copy_from_slice(x);
        p.velocity_m_per_s[3 * i..3 * i + 3].copy_from_slice(v);
    }
    p
}

fn saturn_watch() -> ContactWatch {
    ContactWatch {
        radii_m: vec![58_232.0e3, MOON_RADIUS_M],
        planet: Some(Ellipsoid::new(A_M, C_M).expect("ellipsoïde")),
    }
}

const GM: [f64; 3] = [3.7931e16, 8.978e12, 8.978e12];

#[test]
fn a_moon_reaches_the_ellipsoid_at_the_pole() {
    let (z0, v) = (70.0e6, -1.0e4);
    let step = linear_step(
        3_000.0,
        &[([0.0; 3], [0.0; 3]), ([0.0, 0.0, z0], [0.0, 0.0, v])],
    );
    let c = earliest_member_contact(&step, &GM[..2], &saturn_watch(), &z_pole()).expect("contact");
    let expected = (z0 - (C_M + MOON_RADIUS_M)) / -v;
    assert_eq!((c.a, c.b), (0, 1));
    assert!(
        (c.t_tdb_s - expected).abs() <= TIME_TOL_S,
        "{} contre {expected}",
        c.t_tdb_s
    );
    // La sphère de rayon moyen aurait touché bien plus tôt (3,5 s de vol = 35 km de plus ici, et 5,3 millions de mètres de moins).
    let sphere = (z0 - (58_232.0e3 + MOON_RADIUS_M)) / -v;
    assert!(
        c.t_tdb_s > sphere + 100.0,
        "{} contre la sphère {sphere}",
        c.t_tdb_s
    );
}

#[test]
fn a_moon_reaches_the_ellipsoid_at_the_equator() {
    let (x0, v) = (80.0e6, -1.0e4);
    let step = linear_step(
        6_000.0,
        &[([0.0; 3], [0.0; 3]), ([x0, 0.0, 0.0], [v, 0.0, 0.0])],
    );
    let c = earliest_member_contact(&step, &GM[..2], &saturn_watch(), &z_pole()).expect("contact");
    let expected = (x0 - (A_M + MOON_RADIUS_M)) / -v;
    assert!(
        (c.t_tdb_s - expected).abs() <= TIME_TOL_S,
        "{} contre {expected}",
        c.t_tdb_s
    );
}

#[test]
fn two_moons_touch_as_spheres() {
    let watch = ContactWatch {
        radii_m: vec![58_232.0e3, 1.0e6, 2.0e6],
        planet: Some(Ellipsoid::new(A_M, C_M).expect("ellipsoïde")),
    };
    // Deux lunes à 200 000 km de la planète, sur l'axe y, la première à 1 km/s vers la seconde au repos.
    let step = linear_step(
        200_000.0,
        &[
            ([0.0; 3], [0.0; 3]),
            ([0.0, 3.0e8, 0.0], [0.0, 1.0e3, 0.0]),
            ([0.0, 3.0e8 + 1.0e8, 0.0], [0.0, 0.0, 0.0]),
        ],
    );
    let c = earliest_member_contact(&step, &GM, &watch, &z_pole()).expect("contact");
    assert_eq!((c.a, c.b), (1, 2));
    // Distance initiale 1e8 m, fermeture à 1 km/s jusqu'à R_1 + R_2 = 3e6 m.
    let expected = (1.0e8 - 3.0e6) / 1.0e3;
    assert!(
        (c.t_tdb_s - expected).abs() <= TIME_TOL_S,
        "{} contre {expected}",
        c.t_tdb_s
    );
}

#[test]
fn a_moon_that_misses_gives_no_contact() {
    // Passe à 100 000 km de l'axe : à plus de 10^8 m du centre, jamais au contact.
    let step = linear_step(
        20_000.0,
        &[
            ([0.0; 3], [0.0; 3]),
            ([1.0e8, 0.0, 2.0e8], [0.0, 0.0, -1.0e4]),
        ],
    );
    assert!(earliest_member_contact(&step, &GM[..2], &saturn_watch(), &z_pole()).is_none());
}

#[test]
fn without_an_ellipsoid_the_planet_is_a_sphere() {
    let watch = ContactWatch {
        radii_m: vec![1_188.3e3, 606.0e3],
        planet: None,
    };
    let step = linear_step(
        2_000.0,
        &[
            ([0.0; 3], [0.0; 3]),
            ([0.0, 0.0, 5.0e6], [0.0, 0.0, -2.0e3]),
        ],
    );
    let c = earliest_member_contact(&step, &GM[..2], &watch, &z_pole()).expect("contact");
    let expected = (5.0e6 - (1_188.3e3 + 606.0e3)) / 2.0e3;
    assert!(
        (c.t_tdb_s - expected).abs() <= TIME_TOL_S,
        "{} contre {expected}",
        c.t_tdb_s
    );
}

#[test]
fn the_encounter_limit_follows_the_distance_to_the_surface() {
    use pandora_sim::subsystem::encounter_limit_s;
    let watch = saturn_watch();
    let gm = &GM[..2];
    // Lune à 70 000 km sur l'axe polaire, 10 km/s vers la planète : la moitié de l'espace restant avant le contact exact.
    let (z0, v) = (70.0e6, -1.0e4);
    let pos = [0.0, 0.0, 0.0, 0.0, 0.0, z0];
    let vel = [0.0, 0.0, 0.0, 0.0, 0.0, v];
    let limit = encounter_limit_s(&pos, &vel, gm, &watch, [0.0, 0.0, 1.0]);
    let expected = 0.5 * (z0 - (C_M + MOON_RADIUS_M)) / -v;
    assert!(
        (limit - expected).abs() <= 1.0e-6,
        "{limit} contre {expected}"
    );
    // En éloignement : aucune borne.
    let receding = [0.0, 0.0, 0.0, 0.0, 0.0, 1.0e4];
    assert!(encounter_limit_s(&pos, &receding, gm, &watch, [0.0, 0.0, 1.0]).is_infinite());
}
