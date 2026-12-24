//! Débit estimé, an/s (TX-09, EF-50 (2)) : une formule CALÉE, pas une loi.
//!
//! `T = T_base + n (c_corps) + (S − S0) c_pas + T_dtmax + T_impacts`, débit `= 1/T`, `T` en secondes de calcul par an simulé.
//!
//! - `S` : pas par an du bloc massif, `max(S0, K / P (1 − e)^−0,4)` sur les orbites des corps créés ou modifiés (et de ceux
//!   qui tournent autour d'eux). Les orbites du système livré sont déjà dans `S0`.
//! - `n` : corps massifs en plus des 26 du produit.
//! - `T_dtmax` : sous-pas de masses-tests imposés par `dt_max` (règle D61, la fonction même du monde) au-delà de la grille
//!   de 32 j : `N (an / dt_max − an / 32 j) c_sous-pas`. Un couple « lié » très excentrique (étoile créée et planète ou
//!   astéroïde) met `dt_max` à son plancher de 84 s : ce terme domine alors tout le reste.
//! - `T_impacts` : étoile créée autour du primaire dont le périhélie entre dans la ceinture d'astéroïdes : chaque impact
//!   de masse-test coupe et reprend le jeu entier. Forfait mesuré sur les 128 premiers jours à 1 et 2 au ; le débit remonte
//!   ensuite (moins d'impacts) et cette remontée n'est pas estimée.
//!
//! Calage : `measurements/e21-entree/official-n2-32fc241/steps/e21-cost` (monde sans rendu, 12 fils, machine de
//! référence) : scènes e12 (26 corps, 286,6 pas/an : 0,4946 s/an, 0,3310 sans masses-tests), référence (36 corps :
//! 0,6665 ; 0,3955) et serrée (37 corps, 3 337,7 pas/an : 2,5126 ; 1,0095) ; coût par pas supplémentaire 605 µs (201 sans).
//! `K` : la scène serrée (0,05 au de 1 M☉) ; l'exposant de l'excentricité : un seul point de CRA § 9 (3 694 pas/an à
//! `e = 0,3` contre 3 210).
//!
//! Termes `T_dtmax` et `T_impacts` : `crates/app/tests/e21_close_star_cost.rs` (2026-12-23, même machine). Coût d'un
//! sous-pas : 0,63 à 0,73 µs pour `dt_max` de 4 j à 84 s. Les scènes de calage ont déjà un `T_dtmax` (référence : 16 j,
//! 0,08 s/an ; serrée : 2 j, 1,16 s/an), retiré des coefficients par corps (17,19 ms tout compris auparavant) et par pas
//! (605 µs) avec masses-tests.
//!
//! **Non validé** : autre machine ; rendu en marche ; lune créée ; système dissous (lunes dans le bloc global, `dt_max`
//! des masses-tests réduit) ; `e > 0,3` ; étoile serrée ; plusieurs orbites serrées (seule la plus courte compte, le coût
//! des autres est dans `n`). Mesure finale au lot 6 (CA-194).

use pandora_model::ObjectId;
use pandora_sim::constants::{AU_M, JULIAN_YEAR_S, TEST_MASS_DT_MAX_S};
use pandora_sim::det_math;
use pandora_sim::{BodyState, elements_from_state, test_mass_dt_max_s};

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
const PER_BODY_S_PER_YEAR: (f64, f64) = (0.006_45, 0.009_44 - 0.006_45);
const PER_STEP_S: (f64, f64) = (201.0e-6, 246.0e-6 - 201.0e-6);
/// Calcul d'un sous-pas de masse-test, s.
const TEST_MASS_SUBSTEP_S: f64 = 0.68e-6;
/// `T_impacts` à 10⁴ masses-tests, s par an simulé.
const STAR_IN_BELT_S_PER_YEAR: f64 = 20.0;
/// Périhélie en dessous duquel une étoile atteint la ceinture principale (bord externe, lacune 2:1), m. Seuil de
/// calage, pas une grandeur physique du modèle : mesuré avec des étoiles circulaires à 1 et 2 au (oui) et 5 au (non).
const BELT_OUTER_M: f64 = 3.3 * AU_M;
/// Masse minimale d'une étoile (fusion de l'hydrogène, ~0,08 M☉), en fraction de celle du primaire.
const STAR_OVER_PRIMARY: f64 = 0.08;
/// Sous ce débit, TX-09 s'affiche.
const SLOWDOWN_YEARS_PER_S: f64 = 1.0;

/// Ce que l'estimation lit.
#[derive(Debug, Clone, Copy)]
pub struct ThroughputInput<'a> {
    /// Bloc massif à `t_e`, astre saisi compris (lunes repliées et lunes d'un système qui reste intégré à part exclues ;
    /// lunes d'un système dissous comprises, marquées
    /// `changed`).
    pub system: &'a [SystemBody],
    /// Primaire de la région, présent dans `system` ; `None` : région sans primaire.
    pub primary: Option<ObjectId>,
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

/// Sous-pas par an et par masse-test imposés par `dt_max` au-delà de ceux de la grille de 32 j.
fn extra_substeps_per_year(input: &ThroughputInput<'_>) -> f64 {
    let bodies: Vec<BodyState> = input
        .system
        .iter()
        .map(|b| BodyState {
            position_m: b.state.position_m,
            velocity_m_per_s: b.state.velocity_m_per_s,
            gm_m3_per_s2: b.gm_m3_per_s2,
            radius_m: b.radius_m,
        })
        .collect();
    let primary = input
        .primary
        .and_then(|id| input.system.iter().position(|b| b.id == id));
    let dt_max_s = test_mass_dt_max_s(&bodies, primary);
    JULIAN_YEAR_S / dt_max_s - JULIAN_YEAR_S / TEST_MASS_DT_MAX_S
}

/// Une étoile changée, liée au primaire, dont le périhélie entre dans la ceinture.
fn star_reaches_the_belt(input: &ThroughputInput<'_>) -> bool {
    let Some(primary) = input
        .primary
        .and_then(|id| input.system.iter().find(|b| b.id == id))
    else {
        return false;
    };
    input.system.iter().any(|body| {
        if !body.changed
            || body.id == primary.id
            || body.gm_m3_per_s2 < STAR_OVER_PRIMARY * primary.gm_m3_per_s2
        {
            return false;
        }
        elements_from_state(
            sub(body.state.position_m, primary.state.position_m),
            sub(body.state.velocity_m_per_s, primary.state.velocity_m_per_s),
            primary.gm_m3_per_s2 + body.gm_m3_per_s2,
            0.0,
        )
        .is_ok_and(|el| el.e < 1.0 && el.a_m * (1.0 - el.e) <= BELT_OUTER_M)
    })
}

/// Débit maximal estimé, années simulées par seconde.
pub fn estimate_years_per_s(input: &ThroughputInput<'_>) -> f64 {
    let load = input.test_masses as f64 / CALIBRATION_TEST_MASSES;
    let at = |(without, with): (f64, f64)| without + with * load;
    let impacts_s_per_year = if star_reaches_the_belt(input) {
        load * STAR_IN_BELT_S_PER_YEAR
    } else {
        0.0
    };
    let dt_max_s_per_year =
        input.test_masses as f64 * extra_substeps_per_year(input) * TEST_MASS_SUBSTEP_S;
    let seconds_per_year = at(BASE_S_PER_YEAR)
        + input.added_bodies as f64 * at(PER_BODY_S_PER_YEAR)
        + (steps_per_year(input.system) - BASE_STEPS_PER_YEAR) * at(PER_STEP_S)
        + dt_max_s_per_year
        + impacts_s_per_year;
    1.0 / seconds_per_year
}

/// TX-09 : débit estimé sous 1 an/s, ou lune créée.
pub fn warns_slowdown(years_per_s: f64, creates_moon: bool) -> bool {
    creates_moon || years_per_s < SLOWDOWN_YEARS_PER_S
}
