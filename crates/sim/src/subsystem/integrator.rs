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
use std::collections::VecDeque;
use std::sync::Arc;

use sha2::{Digest, Sha256};

use crate::forces::{ForceKernel, ForceModel};
use crate::ias15::Ias15Snapshot;
use crate::ias15_core::{Core, ExtraForce};
use crate::state::SimError;
use crate::testmass::ring::{PolynomialRing, eval_body_q, eval_positions_q};

use super::contact::{ContactWatch, MemberContact, earliest_member_contact, encounter_limit_s};
use super::hierarchy::{
    BreakMotif, HierarchyBreak, HierarchyWatch, OtherBreaks, first_break, other_breaks,
};
use super::model::SystemModel;
use super::tide::{TideCache, TideField};
use crate::tidal::{TidalEntry, tidal_entries};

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
    /// L'instantané sous la forme d'un [`Ias15Snapshot`] (mêmes champs, rayons nuls) : le codec de fichier est celui de
    /// l'IAS15 (lot 1d, CA-105 : sauvegarde à travers les sous-systèmes).
    pub fn to_ias15_snapshot(&self) -> Ias15Snapshot {
        Ias15Snapshot {
            core: self.core.clone(),
            radii_m: vec![0.0; self.core.gm.len()],
        }
    }

    /// Instantané d'un [`Ias15Snapshot`] décodé. Un sous-système a le noyau `Pairwise` sans 1PN solaire : tout autre modèle
    /// est refusé (les forces propres viennent du modèle du système, jamais du fichier).
    ///
    /// # Errors
    /// Modèle de forces d'un autre noyau, ou nombre de membres hors de `2..=8`.
    pub fn from_ias15_snapshot(s: &Ias15Snapshot) -> Result<Self, SimError> {
        let n = s.core.gm.len();
        let model = s.core.model;
        if !(2..=8).contains(&n)
            || model.kernel != ForceKernel::Pairwise
            || model.solar_1pn
            || s.radii_m.len() != n
        {
            return Err(SimError::Invalid(
                "sous-système : instantané d'un autre modèle que Pairwise sans 1PN solaire, ou de taille hors de 2 à 8"
                    .into(),
            ));
        }
        Ok(Self {
            core: s.core.clone(),
        })
    }

    /// Nombre de membres de l'instantané (planète comprise).
    pub fn members(&self) -> usize {
        self.core.gm.len()
    }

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
    /// État de reprise de chaque pas : `(début du pas, état avant le pas)` (ADR-0009 règle 7 ; ADR-0029 § 4, snapshots).
    /// Vide si `keep_resume` est faux. Mutation sur place : poussé en queue au début d'un pas, élagué en tête par
    /// [`Self::drop_resume_before`], tronqué par [`Self::restore_resume_at`].
    resume: VecDeque<(f64, Core)>,
    keep_resume: bool,
    /// Surveillance de la hiérarchie (lunes § 6) : réglage, première rupture constatée et tampon de lecture du global.
    watch: Option<HierarchyWatch>,
    broken: Option<HierarchyBreak>,
    watch_buffer: Vec<f64>,
    /// Contacts internes (lot 1f, passe 2) : géométrie de contact réglée par la région, et premier contact constaté sur un pas
    /// NATUREL depuis la dernière reprise ou le dernier effacement (comme `broken` : jamais sur un pas coupé, dont le découpage
    /// dépend de l'appelant).
    contact_watch: Option<ContactWatch>,
    contact: Option<MemberContact>,
    /// Entrées sous la limite de Roche fluide (lot 1f, passe 3 ; impacts.md R-1 à R-3) des paires de membres, relevées sur chaque
    /// pas NATUREL (jamais sur un pas coupé, comme `contact`) depuis le dernier [`Self::take_tidal_entries`]. Lecture seule pour la
    /// dynamique : aucune trajectoire ni aucun hachage n'en dépend. Mutation sur place, hors boucle chaude (un `Vec` par pas).
    tidal: Vec<TidalEntry>,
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
            resume: VecDeque::new(),
            keep_resume: false,
            watch: None,
            broken: None,
            watch_buffer: Vec::new(),
            contact_watch: None,
            contact: None,
            tidal: Vec::new(),
        })
    }

    /// Garde l'état de reprise de chaque pas (snapshots du monde, ADR-0029 § 4). Désactivé par défaut : un clone de
    /// l'état par pas, que le banc B0 n'a pas à payer.
    pub fn set_keep_resume(&mut self, on: bool) {
        self.keep_resume = on;
        if !on {
            self.resume.clear();
        }
    }

    /// Remplace l'indice du barycentre dans le global (un retrait de corps du global décale les indices).
    pub fn set_barycentre(&mut self, barycentre: usize) {
        self.barycentre = barycentre;
    }

    /// Début du plus ancien pas gardé pour la reprise (`None` : aucun).
    pub fn oldest_resume_tdb_s(&self) -> Option<f64> {
        self.resume.front().map(|(t, _)| *t)
    }

    /// Instantané d'avant le pas dont le début est le dernier `<= t_tdb_s` (le pas qui contient `t_tdb_s`), avec son début ;
    /// l'état courant si `t_tdb_s` n'est pas avant l'instant courant (le prochain pas le contiendra).
    pub fn resume_snapshot_at(&self, t_tdb_s: f64) -> Option<(f64, SubsystemSnapshot)> {
        if t_tdb_s >= self.time_tdb_s() {
            return Some((self.time_tdb_s(), self.snapshot()));
        }
        self.resume
            .iter()
            .rev()
            .find(|(t, _)| *t <= t_tdb_s)
            .map(|(t, core)| (*t, SubsystemSnapshot { core: core.clone() }))
    }

    /// Reprend l'état d'avant le pas qui contient `t_tdb_s` (le dernier début `<= t_tdb_s`) et retire de la liste de reprise
    /// et de l'anneau tout ce qui est postérieur ; rend le début du pas. Sans effet si le sous-système n'est pas au-delà de
    /// `t_tdb_s`.
    ///
    /// # Errors
    /// `t_tdb_s` antérieur au plus ancien pas gardé (déjà élagué, ou reprise désactivée).
    pub fn restore_resume_at(&mut self, t_tdb_s: f64) -> Result<f64, SimError> {
        if t_tdb_s >= self.time_tdb_s() {
            return Ok(self.time_tdb_s());
        }
        let index = self
            .resume
            .iter()
            .rposition(|(t, _)| *t <= t_tdb_s)
            .ok_or_else(|| {
                SimError::Invalid(format!(
                    "sous-système : aucun état de reprise au plus tard à {t_tdb_s} s TDB (élagué ou désactivé)"
                ))
            })?;
        let (t_start, core) = {
            let (t, core) = &self.resume[index];
            (*t, core.clone())
        };
        self.resume.truncate(index);
        self.core = core;
        self.broken = None;
        self.contact = None;
        self.tidal.clear();
        self.ring.truncate_from(t_start);
        Ok(t_start)
    }

    /// Libère la liste de reprise de ce qui précède le pas qui contient `t_tdb_s` (celui-ci reste). Ne change aucun résultat.
    pub fn drop_resume_before(&mut self, t_tdb_s: f64) {
        while self.resume.len() > 1 && self.resume[1].0 <= t_tdb_s {
            self.resume.pop_front();
        }
    }

    /// Indice du barycentre dans le global.
    pub fn barycentre(&self) -> usize {
        self.barycentre
    }

    /// Modèle du système.
    pub fn model(&self) -> &SystemModel {
        &self.model
    }

    /// Remplace le modèle de forces (GM de la planète seule d'un système dont la planète a changé de GM, puis restauré :
    /// A2 de la revue du lot 1e). Hors de la boucle chaude ; ne touche ni l'état ni l'anneau.
    pub fn set_model(&mut self, model: Arc<SystemModel>) {
        self.model = model;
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
        // Limiteur de rencontre (lot 1f, passe 2) : borne CE pas seulement ; l'état est constant pendant les rejets. Sans paire en
        // approche, aucune borne : le pas est celui d'avant, bit à bit.
        let encounter_limit_s = self.encounter_limit_now();
        if self.keep_resume {
            self.resume
                .push_back((self.time_tdb_s(), self.core.clone()));
        }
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
            if let Some(limit_s) = encounter_limit_s {
                dt = dt.min(limit_s);
            }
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
        if self.watch.is_some() && self.broken.is_none() {
            self.check_hierarchy(&tide);
        }
        if target.is_none() && self.contact.is_none() {
            self.scan_contact();
        }
        // Roche : aussi sur un pas coupé (M1b). Un pas naturel qui dépasse le contact en attente ne tient pas dans l'anneau : il est
        // coupé à `t_c` et n'existe pas sous une autre forme (la résolution reprend du début de ce pas et recoupe à `t_c`). Une entrée
        // de Roche qu'il contient n'est vue que là. L'entrée n'agit pas sur la dynamique : à la différence d'un contact, sa date
        // (polynôme du pas coupé) ne change aucune trajectoire. Une coupe à `t_c` ou `t_e` est fixée par l'historique ; une coupe
        // à la cible d'un `advance_to` (après le contact) ne l'est pas : l'appelant n'en garde que les entrées jusqu'à `t_c`
        // (`cut_subsystems_by`), l'état sauvegardé ne dépend donc pas de la cadence.
        self.scan_tidal();
        Ok(())
    }

    /// Borne du limiteur de rencontre à l'état courant (début du prochain pas) ; `None` sans réglage de contact ou sans paire en
    /// approche. Le réglage dont le nombre de rayons ne suit pas celui des membres est ignoré (comme `scan_contact`).
    fn encounter_limit_now(&self) -> Option<f64> {
        self.contact_watch
            .as_ref()
            .filter(|w| w.radii_m.len() == self.core.gm.len())
            .map(|w| {
                encounter_limit_s(
                    &self.core.pos,
                    &self.core.vel,
                    &self.core.gm,
                    w,
                    self.model.pole.direction_at(self.core.t_hi),
                )
            })
    }

    /// Borne supérieure de la durée du prochain pas naturel : le pas proposé, ramené par le limiteur de rencontre. Un rejet ne peut
    /// que raccourcir le pas, jamais l'allonger.
    fn next_step_bound_s(&self) -> f64 {
        self.encounter_limit_now()
            .map_or(self.core.dt_next, |limit_s| self.core.dt_next.min(limit_s))
    }

    /// Entrées de Roche des paires de membres dans le polynôme du pas qui vient d'être accepté (`tidal::tidal_entries` sur les
    /// positions `rho` : une paire ne dépend que de sa position relative). Rayons : ceux du réglage de contact (sans lui, rien).
    fn scan_tidal(&mut self) {
        let Some(watch) = &self.contact_watch else {
            return;
        };
        if watch.radii_m.len() != self.members() {
            return;
        }
        self.tidal.extend(tidal_entries(
            &self.core.poly,
            &self.core.gm,
            &watch.radii_m,
        ));
    }

    /// Rend et vide les entrées de Roche relevées depuis le dernier appel (ordre des pas, puis des paires).
    pub fn take_tidal_entries(&mut self) -> Vec<TidalEntry> {
        std::mem::take(&mut self.tidal)
    }

    /// Cherche un contact entre deux membres dans le polynôme du pas qui vient d'être accepté.
    fn scan_contact(&mut self) {
        let Some(watch) = &self.contact_watch else {
            return;
        };
        if watch.radii_m.len() != self.members() {
            return;
        }
        self.contact =
            earliest_member_contact(&self.core.poly, &self.core.gm, watch, &self.model.pole);
    }

    /// Règle la géométrie de contact (rayons des membres, ellipsoïde de la planète) ; `None` : aucune détection. Le contact déjà
    /// constaté est gardé : une région qui change un rayon rebâtit l'intégrateur (reprise de l'état).
    pub fn set_contact_watch(&mut self, watch: Option<ContactWatch>) {
        self.contact_watch = watch;
    }

    /// Premier contact entre deux membres constaté depuis la dernière reprise ou le dernier effacement.
    pub fn member_contact(&self) -> Option<MemberContact> {
        self.contact
    }

    /// Efface le contact constaté (sa résolution).
    pub fn clear_contact(&mut self) {
        self.contact = None;
    }

    /// Surveille la hiérarchie à la fin d'un pas accepté (lunes-et-aplatissement.md § 6) : la première rupture est gardée
    /// (`broken`), les suivantes ignorées jusqu'à [`Self::clear_break`]. L'anneau du global ne couvre pas l'instant : rien n'est
    /// évalué (le pas lui-même vient de le lire, cas défensif).
    fn check_hierarchy(&mut self, tide: &TideField) {
        let Some(watch) = self.watch else {
            return;
        };
        let t = self.time_tdb_s();
        let n_global = tide.ring.bodies();
        let t_rel = t - tide.ring_origin_tdb_s;
        let Ok(index) = tide.ring.index_at_rel(t_rel, tide.ring_origin_tdb_s) else {
            return;
        };
        let Some(entry) = tide.ring.entry(index) else {
            return;
        };
        if entry.poly.len() != 3 * n_global || tide.global_gm_m3_per_s2.len() != n_global {
            return;
        }
        let h = PolynomialRing::h_in(entry, t_rel, tide.ring_origin_tdb_s);
        self.watch_buffer.resize(3 * n_global, 0.0);
        eval_positions_q(entry, h, &mut self.watch_buffer);
        if let Some((motif, member)) = first_break(
            &watch,
            &self.core.gm,
            &self.core.pos,
            &self.core.vel,
            &self.watch_buffer,
            tide.global_gm_m3_per_s2,
            self.barycentre,
            // Même polynôme et même instant que les positions (§ 6.0).
            |j| eval_body_q(entry, h, j).1,
        ) {
            let others = self.other_moon_breaks(
                &watch,
                (motif, member),
                &self.watch_buffer,
                tide.global_gm_m3_per_s2,
            );
            self.broken = Some(HierarchyBreak {
                t_tdb_s: t,
                motif,
                member,
                others,
            });
        }
    }

    /// Les autres lunes libérées au même état que la rupture `(motif, member)` (D137) : vide pour une intrusion, dont les lunes sont
    /// toutes liées. Lecture seule, hors de toute trajectoire.
    fn other_moon_breaks(
        &self,
        watch: &HierarchyWatch,
        (motif, member): (BreakMotif, usize),
        global_pos: &[f64],
        global_gm: &[f64],
    ) -> OtherBreaks {
        if !matches!(motif, BreakMotif::Unbound | BreakMotif::HillExit) {
            return OtherBreaks::default();
        }
        other_breaks(
            watch,
            &self.core.gm,
            &self.core.pos,
            &self.core.vel,
            global_pos,
            global_gm,
            self.barycentre,
            member,
        )
    }

    /// Contrôle des déclencheurs à l'instant courant du sous-système (ADR-0029 § 4 : « contrôle des déclencheurs à `t_e` » après
    /// un événement utilisateur sur un membre), sur l'état du global donné (`global_pos` et `global_vel` entrelacés, `global_gm`) : le même
    /// critère que celui de fin de pas ([`first_break`]), sans anneau du global (la coupe dure l'a vidé). Une rupture déjà
    /// constatée est gardée ; sinon la première rupture vraie est consignée à l'instant courant. Sans surveillance, ou avec un
    /// état de global de taille incohérente, rien n'est évalué.
    pub fn check_hierarchy_now(
        &mut self,
        global_pos: &[f64],
        global_vel: &[f64],
        global_gm: &[f64],
    ) {
        let Some(watch) = self.watch else {
            return;
        };
        if self.broken.is_some()
            || global_pos.len() != 3 * global_gm.len()
            || global_vel.len() != global_pos.len()
            || self.barycentre >= global_gm.len()
        {
            return;
        }
        if let Some((motif, member)) = first_break(
            &watch,
            &self.core.gm,
            &self.core.pos,
            &self.core.vel,
            global_pos,
            global_gm,
            self.barycentre,
            |j| std::array::from_fn(|c| global_vel[3 * j + c]),
        ) {
            let others = self.other_moon_breaks(&watch, (motif, member), global_pos, global_gm);
            self.broken = Some(HierarchyBreak {
                t_tdb_s: self.time_tdb_s(),
                motif,
                member,
                others,
            });
        }
    }

    /// Active (ou coupe, avec `None`) la surveillance de la hiérarchie. Efface une rupture déjà constatée.
    pub fn set_hierarchy_watch(&mut self, watch: Option<HierarchyWatch>) {
        self.watch = watch;
        self.broken = None;
    }

    /// Première rupture de hiérarchie constatée depuis la dernière reprise ou le dernier effacement.
    pub fn hierarchy_break(&self) -> Option<HierarchyBreak> {
        self.broken
    }

    /// Efface la rupture constatée (la reprise d'un état antérieur à la rupture, ou son traitement).
    pub fn clear_break(&mut self) {
        self.broken = None;
    }

    /// Vide l'anneau et la liste de reprise (coupe dure : l'histoire d'avant n'est plus lue).
    pub fn clear_history(&mut self) {
        self.ring.clear();
        self.resume.clear();
        self.broken = None;
        self.contact = None;
        self.tidal.clear();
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
        self.resume.retain(|(start, _)| *start < t);
        self.broken = None;
        self.contact = None;
        self.tidal.clear();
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
        self.advance_within_limited(tide, t_limit_tdb_s, u64::MAX)
            .map(|(steps, _)| steps)
    }

    /// Comme [`Self::advance_within`], mais s'arrête après `max_steps` pas même si le pas suivant tiendrait encore avant
    /// `t_limit_tdb_s` (lot 1g, budget de rejeu d'un fichier : un `eps` de 1e-100 dans un état décodé donnerait des pas de
    /// l'ordre de l'ulp, sans fin). Renvoie le nombre de pas faits et si la borne a arrêté la boucle. Avec `u64::MAX`, mêmes
    /// pas, mêmes bits que `advance_within`.
    ///
    /// # Errors
    /// Celles de [`Self::step`].
    pub fn advance_within_limited(
        &mut self,
        tide: &TideField,
        t_limit_tdb_s: f64,
        max_steps: u64,
    ) -> Result<(u64, bool), SimError> {
        let before = self.core.step_count;
        let mut capped = false;
        // Un contact interne constaté arrête le sous-système : le pas suivant traverserait les deux corps (force singulière) ; la
        // région résout le contact (coupe à `t_c`) avant toute suite.
        while self.contact.is_none() && self.time_tdb_s() + self.core.dt_next <= t_limit_tdb_s {
            if self.core.step_count - before >= max_steps {
                capped = true;
                break;
            }
            self.step(tide)?;
        }
        Ok((self.core.step_count - before, capped))
    }

    /// Pas naturels jusqu'à ce que l'instant courant atteigne `t_target_tdb_s`, qu'un contact interne soit constaté, ou que le
    /// prochain pas ne tienne plus dans l'anneau du global (fin de l'anneau `<` fin du pas). Contrairement à [`Self::advance_within`],
    /// la fin du pas est bornée par le limiteur de rencontre : un pas qui contient un contact dépisté est borné par lui (fraction de
    /// l'espace restant, avec un plancher d'une milliseconde), donc en général fini dans l'anneau. Deux cas y échappent
    /// (`docs/physics/modele-dynamique.md`, « Couverture naturelle avant la coupe », limite résiduelle) : un pas non dépisté à son début
    /// (`r . w >= 0` ou `b_lin >= 2 R_cap` dans `is_encounter_candidate`, physiquement improbable), et un pas borné au plancher de 1 ms
    /// dont le contact est à moins de 1 ms de la fin de l'anneau. Un tel pas reste à la coupe, sans balayage : le contact est alors
    /// daté à l'instant de la coupe s'il y a recouvrement (retard inférieur à la durée du pas), manqué sinon. Les pas sont ceux
    /// que le sous-système ferait de toute façon (même état, même anneau, mêmes bits) : seule la décision de les faire change, et le
    /// contact y est détecté sur le polynôme du pas naturel, jamais d'un pas coupé (D7). Renvoie le nombre de pas faits.
    ///
    /// # Errors
    /// Celles de [`Self::step`].
    pub fn advance_covering(
        &mut self,
        tide: &TideField,
        t_target_tdb_s: f64,
    ) -> Result<u64, SimError> {
        self.advance_covering_limited(tide, t_target_tdb_s, u64::MAX)
            .map(|(steps, _)| steps)
    }

    /// Comme [`Self::advance_covering`], avec la borne de pas de [`Self::advance_within_limited`] (lot 1g).
    ///
    /// # Errors
    /// Celles de [`Self::step`].
    pub fn advance_covering_limited(
        &mut self,
        tide: &TideField,
        t_target_tdb_s: f64,
        max_steps: u64,
    ) -> Result<(u64, bool), SimError> {
        let before = self.core.step_count;
        let mut capped = false;
        let ring_end = tide.ring.end_tdb_s().unwrap_or(f64::NEG_INFINITY);
        while self.contact.is_none()
            && self.time_tdb_s() < t_target_tdb_s
            && self.time_tdb_s() + self.next_step_bound_s() <= ring_end
        {
            if self.core.step_count - before >= max_steps {
                capped = true;
                break;
            }
            self.step(tide)?;
        }
        Ok((self.core.step_count - before, capped))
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
        ring_rho_at(&self.ring, self.members(), t_tdb_s)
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

/// Comme [`ring_rho_at`] pour UN membre, sans allocation : mêmes entrée d'anneau et polynôme, donc mêmes bits que
/// `ring_rho_at(..)[member]`. Lecture du chemin chaud du temps de lumière (M2 de la revue du lot 1e).
///
/// # Errors
/// Instant hors de l'anneau, membre hors de l'anneau.
pub fn ring_member_rho_at(
    ring: &PolynomialRing,
    member: usize,
    t_tdb_s: f64,
) -> Result<([f64; 3], [f64; 3]), SimError> {
    if member >= ring.bodies() {
        return Err(SimError::Invalid(format!(
            "sous-système : membre {member} hors de l'anneau ({} corps)",
            ring.bodies()
        )));
    }
    let index = ring.index_at_rel(t_tdb_s, 0.0)?;
    let entry = ring
        .entry(index)
        .ok_or_else(|| SimError::Invalid("sous-système : entrée d'anneau absente".into()))?;
    let h = (t_tdb_s - entry.poly.t0_tdb_s) / entry.poly.dt_s;
    Ok(eval_body_q(entry, h, member))
}

fn chunks3(v: &[f64]) -> Vec<[f64; 3]> {
    v.as_chunks::<3>().0.to_vec()
}

/// États `rho`, `drho` des `members` membres lus sur un anneau de sous-système à `t_tdb_s` (temps absolus, origine de recherche
/// 0 : le résultat ne dépend ni de la première entrée gardée ni des purges). Une copie de l'anneau suffit à lire un membre
/// (vue de lecture d'une région, sans le sous-système vivant).
///
/// # Errors
/// Instant hors de l'anneau.
pub fn ring_rho_at(
    ring: &PolynomialRing,
    members: usize,
    t_tdb_s: f64,
) -> Result<RhoStates, SimError> {
    let index = ring.index_at_rel(t_tdb_s, 0.0)?;
    let entry = ring
        .entry(index)
        .ok_or_else(|| SimError::Invalid("sous-système : entrée d'anneau absente".into()))?;
    let h = (t_tdb_s - entry.poly.t0_tdb_s) / entry.poly.dt_s;
    let (mut pos, mut vel) = (Vec::new(), Vec::new());
    for i in 0..members {
        let (r, v) = eval_body_q(entry, h, i);
        pos.push(r);
        vel.push(v);
    }
    Ok((pos, vel))
}
