//! `sim::runner` : fil physique, anneau de polynômes des pas acceptés, bornage d'horloge (spec 002 F10, § 4.1).
//! Lot P1, porté du prototype (`feat/proto-departage`) ; consommé par `lab` (scénarios `path` et `jitter`, ADR-0017).
//!
//! Le fil physique intègre par pas naturels (jamais coupés) en restant en avance sur l'horloge de présentation :
//! il produit tant que l'instant simulé est inférieur à l'instant CIBLE que lui donne l'appelant
//! ([`Handle::set_target_tdb_s`], typiquement [`clock_target_tdb_s`] évalué à chaque frame). Chaque pas accepté est
//! COPIÉ dans un anneau de polynômes (capacité bornée en mémoire). Le rendu évalue la sortie dense au temps présenté
//! avec [`Handle::sample_into`], sans jamais influencer l'intégration : l'état du fil après N pas est bit-identique
//! à celui d'un intégrateur libre après N pas (CA-15).
//!
//! Écart au prototype (D5, `crates/lab/tests/static_rules.rs`) : le prototype lisait l'horloge murale dans le fil
//! (`Instant`) pour calculer l'instant cible à partir d'une cadence. Les crates du chemin déterministe ne lisent
//! aucune horloge : la cible est maintenant fournie par l'appelant, qui possède l'horloge (`lab`, `app`, puis
//! `SimClock` de `world` en P4). Le statut `busy_ratio` du prototype (rapport de temps mural) disparaît pour la même
//! raison. Le runner est générique sur [`Integrator`] (ENF-10) : l'appelant construit l'intégrateur.
//!
//! Déterminisme : le contenu de l'anneau ne dépend que des pas ; seul le RYTHME de production dépend de la cible.
//! D6 (FTZ/DAZ à 0) est vérifié au démarrage du fil, et sur chaque fil du pool de forces d'`Ias15` à sa création.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::forces::ForceModel;
use crate::fp_env;
use crate::integrator::{Integrator, step_natural};
use crate::state::{SimError, State};
use crate::step_polynomial::StepPolynomial;

/// Avance du fil physique sur l'horloge de présentation, en secondes de temps mural (voir
/// [`clock_target_tdb_s`]).
pub const LEAD_S: f64 = 0.25;
/// Budget mémoire de l'anneau de polynômes, octets.
const RING_BUDGET_BYTES: usize = 64 << 20;
/// Capacité minimale de l'anneau, en pas.
const RING_MIN_STEPS: usize = 64;
/// Capacité maximale de l'anneau, en pas.
const RING_MAX_STEPS: usize = 8192;
/// Sommeil du fil quand il est en avance suffisante (réveillé plus tôt par un changement de cible ou l'arrêt).
const IDLE_PARK: Duration = Duration::from_millis(1);

/// Instant cible à donner à [`Handle::set_target_tdb_s`] : `epoch + warp * (écoulé + LEAD_S)`. `warp_s_per_s` est la
/// cadence en secondes simulées par seconde murale, `wall_elapsed_s` le temps mural écoulé depuis le démarrage.
pub fn clock_target_tdb_s(epoch_tdb_s: f64, warp_s_per_s: f64, wall_elapsed_s: f64) -> f64 {
    epoch_tdb_s + warp_s_per_s * (wall_elapsed_s + LEAD_S)
}

/// Résultat d'un échantillonnage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sample {
    /// Vrai si l'instant demandé a été borné à la production disponible (trop tôt pour l'anneau ou pas encore
    /// produit).
    pub clamped: bool,
}

/// Statistiques du fil physique.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RunnerStats {
    /// Instant simulé atteint, s TDB.
    pub t_sim_tdb_s: f64,
    /// Pas acceptés.
    pub steps: u64,
    /// Échantillonnages bornés depuis le démarrage.
    pub clamp_count: u64,
}

/// État final rendu par [`Handle::stop`].
#[derive(Debug, Clone)]
pub struct RunnerFinal {
    /// État de l'intégrateur à l'arrêt (instant d'intégration réel).
    pub state: State,
    /// Pas acceptés.
    pub steps: u64,
}

struct Ring {
    polys: VecDeque<StepPolynomial>,
    capacity: usize,
    /// Positions à l'époque de l'état initial (servies avant le premier pas).
    initial_positions: Vec<[f64; 3]>,
    epoch_tdb_s: f64,
    /// Vrai dès qu'un polynôme a été évincé (l'époque n'est plus couverte).
    wrapped: bool,
    /// Tampon des vitesses de `sample_into` (protégé par le même verrou : aucune allocation par échantillon).
    velocity_scratch: Vec<f64>,
}

struct Shared {
    ring: Mutex<Ring>,
    stop: AtomicBool,
    steps: AtomicU64,
    t_sim_bits: AtomicU64,
    target_bits: AtomicU64,
    clamp_count: AtomicU64,
}

/// Poignée du fil physique.
pub struct Handle {
    shared: Arc<Shared>,
    join: Option<JoinHandle<Result<RunnerFinal, SimError>>>,
    bodies: usize,
}

impl std::fmt::Debug for Handle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Handle")
            .field("bodies", &self.bodies)
            .finish_non_exhaustive()
    }
}

fn lock(ring: &Mutex<Ring>) -> MutexGuard<'_, Ring> {
    // Un fil mort pendant qu'il tenait le verrou ne laisse que des polynômes complets (copie puis insertion).
    ring.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Capacité de l'anneau, en pas, pour `bodies` corps (budget mémoire borné).
fn ring_capacity(bodies: usize) -> usize {
    let poly_bytes = 10 * 3 * bodies * std::mem::size_of::<f64>();
    (RING_BUDGET_BYTES / poly_bytes.max(1)).clamp(RING_MIN_STEPS, RING_MAX_STEPS)
}

/// Démarre le fil physique : `integrator` est déplacé sur le fil, vérifié (D6), puis initialisé avec `initial` et
/// `forces`. L'instant cible initial est celui de l'état initial : le fil produit un premier pas (état « prêt »)
/// puis attend la première cible.
///
/// # Errors
/// D6 violé sur le fil physique, état initial ou modèle de forces refusés par `reset`, création du fil impossible.
pub fn start<I: Integrator + 'static>(
    integrator: I,
    initial: State,
    forces: ForceModel,
) -> Result<Handle, SimError> {
    let bodies = initial.bodies.len();
    let shared = Arc::new(Shared {
        ring: Mutex::new(Ring {
            polys: VecDeque::new(),
            capacity: ring_capacity(bodies),
            initial_positions: initial.bodies.iter().map(|b| b.position_m).collect(),
            epoch_tdb_s: initial.t_tdb_s,
            wrapped: false,
            velocity_scratch: vec![0.0; 3 * bodies],
        }),
        stop: AtomicBool::new(false),
        steps: AtomicU64::new(0),
        t_sim_bits: AtomicU64::new(initial.t_tdb_s.to_bits()),
        target_bits: AtomicU64::new(initial.t_tdb_s.to_bits()),
        clamp_count: AtomicU64::new(0),
    });
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), SimError>>();
    let thread_shared = Arc::clone(&shared);
    let join = std::thread::Builder::new()
        .name("pandora-physics".into())
        .spawn(move || physics_thread(&thread_shared, &ready_tx, integrator, &initial, forces))
        .map_err(|e| SimError::Integration(format!("création du fil physique : {e}")))?;
    match ready_rx.recv() {
        Ok(Ok(())) => Ok(Handle {
            shared,
            join: Some(join),
            bodies,
        }),
        Ok(Err(e)) => {
            let _ = join.join();
            Err(e)
        }
        Err(_) => Err(SimError::Integration(
            "le fil physique s'est arrêté pendant son démarrage".into(),
        )),
    }
}

fn physics_thread<I: Integrator>(
    shared: &Shared,
    ready: &Sender<Result<(), SimError>>,
    mut integrator: I,
    initial: &State,
    forces: ForceModel,
) -> Result<RunnerFinal, SimError> {
    // D6 sur ce fil, puis initialisation de l'intégrateur.
    if let Err(e) = fp_env::check().and_then(|()| integrator.reset(initial, forces)) {
        let _ = ready.send(Err(e.clone()));
        return Err(e);
    }
    let _ = ready.send(Ok(()));
    let mut steps = 0_u64;
    let mut scratch = StepPolynomial::zeroed(0);
    while !shared.stop.load(Ordering::Acquire) {
        let target = f64::from_bits(shared.target_bits.load(Ordering::Acquire));
        // Premier pas sans condition : même si la cible vaut l'époque (temps figé), l'état « prêt » (un polynôme
        // publié) est atteint. Ensuite le fil attend que la cible dépasse l'instant simulé.
        if steps > 0 && integrator.time_tdb_s() >= target {
            std::thread::park_timeout(IDLE_PARK);
            continue;
        }
        step_natural(&mut integrator)?;
        steps += 1;
        scratch.clone_from(integrator.step_polynomial());
        {
            let mut ring = lock(&shared.ring);
            let mut slot = if ring.polys.len() >= ring.capacity {
                ring.wrapped = true;
                ring.polys
                    .pop_front()
                    .unwrap_or_else(|| StepPolynomial::zeroed(0))
            } else {
                StepPolynomial::zeroed(0)
            };
            slot.clone_from(&scratch);
            ring.polys.push_back(slot);
        }
        shared.steps.store(steps, Ordering::Release);
        shared
            .t_sim_bits
            .store(integrator.time_tdb_s().to_bits(), Ordering::Release);
    }
    Ok(RunnerFinal {
        state: integrator.state(),
        steps,
    })
}

impl Handle {
    /// Fixe l'instant jusqu'où le fil doit produire (s TDB). Une cible antérieure à l'instant simulé n'annule rien
    /// (le fil attend simplement).
    ///
    /// # Errors
    /// `t_tdb_s` non fini.
    pub fn set_target_tdb_s(&self, t_tdb_s: f64) -> Result<(), SimError> {
        if !t_tdb_s.is_finite() {
            return Err(SimError::Invalid(format!(
                "set_target_tdb_s : cible non finie ({t_tdb_s})"
            )));
        }
        self.shared
            .target_bits
            .store(t_tdb_s.to_bits(), Ordering::Release);
        if let Some(join) = &self.join {
            join.thread().unpark();
        }
        Ok(())
    }

    /// Positions (m) à `t_tdb_s` par sortie dense du pas qui contient l'instant. Un instant trop tôt pour
    /// l'anneau ou pas encore produit est borné (`clamped`) et compté.
    ///
    /// # Errors
    /// `positions_out` de mauvaise taille.
    pub fn sample_into(
        &self,
        t_tdb_s: f64,
        positions_out: &mut [[f64; 3]],
    ) -> Result<Sample, SimError> {
        if positions_out.len() != self.bodies {
            return Err(SimError::Invalid(format!(
                "positions_out doit contenir {} corps",
                self.bodies
            )));
        }
        let mut ring = lock(&self.shared.ring);
        let (Some(first), Some(last)) = (ring.polys.front(), ring.polys.back()) else {
            // Aucun pas produit : l'époque seule est connue.
            positions_out.copy_from_slice(&ring.initial_positions);
            let clamped = t_tdb_s != ring.epoch_tdb_s;
            drop(ring);
            self.count(clamped);
            return Ok(Sample { clamped });
        };
        let (t_min, t_max) = (first.t0_tdb_s, last.t1_tdb_s);
        if t_tdb_s == ring.epoch_tdb_s && !ring.wrapped {
            positions_out.copy_from_slice(&ring.initial_positions);
            return Ok(Sample { clamped: false });
        }
        let clamped = !(t_tdb_s >= t_min && t_tdb_s <= t_max);
        let t = if t_tdb_s.is_nan() {
            t_min
        } else {
            t_tdb_s.clamp(t_min, t_max)
        };
        // Premier polynôme dont la fin atteint t (les t0 successifs sont les t1 précédents).
        let index = ring
            .polys
            .partition_point(|p| p.t1_tdb_s < t)
            .min(ring.polys.len() - 1);
        // Écrit dans le tampon de vitesses du verrou, puis recopie les positions dans la sortie de l'appelant.
        let ring = &mut *ring;
        ring.polys[index].evaluate_into(
            t,
            positions_out.as_flattened_mut(),
            &mut ring.velocity_scratch,
        )?;
        self.count(clamped);
        Ok(Sample { clamped })
    }

    fn count(&self, clamped: bool) {
        if clamped {
            self.shared.clamp_count.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Vrai si le fil physique s'est terminé de lui-même (échec d'intégration) ; `stop` rend alors l'erreur.
    pub fn is_finished(&self) -> bool {
        self.join.as_ref().is_some_and(JoinHandle::is_finished)
    }

    /// Statistiques instantanées.
    pub fn stats(&self) -> RunnerStats {
        RunnerStats {
            t_sim_tdb_s: f64::from_bits(self.shared.t_sim_bits.load(Ordering::Acquire)),
            steps: self.shared.steps.load(Ordering::Acquire),
            clamp_count: self.shared.clamp_count.load(Ordering::Relaxed),
        }
    }

    /// Arrête le fil physique et rend son état final.
    ///
    /// # Errors
    /// Échec d'intégration survenu sur le fil, ou panique du fil.
    pub fn stop(mut self) -> Result<RunnerFinal, SimError> {
        self.shared.stop.store(true, Ordering::Release);
        match self.join.take() {
            Some(join) => {
                join.thread().unpark();
                join.join()
                    .map_err(|_| SimError::Integration("le fil physique a paniqué".into()))?
            }
            None => Err(SimError::Invalid("runner déjà arrêté".into())),
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        if let Some(join) = self.join.take() {
            self.shared.stop.store(true, Ordering::Release);
            join.thread().unpark();
            let _ = join.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_target_is_epoch_plus_warp_times_elapsed_plus_lead() {
        assert_eq!(
            clock_target_tdb_s(100.0, 2.0, 3.0),
            100.0 + 2.0 * (3.0 + LEAD_S)
        );
        assert_eq!(clock_target_tdb_s(100.0, 0.0, 99.0), 100.0, "temps figé");
    }

    #[test]
    fn ring_capacity_is_bounded_by_the_memory_budget() {
        assert_eq!(ring_capacity(14), RING_MAX_STEPS);
        assert_eq!(ring_capacity(1_000_000), RING_MIN_STEPS);
        let mid = ring_capacity(300);
        assert!((RING_MIN_STEPS..=RING_MAX_STEPS).contains(&mid));
        assert!(mid * 10 * 3 * 300 * 8 <= RING_BUDGET_BYTES);
    }
}
