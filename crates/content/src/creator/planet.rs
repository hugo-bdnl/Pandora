//! Planète créée : rayon selon la masse et la composition, et valeurs par défaut (CRA § 2).
//!
//! Sources : [F07] Fortney, Marley, Barnes 2007, ApJ 659:1661, éq. 7, 8 et Table 4 (1,0 au) ; [LF14] Lopez, Fortney 2014,
//! ApJ 792:1, éq. 3 ; l'assemblage roche, glace et gaz est celui de CRA § 2.1.

use pandora_model::{Composition, CompositionClass};
use pandora_sim::constants::{EARTH_MASS_KG, EARTH_RADIUS_M, JUPITER_RADIUS_F07_M};
use pandora_sim::det_math;

use super::{DefaultValue, ValueMark};

/// Identifiant du modèle dans les provenances du rayon (ADR-0012).
pub const PLANET_RADIUS_MODEL_ID: &str = "planet-radius-f07-lf14";

/// Branche N jusqu'à cette masse, M⊕.
const N_BRANCH_MAX_EARTHS: f64 = 17.0;
/// Branche G à partir de cette masse, M⊕ ; entre les deux, mélange en `ln m`.
const G_BRANCH_MIN_EARTHS: f64 = 20.0;
/// Partie solide : densité constante sous cette masse, valeur constante au-dessus de la suivante, M⊕.
const CORE_MIN_EARTHS: f64 = 0.01;
const CORE_MAX_EARTHS: f64 = 316.0;

/// Jeu admis sur les bornes du domaine : une masse saisie en M⊕, convertie en kg puis revenue en M⊕, peut dépasser sa
/// borne de quelques ulp.
const BOUND_SLACK: f64 = 8.0 * f64::EPSILON;

/// Colonnes de la Table 4 de [F07] : masse totale, M⊕.
const COLUMN_EARTHS: [f64; 12] = [
    17.0, 28.0, 46.0, 77.0, 129.0, 215.0, 318.0, 464.0, 774.0, 1292.0, 2154.0, 3594.0,
];
/// Lignes : masse du noyau, M⊕, et rayons en `R_J` par colonne ; 0 = « — » (noyau plus lourd que la planète).
#[rustfmt::skip]
const TABLE_4: [(f64, [f64; 12]); 5] = [
    (0.0,   [1.014, 0.993, 0.983, 1.011, 1.050, 1.074, 1.081, 1.084, 1.091, 1.096, 1.075, 1.030]),
    (10.0,  [0.576, 0.738, 0.845, 0.931, 0.997, 1.041, 1.058, 1.068, 1.082, 1.090, 1.072, 1.028]),
    (25.0,  [0.0,   0.400, 0.666, 0.820, 0.924, 0.993, 1.026, 1.046, 1.069, 1.082, 1.067, 1.025]),
    (50.0,  [0.0,   0.0,   0.0,   0.633, 0.810, 0.920, 0.974, 1.011, 1.048, 1.068, 1.058, 1.020]),
    (100.0, [0.0,   0.0,   0.0,   0.0,   0.578, 0.782, 0.878, 0.942, 1.007, 1.041, 1.041, 1.010]),
];

fn log10(x: f64) -> f64 {
    det_math::ln(x) * std::f64::consts::LOG10_E
}

/// Partie solide `r_c(m_c, x)`, R⊕ : `q8 · q7(x)/q7(0)`.
fn solid_radius(core_earths: f64, ice_of_solid: f64) -> f64 {
    let l = log10(core_earths.clamp(CORE_MIN_EARTHS, CORE_MAX_EARTHS));
    let q8 = (0.0592 * (2.0 / 3.0) + 0.0975) * l * l
        + (0.2337 * (2.0 / 3.0) + 0.4938) * l
        + (0.3102 * (2.0 / 3.0) + 0.7932);
    let q7 =
        |x: f64| (0.0912 * x + 0.1603) * l * l + (0.3330 * x + 0.7387) * l + (0.4639 * x + 1.1193);
    let r = q8 * q7(ice_of_solid) / q7(0.0);
    if core_earths < CORE_MIN_EARTHS {
        r * det_math::cbrt(core_earths / CORE_MIN_EARTHS)
    } else {
        r
    }
}

/// Branche N ([LF14] éq. 3), R⊕. Sous 1 M⊕, hors du domaine publié : enveloppe à densité constante, `m^(1/3)`
/// (convention, CRA § 2.1) ; prolonger `m^(-0,21)` ferait grossir la planète quand sa masse baisse.
fn envelope_radius(m: f64, ice_of_solid: f64, gas: f64) -> f64 {
    let mass_factor = if m < 1.0 {
        det_math::cbrt(m)
    } else {
        det_math::pow(m, -0.21)
    };
    solid_radius((1.0 - gas) * m, ice_of_solid)
        + 2.06 * mass_factor * det_math::pow(gas / 0.05, 0.59)
}

/// Une colonne de la Table 4, interpolée au noyau `(1 - x_g) m_j`, R⊕.
fn column_radius(column: usize, ice_of_solid: f64, gas: f64) -> f64 {
    let total = COLUMN_EARTHS[column];
    let core = (1.0 - gas) * total;
    let bare = (total, solid_radius(total, ice_of_solid));
    let nodes = TABLE_4
        .iter()
        .filter(|(_, radii)| radii[column] > 0.0)
        .map(|(node, radii)| {
            (
                *node,
                radii[column] * (JUPITER_RADIUS_F07_M / EARTH_RADIUS_M),
            )
        })
        .chain([bare]);
    let mut below: (f64, f64) = (0.0, 0.0);
    for (node, radius) in nodes {
        if core <= node {
            // Le premier nœud est à 0 : `core == 0` rend sa valeur sans interpoler.
            return if node == below.0 {
                radius
            } else {
                below.1 + (radius - below.1) * ((core - below.0) / (node - below.0))
            };
        }
        below = (node, radius);
    }
    bare.1
}

/// Branche G, R⊕ : linéaire en `ln m` entre les deux colonnes voisines, à `x_g` constant, plus le terme de l'étape 4 de
/// CRA § 2.1, nul sur une colonne, qui rend le rayon sans gaz quand `x_g -> 0`.
fn table_radius(m: f64, ice_of_solid: f64, gas: f64) -> f64 {
    let last = COLUMN_EARTHS.len() - 1;
    if m >= COLUMN_EARTHS[last] {
        return column_radius(last, ice_of_solid, gas);
    }
    let j = COLUMN_EARTHS.iter().rposition(|c| *c <= m).unwrap_or(0);
    let (below, above) = (COLUMN_EARTHS[j], COLUMN_EARTHS[j + 1]);
    let w = det_math::ln(m / below) / det_math::ln(above / below);
    let (low, high) = (
        column_radius(j, ice_of_solid, gas),
        column_radius(j + 1, ice_of_solid, gas),
    );
    let curvature = solid_radius(m, ice_of_solid)
        - (1.0 - w) * solid_radius(below, ice_of_solid)
        - w * solid_radius(above, ice_of_solid);
    low + (high - low) * w + (1.0 - gas) * curvature
}

/// Rayon d'une planète de `mass_earths` M⊕, en R⊕ (CRA § 2.1). Fini et positif pour une masse finie > 0.
pub fn planet_radius_earths(mass_earths: f64, composition: &Composition) -> f64 {
    let (ice, gas) = (composition.ice_fraction(), composition.gas_fraction());
    // Part de glace dans le solide ; `x_g = 1` : 0 (CRA). Bornée à 1 : la somme saisie admet quelques ulp de plus.
    let ice_of_solid = if gas < 1.0 {
        (ice / (1.0 - gas)).min(1.0)
    } else {
        0.0
    };
    let m = mass_earths;
    if gas <= 0.0 {
        solid_radius(m, ice_of_solid)
    } else if m <= N_BRANCH_MAX_EARTHS {
        envelope_radius(m, ice_of_solid, gas)
    } else if m >= G_BRANCH_MIN_EARTHS {
        table_radius(m, ice_of_solid, gas)
    } else {
        let w = det_math::ln(m / N_BRANCH_MAX_EARTHS)
            / det_math::ln(G_BRANCH_MIN_EARTHS / N_BRANCH_MAX_EARTHS);
        (1.0 - w) * envelope_radius(m, ice_of_solid, gas) + w * table_radius(m, ice_of_solid, gas)
    }
}

/// La loi de rayon est-elle dans son domaine (CRA § 2.1, tableau « Domaine ») ?
pub fn planet_radius_in_domain(mass_earths: f64, composition: &Composition) -> bool {
    let (m, gas) = (mass_earths, composition.gas_fraction());
    let at_least = |x: f64, bound: f64| x >= bound * (1.0 - BOUND_SLACK);
    let at_most = |x: f64, bound: f64| x <= bound * (1.0 + BOUND_SLACK);
    if gas <= 0.0 {
        at_least(m, 0.01) && at_most(m, 100.0)
    } else if m < G_BRANCH_MIN_EARTHS * (1.0 - BOUND_SLACK) {
        at_least(m, 1.0) && at_least(gas, 1.0e-4) && at_most(gas, 0.20)
    } else {
        at_most(m, 3594.0) && at_most((1.0 - gas) * m, 100.0)
    }
}

/// Valeurs par défaut d'une planète créée (CRA § 2). L'albédo est celui de Bond (G-4).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanetDefaults {
    pub class: CompositionClass,
    /// Rayon, m : `Law` ou `Extrapolated`.
    pub radius_m: DefaultValue,
    pub bond_albedo: DefaultValue,
    /// Période de rotation sidérale, s.
    pub rotation_period_s: DefaultValue,
    /// Inclinaison de l'axe, rad.
    pub obliquity_rad: DefaultValue,
}

const HOUR_S: f64 = 3600.0;
/// Terre (roche, glace) et Jupiter système III (gaz), heures (CRA § 2.2, [PCK11]).
const EARTH_ROTATION_H: f64 = 23.934_471;
const JUPITER_ROTATION_H: f64 = 9.924_920;

/// Valeurs calculées quand rien n'est déverrouillé. `mass_kg` finie et > 0 (bornes des saisies).
pub fn planet_defaults(mass_kg: f64, composition: &Composition) -> PlanetDefaults {
    let earths = mass_kg / EARTH_MASS_KG;
    let class = composition.class();
    // Albédos de Bond : Mars [NSSDC], Pluton [BU17], Jupiter [LI18].
    let (albedo, hours) = match class {
        CompositionClass::Rock => (0.250, EARTH_ROTATION_H),
        CompositionClass::Ice => (0.72, EARTH_ROTATION_H),
        CompositionClass::Gas => (0.503, JUPITER_ROTATION_H),
    };
    let convention = |value| DefaultValue {
        value,
        mark: ValueMark::Convention,
    };
    let mark = if planet_radius_in_domain(earths, composition) {
        ValueMark::Law
    } else {
        ValueMark::Extrapolated
    };
    PlanetDefaults {
        class,
        radius_m: DefaultValue {
            value: planet_radius_earths(earths, composition) * EARTH_RADIUS_M,
            mark,
        },
        bond_albedo: convention(albedo),
        rotation_period_s: convention(hours * HOUR_S),
        obliquity_rad: convention(0.0),
    }
}
