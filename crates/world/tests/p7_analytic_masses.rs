//! Lot P7 : règles obligatoires du niveau analytique à orbiteurs massifs (`docs/physics/modele-dynamique.md`,
//! section régions analytiques) : (1) GM de chaque orbite = GM_primaire + GM_objet ; (2) le primaire suit le barycentre
//! de la région, pas sa vitesse instantanée (reflet ignoré).
//!
//! Rapport de masse de test : GM_Jupiter / GM_Soleil = 9,5e-4 (valeur de `modele-dynamique.md` : δμ/μ = 9,5e-4 pour
//! une Jupiter héliocentrique), sans valeur tirée de la mémoire.

mod support;

use pandora_events::Change;
use pandora_model::{ObjectId, PropertyKey, StateVector, Unit};
use pandora_sim::constants::{AU_M, GM_SUN_M3_PER_S2};
use pandora_world::region::{AnalyticRegion, RegionPropagator};
use support::{SRC_EPHEMERIS, quantity, state};

const MASS_RATIO: f64 = 9.5e-4;
const GM_JUPITER_LIKE: f64 = MASS_RATIO * GM_SUN_M3_PER_S2;
const TWO_PI: f64 = 2.0 * std::f64::consts::PI;
const A_M: f64 = 5.2 * AU_M;

/// TOL-42 (`tolerances.md`) : `20 eps (1 + 0,05/(1 - e)) + 8 pi eps N`, ici e ~ 0.
fn tol_42(periods: f64) -> f64 {
    f64::EPSILON * (20.0 * 1.05 + 8.0 * std::f64::consts::PI * periods)
}

fn period(mu: f64) -> f64 {
    TWO_PI * (A_M * A_M * A_M / mu).sqrt()
}

fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn relative(region: &AnalyticRegion, t: f64) -> [f64; 3] {
    let (p, j) = (region.state(0, t).unwrap(), region.state(1, t).unwrap());
    [0, 1, 2].map(|k| j.position_m[k] - p.position_m[k])
}

fn gap(a: [f64; 3], b: [f64; 3]) -> f64 {
    norm([0, 1, 2].map(|k| a[k] - b[k]))
}

/// Soleil + Jupiter de test, orbite relative circulaire de GM total ; le Soleil a la vitesse de reflet qui annule la
/// quantité de mouvement totale (barycentre immobile à l'origine).
fn barycentric_pair() -> (Vec<f64>, Vec<StateVector>) {
    let total = GM_SUN_M3_PER_S2 + GM_JUPITER_LIKE;
    let v_rel = (total / A_M).sqrt();
    let (w_sun, w_jup) = (GM_SUN_M3_PER_S2 / total, GM_JUPITER_LIKE / total);
    (
        vec![GM_SUN_M3_PER_S2, GM_JUPITER_LIKE],
        vec![
            state([-w_jup * A_M, 0.0, 0.0], [0.0, -w_jup * v_rel, 0.0]),
            state([w_sun * A_M, 0.0, 0.0], [0.0, w_sun * v_rel, 0.0]),
        ],
    )
}

#[test]
fn a_jovian_mass_orbiter_has_the_two_body_period_with_the_sum_of_the_gm() {
    let (gm, states) = barycentric_pair();
    let region = AnalyticRegion::with_masses(0.0, 0, gm, states).unwrap();
    let total = GM_SUN_M3_PER_S2 + GM_JUPITER_LIKE;
    let initial = relative(&region, 0.0);
    // Après une période de GM total : retour à la position relative initiale (TOL-42, N = 1).
    let miss = gap(relative(&region, period(total)), initial) / A_M;
    assert!(miss <= tol_42(1.0), "écart relatif {miss:e}");
    // Après une période de GM du primaire seul : en retard d'environ pi * 9,5e-4 rad.
    let late = gap(relative(&region, period(GM_SUN_M3_PER_S2)), initial) / A_M;
    println!("écart à la période de GM_primaire seul : {late:e} a (période totale : {miss:e})");
    assert!(
        late > 1.0e-3,
        "la période doit dépendre du GM de l'orbiteur : {late}"
    );
}

#[test]
fn changing_the_gm_of_an_orbiter_keeps_the_state_continuous_and_changes_the_orbit() {
    let (gm, states) = barycentric_pair();
    let mut region = AnalyticRegion::with_masses(0.0, 0, gm, states).unwrap();
    region.advance_to(3.0e7).unwrap();
    let before = region.state(1, 3.0e7).unwrap();
    let zero = quantity(0.0, Unit::M3PerS2, SRC_EPHEMERIS);
    let change = Change::SetProperty {
        id: ObjectId(2),
        key: PropertyKey::new("gm"),
        quantity: zero,
    };
    region.apply(&change, Some(1)).unwrap();
    let after = region.state(1, 3.0e7).unwrap();
    assert!(gap(after.position_m, before.position_m) <= 1.0);
    assert!(gap(after.velocity_m_per_s, before.velocity_m_per_s) <= 1.0e-6);
    // Orbite changée : à la période de l'ancien GM total, l'objet n'est plus revenu à son point de départ.
    let start = relative(&region, 3.0e7);
    let total = GM_SUN_M3_PER_S2 + GM_JUPITER_LIKE;
    let back = relative(&region, 3.0e7 + period(total));
    let moved = gap(back, start) / A_M;
    println!("écart après l'ancienne période, GM d'objet retiré : {moved:e} a");
    assert!(moved > 1.0e-4, "{moved}");
    // Un GM négatif est refusé.
    let negative = quantity(-1.0, Unit::M3PerS2, SRC_EPHEMERIS);
    let bad = Change::SetProperty {
        id: ObjectId(2),
        key: PropertyKey::new("gm"),
        quantity: negative,
    };
    assert!(region.apply(&bad, Some(1)).is_err());
}

#[test]
fn the_primary_follows_the_barycentre_so_the_system_does_not_drift() {
    // Soleil + Jupiter de test, quantité de mouvement totale nulle : le Soleil porte son vrai reflet (~1e-3 de la
    // vitesse de Jupiter). Sur 100 ans, ni le Soleil ni le barycentre ne dérivent (aux périodes entières).
    let (gm, states) = barycentric_pair();
    let total = GM_SUN_M3_PER_S2 + GM_JUPITER_LIKE;
    let mut region = AnalyticRegion::with_masses(0.0, 0, gm.clone(), states.clone()).unwrap();
    assert!(
        norm(region.state(0, 0.0).unwrap().velocity_m_per_s) <= 1.0e-9,
        "vitesse du barycentre nulle"
    );
    let barycentre = |r: &AnalyticRegion, t: f64| {
        let (p, j) = (r.state(0, t).unwrap(), r.state(1, t).unwrap());
        [0, 1, 2].map(|k| (gm[0] * p.position_m[k] + gm[1] * j.position_m[k]) / total)
    };
    let origin = barycentre(&region, 0.0);
    let p = period(total);
    let hundred_years = 100.0 * 365.25 * 86_400.0;
    assert!(8.0 * p <= hundred_years);
    let mut worst = 0.0_f64;
    for n in 1..=8 {
        let t = f64::from(n) * p;
        region.advance_to(t).unwrap();
        worst = worst.max(gap(barycentre(&region, t), origin));
    }
    println!("dérive du barycentre sur 8 périodes (95 ans) : {worst:e} m");
    assert!(worst <= 1.0, "dérive {worst} m");
    // Le Soleil ne dérive pas non plus (0,26 au par siècle avec sa vitesse instantanée).
    region.advance_to(hundred_years).unwrap();
    let sun = region.state(0, hundred_years).unwrap();
    assert!(gap(sun.position_m, states[0].position_m) <= 1.0e-3);
}

#[test]
fn the_region_velocity_is_the_gm_weighted_mean_of_the_initial_velocities() {
    // Soleil immobile et Jupiter en mouvement : vitesse de région = GM_J v_J / (GM_S + GM_J).
    let total = GM_SUN_M3_PER_S2 + GM_JUPITER_LIKE;
    let v_rel = (total / A_M).sqrt();
    let region = AnalyticRegion::with_masses(
        0.0,
        0,
        vec![GM_SUN_M3_PER_S2, GM_JUPITER_LIKE],
        vec![
            state([0.0; 3], [0.0; 3]),
            state([A_M, 0.0, 0.0], [0.0, v_rel, 0.0]),
        ],
    )
    .unwrap();
    let expected = GM_JUPITER_LIKE * v_rel / total;
    let got = region.state(0, 0.0).unwrap().velocity_m_per_s;
    assert!((got[1] - expected).abs() <= 1.0e-12 * expected && got[0] == 0.0 && got[2] == 0.0);
    // Sans GM d'orbiteur (constructeur `new`) : la vitesse du primaire est la sienne.
    let massless = AnalyticRegion::new(
        0.0,
        0,
        GM_SUN_M3_PER_S2,
        vec![
            state([0.0; 3], [3.0, 0.0, 0.0]),
            state([A_M, 0.0, 0.0], [3.0, v_rel, 0.0]),
        ],
    )
    .unwrap();
    assert_eq!(
        massless.state(0, 0.0).unwrap().velocity_m_per_s,
        [3.0, 0.0, 0.0]
    );
}
