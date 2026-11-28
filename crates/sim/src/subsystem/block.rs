//! Intégration d'un seul bloc (ADR-0029, option B) : les lunes sont des corps du global, avec les mêmes forces
//! supplémentaires que le sous-système (zonal, figure, 1PN de la planète, `Delta J_n`) sur les couples planète–lune.
//! Sert (1) de référence au banc B0-3 (écart sous-systèmes contre bloc, TOL-66) et (2) de côté massif d'un système
//! dissous (B0-6, lunes-et-aplatissement.md § 7 : même loi de force qu'avant la bascule).
//!
//! Même `ias15_core` que le reste : le noyau (`ForceModel`) porte Newton et le 1PN du Soleil pour TOUS les corps, le
//! crochet [`ExtraForce`](crate::ias15_core::ExtraForce) ajoute les termes internes de chaque système.

use std::sync::Arc;

use crate::forces::ForceModel;
use crate::ias15_core::{Core, ExtraForce};
use crate::state::{BodyState, SimError, State};
use crate::step_polynomial::StepPolynomial;

use super::model::SystemModel;

const MAX_REJECTIONS_PER_STEP: usize = 200;

/// Un système dans l'état d'un bloc : son modèle et les indices de ses membres (planète en premier).
#[derive(Debug, Clone)]
pub struct BlockSystem {
    pub model: Arc<SystemModel>,
    pub members: Vec<usize>,
}

struct BlockForce<'a> {
    systems: &'a [BlockSystem],
    poles: Vec<[f64; 3]>,
}

impl ExtraForce for BlockForce<'_> {
    fn add(&self, _t_tdb_s: f64, gm: &[f64], pos: &[f64], vel: &[f64], acc: &mut [f64]) {
        for (s, pole) in self.systems.iter().zip(&self.poles) {
            s.model
                .add_internal_terms(&s.members, gm, pos, vel, *pole, acc);
        }
    }
}

/// IAS15 d'un état global qui contient des systèmes dissous (ou, pour la référence, tous les systèmes).
#[derive(Debug)]
pub struct BlockIntegrator {
    core: Core,
    systems: Vec<BlockSystem>,
    radii_m: Vec<f64>,
}

impl BlockIntegrator {
    /// Intégrateur à l'état `initial` (le corps 0 est le primaire), avec les systèmes `systems`.
    ///
    /// # Errors
    /// État invalide, indice de membre hors de l'état, `eps` invalide.
    pub fn new(
        initial: &State,
        forces: ForceModel,
        systems: Vec<BlockSystem>,
        eps: f64,
    ) -> Result<Self, SimError> {
        let n = initial.bodies.len();
        if n == 0 || !(eps.is_finite() && eps > 0.0) || !initial.t_tdb_s.is_finite() {
            return Err(SimError::Invalid(
                "bloc : état vide, eps ou t invalide".into(),
            ));
        }
        if systems
            .iter()
            .any(|s| s.members.len() < 2 || s.members.iter().any(|&i| i >= n))
        {
            return Err(SimError::Invalid(
                "bloc : système sans lune ou indice de membre hors de l'état".into(),
            ));
        }
        let mut core = Core::new(eps, forces, 3 * n, None);
        for (i, b) in initial.bodies.iter().enumerate() {
            let finite = b
                .position_m
                .iter()
                .chain(&b.velocity_m_per_s)
                .all(|v| v.is_finite())
                && b.gm_m3_per_s2.is_finite()
                && b.gm_m3_per_s2 >= 0.0;
            if !finite {
                return Err(SimError::Invalid(format!("bloc : corps {i} invalide")));
            }
            core.gm[i] = b.gm_m3_per_s2;
            core.pos[3 * i..3 * i + 3].copy_from_slice(&b.position_m);
            core.vel[3 * i..3 * i + 3].copy_from_slice(&b.velocity_m_per_s);
        }
        core.t_hi = initial.t_tdb_s;
        Ok(Self {
            core,
            systems,
            radii_m: initial.bodies.iter().map(|b| b.radius_m).collect(),
        })
    }

    /// Instant exact courant, s TDB.
    pub fn time_tdb_s(&self) -> f64 {
        self.core.t_hi - self.core.t_lo
    }

    /// Pas acceptés.
    pub fn accepted_step_count(&self) -> u64 {
        self.core.step_count
    }

    /// Évaluations de force.
    pub fn force_eval_count(&self) -> u64 {
        self.core.force_eval_count
    }

    /// Polynôme du dernier pas accepté.
    pub fn step_polynomial(&self) -> &StepPolynomial {
        &self.core.poly
    }

    /// Octets de tas de l'état.
    pub fn snapshot_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.core.heap_bytes()
    }

    /// État courant (fin du dernier pas accepté).
    pub fn state(&self) -> State {
        State {
            t_tdb_s: self.time_tdb_s(),
            bodies: (0..self.core.gm.len())
                .map(|i| BodyState {
                    position_m: [
                        self.core.pos[3 * i],
                        self.core.pos[3 * i + 1],
                        self.core.pos[3 * i + 2],
                    ],
                    velocity_m_per_s: [
                        self.core.vel[3 * i],
                        self.core.vel[3 * i + 1],
                        self.core.vel[3 * i + 2],
                    ],
                    gm_m3_per_s2: self.core.gm[i],
                    radius_m: self.radii_m[i],
                })
                .collect(),
        }
    }

    /// Un pas naturel accepté.
    ///
    /// # Errors
    /// Valeur non finie, trop de rejets.
    pub fn step(&mut self) -> Result<(), SimError> {
        let t_start = self.core.t_hi;
        let force = BlockForce {
            systems: &self.systems,
            poles: self
                .systems
                .iter()
                .map(|s| s.model.pole.direction_at(t_start))
                .collect(),
        };
        let mut rejections = 0;
        loop {
            let dt = self.core.dt_next;
            if self.core.attempt_with(dt, None, Some(&force))? {
                return Ok(());
            }
            rejections += 1;
            self.core.rejection_count += 1;
            if rejections > MAX_REJECTIONS_PER_STEP {
                return Err(SimError::Integration(
                    "bloc : pas rejeté trop de fois".into(),
                ));
            }
            self.core.dt_next = self.core.proposed_dt;
        }
    }

    /// Pas naturels jusqu'à ce que l'instant courant atteigne ou dépasse `t_tdb_s`.
    ///
    /// # Errors
    /// Celles de [`Self::step`].
    pub fn advance_past(&mut self, t_tdb_s: f64) -> Result<(), SimError> {
        while self.time_tdb_s() < t_tdb_s {
            self.step()?;
        }
        Ok(())
    }

    /// Positions et vitesses de tous les corps à `t_tdb_s`, dans le dernier pas accepté.
    ///
    /// # Errors
    /// Aucun pas accepté ou instant hors du dernier pas.
    #[allow(clippy::type_complexity)]
    pub fn state_at(&self, t_tdb_s: f64) -> Result<(Vec<[f64; 3]>, Vec<[f64; 3]>), SimError> {
        let n = self.core.gm.len();
        if !self.core.has_poly {
            return Err(SimError::Invalid("aucun pas accepté".into()));
        }
        let (mut pos, mut vel) = (vec![0.0; 3 * n], vec![0.0; 3 * n]);
        self.core.poly.evaluate_into(t_tdb_s, &mut pos, &mut vel)?;
        let chunk = |v: &[f64]| -> Vec<[f64; 3]> { v.as_chunks::<3>().0.to_vec() };
        Ok((chunk(&pos), chunk(&vel)))
    }
}
