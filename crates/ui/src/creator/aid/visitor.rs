//! Préréglages de visiteurs interstellaires : `docs/physics/exemples-astres.md` § 1.5, seule source. Un test compare
//! cette table au document. La date du passage n'en fait pas partie : le préréglage ne la remplit pas.

use pandora_i18n::keys::visitor as tx;

/// Valeurs d'un préréglage, dans l'unité du champ : km/s, degrés, au, m, kg/m³.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VisitorPreset {
    pub name_key: &'static str,
    pub v_inf_km_s: f64,
    pub longitude_deg: f64,
    pub latitude_deg: f64,
    pub periapsis_au: f64,
    pub side_deg: f64,
    pub diameter_m: f64,
    /// Origine du diamètre : « modèle », « supposé » ou « estimé ».
    pub diameter_mark: &'static str,
    /// Aucune masse volumique n'a été mesurée : toujours « supposée ».
    pub density_kg_m3: f64,
}

pub const PRESETS: [VisitorPreset; 3] = [
    VisitorPreset {
        name_key: tx::PRESET_OUMUAMUA,
        v_inf_km_s: 26.39,
        longitude_deg: 284.50,
        latitude_deg: 56.83,
        periapsis_au: 0.2561,
        side_deg: 171.5,
        diameter_m: 62.4,
        diameter_mark: tx::MARK_MODEL,
        density_kg_m3: 1_000.0,
    },
    VisitorPreset {
        name_key: tx::PRESET_BORISOV,
        v_inf_km_s: 32.28,
        longitude_deg: 54.32,
        latitude_deg: 42.88,
        periapsis_au: 2.0065,
        side_deg: 11.2,
        diameter_m: 700.0,
        diameter_mark: tx::MARK_SIZE_ASSUMED,
        density_kg_m3: 500.0,
    },
    VisitorPreset {
        name_key: tx::PRESET_ATLAS,
        v_inf_km_s: 57.97,
        longitude_deg: 293.60,
        latitude_deg: 2.34,
        periapsis_au: 1.3564,
        side_deg: 184.3,
        diameter_m: 2_600.0,
        diameter_mark: tx::MARK_ESTIMATED,
        density_kg_m3: 500.0,
    },
];

/// Diamètre du curseur, m : des bornes des météores à celles des astéroïdes (§ 4), pour couvrir les préréglages.
pub const SLIDER: (f64, f64) = (super::data::METEOR_SLIDER.0, super::data::ASTEROID_SLIDER.1);
