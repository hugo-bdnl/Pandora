//! Débit estimé, an/s (TX-09, EF-50 (2)) : une formule CALÉE, pas une loi.
//!
//! `T = T_base + n (c_corps) + (S − S0) c_pas + T_dtmax + T_impacts`, débit `= 1/T`, `T` en secondes de calcul par an simulé.
//!
//! - `S` : pas par an du bloc massif, `max(S0, K / P (1 − e)^−0,4)` sur les orbites des corps créés ou modifiés (et de ceux
//!   qui tournent autour d'eux). Les orbites du système livré sont déjà dans `S0`.
//! - `n` : corps massifs en plus des 26 du produit.
//! - `T_dtmax` : sous-pas de masses-tests imposés par `dt_max` (règles D61 et D165, la fonction même du monde) au-delà de
//!   la grille de 32 j : `N (an / dt_max − an / 32 j) c_sous-pas`. Une étoile créée à 5,5 au ou moins du primaire met
//!   `dt_max` à 4 j. Le plafond local (D165) n'ajoute que quelques sous-pas par an : non estimé.
//! - `T_impacts` : étoile créée autour du primaire dont le périhélie `q` est à 5,5 au ou moins (bord externe des masses-tests
//!   denses, le seuil même de la règle de pas) : chaque impact de masse-test coupe et reprend le jeu entier. Forfait de la
//!   première année, `K / max(q, 2 au)` : `K` calé à 2 au, la décroissance en `1/q` n'ayant que 5 au pour contrôle. Sous
//!   2 au, non mesuré : la valeur de 2 au est gardée. Les années suivantes sont plus rapides (moins d'impacts), non estimé.
//!
//! Calage : `measurements/e21-entree/official-n2-32fc241/steps/e21-cost` (monde sans rendu, 12 fils, machine de
//! référence) : scènes e12 (26 corps, 286,6 pas/an : 0,4946 s/an, 0,3310 sans masses-tests), référence (36 corps :
//! 0,6665 ; 0,3955) et serrée (37 corps, 3 337,7 pas/an : 2,5126 ; 1,0095) ; coût par pas supplémentaire 605 µs (201 sans).
//! `K` : la scène serrée (0,05 au de 1 M☉) ; l'exposant de l'excentricité : un seul point de CRA § 9 (3 694 pas/an à
//! `e = 0,3` contre 3 210).
//!
//! Termes `T_dtmax` et `T_impacts` : `crates/app/tests/e21_close_star_cost.rs` (2026-12-23, même machine) et mesures de la
//! première année de evenements-corps-massifs.md § 6.4 (2026-12-24, 2 à 30 au). Coût d'un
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
use pandora_sim::{
    BodyState, COMPANION_COST_PERIHELION_M, COMPANION_MIN_GM_M3_PER_S2, elements_from_state,
    test_mass_dt_max_s,
};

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
/// `K` de `T_impacts` à 10⁴ masses-tests, s par an simulé fois au (voir le module).
const IMPACT_COST_S_AU_PER_YEAR: f64 = 34.0;
/// Périhélie le plus proche mesuré, m : en dessous, `T_impacts` garde sa valeur.
const IMPACT_COST_NEAREST_M: f64 = 2.0 * AU_M;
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

/// `T_impacts` à 10⁴ masses-tests, s par an simulé : la plus proche des étoiles changées, liées au primaire, dont le
/// périhélie est à [`COMPANION_COST_PERIHELION_M`] ou moins ; 0 sans elle.
fn impact_cost_s_per_year(input: &ThroughputInput<'_>) -> f64 {
    let Some(primary) = input
        .primary
        .and_then(|id| input.system.iter().find(|b| b.id == id))
    else {
        return 0.0;
    };
    input
        .system
        .iter()
        .filter(|body| {
            body.changed && body.id != primary.id && body.gm_m3_per_s2 >= COMPANION_MIN_GM_M3_PER_S2
        })
        .filter_map(|body| {
            elements_from_state(
                sub(body.state.position_m, primary.state.position_m),
                sub(body.state.velocity_m_per_s, primary.state.velocity_m_per_s),
                primary.gm_m3_per_s2 + body.gm_m3_per_s2,
                0.0,
            )
            .ok()
        })
        .filter(|el| el.e < 1.0)
        .map(|el| el.a_m * (1.0 - el.e))
        .filter(|&q| q <= COMPANION_COST_PERIHELION_M)
        .map(|q| IMPACT_COST_S_AU_PER_YEAR * AU_M / q.max(IMPACT_COST_NEAREST_M))
        .fold(0.0, f64::max)
}

/// Débit maximal estimé, années simulées par seconde.
pub fn estimate_years_per_s(input: &ThroughputInput<'_>) -> f64 {
    let load = input.test_masses as f64 / CALIBRATION_TEST_MASSES;
    let at = |(without, with): (f64, f64)| without + with * load;
    let impacts_s_per_year = load * impact_cost_s_per_year(input);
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
