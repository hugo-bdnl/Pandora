//! IAS15 d'un sous-système forcé par le global (ADR-0029 § 1 à 3), bâti sur `ias15_core` : aucune copie de
//! l'algorithme, seul le crochet [`ExtraForce`](crate::ias15_core::ExtraForce) ajoute les termes internes
//! (`SystemModel`) et la marée externe (`TideField`). Noyau `Pairwise` en ordre d'indice, planète en premier.
//!
//! Repère : barycentrique du sous-système (origine au barycentre, axes ICRF), planète effective comprise
//! (lunes-et-aplatissement.md § 3.1). Pas NATURELS seulement : un arrêt ne fait que différer le pas suivant, qui sera le
//! même (ADR-0029 § 2). Pôle évalué au début de chaque pas (§ 3.7).
//!
//! Mutation sur place (règle 5) : `Core` (tampons de l'IAS15) est modifié sur place dans la boucle chaude, comme pour
//! l'intégrateur global ; tout ce qui sort (`state_at`, `hash_into`) est une copie ou un calcul.

use std::cell::RefCell;
use std::sync::Arc;

use sha2::{Digest, Sha256};

use crate::forces::{ForceKernel, ForceModel};
use crate::ias15_core::{Core, ExtraForce};
use crate::state::SimError;
use crate::testmass::ring::PolynomialRing;

use super::model::SystemModel;
use super::tide::{TideCache, TideField};

/// Garde contre les boucles de rejet sans fin (NaN ou force cassée), comme `Ias15`.
const MAX_REJECTIONS_PER_STEP: usize = 200;

/// Force supplémentaire d'un pas du sous-système : termes internes plus marée.
struct SubsystemForce<'a> {
    model: &'a SystemModel,
    idx: &'a [usize],
    tide: TideField<'a>,
    /// Lectures du global déjà faites pendant CE pas (une force par pas et par thread : jamais partagé).
    cache: RefCell<&'a mut TideCache>,
    pole: [f64; 3],
}

impl ExtraForce for SubsystemForce<'_> {
    fn add(&self, t_tdb_s: f64, gm: &[f64], pos: &[f64], vel: &[f64], acc: &mut [f64]) {
        self.model
            .add_internal_terms(self.idx, gm, pos, vel, self.pole, acc);
        self.tide
            .add_cached(&mut self.cache.borrow_mut(), t_tdb_s, gm, pos, vel, acc);
    }
}

/// Conditions initiales d'un sous-système : états barycentriques `rho`, `drho` (planète effective d'abord) et GM.
#[derive(Debug, Clone)]
pub struct SubsystemInit {
    pub model: Arc<SystemModel>,
    /// Indice du barycentre dans le global.
    pub barycentre: usize,
    /// GM des membres, planète effective en tête, m^3/s^2.
    pub gm_m3_per_s2: Vec<f64>,
    pub rho_m: Vec<[f64; 3]>,
    pub drho_m_per_s: Vec<[f64; 3]>,
    pub t0_tdb_s: f64,
    pub eps: f64,
}

/// IAS15 d'un système planète + lunes.
#[derive(Debug)]
pub struct SubsystemIntegrator {
    core: Core,
    model: Arc<SystemModel>,
    barycentre: usize,
    idx: Vec<usize>,
    ring: PolynomialRing,
    keep_ring: bool,
    /// Tampon du cache de marée d'un pas (vidé au début de chaque pas).
    tide_cache: TideCache,
}

impl SubsystemIntegrator {
    /// Intégrateur au début de la grille `t0`.
    ///
    /// # Errors
    /// Longueurs incohérentes, valeur non finie, `eps` invalide.
    pub fn new(init: &SubsystemInit, keep_ring: bool) -> Result<Self, SimError> {
        let n = init.gm_m3_per_s2.len();
        if !(2..=8).contains(&n)
            || init.rho_m.len() != n
            || init.drho_m_per_s.len() != n
            || init.model.figure_k_m2.len() != n
        {
            return Err(SimError::Invalid(
                "sous-système : 2 à 8 membres, autant d'états, de GM et de figures".into(),
            ));
        }
        if !(init.eps.is_finite() && init.eps > 0.0 && init.t0_tdb_s.is_finite()) {
            return Err(SimError::Invalid(
                "sous-système : eps ou t0 invalide".into(),
            ));
        }
        let forces = ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn: false,
        };
        let mut core = Core::new(init.eps, forces, 3 * n, None);
        for i in 0..n {
            let all_finite = init.rho_m[i]
                .iter()
                .chain(&init.drho_m_per_s[i])
                .all(|v| v.is_finite());
            if !all_finite || !(init.gm_m3_per_s2[i].is_finite() && init.gm_m3_per_s2[i] >= 0.0) {
                return Err(SimError::Invalid(format!(
                    "sous-système : membre {i} invalide"
                )));
            }
            core.gm[i] = init.gm_m3_per_s2[i];
            core.pos[3 * i..3 * i + 3].copy_from_slice(&init.rho_m[i]);
            core.vel[3 * i..3 * i + 3].copy_from_slice(&init.drho_m_per_s[i]);
        }
        core.t_hi = init.t0_tdb_s;
        Ok(Self {
            core,
            model: Arc::clone(&init.model),
            barycentre: init.barycentre,
            idx: (0..n).collect(),
            ring: PolynomialRing::new(n),
            keep_ring,
            tide_cache: TideCache::new(),
        })
    }

    /// Indice du barycentre dans le global.
    pub fn barycentre(&self) -> usize {
        self.barycentre
    }

    /// Modèle du système.
    pub fn model(&self) -> &SystemModel {
        &self.model
    }

    /// Nombre de membres (planète comprise).
    pub fn members(&self) -> usize {
        self.core.gm.len()
    }

    /// Instant exact courant (fin du dernier pas accepté), s TDB.
    pub fn time_tdb_s(&self) -> f64 {
        self.core.t_hi - self.core.t_lo
    }

    /// Pas acceptés.
    pub fn accepted_step_count(&self) -> u64 {
        self.core.step_count
    }

    /// Évaluations de force (rejets compris).
    pub fn force_eval_count(&self) -> u64 {
        self.core.force_eval_count
    }

    /// Pas rejetés.
    pub fn rejection_count(&self) -> u64 {
        self.core.rejection_count
    }

    /// Prochain pas d'essai, s.
    pub fn next_dt_s(&self) -> f64 {
        self.core.dt_next
    }

    /// Anneau des polynômes du sous-système (vide si `keep_ring` est faux).
    pub fn ring(&self) -> &PolynomialRing {
        &self.ring
    }

    /// Libère de l'anneau ce qui finit avant `t_tdb_s` (ne change aucun résultat).
    pub fn drop_ring_before(&mut self, t_tdb_s: f64) -> usize {
        self.ring.drop_before(t_tdb_s)
    }

    /// Octets de tas de l'état IAS15 (tampons de travail, polynôme du pas), snapshot d'une place : l'anneau n'est pas
    /// sauvegardé (reconstruit, ADR-0015 § 1 amendé).
    pub fn snapshot_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.core.heap_bytes()
    }

    /// Un pas naturel accepté, dans le champ `tide` du global.
    ///
    /// # Errors
    /// Valeur non finie (dont un anneau global qui ne couvre pas le pas), trop de rejets, pas d'anneau.
    pub fn step(&mut self, tide: &TideField) -> Result<(), SimError> {
        let t_start = self.core.t_hi;
        let tide = TideField {
            barycentre: self.barycentre,
            ..*tide
        };
        self.tide_cache.reset(&tide);
        let force = SubsystemForce {
            model: &self.model,
            idx: &self.idx,
            tide,
            cache: RefCell::new(&mut self.tide_cache),
            pole: self.model.pole.at(t_start),
        };
        let mut rejections = 0;
        loop {
            let dt = self.core.dt_next;
            if self.core.attempt_with(dt, None, Some(&force))? {
                break;
            }
            rejections += 1;
            self.core.rejection_count += 1;
            if rejections > MAX_REJECTIONS_PER_STEP {
                return Err(SimError::Integration(
                    "sous-système : pas rejeté trop de fois".into(),
                ));
            }
            self.core.dt_next = self.core.proposed_dt;
        }
        if self.keep_ring {
            self.ring
                .push(&self.core.poly, vec![[0.0; 3]; self.members()])?;
        }
        Ok(())
    }

    /// Pas naturels dont la fin ne dépasse pas `t_limit_tdb_s` ; arrêt quand le pas suivant (connu avant de le faire :
    /// un rejet ne peut que le raccourcir) la dépasserait (ADR-0029 § 2). Renvoie le nombre de pas faits.
    ///
    /// # Errors
    /// Celles de [`Self::step`].
    pub fn advance_within(
        &mut self,
        tide: &TideField,
        t_limit_tdb_s: f64,
    ) -> Result<u64, SimError> {
        let before = self.core.step_count;
        while self.time_tdb_s() + self.core.dt_next <= t_limit_tdb_s {
            self.step(tide)?;
        }
        Ok(self.core.step_count - before)
    }

    /// Pas naturels jusqu'à ce que l'instant courant atteigne ou dépasse `t_tdb_s` (`t_tdb_s` est alors dans le dernier
    /// pas, lisible par [`Self::state_at`]) : l'échantillonnage de la référence, sans coupe.
    ///
    /// # Errors
    /// Celles de [`Self::step`].
    pub fn advance_past(&mut self, tide: &TideField, t_tdb_s: f64) -> Result<(), SimError> {
        while self.time_tdb_s() < t_tdb_s {
            self.step(tide)?;
        }
        Ok(())
    }

    /// Positions et vitesses barycentriques des membres à `t_tdb_s`, dans le DERNIER pas accepté.
    ///
    /// # Errors
    /// Aucun pas accepté ou instant hors du dernier pas.
    #[allow(clippy::type_complexity)]
    pub fn state_at(&self, t_tdb_s: f64) -> Result<(Vec<[f64; 3]>, Vec<[f64; 3]>), SimError> {
        let n = self.members();
        if !self.core.has_poly {
            return Err(SimError::Invalid("aucun pas accepté".into()));
        }
        let (mut pos, mut vel) = (vec![0.0; 3 * n], vec![0.0; 3 * n]);
        self.core.poly.evaluate_into(t_tdb_s, &mut pos, &mut vel)?;
        Ok((chunks3(&pos), chunks3(&vel)))
    }

    /// État exact au début du prochain pas (positions, vitesses des membres à l'instant courant).
    pub fn current_state(&self) -> (Vec<[f64; 3]>, Vec<[f64; 3]>) {
        (chunks3(&self.core.pos), chunks3(&self.core.vel))
    }

    /// GM des membres.
    pub fn gm(&self) -> &[f64] {
        &self.core.gm
    }

    /// Ajoute à `hasher` l'instant, puis `x, y, z, vx, vy, vz, GM` de chaque membre (D7, mêmes octets que
    /// `state_hash`) : l'état à la fin du dernier pas accepté.
    pub fn hash_into(&self, hasher: &mut Sha256) {
        hasher.update(self.time_tdb_s().to_le_bytes());
        for i in 0..self.members() {
            for c in 0..3 {
                hasher.update(self.core.pos[3 * i + c].to_le_bytes());
            }
            for c in 0..3 {
                hasher.update(self.core.vel[3 * i + c].to_le_bytes());
            }
            hasher.update(self.core.gm[i].to_le_bytes());
        }
    }
}

fn chunks3(v: &[f64]) -> Vec<[f64; 3]> {
    v.as_chunks::<3>().0.to_vec()
}
