//! Pôle de rotation IAU d'un corps (modèle de `pck00011.tpc`, Archinal et al. 2018) : direction unitaire `k` du pôle nord dans
//! les axes ICRF en fonction du temps TDB.
//!
//! Autorité : `docs/physics/lunes-et-aplatissement.md` § 3.7 et `docs/physics/constantes.md` § Pôles. Convention du fichier :
//!
//! ```text
//! alpha0 = a0 + a1 T + a2 T^2 + sum_j A_j sin(theta_j)      delta0 = d0 + d1 T + d2 T^2 + sum_j D_j cos(theta_j)
//! theta_i = phase_i + rate_i T + accel_i T^2                (degrés ; T en siècles juliens TDB depuis J2000)
//! k = (cos delta0 cos alpha0, cos delta0 sin alpha0, sin delta0)
//! ```
//!
//! Le même modèle porte, quand il est fourni, le méridien origine `W` (lot 3g d'E1.2, D136, `docs/physics/orientation-corps.md` § 2) :
//!
//! ```text
//! W = w0 + w1 d + w2 d^2 + sum_j P_j sin(theta_j)           (degrés ; d en jours TDB depuis J2000, theta comme ci-dessus)
//! ```
//!
//! [`IauPole::orientation_xyzw`] en tire la rotation « repère sphère du rendu » vers ICRF ; son axe `+Y` est EXACTEMENT
//! [`IauPole::direction_at`] (mêmes `alpha0`, `delta0`, même code : [`IauPole::angles_deg`]). Le zonal, la collision et le rendu
//! lisent donc un seul modèle de pôle.
//!
//! **Terre après 2076** ([`crate::earth_precession`], `evenements-astres.md` § 5.3) : le modèle dont les coefficients sont
//! exactement ceux de la Terre de `pck00011` (pôle séculaire seul) suit, après `T1`, la précession de long terme. La Terre
//! est reconnue à ses coefficients, seule chose que le codec du champ zonal écrit : une partie relue retrouve le même
//! modèle, sans un octet de plus.
//!
//! **Pôle cinématique** (EF-04 (3), CA-111) : ce modèle est une fonction PURE du temps. Aucun événement (EF-16, EF-20, EF-21 à
//! EF-23) ne le lit ni ne l'écrit : le pôle d'un corps est donc bit-identique avant et après n'importe quel événement. Les
//! transcendantes passent par `det_math` (D3, `libm`).

use crate::constants::JULIAN_YEAR_S;
use crate::det_math;
use crate::earth_precession::{
    EARTH_ALPHA0_DEG, EARTH_DELTA0_DEG, EARTH_PRECESSION_START_TDB_S, junction_offset,
    pole_after_t1,
};
use crate::state::SimError;

/// Secondes dans un siècle julien.
const JULIAN_CENTURY_S: f64 = 100.0 * JULIAN_YEAR_S;
/// Secondes dans un jour.
const DAY_S: f64 = 86_400.0;
/// Degrés vers radians.
const DEG_TO_RAD: f64 = std::f64::consts::PI / 180.0;

/// Angle de précession-nutation `theta = phase + rate T + accel T^2` (degrés, degrés par siècle, degrés par siècle²).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PoleAngle {
    pub phase_deg: f64,
    pub rate_deg_per_cy: f64,
    pub accel_deg_per_cy2: f64,
}

/// Méridien origine `W` : polynôme en jours (degrés, degrés par jour, degrés par jour²) et termes périodiques
/// `(indice d'angle, amplitude en degrés)` sur les angles du pôle.
#[derive(Debug, Clone, PartialEq)]
pub struct PrimeMeridian {
    poly_deg: [f64; 3],
    sin_terms_deg: Vec<(usize, f64)>,
}

/// Modèle de pôle IAU : polynômes de `alpha0` et `delta0` et termes périodiques `(indice d'angle, amplitude en degrés)`, et
/// éventuellement le méridien origine ([`IauPole::with_prime_meridian`]).
#[derive(Debug, Clone, PartialEq)]
pub struct IauPole {
    // `pub(crate)` : lus et reconstruits par le codec de fichier du champ zonal (`forces_zonal/codec.rs`, lot 1g).
    pub(crate) alpha0_deg: [f64; 3],
    pub(crate) delta0_deg: [f64; 3],
    pub(crate) angles: Vec<PoleAngle>,
    pub(crate) alpha_sin_terms_deg: Vec<(usize, f64)>,
    pub(crate) delta_cos_terms_deg: Vec<(usize, f64)>,
    /// Absent : pôle seul (zonal, collision). Hors du codec de fichier du champ zonal (octets inchangés).
    prime_meridian: Option<PrimeMeridian>,
    /// Terre seule : raccord de la précession à `T1`, déduit des coefficients (jamais écrit dans un fichier).
    earth_junction: Option<[f64; 3]>,
}

impl IauPole {
    /// Modèle validé : toutes les valeurs finies, chaque indice de terme dans la table d'angles (indices à partir de 0).
    ///
    /// # Errors
    /// `SimError::Invalid` : valeur non finie ou indice d'angle hors de la table.
    pub fn new(
        alpha0_deg: [f64; 3],
        delta0_deg: [f64; 3],
        angles: Vec<PoleAngle>,
        alpha_sin_terms_deg: Vec<(usize, f64)>,
        delta_cos_terms_deg: Vec<(usize, f64)>,
    ) -> Result<Self, SimError> {
        let finite = alpha0_deg.iter().chain(&delta0_deg).all(|v| v.is_finite())
            && angles.iter().all(|a| {
                a.phase_deg.is_finite()
                    && a.rate_deg_per_cy.is_finite()
                    && a.accel_deg_per_cy2.is_finite()
            })
            && alpha_sin_terms_deg
                .iter()
                .chain(&delta_cos_terms_deg)
                .all(|(_, amplitude)| amplitude.is_finite());
        if !finite {
            return Err(SimError::Invalid("IauPole : valeur non finie".into()));
        }
        let n = angles.len();
        if alpha_sin_terms_deg
            .iter()
            .chain(&delta_cos_terms_deg)
            .any(|(i, _)| *i >= n)
        {
            return Err(SimError::Invalid(
                "IauPole : indice d'angle hors de la table".into(),
            ));
        }
        let is_earth =
            alpha0_deg == EARTH_ALPHA0_DEG && delta0_deg == EARTH_DELTA0_DEG && angles.is_empty();
        let mut pole = Self {
            alpha0_deg,
            delta0_deg,
            angles,
            alpha_sin_terms_deg,
            delta_cos_terms_deg,
            prime_meridian: None,
            earth_junction: None,
        };
        if is_earth {
            let iau_at_t1 = pole.direction_at(EARTH_PRECESSION_START_TDB_S);
            pole.earth_junction = Some(junction_offset(iau_at_t1));
        }
        Ok(pole)
    }

    /// Le même pôle, avec le méridien origine `W` : polynôme `[w0, w1, w2]` (degrés, par jour, par jour²) et termes en `sin`
    /// sur les angles du pôle (indices à partir de 0).
    ///
    /// # Errors
    /// `SimError::Invalid` : valeur non finie ou indice d'angle hors de la table.
    pub fn with_prime_meridian(
        mut self,
        poly_deg: [f64; 3],
        sin_terms_deg: Vec<(usize, f64)>,
    ) -> Result<Self, SimError> {
        let finite = poly_deg.iter().all(|v| v.is_finite())
            && sin_terms_deg
                .iter()
                .all(|(_, amplitude)| amplitude.is_finite());
        if !finite {
            return Err(SimError::Invalid("IauPole : W non fini".into()));
        }
        if sin_terms_deg.iter().any(|(i, _)| *i >= self.angles.len()) {
            return Err(SimError::Invalid(
                "IauPole : indice d'angle de W hors de la table".into(),
            ));
        }
        self.prime_meridian = Some(PrimeMeridian {
            poly_deg,
            sin_terms_deg,
        });
        Ok(self)
    }

    /// Pôle constant et `W` linéaire d'un corps créé (creation-astres.md § 5), depuis les grandeurs du magasin : radians,
    /// `W0` à J2000 TDB, période de rotation sidérale en s. `W = w0 + (360 x 86 400 / P) d` (degrés, `d` en jours).
    ///
    /// # Errors
    /// `SimError::Invalid` : angle non fini, période non finie ou non strictement positive.
    pub fn uniform_rotation(
        alpha0_rad: f64,
        delta0_rad: f64,
        w0_rad: f64,
        period_s: f64,
    ) -> Result<Self, SimError> {
        if !(period_s.is_finite() && period_s > 0.0) {
            return Err(SimError::Invalid(
                "IauPole : période de rotation non strictement positive".into(),
            ));
        }
        let deg = |rad: f64| rad / DEG_TO_RAD;
        Self::new(
            [deg(alpha0_rad), 0.0, 0.0],
            [deg(delta0_rad), 0.0, 0.0],
            Vec::new(),
            Vec::new(),
            Vec::new(),
        )?
        .with_prime_meridian([deg(w0_rad), 360.0 * DAY_S / period_s, 0.0], Vec::new())
    }

    /// Vrai si le modèle porte `W`.
    pub fn has_prime_meridian(&self) -> bool {
        self.prime_meridian.is_some()
    }

    /// Angle `theta_i` en radians au temps `t` en siècles julien.
    fn theta_rad(&self, i: usize, t: f64) -> f64 {
        let a = &self.angles[i];
        (a.phase_deg + a.rate_deg_per_cy * t + a.accel_deg_per_cy2 * t * t) * DEG_TO_RAD
    }

    /// Pôle de précession de la Terre à `t_tdb_s` ; `None` pour tout autre corps et jusqu'à `T1` compris.
    fn precessed(&self, t_tdb_s: f64) -> Option<[f64; 3]> {
        let offset = self.earth_junction?;
        (t_tdb_s > EARTH_PRECESSION_START_TDB_S).then(|| pole_after_t1(t_tdb_s, offset))
    }

    /// Ascension droite et déclinaison du pôle (degrés) à `t_tdb_s` (secondes TDB depuis J2000).
    pub fn angles_deg(&self, t_tdb_s: f64) -> (f64, f64) {
        if let Some([x, y, z]) = self.precessed(t_tdb_s) {
            // `atan2` des deux côtés : bien conditionné près du pôle de l'ICRF, contrairement à `asin(z)`.
            let delta = det_math::atan2(z, (x * x + y * y).sqrt());
            return (det_math::atan2(y, x) / DEG_TO_RAD, delta / DEG_TO_RAD);
        }
        let t = t_tdb_s / JULIAN_CENTURY_S;
        let poly = |c: &[f64; 3]| c[0] + c[1] * t + c[2] * t * t;
        let theta_rad = |i: usize| self.theta_rad(i, t);
        let (mut alpha, mut delta) = (poly(&self.alpha0_deg), poly(&self.delta0_deg));
        for &(i, amplitude) in &self.alpha_sin_terms_deg {
            alpha += amplitude * det_math::sin(theta_rad(i));
        }
        for &(i, amplitude) in &self.delta_cos_terms_deg {
            delta += amplitude * det_math::cos(theta_rad(i));
        }
        (alpha, delta)
    }

    /// Direction unitaire du pôle dans les axes ICRF à `t_tdb_s`.
    pub fn direction_at(&self, t_tdb_s: f64) -> [f64; 3] {
        if let Some(k) = self.precessed(t_tdb_s) {
            return k;
        }
        let (alpha, delta) = self.angles_deg(t_tdb_s);
        let (alpha, delta) = (alpha * DEG_TO_RAD, delta * DEG_TO_RAD);
        let cos_delta = det_math::cos(delta);
        [
            cos_delta * det_math::cos(alpha),
            cos_delta * det_math::sin(alpha),
            det_math::sin(delta),
        ]
    }

    /// Méridien origine `W` (degrés, dans `[0 ; 360[`) à `t_tdb_s` ; `None` sans `W`. Réduit modulo 360 avant toute conversion.
    pub fn prime_meridian_deg(&self, t_tdb_s: f64) -> Option<f64> {
        let w = self.prime_meridian.as_ref()?;
        let t = t_tdb_s / JULIAN_CENTURY_S;
        let d = t_tdb_s / DAY_S;
        let mut deg = w.poly_deg[0] + w.poly_deg[1] * d + w.poly_deg[2] * d * d;
        for &(i, amplitude) in &w.sin_terms_deg {
            deg += amplitude * det_math::sin(self.theta_rad(i, t));
        }
        Some(deg.rem_euclid(360.0))
    }

    /// Rotation du repère « sphère » du rendu (`+Y` = pôle nord, `+X` = longitude 0, longitude est vers `-Z`) vers l'ICRF à
    /// `t_tdb_s`, en quaternion unitaire `[x, y, z, w]` ; `None` sans `W`.
    ///
    /// `R_z(alpha0 + 90) R_x(90 - delta0) R_z(W) R_x(+90)` (`orientation-corps.md` § 2). `delta0` n'est PAS borné à 90 degrés.
    /// Transcendantes par `det_math`, produit de quaternions en arithmétique pure : fonction pure du temps (aucun état).
    pub fn orientation_xyzw(&self, t_tdb_s: f64) -> Option<[f64; 4]> {
        let w_deg = self.prime_meridian_deg(t_tdb_s)?;
        let (alpha_deg, delta_deg) = self.angles_deg(t_tdb_s);
        let rot_z = |deg: f64| {
            let half = 0.5 * deg * DEG_TO_RAD;
            [0.0, 0.0, det_math::sin(half), det_math::cos(half)]
        };
        let rot_x = |deg: f64| {
            let half = 0.5 * deg * DEG_TO_RAD;
            [det_math::sin(half), 0.0, 0.0, det_math::cos(half)]
        };
        let q = quat_mul(rot_z(alpha_deg + 90.0), rot_x(90.0 - delta_deg));
        Some(quat_mul(quat_mul(q, rot_z(w_deg)), rot_x(90.0)))
    }
}

/// Produit de quaternions `[x, y, z, w]` (`a` puis `b` appliqué en premier, comme `glam::DQuat::mul`).
fn quat_mul(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}
