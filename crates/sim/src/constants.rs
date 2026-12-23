//! Constantes de la simulation (un seul module, chaque valeur cite sa source ; ENF-12).
//!
//! Autorité : docs/physics/constantes.md (valeurs relues le 2026-10-23 pour le lot P1). Unités SI, l'unité figure
//! dans le nom. La dynamique utilise GM, jamais G x M. Portage de `constants.rs` du prototype (`feat/proto-departage`) ;
//! seules les constantes utilisées par `sim` sont reprises.

/// Vitesse de la lumière dans le vide, m/s. Exacte. CODATA ; égale à CLIGHT de DE440 (299 792,458 km/s).
pub const SPEED_OF_LIGHT_M_PER_S: f64 = 299_792_458.0;

/// Unité astronomique, m. Exacte. IAU 2012, résolution B2 ; égale à AU de DE440.
pub const AU_M: f64 = 149_597_870_700.0;

/// Jour, s. Exact. JPL SSD, Astrodynamic Parameters.
pub const DAY_S: f64 = 86_400.0;

/// Année julienne (365,25 j), s. Exacte. JPL SSD, Astrodynamic Parameters.
pub const JULIAN_YEAR_S: f64 = 365.25 * DAY_S;

/// GM du Soleil, m^3/s^2 : 1,327 124 400 412 794 7e20.
/// Source : en-tête DE440 (GMS), Park et al. 2021, AJ 161:105, doi:10.3847/1538-3881/abd414 ; converti par
/// GM_SI = GM_en-tête x (AU_km x 1000)^3 / 86400^2 (constantes.md). Valeur alignée sur celle des scènes
/// de test (`crates/sim/tests/fixtures/scenes/*.json`, lecture de l'en-tête avec tous les chiffres) : l'arrondi de la
/// conversion est 3 ulp au-dessus de la valeur littérale du prototype TypeScript. Ce n'est PAS la valeur de l'en-tête
/// Horizons de l'objet 10 (132 712 440 041,939 38 km^3/s^2).
pub const GM_SUN_M3_PER_S2: f64 = 1.327_124_400_412_794_7e20;

/// `(GM)☉ᴺ`, m^3/s^2 : 1,327 124 4e20. Valeur nominale exacte, IAU 2015 Résolution B3 point 4 (Mamajek et al.,
/// arXiv:1510.07674 ; constantes.md « Valeurs nominales IAU 2015 », etoiles.md : `M = mu / (GM)☉ᴺ`). Unité de masse des
/// relations stellaires ; la dynamique utilise `GM_SUN_M3_PER_S2` (DE440), écart relatif 3,1e-10.
pub const GM_SUN_NOMINAL_M3_PER_S2: f64 = 1.3271244e20;

/// Constante gravitationnelle G, m^3 kg^-1 s^-2 : 6,674 30e-11 (CODATA 2022, identique à 2018 ; constantes.md,
/// « Constantes fondamentales », incertitude 2,2e-5 relative). Ne sert qu'à convertir une masse saisie en GM
/// (`mu = G m`, EF-16) : la dynamique n'utilise que GM.
pub const GRAVITATIONAL_CONSTANT_M3_PER_KG_S2: f64 = 6.674_30e-11;

/// Masse minimale d'un corps massif, kg (décision O-1 d'evenements-corps-massifs.md § 11) : sous 1 kg, `mu_i / mu_0`
/// déborde (Soleil à GM = 1e-300 m^3/s^2 : état non fini au premier pas, mesuré). Borne numérique, pas physique.
pub const MASSIVE_MASS_MIN_KG: f64 = 1.0;

/// GM minimal d'un corps massif, m^3/s^2 : `G x 1 kg` (modele-dynamique.md « Bornes physiques des saisies »). Un GM nul
/// équivaut à une masse nulle, refusée.
pub const MASSIVE_GM_MIN_M3_PER_S2: f64 = GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * MASSIVE_MASS_MIN_KG;

/// Masse de la Terre, kg : 5,9722e24. NASA NSSDC, *Earth Fact Sheet* ; unité de conversion `M⊕` des astres créés
/// (creation-astres.md « Constantes »). La dynamique n'utilise que GM.
pub const EARTH_MASS_KG: f64 = 5.972_2e24;

/// Rayon moyen de la Terre, m : 6,371e6. NASA NSSDC ; unité `R⊕` (creation-astres.md « Constantes »).
pub const EARTH_RADIUS_M: f64 = 6.371e6;

/// Rayon `R_J`, m : 7,1492e7. Fortney, Marley, Barnes 2007, note 3 ; unité de la Table 4 (creation-astres.md « Constantes »).
pub const JUPITER_RADIUS_F07_M: f64 = 7.149_2e7;

/// Constante de Stefan-Boltzmann, W m^-2 K^-4 : 5,670 374 419e-8. CODATA, exacte (constantes.md « Constantes
/// fondamentales », chiffres imprimés).
pub const STEFAN_BOLTZMANN_W_PER_M2_K4: f64 = 5.670_374_419e-8;

/// Obliquité du plan `ecliptic_j2000` des éléments saisis, secondes d'arc : 84 381,448 (IAU 1976/80, manuel JPL
/// Horizons ; creation-astres.md § 4). Distincte de l'obliquité IAU 2006 d'affichage (84 381,406).
pub const ECLIPTIC_J2000_OBLIQUITY_ARCSEC: f64 = 84_381.448;

/// Paramètres PPN beta et gamma. Relativité générale (BETA, GAMMA de DE440, constantes.md).
pub const PPN_BETA: f64 = 1.0;
/// Voir [`PPN_BETA`].
pub const PPN_GAMMA: f64 = 1.0;

/// Coefficients du terme 1PN de Schwarzschild (modele-dynamique.md, IERS TN36 éq. 10.12), dérivés de beta et
/// gamma : da = mu/(c^2 r^3) [ (A mu/r - B v^2) r + C (r.v) v ] ; avec beta = gamma = 1 : A = 2(beta+gamma) = 4.
pub const PN_COEFF_MU_OVER_R: f64 = 2.0 * (PPN_BETA + PPN_GAMMA);
/// B = gamma = 1 (voir [`PN_COEFF_MU_OVER_R`]).
pub const PN_COEFF_V2: f64 = PPN_GAMMA;
/// C = 2(1 + gamma) = 4 (voir [`PN_COEFF_MU_OVER_R`]).
pub const PN_COEFF_RDOTV: f64 = 2.0 * (1.0 + PPN_GAMMA);

/// Pas maximal des masses-tests (longueur d'un bloc), s : 32 j = 675 x 2^12 s, de sorte que `k dt_max / 2^l` est exact
/// en f64. Imposé par le forçage de Mercure (période 88 j, `dt_max` = P_Mercure / 2,75) ;
/// masses-tests-pas-decouples.md § 2.4, règle R1 ; écart mesuré 5,3 m à + 100 ans contre `TOL-35` (1 km).
pub const TEST_MASS_DT_MAX_S: f64 = 32.0 * DAY_S;

/// Niveau dyadique maximal : `dt_31` = 1,29 ms >= `dt_min` = 1 ms d'EF-24 (masses-tests-pas-decouples.md § 2.3).
pub const TEST_MASS_LEVEL_MAX: u32 = 31;

/// Pas minimal d'un sous-pas de masse-test, s : une fin de pas plus proche que 1 microseconde passe au point de grille
/// suivant (masses-tests-pas-decouples.md § 2.3, « Fin du pas » ; erreur sur un temps de nœud <= 1 us, § 2.2).
pub const TEST_MASS_MIN_STEP_S: f64 = 1.0e-6;

/// Pas d'essai initial d'une masse-test, en fraction de 1 / n_local, `n_local = sqrt(mu_primaire / r^3)` avec `r`
/// héliocentrique (masses-tests-pas-decouples.md § 2.3, « Pas d'essai initial » : 0,05 / n_local).
pub const TEST_MASS_TRIAL_STEP_OVER_INVERSE_MEAN_MOTION: f64 = 0.05;

/// Limiteur de rencontre : coefficient `eta` de `dt <= eta (|d| - R) / |v_rel|`
/// (masses-tests-pas-decouples.md § 2.5, règle 2 ; `eta` = 0,5).
pub const ENCOUNTER_ETA: f64 = 0.5;

/// Limiteur de rencontre : multiple du rayon de Hill dans la marge de coquille `m_j = 3 R_H,j + 0,01 au`
/// (masses-tests-pas-decouples.md § 2.5, règle 1 ; formule classique, source primaire **NON VÉRIFIÉE**).
pub const ENCOUNTER_HILL_MULTIPLE: f64 = 3.0;

/// Limiteur de rencontre : partie fixe de la marge de coquille, m : 0,01 au (masses-tests-pas-decouples.md § 2.5).
pub const ENCOUNTER_MARGIN_M: f64 = 0.01 * AU_M;

/// Détection de contact : nombre d'intervalles uniformes en `h` sur lesquels la distance est échantillonnée avant la
/// recherche du minimum (modele-dynamique.md § Détection de collision continue, élément 2 : « 16 points uniformes »).
pub const CONTACT_SAMPLES: usize = 16;

/// Détection de contact : durée sous laquelle la bissection s'arrête, s (modele-dynamique.md § Détection de collision
/// continue, élément 3 : `|Δt| <= 1e-6 s`).
pub const CONTACT_TIME_TOLERANCE_S: f64 = 1.0e-6;

/// Détection de contact : écart relatif au rayon de contact sous lequel la bissection s'arrête (modele-dynamique.md
/// § Détection de collision continue, élément 3 : `|f| <= 1e-9 (R_i + R_j)`). Sans dimension.
pub const CONTACT_DISTANCE_RELATIVE_TOLERANCE: f64 = 1.0e-9;

/// Confirmation d'un contact après la coupe exacte, marge additive, m : contact confirmé si la distance exacte est
/// `<= (R_i + R_j)(1 + CONTACT_DISTANCE_RELATIVE_TOLERANCE) + 1 m`. Proposition de plan-p6.md § 3.2 (A1), ordre de
/// 8 ulp à |r| = 1e15 m (0,125 m par ulp), `TOL-54` (A1, confirmé par l'astrophysicist, plan-p6.md rév. A1). Consommée par la résolution (lot P6c1), pas par la détection.
pub const CONTACT_CONFIRM_SLACK_M: f64 = 1.0;

/// Résolution d'un contact : itérations de coupe-confirmation au plus (plan-p6.md § 3.2, A1 ; proposition).
/// Consommée par le lot P6c1.
pub const MAX_CONTACT_ITERATIONS: u32 = 8;

/// Limiteur de rencontre massif : pas minimal, s (`dt_min` = 1 ms de l'étape 1, modele-dynamique.md § Détection de
/// collision continue ; EF-24).
pub const MASSIVE_ENCOUNTER_DT_MIN_S: f64 = 1.0e-3;

/// Limiteur de rencontre massif : fraction de l'espace restant franchissable en un pas, `dt <= f (|d| - R_i - R_j) /
/// |v|` (modele-dynamique.md § Détection de collision continue, étape 1 : « la moitié de l'espace restant »). Sans dimension.
pub const MASSIVE_ENCOUNTER_FRACTION: f64 = 0.5;

/// Filtre des candidats au contact : une paire est candidate si elle est en approche et si `b_lin < k R_cap`, avec
/// `k` = 2 (modele-dynamique.md § Détection de collision continue, étape 1 et élément 2). Sans dimension.
pub const CONTACT_CAPTURE_RADIUS_MULTIPLE: f64 = 2.0;

/// Filtre des candidats au contact : une paire est aussi candidate si sa distance minimale aux extrémités du pas est
/// inférieure à `k (R_i + R_j)`, `k` = 2 (modele-dynamique.md § Détection de collision continue, élément 2).
pub const CONTACT_ENDPOINT_DISTANCE_MULTIPLE: f64 = 2.0;

/// Facteur de sécurité du contrôle de pas (rejet sous ce rapport, croissance bornée par son inverse), identique à
/// celui des corps massifs (PRS23, Pham et al. 2024 ; modele-dynamique.md).
pub const STEP_SAFETY_FACTOR: f64 = 0.25;

/// Seuil de convergence du correcteur `max|db_6| / max|a|` (Rein & Spiegel 2015, éq. 8).
pub const CORRECTOR_THRESHOLD: f64 = 1e-16;

/// Itérations maximales du correcteur (Rein & Spiegel 2015 § 2.2).
pub const CORRECTOR_MAX_ITERATIONS: u32 = 12;

/// Tolérance du critère de pas par défaut (dimensionless). Rein & Spiegel 2015, Pham et al. 2024 (PRS23) § 5 ;
/// modele-dynamique.md.
pub const DEFAULT_EPS: f64 = 1e-9;

/// Constantes de la règle P-B d'un système (masses-tests près d'un système planète + lunes) : numéro Horizons du barycentre,
/// `R_PB` retenu et plancher de distance du plafond de pas intérieur `0,1 R_H`, tous deux en au.
///
/// Source : `docs/physics/lunes-et-aplatissement.md` § 5.1 (tableau « `R_PB` retenu » et « `R_H` (2026) » ; `R_PB = (3 Q / a_lim)^(1/4)`,
/// `a_lim = 10^-13 m s^-2`, valeurs arrondies par le document) et § 5.1 « À l'intérieur de `R_PB` » (plancher `0,1 R_H`, valeurs 2026
/// du tableau). Ce sont des constantes : elles ne sont pas recalculées après un événement (D118, D119).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PbConstants {
    /// Numéro Horizons du barycentre du système (5 à 9).
    pub barycentre_horizons_id: &'static str,
    /// `R_PB` retenu, au.
    pub r_pb_au: f64,
    /// Plancher de distance de `dt_in`, `0,1 R_H`, au.
    pub d_floor_au: f64,
}

/// Les cinq systèmes à lunes, dans l'ordre de `DataSet::systems` (Jupiter, Saturne, Uranus, Neptune, Pluton).
pub const PB_CONSTANTS: [PbConstants; 5] = [
    PbConstants {
        barycentre_horizons_id: "5",
        r_pb_au: 1.31,
        d_floor_au: 0.0356,
    },
    PbConstants {
        barycentre_horizons_id: "6",
        r_pb_au: 0.98,
        d_floor_au: 0.0435,
    },
    PbConstants {
        barycentre_horizons_id: "7",
        r_pb_au: 0.31,
        d_floor_au: 0.0476,
    },
    PbConstants {
        barycentre_horizons_id: "8",
        r_pb_au: 0.33,
        d_floor_au: 0.0771,
    },
    PbConstants {
        barycentre_horizons_id: "9",
        r_pb_au: 0.040,
        d_floor_au: 0.0048,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_definitions() {
        assert_eq!(JULIAN_YEAR_S, 31_557_600.0);
        assert_eq!(PN_COEFF_MU_OVER_R, 4.0);
        assert_eq!(PN_COEFF_V2, 1.0);
        assert_eq!(PN_COEFF_RDOTV, 4.0);
    }

    #[test]
    fn one_au_orbit_period_is_a_julian_year_to_1e_4() {
        let period = 2.0 * std::f64::consts::PI * (AU_M * AU_M * AU_M / GM_SUN_M3_PER_S2).sqrt();
        assert!((period / JULIAN_YEAR_S - 1.0).abs() < 1e-4);
    }
}
