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
//! **Pôle cinématique** (EF-04 (3), CA-111) : ce modèle est une fonction PURE du temps. Aucun événement (EF-16, EF-20, EF-21 à
//! EF-23) ne le lit ni ne l'écrit : le pôle d'un corps est donc bit-identique avant et après n'importe quel événement. Les
//! transcendantes passent par `det_math` (D3, `libm`).

use crate::constants::JULIAN_YEAR_S;
use crate::det_math;
use crate::state::SimError;

/// Secondes dans un siècle julien.
const JULIAN_CENTURY_S: f64 = 100.0 * JULIAN_YEAR_S;
/// Degrés vers radians.
const DEG_TO_RAD: f64 = std::f64::consts::PI / 180.0;

/// Angle de précession-nutation `theta = phase + rate T + accel T^2` (degrés, degrés par siècle, degrés par siècle²).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PoleAngle {
    pub phase_deg: f64,
    pub rate_deg_per_cy: f64,
    pub accel_deg_per_cy2: f64,
}

/// Modèle de pôle IAU : polynômes de `alpha0` et `delta0` et termes périodiques `(indice d'angle, amplitude en degrés)`.
#[derive(Debug, Clone, PartialEq)]
pub struct IauPole {
    // `pub(crate)` : lus et reconstruits par le codec de fichier du champ zonal (`forces_zonal/codec.rs`, lot 1g).
    pub(crate) alpha0_deg: [f64; 3],
    pub(crate) delta0_deg: [f64; 3],
    pub(crate) angles: Vec<PoleAngle>,
    pub(crate) alpha_sin_terms_deg: Vec<(usize, f64)>,
    pub(crate) delta_cos_terms_deg: Vec<(usize, f64)>,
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
        Ok(Self {
            alpha0_deg,
            delta0_deg,
            angles,
            alpha_sin_terms_deg,
            delta_cos_terms_deg,
        })
    }

    /// Ascension droite et déclinaison du pôle (degrés) à `t_tdb_s` (secondes TDB depuis J2000).
    pub fn angles_deg(&self, t_tdb_s: f64) -> (f64, f64) {
        let t = t_tdb_s / JULIAN_CENTURY_S;
        let poly = |c: &[f64; 3]| c[0] + c[1] * t + c[2] * t * t;
        let theta_rad = |i: usize| {
            let a = &self.angles[i];
            (a.phase_deg + a.rate_deg_per_cy * t + a.accel_deg_per_cy2 * t * t) * DEG_TO_RAD
        };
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
        let (alpha, delta) = self.angles_deg(t_tdb_s);
        let (alpha, delta) = (alpha * DEG_TO_RAD, delta * DEG_TO_RAD);
        let cos_delta = det_math::cos(delta);
        [
            cos_delta * det_math::cos(alpha),
            cos_delta * det_math::sin(alpha),
            det_math::sin(delta),
        ]
    }
}
