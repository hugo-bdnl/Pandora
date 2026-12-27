//! Lot 1b d'E1.2 : terme zonal J2 / J4 (`forces_zonal.rs`), pôles IAU (`iau_pole.rs`).
//!
//! Autorité : `docs/physics/lunes-et-aplatissement.md` § 3.3 (formule, signe), § 3.7 (pôle), § 5.2 (rayon d'application, raccord
//! C²) ; tolérance `TOL-67` (`docs/physics/tolerances.md`) : `|Δa| <= 1e-12 |a| + 1e-20 m s^-2` contre une évaluation en
//! précision étendue (`fixtures/zonal/oracle.py`, 60 chiffres, voie indépendante : gradient par différence centrée du potentiel).
//!
//! | Test | Critère |
//! |---|---|
//! | `ca110_zonal_acceleration_matches_the_extended_precision_oracle` | CA-110 : 8 corps, pôle / équateur / 35° / -50°, 3 distances, pôle incliné, `TOL-67` |
//! | `signs_follow_the_documented_controls` | équateur : `-(3/2) mu J2 R^2 / r^4` ; pôle : `+3 mu J2 R^2 / r^4` |
//! | `blend_weight_is_c2_at_both_ends_of_the_ring` | continuité de la valeur, de `w'` et de `w''` en `R_app` et `1,25 R_app` |
//! | `the_weighted_force_has_no_jump_up_to_the_second_derivative` | idem pour `w(d) a^Z(d)` le long d'un rayon |
//! | `application_radius_matches_the_published_values` | `R_app` de lunes § 5.2 (Terre 4,79e6 km, Mars 2,32e6 km, Mercure, Vénus) |
//! | `iau_pole_*` | pôles de constantes.md : Mars à J2000, Neptune, Terre (précession), périodicité des termes |

include!("fixtures/zonal/oracle_cases.rs");

use pandora_sim::det_math;
use pandora_sim::forces_zonal::{
    A_LIM_M_PER_S2, BLEND_RATIO, application_radius_m, blend_weight, zonal_acceleration,
};
use pandora_sim::iau_pole::{IauPole, PoleAngle};

fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

#[test]
fn ca110_zonal_acceleration_matches_the_extended_precision_oracle() {
    let mut worst = 0.0_f64;
    for (body, place, mu, r_ref, j2, j4, r, k, expected) in CASES {
        let a = zonal_acceleration(*r, *k, *mu, *r_ref, *j2, *j4);
        let d = [a[0] - expected[0], a[1] - expected[1], a[2] - expected[2]];
        let bound = 1.0e-12 * norm(*expected) + 1.0e-20;
        assert!(
            norm(d) <= bound,
            "{body} {place} r={:e} : |Δa| = {:e} > {bound:e}",
            norm(*r),
            norm(d)
        );
        worst = worst.max(norm(d) / (norm(*expected) + 1.0e-20));
    }
    // Mesure rapportée : pire écart relatif sur les 96 cas (TOL-67 : 1e-12).
    eprintln!(
        "CA-110 : {} cas, pire écart relatif {worst:e} (seuil 1e-12)",
        CASES.len()
    );
    assert_eq!(CASES.len(), 96);
}

#[test]
fn signs_follow_the_documented_controls() {
    let (mu, r_ref, j2): (f64, f64, f64) = (3.986004355070227e14, 6_378_136.6, 1.08262539e-3);
    let k = [0.0, 0.0, 1.0];
    let d = 4.0 * r_ref;
    let scale = mu * j2 * r_ref * r_ref / (d * d * d * d);
    // Équateur : attraction renforcée, -(3/2) mu J2 R^2 / r^4 vers l'extérieur radial (signe négatif).
    let a = zonal_acceleration([d, 0.0, 0.0], k, mu, r_ref, j2, 0.0);
    assert!((a[0] / scale + 1.5).abs() < 1e-13, "{:?}", a);
    assert!(a[1].abs() < 1e-30 && a[2].abs() < 1e-30);
    // Pôle : +3 mu J2 R^2 / r^4.
    let a = zonal_acceleration([0.0, 0.0, d], k, mu, r_ref, j2, 0.0);
    assert!((a[2] / scale - 3.0).abs() < 1e-13, "{:?}", a);
    // J4 seul à l'équateur : a = -(5/2)·... ; contrôle par la formule de P4(0) = 3/8 : (n+1) P4(0) = 15/8.
    let j4 = -1.0e-3;
    let a = zonal_acceleration([d, 0.0, 0.0], k, mu, r_ref, 0.0, j4);
    let scale4 = mu * j4 * r_ref * r_ref * r_ref * r_ref / (d * d * d * d * d * d);
    assert!((a[0] / scale4 - 5.0 * 3.0 / 8.0).abs() < 1e-13, "{:?}", a);
}

/// `1 - s^3 (10 - 15 s + 6 s^2)` et ses dérivées analytiques en `s`.
fn quintic(s: f64) -> (f64, f64, f64) {
    (
        1.0 - s * s * s * (10.0 - 15.0 * s + 6.0 * s * s),
        -30.0 * s * s * (1.0 - s) * (1.0 - s),
        -60.0 * s * (1.0 - s) * (1.0 - 2.0 * s),
    )
}

#[test]
fn blend_weight_is_c2_at_both_ends_of_the_ring() {
    let r = 4.79e9_f64;
    let ramp = (BLEND_RATIO - 1.0) * r;
    // Plateau 1 sous R_app, 0 au-delà de 1,25 R_app.
    assert_eq!(blend_weight(0.0, r), 1.0);
    assert_eq!(blend_weight(r, r), 1.0);
    assert_eq!(blend_weight(BLEND_RATIO * r, r), 0.0);
    assert_eq!(blend_weight(10.0 * r, r), 0.0);
    for (boundary, plateau) in [(r, 1.0), (BLEND_RATIO * r, 0.0)] {
        // Dérivées d'ordre 0, 1, 2 par différences centrées d'ordre 2 de part et d'autre : toutes nulles au bord
        // (à l'échelle du raccord), donc raccordées aux plateaux.
        let h = ramp * 1.0e-3;
        let f = |d: f64| blend_weight(d, r);
        let inside = if plateau == 1.0 {
            boundary - h
        } else {
            boundary + h
        };
        let outside = if plateau == 1.0 {
            boundary + h
        } else {
            boundary - h
        };
        // Valeur : continue.
        assert!((f(boundary) - plateau).abs() == 0.0);
        // Première dérivée normalisée par la pente maximale du raccord (15/8 / ramp) : o(h).
        let d1 = (f(outside) - f(boundary)) / h * ramp;
        assert!(d1.abs() < 1.0e-4, "w' au bord {boundary}: {d1}");
        // Seconde dérivée normalisée par son ordre de grandeur 10 / ramp^2 : o(h) aussi.
        let d2 = (f(outside) - 2.0 * f(boundary) + f(inside)) / (h * h) * ramp * ramp;
        assert!(d2.abs() < 1.0e-2, "w'' au bord {boundary}: {d2}");
    }
    // La rampe est celle du quintique documenté.
    for i in 1..20 {
        let s = f64::from(i) / 20.0;
        let (w, _, _) = quintic(s);
        assert!((blend_weight(r + s * ramp, r) - w).abs() < 1e-15);
    }
}

#[test]
fn the_weighted_force_has_no_jump_up_to_the_second_derivative() {
    // Force réelle de la Terre sur une masse-test le long d'un rayon, w(d) a^Z(d) : valeur, dérivée première et seconde
    // sans saut en R_app et en 1,25 R_app (différences finies de part et d'autre, pas 1e-4 de la rampe).
    let (mu, r_ref, j2) = (3.986004355070227e14, 6_378_136.6, 1.08262539e-3);
    let k = [0.2, -0.1, (1.0_f64 - 0.05).sqrt()];
    let r_app = application_radius_m(mu, j2, r_ref);
    let dir = [0.6, 0.64, 0.48];
    let f = |d: f64| {
        let a = zonal_acceleration([d * dir[0], d * dir[1], d * dir[2]], k, mu, r_ref, j2, 0.0);
        let w = blend_weight(d, r_app);
        norm(a) * w
    };
    let ramp = (BLEND_RATIO - 1.0) * r_app;
    for boundary in [r_app, BLEND_RATIO * r_app] {
        let h = ramp * 1.0e-3;
        // Échelle : l'accélération a_lim à R_app (la force y vaut ≈ a_lim par définition de R_app).
        let scale = f(r_app - h);
        let left1 = (f(boundary) - f(boundary - h)) / h;
        let right1 = (f(boundary + h) - f(boundary)) / h;
        let left2 = (f(boundary) - 2.0 * f(boundary - h) + f(boundary - 2.0 * h)) / (h * h);
        let right2 = (f(boundary + 2.0 * h) - 2.0 * f(boundary + h) + f(boundary)) / (h * h);
        // Les trois écarts sont normalisés par l'échelle de la force sur la rampe.
        assert!(
            (left1 - right1).abs() * ramp / scale < 1.0e-2,
            "f' saute en {boundary}: {left1} / {right1}"
        );
        assert!(
            (left2 - right2).abs() * ramp * ramp / scale < 1.0e-1,
            "f'' saute en {boundary}: {left2} / {right2}"
        );
    }
    // Valeur : continue à l'arrondi.
    for boundary in [r_app, BLEND_RATIO * r_app] {
        let eps = boundary * 1.0e-15;
        assert!((f(boundary - eps) - f(boundary + eps)).abs() <= 1.0e-18);
    }
}

#[test]
fn application_radius_matches_the_published_values() {
    // lunes-et-aplatissement.md § 5.2 : (3 mu |J2| R_ref^2 / a_lim)^(1/4) ; Terre 4,79e6 km, Mars 2,32e6, Mercure 6,67e5, Vénus 1,12e6.
    assert_eq!(A_LIM_M_PER_S2, 1.0e-13);
    let cases = [
        (
            "earth",
            3.986004355070227e14,
            6_378_136.6,
            1.08262539e-3,
            4.79e9,
        ),
        (
            "mars",
            4.282837485735626e13,
            3_396_000.0,
            1.956608633534895e-3,
            2.32e9,
        ),
        (
            "mercury",
            22031868551400.01,
            2_440_000.0,
            5.029142693e-5,
            6.67e8,
        ),
        (
            "venus",
            324858592000000.1,
            6_051_000.0,
            4.404435325e-6,
            1.12e9,
        ),
    ];
    for (name, mu, r_ref, j2, published) in cases {
        let r = application_radius_m(mu, j2, r_ref);
        assert!(
            (r / published - 1.0).abs() < 5.0e-3,
            "{name} : {r:e} contre {published:e}"
        );
    }
}

fn mars() -> IauPole {
    // constantes.md § Pôles : Mars, termes à longue période obligatoires (BODY499 + BODY4_NUT_PREC_ANGLES).
    let angles = [
        (198.991226, 19139.4819985),
        (226.292679, 38280.8511281),
        (249.663391, 57420.7251593),
        (266.18351, 76560.636795),
        (79.398797, 0.5042615),
        (122.433576, 19139.9407476),
        (43.058401, 38280.8753272),
        (57.663379, 57420.7517205),
        (79.476401, 76560.6495004),
        (166.325722, 0.5042615),
    ]
    .map(|(phase_deg, rate)| PoleAngle {
        phase_deg,
        rate_deg_per_cy: rate,
        accel_deg_per_cy2: 0.0,
    });
    IauPole::new(
        [317.269202, -0.10927547, 0.0],
        [54.432516, -0.05827105, 0.0],
        angles.to_vec(),
        vec![
            (0, 0.000068),
            (1, 0.000238),
            (2, 0.000052),
            (3, 0.000009),
            (4, 0.419057),
        ],
        vec![
            (5, 0.000051),
            (6, 0.000141),
            (7, 0.000031),
            (8, 0.000005),
            (9, 1.591274),
        ],
    )
    .expect("pôle de Mars")
}

fn angles_deg(k: [f64; 3]) -> (f64, f64) {
    (
        det_math::atan2(k[1], k[0]).to_degrees().rem_euclid(360.0),
        det_math::atan2(k[2], (k[0] * k[0] + k[1] * k[1]).sqrt()).to_degrees(),
    )
}

#[test]
fn iau_pole_mars_at_j2000_matches_the_published_pole() {
    // constantes.md : à J2000, alpha = 317,681°, delta = 52,886° (MAR099 ZACPL4 = 317,6809, ZDEPL4 = 52,8864).
    let (a, d) = angles_deg(mars().direction_at(0.0));
    assert!((a - 317.681).abs() < 2.0e-3, "alpha {a}");
    assert!((d - 52.886).abs() < 2.0e-3, "delta {d}");
    // Sans les termes longs, 1,5° d'écart : ils sont bien appliqués (le terme 1,591274 cos(166,3...) pèse ~1,55°).
    let k = mars().direction_at(0.0);
    assert!((norm(k) - 1.0).abs() < 1e-15);
}

#[test]
fn iau_pole_neptune_and_earth_follow_the_tabulated_laws() {
    let neptune = IauPole::new(
        [299.36, 0.0, 0.0],
        [43.46, 0.0, 0.0],
        vec![PoleAngle {
            phase_deg: 357.85,
            rate_deg_per_cy: 52.316,
            accel_deg_per_cy2: 0.0,
        }],
        vec![(0, 0.7)],
        vec![(0, -0.51)],
    )
    .expect("Neptune");
    let n = 357.85_f64.to_radians();
    let (a, d) = angles_deg(neptune.direction_at(0.0));
    assert!((a - (299.36 + 0.70 * det_math::sin(n))).abs() < 1e-12);
    assert!((d - (43.46 - 0.51 * det_math::cos(n))).abs() < 1e-12);
    // Terre : précession seule, alpha = 0 - 0,641 T, delta = 90 - 0,557 T (T en siècles).
    let earth = IauPole::new(
        [0.0, -0.641, 0.0],
        [90.0, -0.557, 0.0],
        vec![],
        vec![],
        vec![],
    )
    .expect("Terre");
    // En 2050, avant `T1` : après 2076 la Terre suit la précession d'`evenements-astres.md` § 5.3 (CA-213).
    let half_century = 0.5 * 36_525.0 * 86_400.0;
    let (_, d) = angles_deg(earth.direction_at(half_century));
    assert!((d - (90.0 - 0.5 * 0.557)).abs() < 1e-12, "{d}");
}

#[test]
fn iau_pole_rejects_malformed_models() {
    let angle = PoleAngle {
        phase_deg: 1.0,
        rate_deg_per_cy: 1.0,
        accel_deg_per_cy2: 0.0,
    };
    // Indice d'angle hors de la table.
    assert!(IauPole::new([0.0; 3], [0.0; 3], vec![angle], vec![(1, 1.0)], vec![]).is_err());
    // Valeur non finie.
    assert!(IauPole::new([f64::NAN, 0.0, 0.0], [0.0; 3], vec![], vec![], vec![]).is_err());
}

#[test]
fn iau_pole_is_a_pure_function_of_time() {
    // Aucun état : deux évaluations au même instant sont identiques bit à bit, quel que soit l'ordre.
    let m = mars();
    let ts = [0.0, 8.0e8, -3.0e8, 2.2e9];
    let first: Vec<_> = ts
        .iter()
        .map(|&t| m.direction_at(t).map(f64::to_bits))
        .collect();
    let second: Vec<_> = ts
        .iter()
        .rev()
        .map(|&t| m.direction_at(t).map(f64::to_bits))
        .collect();
    let second: Vec<_> = second.into_iter().rev().collect();
    assert_eq!(first, second);
}

/// CA-114 (a) / TOL-67 : le terme tel que les masses-tests le reçoivent (`acceleration_on_test_mass` : poids `w_app` du raccord
/// compris) contre `w_app * oracle` en précision étendue, sur les 96 cas (dans `R_app`, dans la couronne, au-delà).
#[test]
fn ca114a_test_mass_term_matches_the_oracle_with_the_ring_weight() {
    use pandora_sim::forces_zonal::{MAX_ZONAL_BODIES, ZonalBody, ZonalBodySpec, ZonalField};
    let (mut inside, mut ring, mut outside) = (0, 0, 0);
    for (body, place, mu, r_ref, j2, j4, r, k, expected) in CASES {
        let pole = IauPole::new([0.0; 3], [90.0, 0.0, 0.0], vec![], vec![], vec![]).unwrap();
        let z = ZonalField::new(vec![
            ZonalBody::new(ZonalBodySpec {
                index: 0,
                mu_alone_m3_per_s2: *mu,
                folded_gm_m3_per_s2: 0.0,
                r_ref_m: *r_ref,
                j2: *j2,
                j4: *j4,
                members: vec![],
                delta_j2: 0.0,
                delta_j4: 0.0,
                pole,
            })
            .unwrap(),
        ])
        .unwrap();
        let mut poles = [[0.0; 3]; MAX_ZONAL_BODIES];
        poles[0] = *k;
        // Planete a l'origine, masse-test en `r` : `r` du cas est deja relatif a la planete.
        let a = z.acceleration_on_test_mass(&poles, &[*mu], &[0.0, 0.0, 0.0], *r);
        let r_app = z.bodies()[0].r_app_m();
        let w = blend_weight(norm(*r), r_app);
        if w == 1.0 {
            inside += 1;
        } else if w == 0.0 {
            outside += 1;
        } else {
            ring += 1;
        }
        let want = [w * expected[0], w * expected[1], w * expected[2]];
        let d = [a[0] - want[0], a[1] - want[1], a[2] - want[2]];
        assert!(
            norm(d) <= 1.0e-12 * norm(want) + 1.0e-20,
            "{body} {place} r={:e} w={w}: |da| = {:e}",
            norm(*r),
            norm(d)
        );
    }
    eprintln!("CA-114 (a) : {inside} cas sous R_app, {ring} dans la couronne, {outside} au-dela");
    assert!(inside > 60 && outside > 0);
}
