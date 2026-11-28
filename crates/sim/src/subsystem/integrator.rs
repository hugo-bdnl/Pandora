//! IAS15 d'un sous-système forcé par le global (ADR-0029 § 1 à 3), bâti sur `ias15_core` : aucune copie de
//! l'algorithme, seul le crochet [`ExtraForce`](crate::ias15_core::ExtraForce) ajoute les termes internes
//! (`SystemModel`) et la marée externe (`TideField`). Noyau `Pairwise` en ordre d'indice, planète en premier.
//!
//! # API de production
//!
//! 1. Construction : [`SubsystemSpec`](super::SubsystemSpec) (barycentre, états `rho`, GM, J2/J4 et `ΔJ_n`, pôle),
//!    validée par `into_init`, puis [`SubsystemIntegrator::new`] ; `keep_ring` garde l'anneau des polynômes des pas.
//! 2. Pas forcé : [`SubsystemIntegrator::step`] et [`SubsystemIntegrator::advance_within`] lisent le global par un
//!    [`TideField`] (anneau de ses polynômes, EN LECTURE SEULE : le type ne permet aucune écriture). `advance_within` ne
//!    fait que des pas naturels dont la fin tient dans la fenêtre couverte par le global (ADR-0029 § 2).
//! 3. Lecture : [`SubsystemIntegrator::rho_at`] (états barycentriques du système) et
//!    [`SubsystemIntegrator::absolute_states_at`] (`r_B + rho`, `v_B + drho`, une addition par composante).
//!
//! Sens unique : le global ne lit jamais un sous-système, et le sous-système n'écrit que dans son propre état et son
//! propre anneau. Preuve : `tests/e12_1c_scene.rs` (global bit-identique avec et sans sous-systèmes).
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
use crate::testmass::ring::{PolynomialRing, eval_body_q};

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

/// États absolus des membres : `r_B + rho_i`, `v_B + drho_i` (planète effective en tête).
#[derive(Debug, Clone, PartialEq)]
pub struct AbsoluteStates {
    pub position_m: Vec<[f64; 3]>,
    pub velocity_m_per_s: Vec<[f64; 3]>,
}

/// États barycentriques d'un système : positions et vitesses des membres relativement à son barycentre.
pub type RhoStates = (Vec<[f64; 3]>, Vec<[f64; 3]>);

/// Instantané de l'état IAS15 d'un sous-système (voir [`SubsystemIntegrator::snapshot`]).
#[derive(Debug, Clone)]
pub struct SubsystemSnapshot {
    core: Core,
}

impl SubsystemSnapshot {
    /// Instant exact de l'instantané, s TDB.
    pub fn time_tdb_s(&self) -> f64 {
        self.core.t_hi - self.core.t_lo
    }

    /// Octets de tas et de pile de l'instantané.
    pub fn bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.core.heap_bytes()
    }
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

    /// Libère de l'anneau ce qui finit avant `t_tdb_s`. Ne change aucun résultat de lecture (bits identiques, testé) :
    /// `rho_at` n'utilise aucune origine liée à la première entrée gardée.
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
        self.run_step(tide, None)
    }

    /// Un pas, naturel (`target` = `None`) ou coupé pour finir exactement à `target` (même découpage que
    /// `Ias15::step_toward` : fin exacte si le pas naturel suffit, sinon moitié du reste pour ne pas laisser un dernier
    /// pas minuscule).
    fn run_step(&mut self, tide: &TideField, target: Option<f64>) -> Result<(), SimError> {
        let n_global = tide.ring.bodies();
        if self.barycentre >= n_global || tide.primary_1pn.is_some_and(|p| p >= n_global) {
            return Err(SimError::Invalid(format!(
                "sous-système : barycentre {} ou primaire {:?} hors du global ({n_global} corps)",
                self.barycentre, tide.primary_1pn
            )));
        }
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
            pole: self.model.pole.direction_at(t_start),
        };
        // Temps compensé : l'instant exact courant est t_hi - t_lo.
        let remaining = target.map(|t| t - self.core.t_hi + self.core.t_lo);
        let mut rejections = 0;
        loop {
            let mut dt = self.core.dt_next;
            let mut exact_end = None;
            if let (Some(rest), Some(t)) = (remaining, target) {
                if dt >= rest {
                    dt = rest;
                    exact_end = Some(t);
                } else if 2.0 * dt > rest {
                    dt = 0.5 * rest;
                }
            }
            if self.core.attempt_with(dt, exact_end, Some(&force))? {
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

    /// Coupe à un point de synchronisation (ADR-0029 § 2, étape 2) : des pas, le dernier raccourci, jusqu'à ce que
    /// l'état soit exactement celui de `t_exact_tdb_s`. Le pas suivant reprend du critère PRS23 de l'état coupé : une
    /// coupe suivie d'une reprise redonne les mêmes bits que le même découpage refait.
    ///
    /// # Errors
    /// `t_exact_tdb_s` non postérieur à l'instant courant, ou au-delà de la fin de l'anneau du global (fenêtre couverte) ;
    /// celles de [`Self::step`].
    pub fn step_to(&mut self, tide: &TideField, t_exact_tdb_s: f64) -> Result<(), SimError> {
        let now = self.time_tdb_s();
        // Conditions écrites en positif : un NaN est refusé.
        let in_future = t_exact_tdb_s > now;
        if !in_future {
            return Err(SimError::Invalid(format!(
                "sous-système : la coupe {t_exact_tdb_s} doit suivre l'instant courant {now}"
            )));
        }
        let covered = tide.ring.end_tdb_s().unwrap_or(f64::NEG_INFINITY);
        let covered_ok = t_exact_tdb_s <= covered;
        if !covered_ok {
            return Err(SimError::Invalid(format!(
                "sous-système : la coupe {t_exact_tdb_s} dépasse la fenêtre couverte par le global (fin {covered})"
            )));
        }
        while t_exact_tdb_s - self.core.t_hi + self.core.t_lo > 0.0 {
            self.run_step(tide, Some(t_exact_tdb_s))?;
        }
        Ok(())
    }

    /// Instantané de l'état IAS15 (dissolution, rembobinage) : l'état du début du prochain pas, sans l'anneau
    /// (reconstruit au rejeu, ADR-0015 § 1). Le codec de fichier est au lot 1d.
    pub fn snapshot(&self) -> SubsystemSnapshot {
        SubsystemSnapshot {
            core: self.core.clone(),
        }
    }

    /// Restaure un instantané du MÊME système : la suite de pas est bit-identique à celle de l'exécution continue.
    /// L'anneau est tronqué à l'instant restauré (les polynômes d'après n'existent plus ; vidé si l'instantané ne vient pas de
    /// l'histoire de cet anneau) ; le cache de marée est
    /// vidé à chaque pas.
    ///
    /// # Errors
    /// Nombre de membres différent.
    pub fn restore(&mut self, snapshot: &SubsystemSnapshot) -> Result<(), SimError> {
        if snapshot.core.gm.len() != self.core.gm.len() {
            return Err(SimError::Invalid(
                "sous-système : instantané d'un système de taille différente".into(),
            ));
        }
        self.core = snapshot.core.clone();
        let t = self.time_tdb_s();
        self.ring.truncate_from(t);
        // Un pas qui enjambe l'instant restauré n'existe plus non plus : l'anneau doit finir en `t` (à 1 ms près, comme
        // `PolynomialRing::push`) pour que le pas suivant s'y raccorde.
        while let Some(end) = self.ring.end_tdb_s() {
            if end <= t + 1.0e-3 {
                break;
            }
            let last = self.ring.len() - 1;
            let Some(t0_last) = self.ring.entry(last).map(|e| e.poly.t0_tdb_s) else {
                break;
            };
            self.ring.truncate_from(t0_last);
        }
        // Instantané d'une autre histoire que celle de l'anneau (le pas qui finit en `t` n'y est pas) : un trou serait
        // refusé au prochain `push`, l'anneau repart donc de `t`.
        if self.ring.end_tdb_s().is_some_and(|end| end < t - 1.0e-3) {
            self.ring.clear();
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
    pub fn state_at(&self, t_tdb_s: f64) -> Result<RhoStates, SimError> {
        let n = self.members();
        if !self.core.has_poly {
            return Err(SimError::Invalid("aucun pas accepté".into()));
        }
        let (mut pos, mut vel) = (vec![0.0; 3 * n], vec![0.0; 3 * n]);
        self.core.poly.evaluate_into(t_tdb_s, &mut pos, &mut vel)?;
        Ok((chunks3(&pos), chunks3(&vel)))
    }

    /// États barycentriques `rho`, `drho` des membres à `t_tdb_s` : lus sur l'anneau du sous-système s'il en garde un
    /// (`keep_ring`), sinon sur le dernier pas accepté ([`Self::state_at`]).
    ///
    /// # Errors
    /// Instant hors de l'anneau (avant son début, après sa fin ou libéré par `drop_ring_before`), ou hors du dernier pas.
    pub fn rho_at(&self, t_tdb_s: f64) -> Result<RhoStates, SimError> {
        if self.ring.is_empty() {
            return self.state_at(t_tdb_s);
        }
        // Temps absolus (origine de recherche 0) et `h` depuis le début du pas : le résultat ne dépend ni de la
        // première entrée gardée ni des purges (`drop_ring_before`) déjà faites.
        let index = self.ring.index_at_rel(t_tdb_s, 0.0)?;
        let entry = self
            .ring
            .entry(index)
            .ok_or_else(|| SimError::Invalid("sous-système : entrée d'anneau absente".into()))?;
        let h = (t_tdb_s - entry.poly.t0_tdb_s) / entry.poly.dt_s;
        let (mut pos, mut vel) = (Vec::new(), Vec::new());
        for i in 0..self.members() {
            let (r, v) = eval_body_q(entry, h, i);
            pos.push(r);
            vel.push(v);
        }
        Ok((pos, vel))
    }

    /// États absolus des membres à `t_tdb_s` : `r_B(t) + rho_i(t)` et `v_B(t) + drho_i(t)`, `r_B` lu sur le polynôme du
    /// global (`global.ring`, la même primitive que le forçage). Le barycentre lu est celui de CE système, quel que soit
    /// `global.barycentre`. Une seule addition par composante : l'état de départ d'une dissolution (ADR-0029 § 4).
    ///
    /// # Errors
    /// Instant non couvert par le global ou par le sous-système, indice de barycentre hors du global.
    pub fn absolute_states_at(
        &self,
        t_tdb_s: f64,
        global: &TideField,
    ) -> Result<AbsoluteStates, SimError> {
        if self.barycentre >= global.ring.bodies() {
            return Err(SimError::Invalid(
                "sous-système : barycentre hors du global".into(),
            ));
        }
        let (rho, drho) = self.rho_at(t_tdb_s)?;
        let t_rel = t_tdb_s - global.ring_origin_tdb_s;
        let index = global.ring.index_at_rel(t_rel, global.ring_origin_tdb_s)?;
        let entry = global
            .ring
            .entry(index)
            .ok_or_else(|| SimError::Invalid("global : entrée d'anneau absente".into()))?;
        let h = PolynomialRing::h_in(entry, t_rel, global.ring_origin_tdb_s);
        let (r_b, v_b) = eval_body_q(entry, h, self.barycentre);
        let add = |b: [f64; 3], x: &[f64; 3]| [b[0] + x[0], b[1] + x[1], b[2] + x[2]];
        Ok(AbsoluteStates {
            position_m: rho.iter().map(|x| add(r_b, x)).collect(),
            velocity_m_per_s: drho.iter().map(|x| add(v_b, x)).collect(),
        })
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
