//! Étoile créée : valeurs par défaut (CRA § 1). Rayon et température par la loi brute (`crate::stellar`, sans ancrage,
//! G-2) ; la température est celle du rayon DE LA LOI, même quand le rayon est déverrouillé. La luminosité n'est pas ici :
//! elle se calcule toujours par `pandora_model::emission::luminosity_w` avec le rayon et la température en vigueur.

use crate::stellar::star_values;

use super::{DefaultValue, ValueMark};

/// Période de rotation d'une étoile créée, s : `360 / 14,1844` jours (Soleil, orientation-corps.md § 3), soit
/// 25,379 995 j. Convention.
pub const STAR_ROTATION_PERIOD_S: f64 = 360.0 / 14.1844 * 86_400.0;

/// Valeurs par défaut d'une étoile créée.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StarDefaults {
    /// Rayon, m : `Law` ou `Extrapolated` (hors de 0,179 à 31 M☉).
    pub radius_m: DefaultValue,
    /// Température effective, K.
    pub effective_temperature_k: DefaultValue,
    /// Période de rotation sidérale, s.
    pub rotation_period_s: DefaultValue,
}

/// Valeurs calculées quand rien n'est déverrouillé. `gm_m3_per_s2` fini et > 0.
pub fn star_defaults(gm_m3_per_s2: f64) -> StarDefaults {
    let values = star_values(gm_m3_per_s2, None);
    let mark = if values.is_extrapolated() {
        ValueMark::Extrapolated
    } else {
        ValueMark::Law
    };
    StarDefaults {
        radius_m: DefaultValue {
            value: values.radius_m,
            mark,
        },
        effective_temperature_k: DefaultValue {
            value: values.effective_temperature_k,
            mark,
        },
        rotation_period_s: DefaultValue {
            value: STAR_ROTATION_PERIOD_S,
            mark: ValueMark::Convention,
        },
    }
}
