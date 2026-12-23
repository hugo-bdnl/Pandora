//! IAS15 : intégrateur de Gauss-Radau d'ordre 15 à pas adaptatif (Rein & Spiegel 2015, MNRAS 446:1424,
//! arXiv:1409.4779) avec le critère de pas PRS23 (Pham, Rein & Spiegel 2024, arXiv:2401.02849).
//! Lot P1, porté du prototype (`feat/proto-departage`), mêmes opérations dans le même ordre ; écrit d'après les
//! articles et docs/physics/modele-dynamique.md (rien n'est traduit de REBOUND, GPL).
//!
//! Schéma d'un pas de longueur dt, temps adimensionnel `h = (t - t0) / dt` dans [0, 1] :
//! - accélération `F(h) = a0 + b_0 h + ... + b_6 h^7` ; positions et vitesses par intégration exacte (éq. 6-7) ;
//! - 7 nœuds de Gauss-Radau par itération du correcteur (`h_0 = 0` réutilise la force du début de pas) ;
//! - arrêt quand `max|db_6| / max|a| < 1e-16` (au moins 2 itérations), quand l'erreur cesse de décroître (dès la
//!   3e), ou après 12 itérations ;
//! - prédiction de b du pas suivant : ré-expansion exacte du polynôme précédent (Everhart 1985) plus la
//!   correction apportée à la prédiction précédente ;
//! - contrôle du pas PRS23 : `tau^2 = 2|y2|^2 / (|y3|^2 + |y2||y4|)`, `dt_new = (7! eps)^(1/7) min tau` ; rejet
//!   si `dt_new < 0,25 dt` (pas refait avec `dt_new`), croissance bornée par `dt / 0,25` ;
//! - sommation compensée (Kahan) des positions, vitesses et du temps (R&S 2015 § 3.2, étendue au temps).
//!
//! Déterminisme : ordre de boucle fixe ; seulement `+ - * /` et `sqrt` dans la boucle d'intégration ; `pow` (via
//! `det_math`) uniquement dans le constructeur de l'état de travail. La suite des pas ne dépend que de l'état.
//!
//! Interface (ENF-10) : [`Ias15`] implémente [`Integrator`]. Un intégrateur non initialisé (avant `reset` ou
//! `restore`) a zéro corps : `state()` est vide, `step_toward` et `dense_output_into` rendent une erreur.
//!
//! Mutation sur place (règle 5) : dans `attempt` / `iterate` (`ias15_core.rs`), tous les tableaux de travail sont
//! modifiés sur place (boucle chaude). Tout ce qui sort de la structure (`state`, `snapshot`) est une copie ;
//! `step_polynomial` prête le polynôme du dernier pas sans copie (lecture seule).
// Les comparaisons `!(x > y)` sont VOLONTAIREMENT sensibles au NaN (un NaN doit être traité comme « non
// conforme ») ; leur réécriture en `x <= y` changerait la sémantique.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use std::sync::Arc;

use crate::collision::massive_encounter_limit_s;
use crate::constants::DEFAULT_EPS;
use crate::forces::{ForceKernel, ForceModel, MAX_FORCE_THREADS, PARALLEL_MIN_BODIES};
use crate::forces_zonal::ZonalField;
use crate::fp_env;
use crate::ias15_core::{Core, ExtraForce};
use crate::integrator::Integrator;
use crate::state::{BodyState, SimError, State};
use crate::step_polynomial::StepPolynomial;
use crate::subsystem::BlockSystem;

/// Figure propre et 1PN de la planète des systèmes dissous (lunes-et-aplatissement.md § 7) : la force supplémentaire d'un pas
/// de l'état global qui contient des anciens membres. Le zonal des mêmes systèmes passe par le champ des corps aplatis.
struct DissolvedForce<'a> {
    systems: &'a [BlockSystem],
}

impl ExtraForce for DissolvedForce<'_> {
    fn add(&self, _t_tdb_s: f64, gm: &[f64], pos: &[f64], vel: &[f64], acc: &mut [f64]) {
        for s in self.systems {
            s.model
                .add_figure_and_1pn_terms(&s.members, gm, pos, vel, acc);
        }
    }
}

/// Configuration de l'intégrateur (le modèle de forces est donné à `reset`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ias15Config {
    /// Tolérance du critère de pas (adimensionnelle, finie, > 0).
    pub eps: f64,
    /// Nombre de fils du noyau `PerTarget` (1 = séquentiel ; > 1 exige `PerTarget` au `reset`). Le résultat est
    /// identique bit à bit pour tout nombre de fils (D4).
    pub threads: usize,
    /// Limiteur de pas de rencontre massif (étape 1 d'EF-24, [`crate::collision::massive_encounter_limit_s`]) : un pas
    /// ne franchit jamais plus de la moitié de l'espace restant entre deux sphères en approche. Désactivé par défaut
    /// (CLI, banc et tests de fidélité inchangés) ; activé par le monde. Ne change rien tant qu'aucune paire n'est en
    /// approche à moins de `2 R_cap`.
    pub encounter_limiter: bool,
}

impl Default for Ias15Config {
    fn default() -> Self {
        Self {
            eps: DEFAULT_EPS,
            threads: 1,
            encounter_limiter: false,
        }
    }
}

/// Garde contre les boucles de rejet sans fin (indique un NaN ou une force cassée).
const MAX_REJECTIONS_PER_STEP: usize = 200;

/// Résultat d'un pas accepté.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepResult {
    pub t_start_tdb_s: f64,
    pub t_end_tdb_s: f64,
    pub dt_s: f64,
    pub iterations: usize,
    pub rejections: usize,
}

/// Copie complète de l'état de l'intégrateur (`snapshot` / `restore`) : instant, positions, vitesses et résidus de
/// compensation, coefficients b et e, pas, compteurs, premier pas, modèle de forces. Les rayons suivent les corps.
#[derive(Debug, Clone)]
pub struct Ias15Snapshot {
    /// Visibles du codec (`ias15_codec.rs`) seulement : le snapshot reste opaque hors du crate.
    pub(crate) core: Core,
    pub(crate) radii_m: Vec<f64>,
}

impl Ias15Snapshot {
    /// Nombre de corps de l'état de reprise (contrôle de cohérence d'un snapshot décodé, `world`).
    pub fn body_count(&self) -> usize {
        self.radii_m.len()
    }

    /// Instant de l'état de reprise (début du pas qui le suit), s TDB : celui de `Integrator::time_tdb_s` après
    /// `restore` (contrôle de cohérence d'un snapshot décodé, `world`).
    pub fn time_tdb_s(&self) -> f64 {
        self.core.t_hi
    }

    /// Octets occupés, tas compris (capacités des tampons de l'état, du polynôme du pas et des rayons).
    pub fn bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.core.heap_bytes()
            + self.radii_m.capacity() * std::mem::size_of::<f64>()
    }
}

/// Intégrateur IAS15.
#[derive(Debug)]
pub struct Ias15 {
    config: Ias15Config,
    /// Rayons des corps (non physiques pour IAS15, immuables après `reset`) : ressortent dans `state()`.
    radii_m: Vec<f64>,
    core: Core,
    pool: Option<Arc<rayon::ThreadPool>>,
    /// Fils demandés pour le noyau `Pairwise` (plafonnés à [`MAX_FORCE_THREADS`]) à partir de [`PARALLEL_MIN_BODIES`]
    /// corps (lot 0 d'E2.1) : réglage d'exécution de l'instance, ni dans [`Ias15Config`], ni dans un snapshot, ni dans un
    /// fichier, sans effet sur un seul bit.
    force_threads: usize,
    /// Pool de ces fils, créé au premier pas qui atteint le seuil, puis gardé.
    force_helpers: Option<Arc<rayon::ThreadPool>>,
    /// Corps aplatis (lot 1b d'E1.2), persistants d'un `reset` à l'autre : configuration de l'instance, comme `config`.
    zonal: Option<Arc<ZonalField>>,
    /// Rayons équatoriaux `(indice, m)` des corps qui ont une forme (planètes aplaties du global) : le limiteur de rencontre les
    /// prend à la place du rayon moyen (lot 1f, passe 5). Configuration de l'instance, comme `zonal` : persistants d'un `reset`.
    equatorial_m: Vec<(usize, f64)>,
    /// Systèmes dissous (lot 1d d'E1.2) : figure et 1PN de la planète sur les anciens membres, persistants d'un `reset` à
    /// l'autre comme `zonal`. Vide : chemin d'avant, bit à bit.
    dissolved: Arc<Vec<BlockSystem>>,
}

/// Modèle de l'état de travail vide d'un intégrateur non initialisé.
const UNINITIALISED_MODEL: ForceModel = ForceModel {
    kernel: ForceKernel::Pairwise,
    solar_1pn: false,
};

fn check_config(config: &Ias15Config) -> Result<(), SimError> {
    if !(config.eps.is_finite() && config.eps > 0.0) {
        return Err(SimError::Invalid(format!(
            "eps doit être fini et > 0, reçu {}",
            config.eps
        )));
    }
    Ok(())
}

/// Pool de fils du noyau `PerTarget` quand `threads > 1` (D6 vérifié sur chaque fil du pool).
fn build_pool(config: &Ias15Config) -> Result<Option<Arc<rayon::ThreadPool>>, SimError> {
    if config.threads == 0 {
        return Err(SimError::Invalid("threads doit être >= 1".into()));
    }
    if config.threads == 1 {
        return Ok(None);
    }
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(config.threads - 1) // le fil appelant fait le k-ième bloc
        .thread_name(|i| format!("pandora-force-{i}"))
        .build()
        .map_err(|e| {
            SimError::Integration(format!(
                "création du pool de {} fils : {e}",
                config.threads - 1
            ))
        })?;
    pool.broadcast(|_| fp_env::check())
        .into_iter()
        .collect::<Result<Vec<()>, SimError>>()?;
    Ok(Some(Arc::new(pool)))
}

fn check_initial_state(initial: &State) -> Result<(), SimError> {
    if initial.bodies.is_empty() {
        return Err(SimError::Invalid("aucun corps".into()));
    }
    if !initial.t_tdb_s.is_finite() {
        return Err(SimError::Invalid("t_tdb_s non fini".into()));
    }
    for (i, b) in initial.bodies.iter().enumerate() {
        let finite = b
            .position_m
            .iter()
            .chain(&b.velocity_m_per_s)
            .all(|v| v.is_finite());
        if !finite || !b.gm_m3_per_s2.is_finite() || b.gm_m3_per_s2 < 0.0 {
            return Err(SimError::Invalid(format!("corps {i} : valeur invalide")));
        }
    }
    Ok(())
}

/// Limiteur de rencontre massif de l'état `core` : rayons de l'état, sauf les rayons équatoriaux `equatorial_m` plus grands.
fn encounter_limit_for(core: &Core, radii_m: &[f64], equatorial_m: &[(usize, f64)]) -> f64 {
    if equatorial_m.is_empty() {
        return massive_encounter_limit_s(&core.pos, &core.vel, &core.gm, radii_m);
    }
    let mut radii = radii_m.to_vec();
    for &(i, equatorial) in equatorial_m {
        if let Some(r) = radii.get_mut(i)
            && equatorial > *r
        {
            *r = equatorial;
        }
    }
    massive_encounter_limit_s(&core.pos, &core.vel, &core.gm, &radii)
}

impl Ias15 {
    /// Crée un intégrateur (non initialisé : appeler `reset` ou `restore`).
    ///
    /// # Errors
    /// `eps` non fini ou <= 0, `threads` nul, échec de création du pool de fils ou D6 violé sur un fil du pool.
    pub fn new(config: Ias15Config) -> Result<Self, SimError> {
        check_config(&config)?;
        let pool = build_pool(&config)?;
        Ok(Self {
            config,
            radii_m: Vec::new(),
            core: Core::new(config.eps, UNINITIALISED_MODEL, 0, pool.clone()),
            pool,
            force_threads: 1,
            force_helpers: None,
            zonal: None,
            equatorial_m: Vec::new(),
            dissolved: Arc::new(Vec::new()),
        })
    }

    /// Systèmes dissous de l'instance (figure et 1PN de la planète sur ses anciens membres) : appliqués à chaque pas suivant ;
    /// à poser AVANT `reset` ou `restore`.
    ///
    /// # Errors
    /// Système de moins de deux membres, ou avec plus de membres que de constantes de figure dans son modèle (indexage hors
    /// tableau à chaque pas). Les indices dans l'état sont contrôlés par `reset` : cette méthode se pose AVANT lui, l'état
    /// n'a alors pas encore la taille qu'il aura.
    pub fn set_dissolved_systems(&mut self, systems: Vec<BlockSystem>) -> Result<(), SimError> {
        let bad = systems
            .iter()
            .any(|s| s.members.len() < 2 || s.members.len() > s.model.figure_k_m2.len());
        if bad {
            return Err(SimError::Invalid(
                "systèmes dissous : système sans lune, ou plus de membres que de constantes de figure".into(),
            ));
        }
        self.dissolved = Arc::new(systems);
        Ok(())
    }

    /// Systèmes dissous de l'instance.
    pub fn dissolved_systems(&self) -> Arc<Vec<BlockSystem>> {
        Arc::clone(&self.dissolved)
    }

    /// Configuration courante (l'`eps` d'un snapshot restauré, le cas échéant).
    pub fn config(&self) -> Ias15Config {
        Ias15Config {
            eps: self.core.eps,
            threads: self.effective_threads(),
            encounter_limiter: self.config.encounter_limiter,
        }
    }

    /// Modèle de forces en vigueur (celui du dernier `reset` ou `restore`).
    pub fn force_model(&self) -> ForceModel {
        self.core.model
    }

    /// Corps aplatis de l'instance (lot 1b d'E1.2) : appliqués à chaque `reset` suivant ; `None` = pas de J2 / J4.
    /// Ne change pas l'état courant : à poser AVANT `reset` (qui valide les indices contre le nouvel état) ou `restore`.
    ///
    /// # Errors
    /// Jamais pour cet intégrateur (la signature est celle de [`Integrator::set_zonal`]).
    pub fn set_zonal_field(&mut self, zonal: Option<Arc<ZonalField>>) -> Result<(), SimError> {
        self.zonal = zonal;
        Ok(())
    }

    /// Corps aplatis de l'instance.
    pub fn zonal_field(&self) -> Option<Arc<ZonalField>> {
        self.zonal.clone()
    }

    /// Rayons équatoriaux des corps qui ont une forme, pour le limiteur de rencontre : `(indice du corps, rayon)`. Un rayon plus
    /// petit que celui du corps, ou un indice hors de l'état, est ignoré. Aucune trajectoire ne change tant qu'aucune paire n'est en
    /// approche d'un de ces corps (le limiteur ne borne que le pas).
    pub fn set_equatorial_radii(&mut self, radii: Vec<(usize, f64)>) {
        self.equatorial_m = radii;
    }

    /// Borne du limiteur de rencontre massif à l'état courant, s : les rayons sont ceux de l'état, sauf les rayons équatoriaux des
    /// corps qui ont une forme ([`Self::set_equatorial_radii`]).
    #[cfg(test)]
    pub(crate) fn encounter_limit_now_s(&self) -> f64 {
        encounter_limit_for(&self.core, &self.radii_m, &self.equatorial_m)
    }

    /// Fils réellement utilisés par le noyau de forces : taille du pool + le fil appelant (1 sans pool).
    pub fn effective_threads(&self) -> usize {
        self.pool
            .as_ref()
            .map_or(1, |p| p.current_num_threads() + 1)
    }

    fn require_initialised(&self) -> Result<(), SimError> {
        if self.core.len == 0 {
            return Err(SimError::Invalid(
                "Ias15 : reset() ou restore() doit être appelé d'abord".into(),
            ));
        }
        Ok(())
    }

    /// Un pas accepté de longueur adaptative (le pas naturel, jamais coupé) : [`Integrator::step_toward`] avec une
    /// cible infinie. Un seul chemin de code pour tous les appelants (CLI, tests, `runner`, `world`).
    ///
    /// # Errors
    /// Intégrateur non initialisé, état non fini, trop de rejets.
    pub fn step(&mut self) -> Result<StepResult, SimError> {
        self.step_toward(f64::INFINITY)
    }

    /// Avance exactement jusqu'à `t_tdb_s` en raccourcissant le dernier pas (événements seulement : ne jamais
    /// l'appeler pour l'horloge de rendu ou l'échantillonnage, voir [`Ias15::advance_past`]).
    ///
    /// # Errors
    /// Cible non postérieure à l'instant courant, ou échec de pas.
    pub fn step_to(&mut self, t_tdb_s: f64) -> Result<StepResult, SimError> {
        self.require_initialised()?;
        let (t_start, steps_before) = {
            let core = &self.core;
            if !(t_tdb_s > core.t_hi) {
                return Err(SimError::Invalid(format!(
                    "step_to : la cible {t_tdb_s} doit suivre l'instant courant {}",
                    core.t_hi
                )));
            }
            (core.t_hi, core.step_count)
        };
        let (mut iterations, mut rejections) = (0, 0);
        while t_tdb_s - self.core.t_hi + self.core.t_lo > 0.0 {
            let r = self.step_toward(t_tdb_s)?;
            iterations += r.iterations;
            rejections += r.rejections;
        }
        let core = &self.core;
        let single = core.step_count - steps_before == 1;
        Ok(StepResult {
            t_start_tdb_s: t_start,
            t_end_tdb_s: core.t_hi,
            dt_s: if single {
                core.poly.dt_s
            } else {
                core.t_hi - t_start
            },
            iterations,
            rejections,
        })
    }

    /// Enchaîne des pas naturels (jamais coupés) tant que l'instant courant est strictement avant `t_tdb_s` ;
    /// ensuite `t_tdb_s` appartient au dernier pas et [`Ias15::dense_output_into`] peut l'évaluer. C'est
    /// l'échantillonnage de la référence TS : la suite de pas est celle de l'intégration libre.
    ///
    /// # Errors
    /// Intégrateur non initialisé, ou échec de pas.
    pub fn advance_past(&mut self, t_tdb_s: f64) -> Result<(), SimError> {
        self.require_initialised()?;
        while self.core.t_hi < t_tdb_s {
            self.step()?;
        }
        Ok(())
    }

    /// Pool du noyau de forces : celui de la configuration (noyau `PerTarget`), sinon les fils d'appoint.
    fn force_pool(&self) -> Option<Arc<rayon::ThreadPool>> {
        self.pool.clone().or_else(|| self.force_helpers.clone())
    }

    /// Crée le pool d'appoint au premier pas dont l'effectif le justifie : `reset`, `restore`, ajout d'un corps en cours
    /// de partie passent tous par ici, et un échec remonte par le pas.
    fn ensure_force_helpers(&mut self) -> Result<(), SimError> {
        if self.force_helpers.is_none()
            && self.pool.is_none()
            && self.force_threads > 1
            && self.core.len / 3 >= PARALLEL_MIN_BODIES
        {
            self.force_helpers = build_pool(&Ias15Config {
                threads: self.force_threads,
                ..self.config
            })?;
            self.core.pool = self.force_pool();
        }
        Ok(())
    }

    /// Pas acceptés depuis le dernier `reset`.
    pub fn accepted_step_count(&self) -> u64 {
        self.core.step_count
    }

    /// Itérations du correcteur cumulées sur les pas acceptés.
    pub fn iteration_count(&self) -> u64 {
        self.core.iteration_count
    }

    /// Évaluations complètes de l'accélération (rejets compris).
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

    /// Sortie dense au temps `t` dans le DERNIER pas accepté : positions et vitesses par corps.
    ///
    /// # Errors
    /// Aucun pas accepté, `t` hors de `[t0, t_courant]`, tableaux de mauvaise taille.
    pub fn dense_output_into(
        &self,
        t_tdb_s: f64,
        pos: &mut [[f64; 3]],
        vel: &mut [[f64; 3]],
    ) -> Result<(), SimError> {
        let core = &self.core;
        if !core.has_poly {
            return Err(SimError::Invalid("aucun pas accepté".into()));
        }
        let n = core.len / 3;
        if pos.len() != n || vel.len() != n {
            return Err(SimError::Invalid(format!(
                "les sorties doivent contenir {n} corps"
            )));
        }
        // Le polynôme couvre [t0, t1] (t1 = fin réelle du pas) : un instant entre t0 + dt et t1 est servi.
        core.poly
            .evaluate_into(t_tdb_s, pos.as_flattened_mut(), vel.as_flattened_mut())
    }
}

impl Integrator for Ias15 {
    type Snapshot = Ias15Snapshot;

    /// Réinitialise l'intégrateur à l'état `initial` avec le modèle de forces `forces`. Le corps 0 est l'étoile
    /// primaire (voir [`crate::forces::PRIMARY_BODY_INDEX`]).
    ///
    /// # Errors
    /// État vide, valeur non finie, GM négatif, 1PN actif avec un corps 0 sans GM > 0 (`PrimaryWithoutMass`), `threads > 1` avec le noyau `Pairwise` (séquentiel).
    fn reset(&mut self, initial: &State, forces: ForceModel) -> Result<(), SimError> {
        check_initial_state(initial)?;
        if forces.solar_1pn && !(initial.bodies[0].gm_m3_per_s2 > 0.0) {
            return Err(SimError::PrimaryWithoutMass);
        }
        if self.pool.is_some() && forces.kernel != ForceKernel::PerTarget {
            return Err(SimError::Invalid(
                "threads > 1 exige le noyau PerTarget (le noyau Pairwise est séquentiel)".into(),
            ));
        }
        let n = initial.bodies.len();
        if let Some(zonal) = &self.zonal {
            zonal.validate_for(n)?;
        }
        if self
            .dissolved
            .iter()
            .any(|s| s.members.iter().any(|&i| i >= n))
        {
            return Err(SimError::Invalid(
                "systèmes dissous : membre hors de l'état".into(),
            ));
        }
        let mut core = Core::new(self.config.eps, forces, 3 * n, self.force_pool());
        core.zonal.clone_from(&self.zonal);
        for (i, b) in initial.bodies.iter().enumerate() {
            core.gm[i] = b.gm_m3_per_s2;
            core.pos[3 * i..3 * i + 3].copy_from_slice(&b.position_m);
            core.vel[3 * i..3 * i + 3].copy_from_slice(&b.velocity_m_per_s);
        }
        core.t_hi = initial.t_tdb_s;
        self.radii_m = initial.bodies.iter().map(|b| b.radius_m).collect();
        self.core = core;
        Ok(())
    }

    /// Exactement UN pas accepté vers `t_tdb_s` : le pas naturel s'il est assez court, le pas qui finit
    /// exactement à la cible s'il l'atteindrait ou la dépasserait, ou la moitié du reste s'il laisserait un
    /// dernier pas minuscule. Une cible `+inf` donne donc toujours le pas naturel (voir
    /// [`crate::integrator::step_natural`]) ; le temps ne dépasse jamais la cible (EF-14).
    ///
    /// # Errors
    /// Intégrateur non initialisé, cible non postérieure à l'instant courant (ou NaN), échec de pas.
    fn step_toward(&mut self, t_tdb_s: f64) -> Result<StepResult, SimError> {
        self.require_initialised()?;
        // qa-touch
        self.ensure_force_helpers()?;
        let core = &mut self.core;
        // Temps compensé : l'instant exact courant est t_hi - t_lo.
        let remaining = t_tdb_s - core.t_hi + core.t_lo;
        if !(remaining > 0.0) {
            return Err(SimError::Invalid(format!(
                "step_toward : la cible {t_tdb_s} doit suivre l'instant courant {}",
                core.t_hi
            )));
        }
        let t_start = core.t_hi;
        let (mut iterations, mut rejections) = (0, 0);
        // Limiteur massif : borne CE pas seulement (`dt_next` reste celui du critère PRS23) ; l'état est constant
        // pendant les rejets, la borne l'est donc aussi.
        let encounter_limit_s = self
            .config
            .encounter_limiter
            .then(|| encounter_limit_for(core, &self.radii_m, &self.equatorial_m));
        let dissolved_force = (!self.dissolved.is_empty()).then(|| DissolvedForce {
            systems: &self.dissolved,
        });
        loop {
            let mut dt = core.dt_next;
            if let Some(limit_s) = encounter_limit_s {
                dt = dt.min(limit_s);
            }
            let mut exact_target = None;
            if dt >= remaining {
                dt = remaining;
                exact_target = Some(t_tdb_s);
            } else if 2.0 * dt > remaining {
                // Couper en deux plutôt que laisser un dernier pas minuscule qui freinerait le pas suivant.
                dt = 0.5 * remaining;
            }
            let accepted = match &dissolved_force {
                Some(force) => core.attempt_with(dt, exact_target, Some(force))?,
                None => core.attempt(dt, exact_target)?,
            };
            iterations += core.last_iterations;
            if accepted {
                break;
            }
            rejections += 1;
            core.rejection_count += 1;
            if rejections > MAX_REJECTIONS_PER_STEP {
                return Err(SimError::Integration("pas rejeté trop de fois".into()));
            }
            core.dt_next = core.proposed_dt;
        }
        Ok(StepResult {
            t_start_tdb_s: t_start,
            t_end_tdb_s: core.t_hi,
            dt_s: core.poly.dt_s,
            iterations,
            rejections,
        })
    }

    fn time_tdb_s(&self) -> f64 {
        self.core.t_hi
    }

    /// Copie de l'état courant à l'instant d'intégration (pas de sortie dense). Vide avant `reset`.
    fn state(&self) -> State {
        let core = &self.core;
        let bodies = self
            .radii_m
            .iter()
            .enumerate()
            .map(|(i, &radius_m)| BodyState {
                position_m: [core.pos[3 * i], core.pos[3 * i + 1], core.pos[3 * i + 2]],
                velocity_m_per_s: [core.vel[3 * i], core.vel[3 * i + 1], core.vel[3 * i + 2]],
                gm_m3_per_s2: core.gm[i],
                radius_m,
            })
            .collect();
        State {
            t_tdb_s: core.t_hi,
            bodies,
        }
    }

    /// Polynôme du dernier pas accepté (nul tant qu'aucun pas n'a été accepté).
    fn step_polynomial(&self) -> &StepPolynomial {
        &self.core.poly
    }

    /// État de reprise : au DÉBUT du pas courant au sens d'ADR-0009 règle 7, c'est-à-dire l'état complet à
    /// l'instant courant, d'où la suite de pas est bit-identique à l'exécution continue.
    fn snapshot(&self) -> Ias15Snapshot {
        // Un snapshot ne porte aucun pool (il garderait des fils vivants) : `restore` repose celui de l'instance.
        let mut core = self.core.clone();
        core.pool = None;
        Ias15Snapshot {
            core,
            radii_m: self.radii_m.clone(),
        }
    }

    /// Restaure un snapshot : la suite de pas est alors bit-identique à celle de l'exécution continue. L'`eps`, le
    /// noyau et le 1PN sont ceux du snapshot ; le pool de fils reste celui de cette instance (le résultat ne
    /// dépend pas du nombre de fils).
    fn restore(&mut self, s: &Ias15Snapshot) {
        let mut core = s.core.clone();
        core.pool = self.force_pool();
        // Le snapshot d'un intégrateur configuré porte ses corps aplatis (retour arrière, ADR-0015) ; un snapshot décodé
        // d'un fichier n'en porte pas (le fichier le range dans le snapshot de la région, lot 1g) et garde ceux de cette instance, que
        // `NBodyRegion::restore` a posés depuis ce champ juste avant.
        if core.zonal.is_some() {
            self.zonal.clone_from(&core.zonal);
        } else {
            core.zonal.clone_from(&self.zonal);
        }
        self.core = core;
        self.radii_m = s.radii_m.clone();
    }

    fn snapshot_bytes(s: &Ias15Snapshot) -> usize {
        s.bytes()
    }

    fn set_force_threads(&mut self, threads: usize) -> Result<(), SimError> {
        if threads == 0 {
            return Err(SimError::Invalid("threads doit être >= 1".into()));
        }
        let threads = threads.min(MAX_FORCE_THREADS);
        if threads != self.force_threads {
            self.force_threads = threads;
            self.force_helpers = None;
            self.core.pool = self.force_pool();
        }
        Ok(())
    }

    fn active_force_threads(&self) -> usize {
        match &self.core.pool {
            Some(pool) if self.core.len / 3 >= PARALLEL_MIN_BODIES => {
                pool.current_num_threads() + 1
            }
            _ => 1,
        }
    }

    fn set_zonal(&mut self, zonal: Option<Arc<ZonalField>>) -> Result<(), SimError> {
        self.set_zonal_field(zonal)
    }

    fn zonal(&self) -> Option<Arc<ZonalField>> {
        self.zonal_field()
    }

    fn set_dissolved(&mut self, systems: Vec<BlockSystem>) -> Result<(), SimError> {
        self.set_dissolved_systems(systems)
    }

    fn set_equatorial_radii(&mut self, radii: Vec<(usize, f64)>) {
        Self::set_equatorial_radii(self, radii);
    }

    fn dissolved(&self) -> Arc<Vec<BlockSystem>> {
        self.dissolved_systems()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::{AU_M, DAY_S, GM_SUN_M3_PER_S2};

    fn pair(e: f64) -> State {
        // Soleil (GM DE440) fixe à l'origine + corps sans masse au périhélie d'une orbite de a = 1 au.
        let mu = GM_SUN_M3_PER_S2;
        let rp = AU_M * (1.0 - e);
        let vp = (mu * (1.0 + e) / rp).sqrt();
        let body = |gm: f64, p: [f64; 3], v: [f64; 3]| BodyState {
            gm_m3_per_s2: gm,
            radius_m: 0.0,
            position_m: p,
            velocity_m_per_s: v,
        };
        State {
            t_tdb_s: 0.0,
            bodies: vec![
                body(mu, [0.0; 3], [0.0; 3]),
                body(0.0, [rp, 0.0, 0.0], [0.0, vp, 0.0]),
            ],
        }
    }

    fn model(solar_1pn: bool) -> ForceModel {
        ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn,
        }
    }

    fn integrator(pn: bool, state: &State) -> Ias15 {
        let mut it = Ias15::new(Ias15Config::default()).expect("config valide");
        it.reset(state, model(pn)).expect("état initial fini");
        it
    }

    fn bits(s: &State) -> Vec<u64> {
        s.bodies
            .iter()
            .flat_map(|b| b.position_m.into_iter().chain(b.velocity_m_per_s))
            .map(f64::to_bits)
            .chain([s.t_tdb_s.to_bits()])
            .collect()
    }

    #[test]
    fn a_step_producing_nan_is_refused_and_leaves_the_state_untouched() {
        // Sonde posée sur le Soleil : r = 0, accélération 0/0 = NaN. Ni un pas ni un état NaN ne sont acceptés.
        let mut state = pair(0.0);
        state.bodies[1].position_m = [0.0; 3];
        let mut it = integrator(false, &state);
        assert!(it.step().is_err());
        assert_eq!(it.accepted_step_count(), 0);
        assert!(
            it.state().bodies[1]
                .position_m
                .iter()
                .all(|v| v.is_finite())
        );
    }

    #[test]
    fn effective_threads_is_the_pool_size_actually_obtained() {
        for asked in [1, 3] {
            let it = Ias15::new(Ias15Config {
                threads: asked,
                ..Ias15Config::default()
            })
            .expect("config valide");
            assert_eq!(it.effective_threads(), asked);
            assert_eq!(it.config().threads, asked);
        }
    }

    #[test]
    fn invalid_configuration_is_refused() {
        for eps in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(
                Ias15::new(Ias15Config {
                    eps,
                    ..Ias15Config::default()
                })
                .is_err()
            );
        }
        assert!(
            Ias15::new(Ias15Config {
                threads: 0,
                ..Ias15Config::default()
            })
            .is_err()
        );
    }

    #[test]
    fn using_an_uninitialised_integrator_is_an_error_and_its_state_is_empty() {
        let mut it = Ias15::new(Ias15Config::default()).expect("config");
        assert!(it.step().is_err());
        assert!(it.step_toward(1.0).is_err());
        assert!(it.step_to(1.0).is_err());
        assert!(it.advance_past(1.0).is_err());
        assert!(it.state().bodies.is_empty());
        assert_eq!(it.time_tdb_s(), 0.0);
        assert!(it.dense_output_into(0.0, &mut [], &mut []).is_err());
    }

    #[test]
    fn reset_validates_the_initial_state_and_the_kernel_thread_pair() {
        let mut it = Ias15::new(Ias15Config::default()).expect("config");
        let empty = State {
            t_tdb_s: 0.0,
            bodies: Vec::new(),
        };
        assert!(it.reset(&empty, model(false)).is_err(), "aucun corps");
        let mut s = pair(0.1);
        s.bodies[1].position_m[0] = f64::NAN;
        assert!(it.reset(&s, model(false)).is_err(), "position NaN");
        let mut s = pair(0.1);
        s.t_tdb_s = f64::INFINITY;
        assert!(it.reset(&s, model(false)).is_err(), "temps infini");
        let mut s = pair(0.1);
        s.bodies[1].gm_m3_per_s2 = -1.0;
        assert!(it.reset(&s, model(false)).is_err(), "GM négatif");
        let mut pooled = Ias15::new(Ias15Config {
            threads: 2,
            ..Ias15Config::default()
        })
        .expect("2 fils");
        assert!(
            pooled.reset(&pair(0.1), model(false)).is_err(),
            "2 fils avec Pairwise"
        );
        let per_target = ForceModel {
            kernel: ForceKernel::PerTarget,
            solar_1pn: false,
        };
        assert!(pooled.reset(&pair(0.1), per_target).is_ok());
    }

    #[test]
    fn solar_1pn_needs_a_massive_primary_at_index_0() {
        let mut it = Ias15::new(Ias15Config::default()).expect("config");
        let mut s = pair(0.1);
        s.bodies[0].gm_m3_per_s2 = 0.0;
        assert_eq!(it.reset(&s, model(true)), Err(SimError::PrimaryWithoutMass));
        assert!(
            it.reset(&s, model(false)).is_ok(),
            "sans 1PN, un primaire sans masse reste permis"
        );
    }

    #[test]
    fn a_failed_reset_leaves_the_previous_run_intact() {
        let mut it = integrator(true, &pair(0.3));
        for _ in 0..5 {
            it.step().expect("pas");
        }
        let before = bits(&it.state());
        let mut bad = pair(0.3);
        bad.bodies[0].gm_m3_per_s2 = f64::NAN;
        assert!(it.reset(&bad, model(true)).is_err());
        assert_eq!(bits(&it.state()), before);
        assert_eq!(it.accepted_step_count(), 5);
    }

    #[test]
    fn state_returns_radii_and_gm_of_the_initial_bodies() {
        let mut s = pair(0.2);
        s.bodies[1].radius_m = 6.4e6;
        s.bodies[1].gm_m3_per_s2 = 3.986e14;
        let it = integrator(false, &s);
        assert_eq!(it.state(), s);
        assert_eq!(it.force_model(), model(false));
    }

    #[test]
    fn two_instances_are_bit_identical() {
        let run = || {
            let mut it = integrator(true, &pair(0.6));
            for _ in 0..300 {
                it.step().expect("pas");
            }
            it.state()
        };
        assert_eq!(bits(&run()), bits(&run()));
    }

    #[test]
    fn snapshot_restore_resumes_bit_identically() {
        let mut a = integrator(true, &pair(0.3));
        for _ in 0..40 {
            a.step().expect("pas");
        }
        let snap = a.snapshot();
        // Instance de configuration différente : le modèle de forces du snapshot doit l'emporter.
        let mut b = integrator(false, &pair(0.9));
        b.restore(&snap);
        assert_eq!(b.force_model(), model(true));
        for _ in 0..100 {
            let (ra, rb) = (a.step().expect("a"), b.step().expect("b"));
            assert_eq!(ra.dt_s.to_bits(), rb.dt_s.to_bits());
            assert_eq!(ra.iterations, rb.iterations);
        }
        assert_eq!(bits(&a.state()), bits(&b.state()));
        assert_eq!(a.accepted_step_count(), b.accepted_step_count());
        assert_eq!(a.iteration_count(), b.iteration_count());
    }

    #[test]
    fn snapshot_bytes_counts_the_heap_buffers_not_only_the_stack_size() {
        let mut a = integrator(true, &pair(0.3));
        for _ in 0..5 {
            a.step().expect("pas");
        }
        let bytes = <Ias15 as Integrator>::snapshot_bytes(&a.snapshot());
        // 2 corps : au moins le polynôme du pas (7 jeux de 3 n pour b, plus 3 vecteurs de 3 n) en plus de la pile.
        let polynomial = (7 * 6 + 3 * 6) * std::mem::size_of::<f64>();
        assert!(
            bytes >= std::mem::size_of::<Ias15Snapshot>() + polynomial,
            "{bytes}"
        );
        // Borne haute grossière : quelques dizaines de tampons de 3 n valeurs, pas des Mio.
        assert!(bytes < 64 * 1024, "{bytes}");
    }

    #[test]
    fn step_to_reaches_the_target_exactly_and_step_toward_reproduces_it() {
        let target = 23.7 * DAY_S;
        let mut a = integrator(false, &pair(0.3));
        for _ in 0..6 {
            a.step().expect("pas");
        }
        let mut b = Ias15::new(Ias15Config::default()).expect("b");
        b.restore(&a.snapshot());
        let t_from = a.time_tdb_s();
        a.step_to(t_from + target).expect("step_to");
        while b.time_tdb_s() < t_from + target {
            let before = b.accepted_step_count();
            b.step_toward(t_from + target).expect("step_toward");
            assert_eq!(b.accepted_step_count() - before, 1);
        }
        assert_eq!(b.time_tdb_s(), t_from + target);
        assert_eq!(bits(&a.state()), bits(&b.state()));
        assert!(a.step_to(t_from).is_err(), "cible passée refusée");
        assert!(b.step_toward(f64::NAN).is_err(), "cible NaN refusée");
    }

    #[test]
    fn step_toward_never_passes_the_target_and_infinity_gives_the_natural_step() {
        let mut a = integrator(false, &pair(0.3));
        let mut b = integrator(false, &pair(0.3));
        let natural = a.step().expect("pas naturel");
        let toward = b.step_toward(f64::INFINITY).expect("cible infinie");
        assert_eq!(natural, toward);
        assert_eq!(bits(&a.state()), bits(&b.state()));
        let target = b.time_tdb_s() + 1.0;
        b.step_toward(target).expect("cible proche");
        assert_eq!(b.time_tdb_s(), target, "le pas finit exactement à la cible");
    }

    #[test]
    fn dense_output_at_the_end_of_a_step_equals_the_state_to_rounding() {
        let mut it = integrator(true, &pair(0.4));
        for _ in 0..20 {
            it.step().expect("pas");
        }
        let (mut p, mut v) = ([[0.0; 3]; 2], [[0.0; 3]; 2]);
        let t = it.time_tdb_s();
        it.dense_output_into(t, &mut p, &mut v).expect("dense");
        let s = it.state();
        for (i, b) in s.bodies.iter().enumerate() {
            for (dense, exact) in p[i].iter().zip(b.position_m) {
                assert!((dense - exact).abs() <= 1e-6 + 1e-13 * exact.abs());
            }
        }
        assert!(it.dense_output_into(t + 1e6, &mut p, &mut v).is_err());
        assert!(it.dense_output_into(t, &mut p[..1], &mut v[..1]).is_err());
    }

    #[test]
    fn step_polynomial_is_the_last_accepted_step() {
        let mut it = integrator(false, &pair(0.2));
        assert_eq!(
            it.step_polynomial().dt_s,
            1.0,
            "polynôme nul avant tout pas"
        );
        let r = it.step().expect("pas");
        let p = it.step_polynomial();
        assert_eq!(
            (p.t0_tdb_s, p.t1_tdb_s, p.dt_s),
            (r.t_start_tdb_s, r.t_end_tdb_s, r.dt_s)
        );
        assert_eq!(p.len(), 6);
    }

    #[test]
    fn counters_follow_the_scheme() {
        let mut it = integrator(false, &pair(0.2));
        for _ in 0..30 {
            it.step().expect("pas");
        }
        assert_eq!(it.accepted_step_count(), 30);
        assert!(it.iteration_count() >= 60);
        // Par pas : 1 évaluation au début + 7 par itération.
        assert!(it.force_eval_count() >= 30 * (1 + 7 * 2));
        assert!(it.next_dt_s() > 0.0);
    }

    /// m2 : le limiteur de rencontre massif prend le rayon ÉQUATORIAL d'un corps qui a une forme (lot 1f, passe 5) : un rayon moyen
    /// plus petit laisserait un pas franchir la surface réelle d'une planète aplatie en approche équatoriale.
    #[test]
    fn the_encounter_limit_uses_the_equatorial_radius_of_a_shaped_body() {
        use crate::constants::MASSIVE_ENCOUNTER_FRACTION;
        let (r_mean, r_eq, r_probe, d, speed) = (1.0e6, 1.2e6, 1.0e3, 1.0e9, 1.0e3);
        let body = |gm: f64, radius_m: f64, x: f64, vx: f64| BodyState {
            gm_m3_per_s2: gm,
            radius_m,
            position_m: [x, 0.0, 0.0],
            velocity_m_per_s: [vx, 0.0, 0.0],
        };
        let state = State {
            t_tdb_s: 0.0,
            bodies: vec![
                body(1.0e12, r_mean, 0.0, 0.0),
                body(0.0, r_probe, d, -speed),
            ],
        };
        let mut it = Ias15::new(Ias15Config {
            encounter_limiter: true,
            ..Ias15Config::default()
        })
        .expect("config valide");
        it.reset(&state, model(false)).expect("état initial fini");
        let spherical = MASSIVE_ENCOUNTER_FRACTION * (d - r_mean - r_probe) / speed;
        assert_eq!(it.encounter_limit_now_s(), spherical);
        it.set_equatorial_radii(vec![(0, r_eq)]);
        let shaped = MASSIVE_ENCOUNTER_FRACTION * (d - r_eq - r_probe) / speed;
        assert_eq!(it.encounter_limit_now_s(), shaped);
        assert!(shaped < spherical);
        // Un rayon équatorial plus petit que le rayon du corps ne le réduit pas ; l'indice hors de l'état est ignoré.
        it.set_equatorial_radii(vec![(0, 0.5 * r_mean), (7, 1.0e9)]);
        assert_eq!(it.encounter_limit_now_s(), spherical);
    }

    /// `n` corps de masse faible sur des orbites circulaires autour du Soleil.
    fn ring(n: usize) -> State {
        let bodies = (0..n)
            .map(|i| {
                let (gm, r) = if i == 0 {
                    (GM_SUN_M3_PER_S2, 0.0)
                } else {
                    (1.0e9, AU_M * (1.0 + 0.05 * i as f64))
                };
                let v = if i == 0 {
                    0.0
                } else {
                    (GM_SUN_M3_PER_S2 / r).sqrt()
                };
                BodyState {
                    gm_m3_per_s2: gm,
                    radius_m: 0.0,
                    position_m: [r, 0.0, 0.0],
                    velocity_m_per_s: [0.0, v, 0.0],
                }
            })
            .collect();
        State {
            t_tdb_s: 0.0,
            bodies,
        }
    }

    /// Le réglage des fils survit à `reset` et `restore`, le pool naît au franchissement du seuil (63 puis 64 corps),
    /// est plafonné, et un snapshot n'en porte aucun. Les bits ne montrent rien de tout cela.
    #[test]
    fn force_threads_survive_reset_and_restore_and_snapshots_carry_no_pool() {
        let model = ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn: false,
        };
        let mut it = Ias15::new(Ias15Config::default()).unwrap();
        it.set_force_threads(12).unwrap();
        it.reset(&ring(PARALLEL_MIN_BODIES - 1), model).unwrap();
        it.step().unwrap();
        assert!(it.force_helpers.is_none(), "sous le seuil : aucun fil créé");
        assert_eq!(it.active_force_threads(), 1);
        let below = it.snapshot();

        it.reset(&ring(PARALLEL_MIN_BODIES), model).unwrap();
        it.step().unwrap();
        assert_eq!(it.active_force_threads(), MAX_FORCE_THREADS);
        let above = it.snapshot();
        assert!(above.core.pool.is_none(), "snapshot sans pool");

        it.restore(&below);
        it.step().unwrap();
        assert_eq!(it.active_force_threads(), 1);
        it.restore(&above);
        it.step().unwrap();
        assert_eq!(it.active_force_threads(), MAX_FORCE_THREADS);

        // Instance neuve (chargement) : réglage posé avant `restore`.
        let mut fresh = Ias15::new(Ias15Config::default()).unwrap();
        fresh.set_force_threads(3).unwrap();
        fresh.restore(&above);
        fresh.step().unwrap();
        assert_eq!(fresh.active_force_threads(), 3);
        assert!(fresh.set_force_threads(0).is_err());
    }
}
