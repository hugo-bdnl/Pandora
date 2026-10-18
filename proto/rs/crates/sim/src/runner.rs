//! `sim::runner` : fil physique, anneau de polynômes des pas acceptés, bornage d'horloge (spec 002 F10, § 4.1).
//!
//! Le fil physique intègre par pas naturels (jamais coupés : `step_to` n'est jamais appelé par l'horloge) en
//! restant en avance sur l'horloge de présentation : il produit tant que `t_sim < t0 + warp * (écoulé + LEAD_S)`.
//! Chaque pas accepté est COPIÉ dans un anneau de polynômes (capacité bornée en mémoire). Le rendu évalue la sortie
//! dense au temps présenté avec [`Handle::sample_into`], sans jamais influencer l'intégration : l'état du fil
//! après N pas est bit-identique à celui d'un `Ias15` libre après N pas (CA-15).
//!
//! Déterminisme : le contenu de l'anneau ne dépend que des pas ; seul le RYTHME de production dépend de l'horloge
//! murale. D6 (FTZ/DAZ à 0) est vérifié au démarrage du fil, et sur chaque fil du pool de forces.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::constants::JULIAN_YEAR_S;
use crate::fp_env;
use crate::ias15::{Ias15, Ias15Config};
use crate::scene::{Scene, SimError, State};
use crate::step_polynomial::StepPolynomial;

/// Avance du fil physique sur l'horloge de présentation, en secondes de temps mural.
pub const LEAD_S: f64 = 0.25;
/// Budget mémoire de l'anneau de polynômes, octets.
const RING_BUDGET_BYTES: usize = 64 << 20;
/// Capacité minimale de l'anneau, en pas.
const RING_MIN_STEPS: usize = 64;
/// Capacité maximale de l'anneau, en pas.
const RING_MAX_STEPS: usize = 8192;
/// Sommeil du fil quand il est en avance suffisante.
const IDLE_PARK: Duration = Duration::from_millis(1);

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
    pub t_sim: f64,
    /// Pas acceptés.
    pub steps: u64,
    /// Échantillonnages bornés depuis le démarrage.
    pub clamp_count: u64,
    /// Fraction du temps mural passée à intégrer (0 à 1).
    pub busy_ratio: f64,
}

/// État final rendu par [`Handle::stop`].
#[derive(Debug, Clone)]
pub struct RunnerFinal {
    /// État de l'intégrateur à l'arrêt (instant d'intégration réel).
    pub state: State,
    /// Pas acceptés.
    pub steps: u64,
    /// Fils réellement utilisés par le noyau de forces (pas seulement demandés).
    pub threads: usize,
}

struct Ring {
    polys: VecDeque<StepPolynomial>,
    capacity: usize,
    /// Positions à l'époque de la scène (servies avant le premier pas).
    initial_positions: Vec<[f64; 3]>,
    epoch_tdb_s: f64,
    /// Vrai dès qu'un polynôme a été évincé (l'époque n'est plus couverte).
    wrapped: bool,
}

struct Shared {
    ring: Mutex<Ring>,
    stop: AtomicBool,
    steps: AtomicU64,
    t_sim_bits: AtomicU64,
    clamp_count: AtomicU64,
    busy_ns: AtomicU64,
    started: Instant,
}

/// Poignée du fil physique.
pub struct Handle {
    shared: Arc<Shared>,
    join: Option<JoinHandle<Result<RunnerFinal, SimError>>>,
    bodies: usize,
    threads: usize,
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

/// Démarre le fil physique.
///
/// # Errors
/// Cadence invalide, configuration ou scène invalide, D6 violé sur le fil physique.
pub fn start(scene: Scene, config: Ias15Config, warp_years_per_s: f64) -> Result<Handle, SimError> {
    if !(warp_years_per_s.is_finite() && warp_years_per_s >= 0.0) {
        return Err(SimError::Invalid(format!(
            "warp_years_per_s doit être fini et >= 0 (0 = temps figé), reçu {warp_years_per_s}"
        )));
    }
    let bodies = scene.bodies.len();
    let poly_bytes = 10 * 3 * bodies * std::mem::size_of::<f64>();
    let capacity = (RING_BUDGET_BYTES / poly_bytes.max(1)).clamp(RING_MIN_STEPS, RING_MAX_STEPS);
    let initial = scene.initial_state();
    let shared = Arc::new(Shared {
        ring: Mutex::new(Ring {
            polys: VecDeque::with_capacity(capacity),
            capacity,
            initial_positions: initial.bodies.iter().map(|b| b.position_m).collect(),
            epoch_tdb_s: scene.epoch_tdb_s,
            wrapped: false,
        }),
        stop: AtomicBool::new(false),
        steps: AtomicU64::new(0),
        t_sim_bits: AtomicU64::new(scene.epoch_tdb_s.to_bits()),
        clamp_count: AtomicU64::new(0),
        busy_ns: AtomicU64::new(0),
        started: Instant::now(),
    });
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<usize, SimError>>();
    let thread_shared = Arc::clone(&shared);
    let join = std::thread::Builder::new()
        .name("pandora-physics".into())
        .spawn(move || {
            physics_thread(
                &thread_shared,
                &ready_tx,
                &initial,
                config,
                warp_years_per_s,
            )
        })
        .map_err(|e| SimError::Integration(format!("création du fil physique : {e}")))?;
    match ready_rx.recv() {
        Ok(Ok(threads)) => Ok(Handle {
            shared,
            join: Some(join),
            bodies,
            threads,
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

fn physics_thread(
    shared: &Shared,
    ready: &Sender<Result<usize, SimError>>,
    initial: &State,
    config: Ias15Config,
    warp_years_per_s: f64,
) -> Result<RunnerFinal, SimError> {
    // D6 sur ce fil, puis création de l'intégrateur (qui le vérifie sur les fils du pool de forces).
    let setup = fp_env::check().and_then(|()| {
        let mut it = Ias15::new(config)?;
        it.reset(initial)?;
        Ok(it)
    });
    let mut it = match setup {
        Ok(it) => {
            let _ = ready.send(Ok(it.effective_threads()));
            it
        }
        Err(e) => {
            let _ = ready.send(Err(SimError::Integration(e.to_string())));
            return Err(e);
        }
    };
    let warp_s_per_s = warp_years_per_s * JULIAN_YEAR_S;
    let mut scratch = StepPolynomial::zeroed(0);
    while !shared.stop.load(Ordering::Acquire) {
        let elapsed = shared.started.elapsed().as_secs_f64();
        let target = initial.t_tdb_s + warp_s_per_s * (elapsed + LEAD_S);
        // Premier pas sans condition : même si la cible arrondie vaut l'époque (warp minuscule ou nul), l'état
        // « prêt » (un polynôme publié) est atteint. shortcut: le warp 0 produit ce seul pas puis attend.
        if it.accepted_step_count()? > 0 && it.time_tdb_s()? >= target {
            std::thread::park_timeout(IDLE_PARK);
            continue;
        }
        let busy = Instant::now();
        it.step()?;
        it.copy_step_polynomial_into(&mut scratch)?;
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
        shared
            .steps
            .store(it.accepted_step_count()?, Ordering::Release);
        shared
            .t_sim_bits
            .store(it.time_tdb_s()?.to_bits(), Ordering::Release);
        let spent = u64::try_from(busy.elapsed().as_nanos()).unwrap_or(u64::MAX);
        shared.busy_ns.fetch_add(spent, Ordering::Relaxed);
    }
    Ok(RunnerFinal {
        state: it.state()?,
        steps: it.accepted_step_count()?,
        threads: it.effective_threads(),
    })
}

impl Handle {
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
        let mut velocities = vec![[0.0; 3]; self.bodies];
        let ring = lock(&self.shared.ring);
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
        ring.polys[index].evaluate_into(
            t,
            positions_out.as_flattened_mut(),
            velocities.as_flattened_mut(),
        )?;
        drop(ring);
        self.count(clamped);
        Ok(Sample { clamped })
    }

    fn count(&self, clamped: bool) {
        if clamped {
            self.shared.clamp_count.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Fils réellement obtenus par le noyau de forces.
    pub fn threads(&self) -> usize {
        self.threads
    }

    /// Vrai si le fil physique s'est terminé de lui-même (échec d'intégration) ; `stop` rend alors l'erreur.
    pub fn is_finished(&self) -> bool {
        self.join.as_ref().is_some_and(JoinHandle::is_finished)
    }

    /// Statistiques instantanées.
    pub fn stats(&self) -> RunnerStats {
        let elapsed = self.shared.started.elapsed().as_secs_f64();
        let busy = self.shared.busy_ns.load(Ordering::Relaxed) as f64 * 1e-9;
        RunnerStats {
            t_sim: f64::from_bits(self.shared.t_sim_bits.load(Ordering::Acquire)),
            steps: self.shared.steps.load(Ordering::Acquire),
            clamp_count: self.shared.clamp_count.load(Ordering::Relaxed),
            busy_ratio: if elapsed > 0.0 {
                (busy / elapsed).min(1.0)
            } else {
                0.0
            },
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
    use crate::scene::parse_scene;

    const SCENE: &str = r#"{"formatVersion":1,"name":"mini","epochTdbS":1000,"primaryIndex":0,"bodies":[
        {"id":"sun","name":"Sun","gmM3PerS2":1.32712440041279e20,"radiusM":7e8,"positionM":[0,0,0],"velocityMPerS":[0,0,0]},
        {"id":"earth","name":"Earth","gmM3PerS2":3.986004418e14,"radiusM":6.4e6,"positionM":[1.495978707e11,0,0],"velocityMPerS":[0,29784.7,0]}]}"#;

    fn scene() -> Scene {
        parse_scene(SCENE).expect("scène de test")
    }

    #[test]
    fn runner_rejects_an_invalid_pace_and_a_wrong_output_size() {
        for warp in [-1.0, f64::NAN, f64::INFINITY] {
            assert!(start(scene(), Ias15Config::default(), warp).is_err());
        }
        let handle = start(scene(), Ias15Config::default(), 1.0).expect("démarrage");
        assert!(handle.sample_into(1000.0, &mut [[0.0; 3]; 3]).is_err());
        handle.stop().expect("arrêt");
    }

    #[test]
    fn runner_serves_the_epoch_and_clamps_the_future() {
        let handle = start(scene(), Ias15Config::default(), 1e-9).expect("démarrage");
        let mut p = [[0.0; 3]; 2];
        handle.sample_into(1000.0, &mut p).expect("époque");
        assert_eq!(p[1], [1.495978707e11, 0.0, 0.0]);
        let far = handle.sample_into(1.0e12, &mut p).expect("futur");
        assert!(far.clamped);
        assert!(handle.stats().clamp_count >= 1);
    }

    fn wait_steps(handle: &Handle, n: u64) {
        let t = Instant::now();
        while handle.stats().steps < n {
            assert!(
                t.elapsed() < Duration::from_secs(20),
                "{:?}",
                handle.stats()
            );
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn runner_frozen_time_is_accepted_and_makes_exactly_one_first_step() {
        let handle = start(scene(), Ias15Config::default(), 0.0).expect("warp 0 accepté");
        wait_steps(&handle, 1);
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(handle.stats().steps, 1);
        assert_eq!(handle.stop().expect("arrêt").steps, 1);
    }

    #[test]
    fn runner_tiny_warp_still_makes_the_first_step_unconditionally() {
        // 1e-30 an/s : la cible arrondie vaut l'époque ; sans premier pas inconditionnel rien n'est jamais produit.
        let handle = start(scene(), Ias15Config::default(), 1e-30).expect("démarrage");
        wait_steps(&handle, 1);
        assert!(handle.stats().t_sim > 1000.0);
        handle.stop().expect("arrêt");
    }

    #[test]
    fn runner_refuses_a_nan_step_and_publishes_nothing() {
        let text = SCENE.replace("[1.495978707e11,0,0]", "[0,0,0]");
        let handle = start(
            parse_scene(&text).expect("scène"),
            Ias15Config::default(),
            1.0,
        )
        .expect("démarrage");
        let t = Instant::now();
        while !handle.is_finished() {
            assert!(t.elapsed() < Duration::from_secs(20));
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(handle.stats().steps, 0);
        let mut p = [[0.0; 3]; 2];
        handle.sample_into(1000.0, &mut p).expect("époque");
        assert!(p.iter().flatten().all(|v| v.is_finite()));
        assert!(handle.stop().is_err());
    }

    #[test]
    fn runner_reports_the_threads_actually_obtained() {
        for asked in [1, 3] {
            let config = Ias15Config {
                kernel: crate::ias15::ForceKernel::PerTarget,
                threads: asked,
                ..Ias15Config::default()
            };
            let handle = start(scene(), config, 1.0).expect("démarrage");
            assert_eq!(handle.threads(), asked);
            assert_eq!(handle.stop().expect("arrêt").threads, asked);
        }
    }
}
