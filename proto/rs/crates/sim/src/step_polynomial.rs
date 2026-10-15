//! Polynôme d'un pas accepté et sortie dense (Rein & Spiegel 2015, éq. 6-7). Portage de `step-polynomial.ts`.
//!
//! Disposition : tous les tableaux sont plats, `3 n` composantes ; `b` contient 7 jeux consécutifs de `3 n`
//! (`b[k * 3n + i]` = coefficient b_k de la composante i). Accélération sur le pas, `h = (t - t0) / dt` :
//! `F(h) = a0 + b_0 h + ... + b_6 h^7`.

use crate::scene::SimError;

/// Polynôme du pas : état au début du pas, accélération initiale et coefficients b.
#[derive(Debug, Clone, PartialEq)]
pub struct StepPolynomial {
    /// Début du pas, s TDB.
    pub t0_tdb_s: f64,
    /// Durée du pas, s.
    pub dt_s: f64,
    /// Positions au début du pas, m.
    pub position_m: Vec<f64>,
    /// Vitesses au début du pas, m/s.
    pub velocity_m_per_s: Vec<f64>,
    /// Accélérations au début du pas, m/s^2.
    pub acceleration_m_per_s2: Vec<f64>,
    /// Coefficients b (7 jeux de `3 n`).
    pub b: Vec<f64>,
}

impl StepPolynomial {
    /// Polynôme vide pour `len = 3 n` composantes.
    pub fn zeroed(len: usize) -> Self {
        Self {
            t0_tdb_s: 0.0,
            dt_s: 1.0,
            position_m: vec![0.0; len],
            velocity_m_per_s: vec![0.0; len],
            acceleration_m_per_s2: vec![0.0; len],
            b: vec![0.0; 7 * len],
        }
    }

    /// Nombre de composantes (`3 n`).
    pub fn len(&self) -> usize {
        self.position_m.len()
    }

    /// Vrai si le polynôme n'a aucune composante.
    pub fn is_empty(&self) -> bool {
        self.position_m.is_empty()
    }

    /// Écrit position (m) et vitesse (m/s) à `t_tdb_s` dans les sorties plates (`3 n` composantes).
    ///
    /// # Errors
    /// `t_tdb_s` hors de `[t0, t0 + dt]` ou sorties trop courtes.
    pub fn evaluate_into(
        &self,
        t_tdb_s: f64,
        position_out_m: &mut [f64],
        velocity_out_m_per_s: &mut [f64],
    ) -> Result<(), SimError> {
        let m = self.len();
        if !(t_tdb_s >= self.t0_tdb_s && t_tdb_s <= self.t0_tdb_s + self.dt_s) {
            return Err(SimError::Invalid(format!(
                "t={t_tdb_s} hors du pas [{}, {}]",
                self.t0_tdb_s,
                self.t0_tdb_s + self.dt_s
            )));
        }
        if position_out_m.len() < m || velocity_out_m_per_s.len() < m {
            return Err(SimError::Invalid("tableaux de sortie trop courts".into()));
        }
        let h = (t_tdb_s - self.t0_tdb_s) / self.dt_s;
        let dth = self.dt_s * h;
        let b = &self.b;
        for i in 0..m {
            let a0 = self.acceleration_m_per_s2[i];
            let (b0, b1, b2, b3) = (b[i], b[m + i], b[2 * m + i], b[3 * m + i]);
            let (b4, b5, b6) = (b[4 * m + i], b[5 * m + i], b[6 * m + i]);
            let v_series = a0
                + h * (b0 / 2.0
                    + h * (b1 / 3.0
                        + h * (b2 / 4.0
                            + h * (b3 / 5.0 + h * (b4 / 6.0 + h * (b5 / 7.0 + h * (b6 / 8.0)))))));
            let x_series = a0 / 2.0
                + h * (b0 / 6.0
                    + h * (b1 / 12.0
                        + h * (b2 / 20.0
                            + h * (b3 / 30.0
                                + h * (b4 / 42.0 + h * (b5 / 56.0 + h * (b6 / 72.0)))))));
            velocity_out_m_per_s[i] = self.velocity_m_per_s[i] + dth * v_series;
            position_out_m[i] =
                self.position_m[i] + dth * (self.velocity_m_per_s[i] + dth * x_series);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_acceleration_is_exact() {
        let mut p = StepPolynomial::zeroed(3);
        p.dt_s = 10.0;
        p.position_m = vec![1.0, 0.0, 0.0];
        p.velocity_m_per_s = vec![2.0, 0.0, 0.0];
        p.acceleration_m_per_s2 = vec![0.5, 0.0, 0.0];
        let (mut x, mut v) = ([0.0; 3], [0.0; 3]);
        p.evaluate_into(4.0, &mut x, &mut v).expect("dans le pas");
        // x = 1 + 2*4 + 0.5*0.5*16 = 13 ; v = 2 + 0.5*4 = 4.
        assert_eq!((x[0], v[0]), (13.0, 4.0));
    }

    #[test]
    fn evaluation_outside_the_step_is_refused() {
        let p = StepPolynomial::zeroed(3);
        let (mut x, mut v) = ([0.0; 3], [0.0; 3]);
        assert!(p.evaluate_into(1.5, &mut x, &mut v).is_err());
        assert!(p.evaluate_into(-0.1, &mut x, &mut v).is_err());
    }
}
