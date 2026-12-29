//! Orbiteur direct non lié du primaire (visiteur interstellaire, corps éjecté) : son hyperbole autour du primaire, de GM
//! `GM_primaire + GM_objet`, sans force non gravitationnelle (`docs/physics/modele-dynamique.md`, régions analytiques ;
//! formules de `evenements-astres.md` § 3.2). Une lune ou le barycentre d'un système non liés restent refusés.

use pandora_sim::hyperbola::{Arrival, arrival_state, read_arrival};
use pandora_sim::{ConicElements, SimError, elements_from_state};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Hyperbola {
    /// `since_periapsis_s` est celui de `epoch_tdb_s` : à l'ancrage, aucun arrondi de date ne s'ajoute (`TOL-106`).
    pub(super) arrival: Arrival,
    pub(super) epoch_tdb_s: f64,
    pub(super) mu_m3_per_s2: f64,
}

impl Hyperbola {
    pub(super) fn relative_state(&self, t_tdb_s: f64) -> Result<([f64; 3], [f64; 3]), SimError> {
        let at = Arrival {
            since_periapsis_s: self.arrival.since_periapsis_s + (t_tdb_s - self.epoch_tdb_s),
            ..self.arrival
        };
        arrival_state(self.mu_m3_per_s2, &at)
    }

    /// Valeurs relues d'un fichier : finies, GM, vitesse à l'infini et distance minimale strictement positifs.
    pub(super) fn is_valid(&self) -> bool {
        self.epoch_tdb_s.is_finite()
            && self
                .relative_state(self.epoch_tdb_s)
                .is_ok_and(|(r, v)| r.iter().chain(&v).all(|c| c.is_finite()))
    }
}

/// L'orbite d'un orbiteur direct : ellipse, ou hyperbole.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum DirectOrbit {
    Ellipse(ConicElements),
    Hyperbola(Hyperbola),
}

/// L'orbite de l'état relatif `(r, v)` à `t_tdb_s`. L'erreur de la reprise d'une hyperbole est celle de `TOL-106`.
///
/// # Errors
/// Celle de l'ellipse si l'état n'est ni lié ni une hyperbole (parabole, trajectoire rectiligne, valeur non finie).
pub(super) fn direct_orbit(
    r_m: [f64; 3],
    v_m_per_s: [f64; 3],
    mu_m3_per_s2: f64,
    t_tdb_s: f64,
) -> Result<DirectOrbit, SimError> {
    let refused = match elements_from_state(r_m, v_m_per_s, mu_m3_per_s2, t_tdb_s) {
        Ok(elements) => return Ok(DirectOrbit::Ellipse(elements)),
        Err(e) => e,
    };
    let Ok((arrival, _)) = read_arrival(mu_m3_per_s2, r_m, v_m_per_s) else {
        return Err(refused);
    };
    let hyperbola = Hyperbola {
        arrival,
        epoch_tdb_s: t_tdb_s,
        mu_m3_per_s2,
    };
    if hyperbola.is_valid() {
        Ok(DirectOrbit::Hyperbola(hyperbola))
    } else {
        Err(refused)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parabolic_and_straight_line_states_stay_refused() {
        let mu = 1.327_124_400_41e20_f64;
        let r = [1.5e11, 0.0, 0.0];
        let escape = (2.0 * mu / r[0]).sqrt();
        assert!(direct_orbit(r, [2.0 * escape, 0.0, 0.0], mu, 0.0).is_err());
        assert!(direct_orbit(r, [-2.0 * escape, 0.0, 0.0], mu, 0.0).is_err());
        let parabola = direct_orbit([2.0, 0.0, 0.0], [0.0, 1.0, 0.0], 1.0, 0.0);
        assert!(parabola.is_err(), "parabole exacte");
        assert!(matches!(
            direct_orbit(r, [0.0, 1.5 * escape, 0.0], mu, 0.0),
            Ok(DirectOrbit::Hyperbola(_))
        ));
    }
}
