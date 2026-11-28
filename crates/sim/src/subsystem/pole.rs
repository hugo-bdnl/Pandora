//! Pôle de rotation des planètes à lunes (modèle IAU 2015, pck00011) : `k = (cos d cos a, cos d sin a, sin d)` dans les
//! axes ICRF, `a(T)`, `d(T)` en degrés, `T` en siècles juliens TDB depuis J2000.
//!
//! Source des valeurs : `docs/physics/constantes.md` § Pôles (IAU 2015, pck00011). Évalué UNE fois au début de chaque pas
//! du sous-système (lunes-et-aplatissement.md § 3.7) : la force reste une fonction de l'état au sein du pas.
//! Transcendantes par `det_math` (D3).
//!
//! Écart connu du prototype B0 (consigné au rapport) : pour Jupiter, les termes de nutation-précession
//! (`BODY599_NUT_PREC_*`, amplitudes <= 0,0021 degré) ne sont pas dans `constantes.md` ; seuls les termes linéaires sont
//! portés. L'erreur d'orientation (4 x 10^-5 rad au plus) est sans effet sur le nombre de pas.

use crate::constants::JULIAN_YEAR_S;
use crate::det_math;
use crate::iau_pole::{IauPole, PoleAngle};

/// Secondes dans un siècle julien.
const JULIAN_CENTURY_S: f64 = 100.0 * JULIAN_YEAR_S;
/// Degrés vers radians.
const DEG_TO_RAD: f64 = std::f64::consts::PI / 180.0;

/// Terme périodique de Neptune : `N = n0 + n1 T` (degrés), `a += amp_ra sin N`, `d += amp_dec cos N` (degrés).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeriodicTerm {
    pub n0_deg: f64,
    pub n1_deg_per_century: f64,
    pub ra_amplitude_deg: f64,
    pub dec_amplitude_deg: f64,
}

/// Modèle de pôle : angles linéaires en `T` et terme périodique éventuel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PoleModel {
    pub ra0_deg: f64,
    pub ra_rate_deg_per_century: f64,
    pub dec0_deg: f64,
    pub dec_rate_deg_per_century: f64,
    pub periodic: Option<PeriodicTerm>,
}

impl PoleModel {
    /// Jupiter (`BODY599_POLE_*`, termes linéaires seuls : voir l'écart du module).
    pub const JUPITER: Self = Self::linear(268.056595, -0.006499, 64.495303, 0.002413);
    /// Saturne.
    pub const SATURN: Self = Self::linear(40.589, -0.036, 83.537, -0.004);
    /// Uranus.
    pub const URANUS: Self = Self::linear(257.311, 0.0, -15.175, 0.0);
    /// Neptune : `a = 299,36 + 0,70 sin N`, `d = 43,46 - 0,51 cos N`, `N = 357,85 + 52,316 T`.
    pub const NEPTUNE: Self = Self {
        ra0_deg: 299.36,
        ra_rate_deg_per_century: 0.0,
        dec0_deg: 43.46,
        dec_rate_deg_per_century: 0.0,
        periodic: Some(PeriodicTerm {
            n0_deg: 357.85,
            n1_deg_per_century: 52.316,
            ra_amplitude_deg: 0.70,
            dec_amplitude_deg: -0.51,
        }),
    };
    /// Pluton (et Charon).
    pub const PLUTO: Self = Self::linear(132.993, 0.0, -6.163, 0.0);

    const fn linear(ra0: f64, ra_rate: f64, dec0: f64, dec_rate: f64) -> Self {
        Self {
            ra0_deg: ra0,
            ra_rate_deg_per_century: ra_rate,
            dec0_deg: dec0,
            dec_rate_deg_per_century: dec_rate,
            periodic: None,
        }
    }

    /// Ascension droite et déclinaison (degrés) à `t_tdb_s` (secondes TDB depuis J2000).
    pub fn angles_deg(&self, t_tdb_s: f64) -> (f64, f64) {
        let t = t_tdb_s / JULIAN_CENTURY_S;
        let mut ra = self.ra0_deg + self.ra_rate_deg_per_century * t;
        let mut dec = self.dec0_deg + self.dec_rate_deg_per_century * t;
        if let Some(p) = self.periodic {
            let n = (p.n0_deg + p.n1_deg_per_century * t) * DEG_TO_RAD;
            ra += p.ra_amplitude_deg * det_math::sin(n);
            dec += p.dec_amplitude_deg * det_math::cos(n);
        }
        (ra, dec)
    }

    /// Le même pôle sous la forme de production ([`IauPole`]) : les mêmes angles, bit à bit (`accel` nul).
    pub fn to_iau_pole(&self) -> IauPole {
        let (angles, alpha_terms, delta_terms) = match self.periodic {
            Some(p) => (
                vec![PoleAngle {
                    phase_deg: p.n0_deg,
                    rate_deg_per_cy: p.n1_deg_per_century,
                    accel_deg_per_cy2: 0.0,
                }],
                vec![(0, p.ra_amplitude_deg)],
                vec![(0, p.dec_amplitude_deg)],
            ),
            None => (Vec::new(), Vec::new(), Vec::new()),
        };
        IauPole::new(
            [self.ra0_deg, self.ra_rate_deg_per_century, 0.0],
            [self.dec0_deg, self.dec_rate_deg_per_century, 0.0],
            angles,
            alpha_terms,
            delta_terms,
        )
        .expect("un PoleModel est fini par construction")
    }

    /// Pôle unitaire dans les axes ICRF à `t_tdb_s`.
    pub fn at(&self, t_tdb_s: f64) -> [f64; 3] {
        let (ra, dec) = self.angles_deg(t_tdb_s);
        let (ra, dec) = (ra * DEG_TO_RAD, dec * DEG_TO_RAD);
        let cd = det_math::cos(dec);
        [
            cd * det_math::cos(ra),
            cd * det_math::sin(ra),
            det_math::sin(dec),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn norm(v: [f64; 3]) -> f64 {
        (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
    }

    #[test]
    fn pole_is_a_unit_vector_for_every_planet_over_a_century() {
        for m in [
            PoleModel::JUPITER,
            PoleModel::SATURN,
            PoleModel::URANUS,
            PoleModel::NEPTUNE,
            PoleModel::PLUTO,
        ] {
            for t in [-1.0e9, 0.0, 8.2e8, 3.0e9] {
                assert!((norm(m.at(t)) - 1.0).abs() < 1e-15);
            }
        }
    }

    #[test]
    fn j2000_angles_are_the_tabulated_constants() {
        let (ra, dec) = PoleModel::SATURN.angles_deg(0.0);
        assert_eq!((ra, dec), (40.589, 83.537));
        // Neptune à J2000 : N = 357,85 degrés.
        let (ra, dec) = PoleModel::NEPTUNE.angles_deg(0.0);
        let n = det_math::sin(357.85 * DEG_TO_RAD);
        let c = det_math::cos(357.85 * DEG_TO_RAD);
        assert!((ra - (299.36 + 0.70 * n)).abs() < 1e-12);
        assert!((dec - (43.46 - 0.51 * c)).abs() < 1e-12);
    }

    #[test]
    fn the_production_pole_is_bit_identical_to_the_prototype_pole() {
        for m in [
            PoleModel::JUPITER,
            PoleModel::SATURN,
            PoleModel::URANUS,
            PoleModel::NEPTUNE,
            PoleModel::PLUTO,
        ] {
            let iau = m.to_iau_pole();
            for t in [-1.0e9, 0.0, 8.2e8, 1.5e9, 3.0e9] {
                let (a, b) = (m.at(t), iau.direction_at(t));
                for c in 0..3 {
                    assert_eq!(a[c].to_bits(), b[c].to_bits(), "t = {t}, composante {c}");
                }
            }
        }
    }

    #[test]
    fn saturn_pole_drifts_by_the_tabulated_rate_over_a_century() {
        let (ra0, _) = PoleModel::SATURN.angles_deg(0.0);
        let (ra1, _) = PoleModel::SATURN.angles_deg(JULIAN_CENTURY_S);
        assert!((ra1 - ra0 + 0.036).abs() < 1e-12);
    }

    #[test]
    fn uranus_pole_has_the_tabulated_declination() {
        let k = PoleModel::URANUS.at(0.0);
        assert!((k[2] - det_math::sin(-15.175 * DEG_TO_RAD)).abs() < 1e-14);
    }
}
