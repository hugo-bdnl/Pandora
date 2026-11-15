//! États à T0 des corps des captures de référence CA-60 (positions ICRF au barycentre du système solaire, mètres).
//!
//! T0 = 2026-01-01 00:00:00 TDB = 820 497 600 s après J2000 TDB (premier état de `data/ephemeris/2026.json`, JPL Horizons
//! DE441, extraction du 2026-10-27, `request` du fichier). Générée par un script ponctuel : ne pas éditer à la main.

pub const T0_TDB_S: f64 = 820_497_600.0;
pub const SUN_M: [f64; 3] = [-458863967.4035421, -767304103.760174, -311195587.2581376];
pub const EARTH_M: [f64; 3] = [-26531002415.56548, 132064399546.2592, 57268703374.95859];
pub const MOON_M: [f64; 3] = [-26386676688.07356, 132353983703.80411, 57428862297.960266];
pub const SATURN_M: [f64; 3] = [1421819459483.561, 57395363247.6392, -37533241326.94945];
