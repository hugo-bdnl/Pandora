//! Unités de saisie du créateur (spec 005, « Valeurs proposées à l'ouverture ») vers le SI. Ce sont des définitions, pas
//! des lois ; chacune cite sa source et un test de `app` vérifie l'égalité avec les constantes du noyau.

/// `R☉ᴺ`, m (IAU 2015 B3, `docs/physics/constantes.md`).
pub const SOLAR_RADIUS_M: f64 = pandora_model::emission::RADIUS_SUN_NOMINAL_M;
/// `R⊕`, m (NSSDC, unité de conversion de `docs/physics/creation-astres.md`).
pub const EARTH_RADIUS_M: f64 = 6.371e6;
/// `M⊕`, kg (NSSDC, idem).
pub const EARTH_MASS_KG: f64 = 5.972_2e24;
/// `(GM)☉ᴺ`, m³/s² (IAU 2015 B3) : une étoile saisie en M☉ a `GM = M (GM)☉ᴺ`.
pub const GM_SUN_M3_PER_S2: f64 = 1.327_124_4e20;
/// Unité astronomique, m (UAI 2012 B2).
pub const AU_M: f64 = crate::format::AU_M;
pub const KM_M: f64 = 1_000.0;
pub const HOUR_S: f64 = 3_600.0;
pub const DAY_S: f64 = 86_400.0;
/// Année julienne, s (`constantes.md`).
pub const YEAR_S: f64 = 31_557_600.0;
pub const DEG_RAD: f64 = std::f64::consts::PI / 180.0;
pub const PERCENT: f64 = 100.0;
/// Vitesse de la lumière, m/s (définition du SI).
pub const SPEED_OF_LIGHT_M_PER_S: f64 = 299_792_458.0;
/// Année-lumière (UAI : distance parcourue par la lumière en une année julienne), au.
pub const LIGHT_YEAR_AU: f64 = SPEED_OF_LIGHT_M_PER_S * YEAR_S / AU_M;
/// `L☉ᴺ`, W (IAU 2015 B3).
pub const SOLAR_LUMINOSITY_W: f64 = pandora_model::emission::LUMINOSITY_SUN_NOMINAL_W;
