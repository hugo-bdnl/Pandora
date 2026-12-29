//! CA-168 (`TOL-85`, `docs/physics/creation-astres.md` § 9, ADR-0030 point 9) : précision d'une orbite serrée de 0,05 au, à
//! l'origine et à 10^15 m, contre la solution de Kepler, sur le chemin d'intégration du produit (`solar_nbody_region` :
//! `NBodyRegion<Ias15>`, limiteur de rencontre, `DEFAULT_EPS`) pour une région sans primaire solaire, donc newtonienne.
//!
//! Étoile de 1 M☉ (`GM_SUN_M3_PER_S2`) et planète de 1 M⊕, barycentre au repos en `O`. La référence est la conique de l'état
//! relatif RÉELLEMENT représenté au départ (positions absolues arrondies) : l'écart mesuré est celui de l'intégration.
//! Le système étoile + planète est AU REPOS (barycentre immobile en `O`) ; à 10^15 m, des cas de plus le mettent en mouvement à
//! 10 km/s (direction tirée), contre les mêmes seuils (b). 16 orientations (plan et phase) par distance, directions de `O` différentes, mêmes cas à chaque exécution.

use std::sync::Arc;

use pandora_model::{DynamicsRole, ObjectId, StateVector};
use pandora_sim::constants::{AU_M, GM_SUN_M3_PER_S2, JULIAN_YEAR_S};
use pandora_sim::det_math::{cos, sin};
use pandora_sim::kepler::{elements_from_state, state_from_elements};
use pandora_world::world::{RegionBody, RegionBuild, solar_nbody_region};

/// GM terrestre DE440, m^3/s^2 (`docs/physics/constantes.md`).
const GM_EARTH_M3_PER_S2: f64 = 3.986_004_355_070_227e14;
const RADIUS_SUN_M: f64 = 6.957e8;
const RADIUS_EARTH_M: f64 = 6_371_008.4;
const A_M: f64 = 0.05 * AU_M;
const CASES: usize = 16;
/// Cas en mouvement à 10^15 m, et vitesse du barycentre, m/s.
const MOVING_CASES: usize = 8;
const BULK_SPEED_M_PER_S: f64 = 1.0e4;

/// `TOL-85` (a) à l'origine et (b) à 10^15 m : (distance de `O`, m ; seuil à + 1 an, m ; seuil à + 10 ans, m).
const TOL_85: [(f64, f64, f64); 2] = [(0.0, 0.05, 1.0), (1.0e15, 5.0e3, 1.5e5)];

/// Suite déterministe dans `[0 ; 1[` (splitmix64, domaine public).
fn uniform(seed: &mut u64) -> f64 {
    *seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *seed;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((z ^ (z >> 31)) >> 11) as f64 / 9_007_199_254_740_992.0
}

/// Vecteur unitaire tiré uniformément sur la sphère.
fn unit(seed: &mut u64) -> [f64; 3] {
    let z = 2.0 * uniform(seed) - 1.0;
    let a = std::f64::consts::TAU * uniform(seed);
    let s = (1.0 - z * z).sqrt();
    [s * cos(a), s * sin(a), z]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// Écarts de position relative à Kepler à + 1 an et + 10 ans, m.
fn errors_m(case: usize, distance_m: f64, bulk_m_per_s: f64) -> (f64, f64) {
    let mut seed = 0x00e2_1000 + case as u64;
    // Base orthonormée (u, w) du plan de l'orbite circulaire, départ en u.
    let u = unit(&mut seed);
    let other = unit(&mut seed);
    let n = cross(u, other);
    let n = n.map(|c| c / norm(n));
    let w = cross(n, u);
    let centre = unit(&mut seed).map(|c| c * distance_m);
    let bulk = unit(&mut seed).map(|c| c * bulk_m_per_s);
    let mu = GM_SUN_M3_PER_S2 + GM_EARTH_M3_PER_S2;
    let speed = (mu / A_M).sqrt();
    let planet_share = GM_EARTH_M3_PER_S2 / mu;
    let body = |id, share: f64, gm, radius_m| RegionBody {
        id: ObjectId(id),
        role: DynamicsRole::Massive,
        state: StateVector {
            position_m: std::array::from_fn(|c| centre[c] + share * A_M * u[c]),
            velocity_m_per_s: std::array::from_fn(|c| bulk[c] + share * speed * w[c]),
        },
        gm_m3_per_s2: gm,
        radius_m,
    };
    let bodies = vec![
        body(1, -planet_share, GM_SUN_M3_PER_S2, RADIUS_SUN_M),
        body(2, 1.0 - planet_share, GM_EARTH_M3_PER_S2, RADIUS_EARTH_M),
    ];
    let start = [bodies[0].state, bodies[1].state];
    let elements = elements_from_state(
        sub(start[1].position_m, start[0].position_m),
        sub(start[1].velocity_m_per_s, start[0].velocity_m_per_s),
        mu,
        0.0,
    )
    .expect("orbite liée");
    let build = RegionBuild {
        non_gravity: Vec::new(),
        flat_planets: Arc::new(Vec::new()),
        zonal: None,
        systems: None,
        t0_tdb_s: 0.0,
        grid_epoch_tdb_s: 0.0,
        primary: None,
        solar_1pn: false,
        bodies,
        test_mass_categories: Default::default(),
    };
    let mut region = solar_nbody_region(&build, 1).expect("région");
    let mut error_at = |years: f64| {
        let t = years * JULIAN_YEAR_S;
        region.advance_to(t).expect("avance");
        let star = region.state(0, t).expect("étoile");
        let planet = region.state(1, t).expect("planète");
        let (expected, _) = state_from_elements(&elements, t).expect("Kepler");
        norm(sub(sub(planet.position_m, star.position_m), expected))
    };
    (error_at(1.0), error_at(10.0))
}

/// Pire écart sur `cases` orientations ; les cas hors seuil vont dans `failures`.
fn check(
    (distance_m, tol_1_m, tol_10_m): (f64, f64, f64),
    bulk_m_per_s: f64,
    cases: usize,
    failures: &mut Vec<String>,
) {
    let (mut worst_1, mut worst_10) = (0.0_f64, 0.0_f64);
    for case in 0..cases {
        let (e1, e10) = errors_m(case, distance_m, bulk_m_per_s);
        // `!(<=)` : un NaN est un échec.
        if !(e1 <= tol_1_m && e10 <= tol_10_m) {
            failures.push(format!(
                "d={distance_m:e} v={bulk_m_per_s:e} cas={case} : {e1:e} m, {e10:e} m"
            ));
        }
        worst_1 = worst_1.max(e1);
        worst_10 = worst_10.max(e10);
    }
    println!(
        "TOL-85 d={distance_m:e} m, barycentre à {bulk_m_per_s:e} m/s, {cases} cas : pire +1 an {worst_1:.4e} m (seuil {tol_1_m:e}), +10 ans {worst_10:.4e} m (seuil {tol_10_m:e})"
    );
}

#[test]
fn ca168_tight_orbit_stays_within_tol_85_at_the_origin_and_at_1e15_m() {
    let mut failures = Vec::new();
    for row in TOL_85 {
        check(row, 0.0, CASES, &mut failures);
    }
    check(TOL_85[1], BULK_SPEED_M_PER_S, MOVING_CASES, &mut failures);
    assert!(failures.is_empty(), "hors TOL-85 : {failures:#?}");
}
