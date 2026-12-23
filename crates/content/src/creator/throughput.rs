//! Débit estimé, an/s (TX-09, EF-50 (2)) : une formule CALÉE, pas une loi.
//!
//! `T = T_base + n (c_corps) + (S − S0) c_pas`, débit `= 1/T`, `T` en secondes de calcul par an simulé.
//!
//! - `S` : pas par an du bloc massif, `max(S0, K / P (1 − e)^−0,4)` sur les orbites des corps créés ou modifiés (et de ceux
//!   qui tournent autour d'eux). Les orbites du système livré sont déjà dans `S0`.
//! - `n` : corps massifs en plus des 26 du produit.
//! - Chaque coefficient est linéaire en nombre de masses-tests, entre 0 et 10⁴.
//!
//! Calage : `measurements/e21-entree/official-n2-32fc241/steps/e21-cost` (monde sans rendu, 12 fils, machine de
//! référence) : scènes e12 (26 corps, 286,6 pas/an : 0,4946 s/an, 0,3310 sans masses-tests), référence (36 corps :
//! 0,6665 ; 0,3955) et serrée (37 corps, 3 337,7 pas/an : 2,5126 ; 1,0095) ; coût par pas supplémentaire 605 µs (201 sans).
//! `K` : la scène serrée (0,05 au de 1 M☉) ; l'exposant de l'excentricité : un seul point de CRA § 9 (3 694 pas/an à
//! `e = 0,3` contre 3 210).
//!
//! **Non validé** : autre machine ; rendu en marche ; lune créée ; système dissous (lunes dans le bloc global, `dt_max`
//! des masses-tests réduit) ; `e > 0,3` ; étoile serrée ; plusieurs orbites serrées (seule la plus courte compte, le coût
//! des autres est dans `n`). Mesure finale au lot 6 (CA-194).

use pandora_sim::constants::JULIAN_YEAR_S;
use pandora_sim::det_math;
use pandora_sim::elements_from_state;

use super::system::{Host, SystemBody, centre_of, hosts, sub};

/// Pas par an du bloc massif du produit (`S0`).
const BASE_STEPS_PER_YEAR: f64 = 286.6;
/// Pas par an fois période en années d'une orbite circulaire : 3 337,7 pas/an à 0,05 au de 1 M☉ (P = 0,011 18 an).
const STEPS_PER_ORBIT: f64 = 37.3;
/// Exposant de `(1 − e)` (1,15 fois plus de pas à `e = 0,3`).
const ECCENTRICITY_EXPONENT: f64 = -0.4;
/// Masses-tests du calage.
const CALIBRATION_TEST_MASSES: f64 = 1.0e4;
/// `(sans masses-tests, ajout à 10⁴)` : secondes par an du monde du produit, par corps ajouté et par pas en plus.
const BASE_S_PER_YEAR: (f64, f64) = (0.3310, 0.4946 - 0.3310);
const PER_BODY_S_PER_YEAR: (f64, f64) = (0.006_45, 0.017_19 - 0.006_45);
const PER_STEP_S: (f64, f64) = (201.0e-6, 605.0e-6 - 201.0e-6);
/// Sous ce débit, TX-09 s'affiche.
const SLOWDOWN_YEARS_PER_S: f64 = 1.0;

/// Ce que l'estimation lit.
#[derive(Debug, Clone, Copy)]
pub struct ThroughputInput<'a> {
    /// Bloc massif à `t_e`, astre saisi compris (lunes repliées et lunes d'un système qui reste intégré à part exclues ;
    /// lunes d'un système dissous comprises, marquées
    /// `changed`).
    pub system: &'a [SystemBody],
    /// Corps massifs en plus de ceux du système livré.
    pub added_bodies: usize,
    pub test_masses: usize,
}

/// Pas par an demandés par la plus courte des orbites changées.
fn steps_per_year(system: &[SystemBody]) -> f64 {
    let hosts = hosts(system);
    let changed = |host: Host| {
        let is = |id| system.iter().any(|b| b.id == id && b.changed);
        match host {
            Host::Body(a) => is(a),
            Host::Pair(a, b) => is(a) || is(b),
        }
    };
    let mut steps = BASE_STEPS_PER_YEAR;
    for (body, host) in system.iter().zip(&hosts) {
        let Some(host) = *host else {
            continue;
        };
        if !(body.changed || changed(host)) {
            continue;
        }
        let Some(centre) = centre_of(system, host) else {
            continue;
        };
        let mu = centre.gm_m3_per_s2 + body.gm_m3_per_s2;
        let Ok(el) = elements_from_state(
            sub(body.state.position_m, centre.position_m),
            sub(body.state.velocity_m_per_s, centre.velocity_m_per_s),
            mu,
            0.0,
        ) else {
            continue;
        };
        let period_years =
            2.0 * std::f64::consts::PI * (el.a_m * el.a_m * el.a_m / mu).sqrt() / JULIAN_YEAR_S;
        let needed =
            STEPS_PER_ORBIT / period_years * det_math::pow(1.0 - el.e, ECCENTRICITY_EXPONENT);
        steps = steps.max(needed);
    }
    steps
}

/// Débit maximal estimé, années simulées par seconde.
pub fn estimate_years_per_s(input: &ThroughputInput<'_>) -> f64 {
    let load = input.test_masses as f64 / CALIBRATION_TEST_MASSES;
    let at = |(without, with): (f64, f64)| without + with * load;
    let seconds_per_year = at(BASE_S_PER_YEAR)
        + input.added_bodies as f64 * at(PER_BODY_S_PER_YEAR)
        + (steps_per_year(input.system) - BASE_STEPS_PER_YEAR) * at(PER_STEP_S);
    1.0 / seconds_per_year
}

/// TX-09 : débit estimé sous 1 an/s, ou lune créée.
pub fn warns_slowdown(years_per_s: f64, creates_moon: bool) -> bool {
    creates_moon || years_per_s < SLOWDOWN_YEARS_PER_S
}
