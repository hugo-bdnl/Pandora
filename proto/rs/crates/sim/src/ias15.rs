//! IAS15 : intégrateur de Gauss-Radau d'ordre 15 à pas adaptatif (Rein & Spiegel 2015, MNRAS 446:1424,
//! arXiv:1409.4779) avec le critère de pas PRS23 (Pham, Rein & Spiegel 2024, arXiv:2401.02849).
//! Portage de `src/sim-core/integrators/ias15.ts` (branche `feat/perf-prototype`), mêmes opérations dans le même
//! ordre ; écrit d'après les articles et docs/physics/modele-dynamique.md (rien n'est traduit de REBOUND, GPL).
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
//! `det_math`) uniquement dans le constructeur. La suite des pas ne dépend que de l'état.
//!
//! Mutation sur place (règle 5) : dans `attempt` / `iterate`, tous les tableaux de travail sont modifiés sur place
//! (boucle chaude). Tout ce qui sort de la structure (`state`, `snapshot`, `step_polynomial`) est une copie.
// Les comparaisons `!(x > y)` sont VOLONTAIREMENT sensibles au NaN (parité avec le TS : un NaN doit être traité
// comme « non conforme ») ; leur réécriture en `x <= y` changerait la sémantique.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::constants::DEFAULT_EPS;
pub use crate::forces::ForceKernel;
use std::sync::Arc;

use crate::fp_env;
use crate::ias15_core::Core;
use crate::scene::{BodyState, SimError, State};
use crate::step_polynomial::StepPolynomial;

/// Configuration de l'intégrateur.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ias15Config {
    /// Tolérance du critère de pas (adimensionnelle, finie, > 0).
    pub eps: f64,
    /// Inclure le terme 1PN solaire.
    pub pn: bool,
    /// Noyau de force.
    pub kernel: ForceKernel,
    /// Nombre de fils du noyau `per-target` (1 = séquentiel ; > 1 exige `per-target`). Le résultat est identique bit à bit pour tout nombre de fils.
    pub threads: usize,
}

impl Default for Ias15Config {
    fn default() -> Self {
        Self {
            eps: DEFAULT_EPS,
            pn: true,
            kernel: ForceKernel::Pairwise,
            threads: 1,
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

/// Identité des corps (non physique, immuable après `reset`).
#[derive(Debug, Clone)]
struct BodyMeta {
    id: String,
    name: String,
    radius_m: f64,
}

/// Copie complète de l'état de l'intégrateur (`snapshot` / `restore`).
#[derive(Debug, Clone)]
pub struct Snapshot {
    core: Core,
    meta: Vec<BodyMeta>,
}

/// Intégrateur IAS15.
#[derive(Debug)]
pub struct Ias15 {
    config: Ias15Config,
    meta: Vec<BodyMeta>,
    core: Option<Core>,
    pool: Option<Arc<rayon::ThreadPool>>,
}

fn check_config(config: &Ias15Config) -> Result<(), SimError> {
    if !(config.eps.is_finite() && config.eps > 0.0) {
        return Err(SimError::Invalid(format!(
            "eps doit être fini et > 0, reçu {}",
            config.eps
        )));
    }
    Ok(())
}

/// Pool de fils du noyau `per-target` quand `threads > 1` (D6 vérifié sur chaque fil du pool).
fn build_pool(config: &Ias15Config) -> Result<Option<Arc<rayon::ThreadPool>>, SimError> {
    if config.threads == 0 {
        return Err(SimError::Invalid("threads doit être >= 1".into()));
    }
    if config.threads == 1 {
        return Ok(None);
    }
    if config.kernel != ForceKernel::PerTarget {
        return Err(SimError::Invalid(
            "threads > 1 exige le noyau per-target (le noyau pairwise est séquentiel)".into(),
        ));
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

impl Ias15 {
    /// Crée un intégrateur (non initialisé : appeler `reset` ou `restore`).
    ///
    /// # Errors
    /// `eps` non fini ou <= 0.
    pub fn new(config: Ias15Config) -> Result<Self, SimError> {
        check_config(&config)?;
        let pool = build_pool(&config)?;
        Ok(Self {
            config,
            meta: Vec::new(),
            core: None,
            pool,
        })
    }

    /// Configuration courante (celle d'un snapshot restauré, le cas échéant).
    pub fn config(&self) -> Ias15Config {
        match &self.core {
            Some(c) => Ias15Config {
                eps: c.eps,
                pn: c.pn,
                kernel: c.kernel,
                threads: self.effective_threads(),
            },
            None => Ias15Config {
                threads: self.effective_threads(),
                ..self.config
            },
        }
    }

    /// Fils réellement utilisés par le noyau de forces : taille du pool + le fil appelant (1 sans pool).
    pub fn effective_threads(&self) -> usize {
        self.pool
            .as_ref()
            .map_or(1, |p| p.current_num_threads() + 1)
    }

    /// Réinitialise l'intégrateur à l'état `initial`.
    ///
    /// # Errors
    /// État vide, indice du primaire hors plage, valeur non finie, GM négatif.
    pub fn reset(&mut self, initial: &State) -> Result<(), SimError> {
        let n = initial.bodies.len();
        if n == 0 {
            return Err(SimError::Invalid("aucun corps".into()));
        }
        if initial.primary_index >= n {
            return Err(SimError::Invalid("primary_index hors plage".into()));
        }
        if !initial.t_tdb_s.is_finite() {
            return Err(SimError::Invalid("t_tdb_s non fini".into()));
        }
        let len = 3 * n;
        let mut core = Core::new(&self.config, initial.primary_index, len, self.pool.clone());
        for (i, b) in initial.bodies.iter().enumerate() {
            let finite = b
                .position_m
                .iter()
                .chain(&b.velocity_m_per_s)
                .all(|v| v.is_finite());
            if !finite || !b.gm_m3_per_s2.is_finite() || b.gm_m3_per_s2 < 0.0 {
                return Err(SimError::Invalid(format!(
                    "corps `{}` : valeur invalide",
                    b.id
                )));
            }
            core.gm[i] = b.gm_m3_per_s2;
            core.pos[3 * i..3 * i + 3].copy_from_slice(&b.position_m);
            core.vel[3 * i..3 * i + 3].copy_from_slice(&b.velocity_m_per_s);
        }
        core.t_hi = initial.t_tdb_s;
        self.meta = initial
            .bodies
            .iter()
            .map(|b| BodyMeta {
                id: b.id.clone(),
                name: b.name.clone(),
                radius_m: b.radius_m,
            })
            .collect();
        self.core = Some(core);
        Ok(())
    }

    fn core(&self) -> Result<&Core, SimError> {
        self.core.as_ref().ok_or_else(|| {
            SimError::Invalid("Ias15 : reset() ou restore() doit être appelé d'abord".into())
        })
    }

    fn core_mut(&mut self) -> Result<&mut Core, SimError> {
        self.core.as_mut().ok_or_else(|| {
            SimError::Invalid("Ias15 : reset() ou restore() doit être appelé d'abord".into())
        })
    }

    /// Un pas accepté de longueur adaptative (le pas naturel).
    ///
    /// # Errors
    /// Intégrateur non initialisé, état non fini, trop de rejets.
    pub fn step(&mut self) -> Result<StepResult, SimError> {
        let core = self.core_mut()?;
        let t_start = core.t_hi;
        let mut dt = core.dt_next;
        let (mut iterations, mut rejections) = (0, 0);
        loop {
            let accepted = core.attempt(dt, None)?;
            iterations += core.last_iterations;
            if accepted {
                break;
            }
            rejections += 1;
            core.rejection_count += 1;
            if rejections > MAX_REJECTIONS_PER_STEP {
                return Err(SimError::Integration("pas rejeté trop de fois".into()));
            }
            dt = core.proposed_dt;
        }
        Ok(StepResult {
            t_start_tdb_s: t_start,
            t_end_tdb_s: core.t_hi,
            dt_s: core.poly.dt_s,
            iterations,
            rejections,
        })
    }

    /// Avance exactement jusqu'à `t_tdb_s` en raccourcissant le dernier pas (événements seulement : ne jamais
    /// l'appeler pour l'horloge de rendu ou l'échantillonnage, voir [`Ias15::advance_past`]).
    ///
    /// # Errors
    /// Cible non postérieure à l'instant courant, ou échec de pas.
    pub fn step_to(&mut self, t_tdb_s: f64) -> Result<StepResult, SimError> {
        let (t_start, steps_before) = {
            let core = self.core()?;
            if !(t_tdb_s > core.t_hi) {
                return Err(SimError::Invalid(format!(
                    "step_to : la cible {t_tdb_s} doit suivre l'instant courant {}",
                    core.t_hi
                )));
            }
            (core.t_hi, core.step_count)
        };
        let (mut iterations, mut rejections) = (0, 0);
        loop {
            let core = self.core()?;
            if !(t_tdb_s - core.t_hi + core.t_lo > 0.0) {
                break;
            }
            let r = self.step_toward(t_tdb_s)?;
            iterations += r.iterations;
            rejections += r.rejections;
        }
        let core = self.core()?;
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

    /// Exactement UN pas accepté vers `t_tdb_s` : le pas naturel s'il est assez court, le pas qui finit
    /// exactement à la cible s'il l'atteindrait ou la dépasserait, ou la moitié du reste s'il laisserait un
    /// dernier pas minuscule (même règle que [`Ias15::step_to`], qui boucle sur cette méthode).
    ///
    /// # Errors
    /// Cible non postérieure à l'instant courant, ou échec de pas.
    pub fn step_toward(&mut self, t_tdb_s: f64) -> Result<StepResult, SimError> {
        let core = self.core_mut()?;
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
        loop {
            let mut dt = core.dt_next;
            let mut exact_target = None;
            if dt >= remaining {
                dt = remaining;
                exact_target = Some(t_tdb_s);
            } else if 2.0 * dt > remaining {
                // Couper en deux plutôt que laisser un dernier pas minuscule qui freinerait le pas suivant.
                dt = 0.5 * remaining;
            }
            let accepted = core.attempt(dt, exact_target)?;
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

    /// Enchaîne des pas naturels (jamais coupés) tant que l'instant courant est strictement avant `t_tdb_s` ;
    /// ensuite `t_tdb_s` appartient au dernier pas et [`Ias15::dense_output_into`] peut l'évaluer. C'est
    /// l'échantillonnage de la référence TS (`gen-reference.ts`) : la suite de pas est celle de l'intégration libre.
    ///
    /// # Errors
    /// Échec de pas.
    pub fn advance_past(&mut self, t_tdb_s: f64) -> Result<(), SimError> {
        while self.core()?.t_hi < t_tdb_s {
            self.step()?;
        }
        Ok(())
    }

    /// Instant courant, s TDB (sans allocation).
    pub fn time_tdb_s(&self) -> Result<f64, SimError> {
        Ok(self.core()?.t_hi)
    }

    /// Pas acceptés depuis le dernier `reset`.
    pub fn accepted_step_count(&self) -> Result<u64, SimError> {
        Ok(self.core()?.step_count)
    }

    /// Itérations du correcteur cumulées sur les pas acceptés.
    pub fn iteration_count(&self) -> Result<u64, SimError> {
        Ok(self.core()?.iteration_count)
    }

    /// Évaluations complètes de l'accélération (rejets compris).
    pub fn force_eval_count(&self) -> Result<u64, SimError> {
        Ok(self.core()?.force_eval_count)
    }

    /// Pas rejetés.
    pub fn rejection_count(&self) -> Result<u64, SimError> {
        Ok(self.core()?.rejection_count)
    }

    /// Prochain pas d'essai, s.
    pub fn next_dt_s(&self) -> Result<f64, SimError> {
        Ok(self.core()?.dt_next)
    }

    /// Copie de l'état courant à l'instant d'intégration (pas de sortie dense).
    ///
    /// # Errors
    /// Intégrateur non initialisé.
    pub fn state(&self) -> Result<State, SimError> {
        let core = self.core()?;
        let bodies = self
            .meta
            .iter()
            .enumerate()
            .map(|(i, m)| BodyState {
                id: m.id.clone(),
                name: m.name.clone(),
                gm_m3_per_s2: core.gm[i],
                radius_m: m.radius_m,
                position_m: [core.pos[3 * i], core.pos[3 * i + 1], core.pos[3 * i + 2]],
                velocity_m_per_s: [core.vel[3 * i], core.vel[3 * i + 1], core.vel[3 * i + 2]],
            })
            .collect();
        Ok(State {
            t_tdb_s: core.t_hi,
            primary_index: core.primary,
            bodies,
        })
    }

    /// Copie complète de l'état de l'intégrateur.
    ///
    /// # Errors
    /// Intégrateur non initialisé.
    pub fn snapshot(&self) -> Result<Snapshot, SimError> {
        Ok(Snapshot {
            core: self.core()?.clone(),
            meta: self.meta.clone(),
        })
    }

    /// Restaure un snapshot : la suite de pas est alors bit-identique à celle de l'exécution continue.
    /// La configuration (eps, 1PN, noyau) est celle du snapshot.
    pub fn restore(&mut self, snapshot: &Snapshot) {
        let mut core = snapshot.core.clone();
        core.pool = self.pool.clone();
        self.core = Some(core);
        self.meta = snapshot.meta.clone();
    }

    /// Polynôme (copie) du dernier pas accepté.
    ///
    /// # Errors
    /// Aucun pas accepté.
    pub fn step_polynomial(&self) -> Result<StepPolynomial, SimError> {
        let core = self.core()?;
        if !core.has_poly {
            return Err(SimError::Invalid("aucun pas accepté".into()));
        }
        Ok(core.poly.clone())
    }

    /// Copie le polynôme du dernier pas accepté dans `dst`, en réutilisant ses tampons (pas d'allocation une fois
    /// `dst` dimensionné) : c'est la voie du `runner`, qui publie chaque pas accepté.
    ///
    /// # Errors
    /// Aucun pas accepté.
    pub fn copy_step_polynomial_into(&self, dst: &mut StepPolynomial) -> Result<(), SimError> {
        let core = self.core()?;
        if !core.has_poly {
            return Err(SimError::Invalid("aucun pas accepté".into()));
        }
        dst.clone_from(&core.poly);
        Ok(())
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
        let core = self.core()?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::DAY_S;

    fn pair(e: f64) -> State {
        // Soleil (GM DE440) fixe à l'origine + corps sans masse au périhélie d'une orbite de a = 1 au.
        let mu = crate::constants::GM_SUN_M3_PER_S2;
        let a = crate::constants::AU_M;
        let rp = a * (1.0 - e);
        let vp = (mu * (1.0 + e) / rp).sqrt();
        let body = |id: &str, gm: f64, p: [f64; 3], v: [f64; 3]| BodyState {
            id: id.into(),
            name: id.into(),
            gm_m3_per_s2: gm,
            radius_m: 0.0,
            position_m: p,
            velocity_m_per_s: v,
        };
        State {
            t_tdb_s: 0.0,
            primary_index: 0,
            bodies: vec![
                body("sun", mu, [0.0; 3], [0.0; 3]),
                body("probe", 0.0, [rp, 0.0, 0.0], [0.0, vp, 0.0]),
            ],
        }
    }

    fn integrator(pn: bool) -> Ias15 {
        Ias15::new(Ias15Config {
            pn,
            ..Ias15Config::default()
        })
        .expect("config valide")
    }

    #[test]
    fn a_step_producing_nan_is_refused_and_leaves_the_state_untouched() {
        // Sonde posée sur le Soleil : r = 0, accélération 0/0 = NaN. Ni un pas ni un état NaN ne sont acceptés.
        let mut state = pair(0.0);
        state.bodies[1].position_m = [0.0; 3];
        let mut it = integrator(false);
        it.reset(&state).expect("état initial fini");
        assert!(it.step().is_err());
        assert_eq!(it.accepted_step_count().expect("compteur"), 0);
        assert!(
            it.state().expect("état").bodies[1]
                .position_m
                .iter()
                .all(|v| v.is_finite())
        );
    }

    #[test]
    fn effective_threads_is_the_pool_size_actually_obtained() {
        for (kernel, asked) in [
            (ForceKernel::Pairwise, 1),
            (ForceKernel::PerTarget, 1),
            (ForceKernel::PerTarget, 3),
        ] {
            let it = Ias15::new(Ias15Config {
                kernel,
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
    }

    #[test]
    fn using_an_uninitialised_integrator_is_an_error() {
        let mut it = integrator(false);
        assert!(it.step().is_err());
        assert!(it.state().is_err());
        assert!(it.snapshot().is_err());
    }

    #[test]
    fn reset_validates_the_initial_state() {
        let mut it = integrator(false);
        let mut s = pair(0.1);
        s.primary_index = 5;
        assert!(it.reset(&s).is_err());
        let mut s = pair(0.1);
        s.bodies[1].position_m[0] = f64::NAN;
        assert!(it.reset(&s).is_err());
        let mut s = pair(0.1);
        s.t_tdb_s = f64::INFINITY;
        assert!(it.reset(&s).is_err());
    }

    #[test]
    fn two_instances_are_bit_identical() {
        let run = || {
            let mut it = integrator(true);
            it.reset(&pair(0.6)).expect("reset");
            for _ in 0..300 {
                it.step().expect("pas");
            }
            it.state().expect("état")
        };
        let (a, b) = (run(), run());
        for (x, y) in a.bodies.iter().zip(&b.bodies) {
            assert_eq!(
                x.position_m.map(f64::to_bits),
                y.position_m.map(f64::to_bits)
            );
            assert_eq!(
                x.velocity_m_per_s.map(f64::to_bits),
                y.velocity_m_per_s.map(f64::to_bits)
            );
        }
        assert_eq!(a.t_tdb_s.to_bits(), b.t_tdb_s.to_bits());
    }

    #[test]
    fn snapshot_restore_resumes_bit_identically() {
        let mut a = integrator(true);
        a.reset(&pair(0.3)).expect("reset");
        for _ in 0..40 {
            a.step().expect("pas");
        }
        let snap = a.snapshot().expect("snapshot");
        let mut b = integrator(false); // configuration différente : celle du snapshot doit l'emporter
        b.restore(&snap);
        for _ in 0..100 {
            let (ra, rb) = (a.step().expect("a"), b.step().expect("b"));
            assert_eq!(ra.dt_s.to_bits(), rb.dt_s.to_bits());
            assert_eq!(ra.iterations, rb.iterations);
        }
        let (sa, sb) = (a.state().expect("a"), b.state().expect("b"));
        for (x, y) in sa.bodies.iter().zip(&sb.bodies) {
            assert_eq!(
                x.position_m.map(f64::to_bits),
                y.position_m.map(f64::to_bits)
            );
            assert_eq!(
                x.velocity_m_per_s.map(f64::to_bits),
                y.velocity_m_per_s.map(f64::to_bits)
            );
        }
        assert_eq!(sa.t_tdb_s.to_bits(), sb.t_tdb_s.to_bits());
        assert_eq!(
            a.accepted_step_count().expect("a"),
            b.accepted_step_count().expect("b")
        );
        assert_eq!(
            a.iteration_count().expect("a"),
            b.iteration_count().expect("b")
        );
    }

    #[test]
    fn step_to_reaches_the_target_exactly_and_step_toward_reproduces_it() {
        let target = 23.7 * DAY_S;
        let mut a = integrator(false);
        a.reset(&pair(0.3)).expect("reset");
        for _ in 0..6 {
            a.step().expect("pas");
        }
        let mut b = integrator(false);
        b.restore(&a.snapshot().expect("snapshot"));
        let t_from = a.time_tdb_s().expect("t");
        a.step_to(t_from + target).expect("step_to");
        while b.time_tdb_s().expect("t") < t_from + target {
            let before = b.accepted_step_count().expect("n");
            b.step_toward(t_from + target).expect("step_toward");
            assert_eq!(b.accepted_step_count().expect("n") - before, 1);
        }
        assert_eq!(b.time_tdb_s().expect("t"), t_from + target);
        let (sa, sb) = (a.state().expect("a"), b.state().expect("b"));
        for (x, y) in sa.bodies.iter().zip(&sb.bodies) {
            assert_eq!(
                x.position_m.map(f64::to_bits),
                y.position_m.map(f64::to_bits)
            );
        }
        assert!(a.step_to(t_from).is_err(), "cible passée refusée");
    }

    #[test]
    fn dense_output_at_the_end_of_a_step_equals_the_state_to_rounding() {
        let mut it = integrator(true);
        it.reset(&pair(0.4)).expect("reset");
        for _ in 0..20 {
            it.step().expect("pas");
        }
        let (mut p, mut v) = ([[0.0; 3]; 2], [[0.0; 3]; 2]);
        let t = it.time_tdb_s().expect("t");
        it.dense_output_into(t, &mut p, &mut v).expect("dense");
        let s = it.state().expect("état");
        for (i, b) in s.bodies.iter().enumerate() {
            for (dense, exact) in p[i].iter().zip(b.position_m) {
                assert!((dense - exact).abs() <= 1e-6 + 1e-13 * exact.abs());
            }
        }
        assert!(it.dense_output_into(t + 1e6, &mut p, &mut v).is_err());
        assert!(it.dense_output_into(t, &mut p[..1], &mut v[..1]).is_err());
    }

    #[test]
    fn counters_follow_the_scheme() {
        let mut it = integrator(false);
        it.reset(&pair(0.2)).expect("reset");
        for _ in 0..30 {
            it.step().expect("pas");
        }
        assert_eq!(it.accepted_step_count().expect("n"), 30);
        assert!(it.iteration_count().expect("n") >= 60);
        // Par pas : 1 évaluation au début + 7 par itération.
        assert!(it.force_eval_count().expect("n") >= 30 * (1 + 7 * 2));
        assert!(it.step_polynomial().is_ok());
    }
}
