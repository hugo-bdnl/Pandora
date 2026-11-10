//! Relations d'étoiles (EF-18, EF-19), d'après `docs/physics/etoiles.md` (lot P5c) : fonctions pures
//! masse → (rayon, luminosité, température effective), en SI.
//!
//! Source : Eker, Z., Bakış, V., Bilir, S., et al. 2018, MNRAS 479(4):5491, doi:10.1093/mnras/sty1834, arXiv:1807.02568
//! (Tables 4 et 5, relues le 2026-10-11 d'après etoiles.md). Notation : `M = μ / (GM)☉ᴺ` en masses solaires nominales
//! (IAU 2015 B3 point 4), `x = log₁₀ M`.
//!
//! - Étoile créée par l'utilisateur : valeurs brutes de la relation (`Anchor` absente).
//! - Étoile à valeurs réelles de référence (le Soleil) : `X(M) = X_ref f_X(M) / f_X(M_ref)`, indépendante du chemin
//!   (aller-retour de masse → valeurs d'origine exactes) ; voir [`Anchor`] et [`SUN_ANCHOR`].
//! - Hors de 0,179 à 31 M☉ : le morceau le plus proche est prolongé, les valeurs sont produites et [`Domain`] le
//!   dit ; l'appelant les marque « spéculatives » (EF-19, ADR-0012) sans rien bloquer.
//!
//! Déterminisme (ENF-08) : seules les fonctions de `pandora_sim::det_math` et `sqrt` IEEE ; aucune fonction
//! transcendante de la bibliothèque standard (barrière : `clippy::disallowed_methods`).
//!
//! Les relations ignorent âge, métallicité, rotation, géantes et naines blanches : elles servent à l'affichage et au
//! rendu (R sert aussi au recouvrement) ; L et T n'ont aucun effet dynamique en R1.

use pandora_sim::constants::{GM_SUN_M3_PER_S2, GM_SUN_NOMINAL_M3_PER_S2};
use pandora_sim::det_math;

/// `L☉ᴺ`, W : 3,828 × 10²⁶ (nominale exacte, IAU 2015 B3, constantes.md).
pub const LUMINOSITY_SUN_NOMINAL_W: f64 = 3.828e26;
/// `R☉ᴺ`, m : 6,957 × 10⁸ (nominale exacte, IAU 2015 B3, constantes.md).
pub const RADIUS_SUN_NOMINAL_M: f64 = 6.957e8;
/// `T☉ᴺ`, K : 5772 (nominale exacte, IAU 2015 B3, constantes.md). Valeur de conversion Stefan-Boltzmann d'etoiles.md.
pub const TEMPERATURE_SUN_NOMINAL_K: f64 = 5772.0;

/// Borne basse du domaine, M☉ (Eker et al. 2018 : 0,179 ≤ M).
pub const DOMAIN_MIN_SOLAR: f64 = 0.179;
/// Borne haute du domaine, M☉ (Eker et al. 2018 : M ≤ 31).
pub const DOMAIN_MAX_SOLAR: f64 = 31.0;

/// Identifiant Horizons (`COMMAND`) du Soleil, seule étoile à valeurs réelles de référence : elle est ancrée sur
/// [`SUN_ANCHOR`] (etoiles.md « Ancrage sur le Soleil »). Les données du Soleil ne portent ni L ni T : la référence est
/// ici, et non dans les données, jusqu'à ce que `data/bodies/` les fournisse.
pub const SUN_HORIZONS_ID: &str = "10";

/// Identifiant du modèle dans les provenances `Derived` et `Speculative` (ADR-0012).
pub const MODEL_ID: &str = "stellar-eker-2018";

/// Clé i18n du motif de la provenance `Speculative` : masse d'étoile hors de 0,179 à 31 M☉ (EF-19, D27).
pub const EXTRAPOLATED_REASON_KEY: &str = "provenance-reason-star-mass-out-of-range";

/// Un morceau de la relation masse–luminosité (Table 4) : `log₁₀(L/L☉) = slope x + intercept` pour M ≤ `upper_solar`.
struct LuminosityPiece {
    upper_solar: f64,
    slope: f64,
    intercept: f64,
}

/// Table 4 d'etoiles.md. Un morceau couvre `]borne du précédent, upper_solar]` ; le premier est prolongé sous 0,179 et
/// le dernier au-dessus de 31 (morceau le plus proche, EF-19).
const MASS_LUMINOSITY: [LuminosityPiece; 6] = [
    // Ultra-faible masse, 0,179 ≤ M ≤ 0,45, σ = 0,076.
    LuminosityPiece {
        upper_solar: 0.45,
        slope: 2.028,
        intercept: -0.976,
    },
    // Très faible masse, 0,45 < M ≤ 0,72, σ = 0,109.
    LuminosityPiece {
        upper_solar: 0.72,
        slope: 4.572,
        intercept: -0.102,
    },
    // Faible masse, 0,72 < M ≤ 1,05, σ = 0,129.
    LuminosityPiece {
        upper_solar: 1.05,
        slope: 5.743,
        intercept: -0.007,
    },
    // Masse intermédiaire, 1,05 < M ≤ 2,40, σ = 0,140.
    LuminosityPiece {
        upper_solar: 2.40,
        slope: 4.329,
        intercept: 0.010,
    },
    // Forte masse, 2,40 < M ≤ 7, σ = 0,165.
    LuminosityPiece {
        upper_solar: 7.0,
        slope: 3.967,
        intercept: 0.093,
    },
    // Très forte masse, 7 < M ≤ 31, σ = 0,152.
    LuminosityPiece {
        upper_solar: 31.0,
        slope: 2.865,
        intercept: 1.105,
    },
];

/// Table 5 : limite entre le morceau « rayon polynomial, T de Stefan-Boltzmann » (M ≤ limite) et le morceau
/// « T polynomial, R de Stefan-Boltzmann » (M > limite), M☉.
const MRR_MTR_LIMIT_SOLAR: f64 = 1.5;
/// Table 5, rayon, 0,179 ≤ M ≤ 1,5 : `R/R☉ = a2 M² + a1 M + a0` (σ = 0,176).
const RADIUS_POLY: [f64; 3] = [0.438, 0.479, 0.075];
/// Table 5, température, 1,5 < M ≤ 31 : `log₁₀ T = b2 x² + b1 x + b0` (σ = 0,042 dex), T en K.
const LOG_TEMPERATURE_POLY: [f64; 3] = [-0.170, 0.888, 3.671];

/// Où tombe la masse par rapport au domaine d'Eker et al. 2018.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Domain {
    /// 0,179 ≤ M ≤ 31 M☉ (bornes comprises).
    Inside,
    /// M < 0,179 M☉ : extrapolé.
    BelowRange,
    /// M > 31 M☉ : extrapolé.
    AboveRange,
}

/// Rayon, luminosité et température effective d'une étoile de masse donnée, et le domaine de la relation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StellarValues {
    pub radius_m: f64,
    pub luminosity_w: f64,
    pub effective_temperature_k: f64,
    pub domain: Domain,
}

impl StellarValues {
    /// Vrai hors du domaine : valeurs à marquer `Speculative` (EF-19).
    pub fn is_extrapolated(&self) -> bool {
        self.domain != Domain::Inside
    }
}

/// Valeurs de référence d'une étoile réelle à la masse `mass_solar` (etoiles.md « Ancrage sur le Soleil »).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Anchor {
    /// Masse de référence en M☉ nominales (`μ_ref / (GM)☉ᴺ`).
    pub mass_solar: f64,
    pub radius_m: f64,
    pub luminosity_w: f64,
    pub effective_temperature_k: f64,
}

/// Le Soleil : `M_ref = μ☉(DE440) / (GM)☉ᴺ` (1,000 000 000 311, etoiles.md), `L_ref`, `R_ref`, `T_ref` nominaux IAU.
pub const SUN_ANCHOR: Anchor = Anchor {
    mass_solar: GM_SUN_M3_PER_S2 / GM_SUN_NOMINAL_M3_PER_S2,
    radius_m: RADIUS_SUN_NOMINAL_M,
    luminosity_w: LUMINOSITY_SUN_NOMINAL_W,
    effective_temperature_k: TEMPERATURE_SUN_NOMINAL_K,
};

/// Masse en M☉ nominales d'un GM : `M = μ / (GM)☉ᴺ`.
pub fn to_solar_masses(gm_m3_per_s2: f64) -> f64 {
    gm_m3_per_s2 / GM_SUN_NOMINAL_M3_PER_S2
}

/// Domaine d'une masse en M☉ (bornes comprises dans le domaine).
pub fn domain_of(mass_solar: f64) -> Domain {
    if mass_solar < DOMAIN_MIN_SOLAR {
        Domain::BelowRange
    } else if mass_solar > DOMAIN_MAX_SOLAR {
        Domain::AboveRange
    } else {
        Domain::Inside
    }
}

/// `log₁₀` par le logarithme déterministe.
fn log10(x: f64) -> f64 {
    det_math::ln(x) * std::f64::consts::LOG10_E
}

/// `10^y` par la puissance déterministe.
fn pow10(y: f64) -> f64 {
    det_math::pow(10.0, y)
}

/// Relation brute (étoile créée) en SI, sans ancrage ni domaine.
struct Raw {
    radius_m: f64,
    luminosity_w: f64,
    temperature_k: f64,
}

fn luminosity_solar(mass_solar: f64, x: f64) -> f64 {
    let piece = MASS_LUMINOSITY
        .iter()
        .find(|p| mass_solar <= p.upper_solar)
        .unwrap_or(&MASS_LUMINOSITY[MASS_LUMINOSITY.len() - 1]);
    pow10(piece.slope * x + piece.intercept)
}

/// Table 5, `(R/R☉, T en K)` : rayon polynomial et T de Stefan-Boltzmann jusqu'à 1,5 M☉, puis T polynomial et R de
/// Stefan-Boltzmann (`T = T☉ (L/L☉)^{1/4} (R/R☉)^{-1/2}` ; `R/R☉ = (L/L☉)^{1/2} (T☉/T)²`).
fn radius_and_temperature(mass_solar: f64, x: f64, l_solar: f64) -> (f64, f64) {
    if mass_solar <= MRR_MTR_LIMIT_SOLAR {
        let [a2, a1, a0] = RADIUS_POLY;
        let r_solar = (a2 * mass_solar + a1) * mass_solar + a0;
        let t_k = TEMPERATURE_SUN_NOMINAL_K * l_solar.sqrt().sqrt() / r_solar.sqrt();
        (r_solar, t_k)
    } else {
        let [b2, b1, b0] = LOG_TEMPERATURE_POLY;
        let t_k = pow10((b2 * x + b1) * x + b0);
        let ratio = TEMPERATURE_SUN_NOMINAL_K / t_k;
        (l_solar.sqrt() * (ratio * ratio), t_k)
    }
}

fn raw(mass_solar: f64) -> Raw {
    let x = log10(mass_solar);
    let l_solar = luminosity_solar(mass_solar, x);
    let (r_solar, t_k) = radius_and_temperature(mass_solar, x, l_solar);
    Raw {
        radius_m: r_solar * RADIUS_SUN_NOMINAL_M,
        luminosity_w: l_solar * LUMINOSITY_SUN_NOMINAL_W,
        temperature_k: t_k,
    }
}

/// Rayon, luminosité et température d'une étoile de GM `gm_m3_per_s2`.
///
/// `anchor` : `None` pour une étoile créée (valeurs brutes), `Some` pour une étoile à valeurs réelles de référence
/// (`X = X_ref f_X(M) / f_X(M_ref)`). Hors de 0,179 à 31 M☉ le morceau le plus proche est prolongé et
/// [`StellarValues::domain`] n'est plus `Inside`. Fonction pure et déterministe.
///
/// `gm_m3_per_s2` doit être fini et strictement positif (borne des saisies, `bounds`) : sinon les valeurs ne sont pas
/// finies.
pub fn star_values(gm_m3_per_s2: f64, anchor: Option<&Anchor>) -> StellarValues {
    let mass_solar = to_solar_masses(gm_m3_per_s2);
    let now = raw(mass_solar);
    let (radius_m, luminosity_w, effective_temperature_k) = match anchor {
        None => (now.radius_m, now.luminosity_w, now.temperature_k),
        Some(a) => {
            let at_ref = raw(a.mass_solar);
            (
                a.radius_m * (now.radius_m / at_ref.radius_m),
                a.luminosity_w * (now.luminosity_w / at_ref.luminosity_w),
                a.effective_temperature_k * (now.temperature_k / at_ref.temperature_k),
            )
        }
    };
    StellarValues {
        radius_m,
        luminosity_w,
        effective_temperature_k,
        domain: domain_of(mass_solar),
    }
}
