//! Échantillonnage de la sortie dense du propagateur (usage visuel, jamais réinjecté dans la physique). Découpé de
//! `propagator.rs` (lot P6b, étape 0, sans changement de comportement).

use crate::state::SimError;

use super::particle::{RECORD_STRIDE, eval_record};
use super::propagator::{SAMPLE_SLACK_S, Span, TestMassPropagator};

impl TestMassPropagator {
    /// Positions des masses-tests à `t_tdb_s`, par sortie dense du sous-pas qui le couvre (au temps validé ou
    /// après : l'état commun lui-même).
    ///
    /// # Errors
    /// Instant hors des blocs gardés, sortie de mauvaise taille.
    pub fn sample_into(
        &self,
        t_tdb_s: f64,
        out_position_m: &mut [[f64; 3]],
    ) -> Result<(), SimError> {
        let mut velocity = vec![[0.0; 3]; out_position_m.len()];
        self.sample_state_into(t_tdb_s, out_position_m, &mut velocity)
    }

    /// Positions et vitesses (voir [`Self::sample_into`]).
    ///
    /// # Errors
    /// Instant hors des blocs gardés, sorties de mauvaise taille.
    pub fn sample_state_into(
        &self,
        t_tdb_s: f64,
        out_position_m: &mut [[f64; 3]],
        out_velocity_m_per_s: &mut [[f64; 3]],
    ) -> Result<(), SimError> {
        let n = self.particles.len();
        if out_position_m.len() != n || out_velocity_m_per_s.len() != n {
            return Err(SimError::Invalid(format!(
                "sample : {n} masses-tests, sorties de {} et {}",
                out_position_m.len(),
                out_velocity_m_per_s.len()
            )));
        }
        let t = t_tdb_s - self.config.params.grid_origin_tdb_s;
        let start = self
            .spans
            .front()
            .map_or(self.t_common_rel_s, |s| s.start_rel_s);
        if !(t >= start - SAMPLE_SLACK_S && t <= self.t_common_rel_s + SAMPLE_SLACK_S) {
            return Err(SimError::Invalid(format!(
                "sample : t = {t_tdb_s} hors des blocs gardés [{}, {}]",
                self.config.params.grid_origin_tdb_s + start,
                self.validated_time_tdb_s()
            )));
        }
        if t >= self.t_common_rel_s {
            for (i, p) in self.particles.iter().enumerate() {
                out_position_m[i] = p.x;
                out_velocity_m_per_s[i] = p.v;
            }
            return Ok(());
        }
        let span = self.span_containing(t)?;
        for (i, rec) in span.records.iter().enumerate() {
            let (x, v) = self.sample_one(i, rec, t)?;
            out_position_m[i] = x;
            out_velocity_m_per_s[i] = v;
        }
        Ok(())
    }

    /// Position et vitesse de la seule masse-test `i` à `t_tdb_s` (voir [`Self::sample_state_into`]) : coût
    /// indépendant du nombre de masses-tests.
    ///
    /// # Errors
    /// Indice inconnu, instant hors des blocs gardés, masse-test apparue après cet instant.
    pub fn sample_particle(
        &self,
        t_tdb_s: f64,
        i: usize,
    ) -> Result<([f64; 3], [f64; 3]), SimError> {
        let p = self
            .particles
            .get(i)
            .ok_or_else(|| SimError::Invalid(format!("masse-test {i} inconnue")))?;
        let t = t_tdb_s - self.config.params.grid_origin_tdb_s;
        let start = self
            .spans
            .front()
            .map_or(self.t_common_rel_s, |s| s.start_rel_s);
        if !(t >= start - SAMPLE_SLACK_S && t <= self.t_common_rel_s + SAMPLE_SLACK_S) {
            return Err(SimError::Invalid(format!(
                "sample : t = {t_tdb_s} hors des blocs gardés [{}, {}]",
                self.config.params.grid_origin_tdb_s + start,
                self.validated_time_tdb_s()
            )));
        }
        if t >= self.t_common_rel_s {
            return Ok((p.x, p.v));
        }
        self.sample_one(i, &self.span_containing(t)?.records[i], t)
    }

    /// Échantillon de la particule `i` dans les enregistrements `rec` : une particule gelée est bornée à son instant
    /// de contact (état au contact au-delà), les enregistrements d'un bloc postérieur à son contact étant vides.
    fn sample_one(&self, i: usize, rec: &[f64], t: f64) -> Result<([f64; 3], [f64; 3]), SimError> {
        let p = &self.particles[i];
        match p.contact {
            Some(c) if t >= c.t_rel_s => Ok((p.x, p.v)),
            _ => sample_record(i, rec, t),
        }
    }

    /// Le dernier bloc gardé qui commence à `t` ou avant.
    pub(super) fn span_containing(&self, t: f64) -> Result<&Span, SimError> {
        self.spans
            .iter()
            .rev()
            .find(|s| s.start_rel_s - SAMPLE_SLACK_S <= t)
            .ok_or_else(|| SimError::Invalid("sample : avant les blocs gardés".into()))
    }
}

/// Position et vitesse à `t` (relatif) depuis les enregistrements de sous-pas de la particule `i` (sortie dense).
fn sample_record(i: usize, rec: &[f64], t: f64) -> Result<([f64; 3], [f64; 3]), SimError> {
    let count = rec.len() / RECORD_STRIDE;
    if count == 0 {
        return Err(SimError::Invalid(format!(
            "sample : aucun sous-pas enregistré pour la masse-test {i} (apparue après)"
        )));
    }
    // Dernier enregistrement de début <= t (recherche dichotomique).
    let (mut lo, mut hi) = (0, count - 1);
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if rec[mid * RECORD_STRIDE] <= t {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let r = &rec[lo * RECORD_STRIDE..(lo + 1) * RECORD_STRIDE];
    let h = ((t - r[0]) / r[1]).clamp(0.0, 1.0);
    Ok(eval_record(r, h))
}
