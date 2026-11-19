//! Échantillonnage de la sortie dense du propagateur (usage visuel, jamais réinjecté dans la physique). Découpé de
//! `propagator.rs` (lot P6b, étape 0, sans changement de comportement). Le calcul lui-même est dans `read_view.rs`
//! (`Window`), partagé avec `TestMassReadView` (ADR-0028).

use crate::state::SimError;

use super::propagator::{Span, TestMassPropagator};
use super::read_view::{ParticleTail, Window};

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
        self.window().sample_state_into(
            t_tdb_s,
            self.particles.len(),
            |i| ParticleTail::of(&self.particles[i]),
            out_position_m,
            out_velocity_m_per_s,
        )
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
        self.window()
            .sample_particle(t_tdb_s, i, ParticleTail::of(p))
    }

    fn window(&self) -> Window<'_, Span> {
        Window {
            grid_origin_tdb_s: self.config.params.grid_origin_tdb_s,
            t_common_rel_s: self.t_common_rel_s,
            spans: &self.spans,
        }
    }
}
