//! Axe de la Terre après `T1` : précession de long terme (`docs/physics/evenements-astres.md` § 5.3, `TOL-98` (a), (b)).
//!
//! **Sources.** Modèle : Vondrák, Capitaine et Wallace 2011, A&A 534, A22 ([VCW11]), pôle de l'équateur. Coefficients :
//! bibliothèque ERFA (liberfa, licence BSD 3 clauses), fonction `eraLtpequ` de `src/ltpequ.c`
//! (<https://github.com/liberfa/erfa>), relus par `docs/physics/evenements-astres.md` § 5.3. Pôle IAU linéaire de la Terre :
//! `pck00011.tpc` (`BODY399_POLE_RA`, `BODY399_POLE_DEC`).
//!
//! **Raccord.** `T1` = `T0_MAX_TDB_S` (28 123,5 jours). Jusqu'à `T1` compris, [`crate::IauPole`] garde son polynôme linéaire,
//! aux mêmes bits qu'E2.1. Après, `k = normaliser(k_V(t) + [k_IAU(T1) - k_V(T1)])` : décalage constant de 1,05″, donc aucun
//! saut.

use crate::constants::JULIAN_YEAR_S;
use crate::det_math;

/// `T1`, secondes TDB depuis J2000 : 2076-12-31 00:00 TDB (= `pandora_data::T0_MAX_TDB_S`, égalité testée dans `world`).
pub const EARTH_PRECESSION_START_TDB_S: f64 = 2_429_870_400.0;

/// Pôle IAU de la Terre (`pck00011`) : `alpha0` et `delta0` (degrés ; par siècle julien ; par siècle²).
pub(crate) const EARTH_ALPHA0_DEG: [f64; 3] = [0.0, -0.641, 0.0];
pub(crate) const EARTH_DELTA0_DEG: [f64; 3] = [90.0, -0.557, 0.0];

/// Secondes d'arc vers radians.
const ARCSEC_TO_RAD: f64 = std::f64::consts::PI / (180.0 * 3600.0);

/// Partie polynomiale de `X` puis de `Y` (secondes d'arc ; puissances 0 à 3 de `T`, en siècles juliens).
const X_POLY_ARCSEC: [f64; 4] = [5453.282155, 0.4252841, -0.00037173, -0.000000152];
const Y_POLY_ARCSEC: [f64; 4] = [-73750.930350, -0.7675452, -0.00018725, 0.000000231];

/// Termes périodiques : période (siècles juliens), `C_x`, `C_y`, `S_x`, `S_y` (secondes d'arc).
#[rustfmt::skip]
const PERIODIC: [[f64; 5]; 14] = [
    [256.75, -819.940624, 75004.344875, 81491.287984, 1558.515853],
    [708.15, -8444.676815, 624.033993, 787.163481, 7774.939698],
    [274.2, 2600.009459, 1251.136893, 1251.296102, -2219.534038],
    [241.45, 2755.175630, -1102.212834, -1257.950837, -2523.969396],
    [2309.0, -167.659835, -2660.664980, -2966.799730, 247.850422],
    [492.2, 871.855056, 699.291817, 639.744522, -846.485643],
    [396.1, 44.769698, 153.167220, 131.600209, -1393.124055],
    [288.9, -512.313065, -950.865637, -445.040117, 368.526116],
    [231.1, -819.415595, 499.754645, 584.522874, 749.045012],
    [1610.0, -538.071099, -145.188210, -89.756563, 444.704518],
    [620.0, -189.793622, 558.116553, 524.429630, 235.934465],
    [157.87, -402.922932, -23.923029, -13.549067, 374.049623],
    [220.3, 179.516345, -165.405086, -210.157124, -171.330180],
    [1200.0, -9.814756, 9.344131, -44.919798, -22.899655],
];

/// `k_V(t)` : pôle de l'équateur de [VCW11] dans les axes ICRF, `t` en secondes TDB depuis J2000.
fn vondrak_pole(t_tdb_s: f64) -> [f64; 3] {
    let t = t_tdb_s / (100.0 * JULIAN_YEAR_S);
    let (mut x, mut y) = (0.0, 0.0);
    for [period_cy, cx, cy, sx, sy] in PERIODIC {
        let a = std::f64::consts::TAU * t / period_cy;
        let (sin, cos) = (det_math::sin(a), det_math::cos(a));
        x += cos * cx + sin * sx;
        y += cos * cy + sin * sy;
    }
    let poly = |c: [f64; 4]| c[0] + t * (c[1] + t * (c[2] + t * c[3]));
    let x = (x + poly(X_POLY_ARCSEC)) * ARCSEC_TO_RAD;
    let y = (y + poly(Y_POLY_ARCSEC)) * ARCSEC_TO_RAD;
    let w = 1.0 - x * x - y * y;
    [x, y, if w > 0.0 { w.sqrt() } else { 0.0 }]
}

/// Raccord : `k_IAU(T1) - k_V(T1)`, `iau_at_t1` étant le pôle linéaire à `T1`.
pub(crate) fn junction_offset(iau_at_t1: [f64; 3]) -> [f64; 3] {
    let v = vondrak_pole(EARTH_PRECESSION_START_TDB_S);
    [0, 1, 2].map(|k| iau_at_t1[k] - v[k])
}

/// Pôle après `T1` : `normaliser(k_V(t) + offset)`.
pub(crate) fn pole_after_t1(t_tdb_s: f64, offset: [f64; 3]) -> [f64; 3] {
    let v = vondrak_pole(t_tdb_s);
    let k = [0, 1, 2].map(|i| v[i] + offset[i]);
    let norm = (k[0] * k[0] + k[1] * k[1] + k[2] * k[2]).sqrt();
    k.map(|c| c / norm)
}
