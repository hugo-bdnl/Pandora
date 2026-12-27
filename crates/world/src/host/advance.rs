//! Avance jusqu'à une date (lot A1.3 d'E2.2a, ADR-0033 § 3) : sur le fil de simulation, dans le monde vivant.
//!
//! Une tranche d'au plus `SLICE_MAX_S` par tour de la boucle du fil : les commandes sont lues entre deux tranches
//! (`StopAdvance` et `Shutdown` acceptés, les autres refusées). Horloge figée et vue publiée inchangée jusqu'à la fin.
//! Les pas ne sont pas coupés par la cible : l'état est celui de la vitesse normale, au bit près (CA-217). L'historique
//! reste celui d'ADR-0015 (places bornées, plafond dur) quelle que soit la durée.
//!
//! Au-delà de [`LONG_ADVANCE_THRESHOLD_S`], un événement `long-advance` est soumis avant la première tranche (lot A1.4,
//! `world_suspend.rs`) ; l'arrêt y écrit la date atteinte et réveille les corps. En dessous, tout est suivi et rien
//! n'entre au journal.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use pandora_events::EventKind;
use pandora_model::{EventId, MessageKey};

use super::{
    HostHandle, HostNotice, MAX_PENDING_NOTICES, SLICE_MAX_S, Shared, Worker, lock, notice_key,
    pacing, try_lock,
};
use crate::error::WorldError;
use crate::region::RegionPropagator;
use crate::time::check_sim_range_tdb_s;
use crate::world::World;
use crate::world_suspend::{LONG_ADVANCE_KIND, LONG_ADVANCE_THRESHOLD_S};

/// Clé de la notice d'une avance arrêtée par l'utilisateur (TX-30) ; argument `t_tdb_s` : la date atteinte.
pub const NOTICE_ADVANCE_STOPPED: &str = "world-advance-stopped";
/// Clé de la notice d'une avance longue effacée par un retour arrière (TX-32) ; argument `t_tdb_s` : sa date de fin.
pub const NOTICE_ADVANCE_ERASED: &str = "world-advance-erased";
/// Période minimale entre deux `HostNotice::Progress` : la file des notices est bornée.
const PROGRESS_PERIOD: Duration = Duration::from_millis(100);
/// Durée visée de l'essai à blanc, copie non comprise (ADR-0033 § 3), et tranche quand la région n'a pas de fenêtre.
const DRY_RUN: Duration = Duration::from_millis(100);
/// Attente la plus longue du verrou du monde avant de renoncer à l'estimation.
const LOCK_WAIT: Duration = Duration::from_millis(100);
const DRY_RUN_STEP_S: f64 = 16.0 * 86_400.0;

/// Avance en cours (`HostHandle::advance_status`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdvanceStatus {
    /// Date présentée au moment de la demande.
    pub start_tdb_s: f64,
    pub target_tdb_s: f64,
    /// Date atteinte ; ne recule jamais.
    pub reached_tdb_s: f64,
    /// Temps restant estimé au débit mesuré, s ; `None` avant la première mesure.
    pub remaining_s: Option<f64>,
}

pub(super) struct Advance {
    start_tdb_s: f64,
    target_tdb_s: f64,
    /// Instant du monde au départ : ce qui le précède était déjà calculé et ne compte pas dans le débit.
    computed_from_tdb_s: f64,
    begun: Instant,
    announced: Instant,
    /// Événements appliqués, rapports et ignorés, annoncés à la fin (vue, horloge, puis rapport).
    notices: Vec<HostNotice>,
    /// L'événement `long-advance` de cette avance.
    long: Option<EventId>,
}

impl HostHandle {
    /// Avance en cours, `None` sinon. Sans le verrou du monde.
    pub fn advance_status(&self) -> Option<AdvanceStatus> {
        *lock(&self.shared.advance)
    }

    /// Essai à blanc (ADR-0033 § 3) : attente estimée, en s, d'une avance jusqu'à `t_tdb_s`, au-delà de 100 ans dans le
    /// mode `follow_moons` choisi. Sur un fil à part, sur une
    /// copie détachée des corps, au plus une centaine de millisecondes ; le verrou du monde n'est pris que le temps de la
    /// copie. `None` : pas d'estimation (avance en cours, monde occupé, date hors plage, région sans copie). Ne prévoit ni
    /// passage proche ni système dissous.
    pub fn estimate_advance_s(&self, t_tdb_s: f64, follow_moons: bool) -> Receiver<Option<f64>> {
        let (send, receive) = mpsc::channel();
        let shared = Arc::clone(&self.shared);
        // Même origine du seuil que l'avance elle-même : la date présentée.
        let present_tdb_s = self.present_tdb_s().0;
        // Fil non joint : borné par `DRY_RUN`. S'il ne part pas, l'émetteur est abandonné et le receveur le voit.
        let _ = std::thread::Builder::new()
            .name("pandora-estimate".into())
            .spawn(move || {
                let _ = send.send(dry_run(&shared, t_tdb_s, present_tdb_s, follow_moons));
            });
        receive
    }
}

fn dry_run(
    shared: &Shared,
    target_tdb_s: f64,
    present_tdb_s: f64,
    follow_moons: bool,
) -> Option<f64> {
    if pandora_sim::fp_env::check().is_err() || check_sim_range_tdb_s(target_tdb_s).is_err() {
        return None;
    }
    let (from_tdb_s, mut copies) = detach(shared, target_tdb_s, present_tdb_s, follow_moons)?;
    let span_s = target_tdb_s - from_tdb_s;
    if !span_s.is_finite() {
        return None;
    }
    if span_s <= 0.0 {
        return Some(0.0);
    }
    // Un bloc de masses-tests par tranche (la fenêtre gardée en compte trois).
    let step_s = copies
        .iter()
        .filter_map(|p| p.sweep_window_s())
        .reduce(f64::min)
        .map_or(DRY_RUN_STEP_S, |w| w / 3.0);
    // Mesuré après la copie : l'attente du verrou n'entre ni dans le budget ni dans le débit.
    let begun = Instant::now();
    let (mut t_tdb_s, mut blocks) = (from_tdb_s, 0_u32);
    loop {
        t_tdb_s += step_s;
        blocks += 1;
        copies
            .iter_mut()
            .try_for_each(|p| p.advance_to(t_tdb_s).map(drop))
            .ok()?;
        // Arrêt quand un bloc de plus dépasserait la durée visée.
        if begun.elapsed() + begun.elapsed() / blocks >= DRY_RUN {
            let rate = (t_tdb_s - from_tdb_s) / begun.elapsed().as_secs_f64();
            return Some(span_s / rate);
        }
    }
}

/// Copie détachée du monde, `None` si une avance est en cours ou si le verrou n'est pas obtenu en `LOCK_WAIT`.
fn detach(
    shared: &Shared,
    target_tdb_s: f64,
    present_tdb_s: f64,
    follow_moons: bool,
) -> Option<(f64, Vec<Box<dyn RegionPropagator>>)> {
    let asked = Instant::now();
    // Comme la présentation : le fil de simulation laisse la main après sa tranche.
    shared.presenter_waiting.store(true, Ordering::Release);
    let world = loop {
        match try_lock(&shared.world) {
            None if asked.elapsed() < LOCK_WAIT => std::thread::yield_now(),
            world => break world,
        }
    };
    shared.presenter_waiting.store(false, Ordering::Release);
    let world = world?;
    // Lu sous le verrou du monde : aucune tranche ne peut avoir précédé sans que l'avance soit visible.
    if lock(&shared.advance).is_some() {
        return None;
    }
    let (from_tdb_s, mut copies) = world.detached_propagators()?;
    // Une avance longue ne suit pas tout : les copies sont suspendues comme le monde le sera.
    if target_tdb_s - present_tdb_s > LONG_ADVANCE_THRESHOLD_S {
        world.suspend_copies(&mut copies, follow_moons).ok()?;
    }
    Some((from_tdb_s, copies))
}

impl Worker {
    /// `AdvanceTo` : refusé hors de la plage de simulation ou à une date qui n'est pas après la date présentée.
    pub(super) fn start_advance(&mut self, target_tdb_s: f64, follow_moons: bool) {
        if let Err(e) = check_sim_range_tdb_s(target_tdb_s) {
            self.reject(&e);
            return;
        }
        let wall_s = self.wall_s();
        let start_tdb_s = self.clock.bounded_target_tdb_s(wall_s).0;
        if target_tdb_s <= start_tdb_s {
            self.reject(&WorldError::AdvanceNotFuture {
                t_tdb_s: target_tdb_s,
                present_tdb_s: start_tdb_s,
            });
            return;
        }
        let (computed_from_tdb_s, long) = {
            let mut world = lock(&self.shared.world);
            let from_tdb_s = world.time_tdb_s();
            let long = (target_tdb_s - start_tdb_s > LONG_ADVANCE_THRESHOLD_S).then(|| {
                world.submit(
                    EventKind(LONG_ADVANCE_KIND.to_owned()),
                    from_tdb_s,
                    serde_json::json!({ "until_tdb_s": target_tdb_s, "follow_moons": follow_moons }),
                )
            });
            match long.transpose() {
                Ok(long) => (from_tdb_s, long),
                Err(e) => {
                    drop(world);
                    self.reject(&e);
                    return;
                }
            }
        };
        self.set_clock(self.clock.paused(wall_s, true));
        *lock(&self.shared.advance) = Some(AdvanceStatus {
            start_tdb_s,
            target_tdb_s,
            reached_tdb_s: start_tdb_s,
            remaining_s: None,
        });
        self.advance = Some(Advance {
            start_tdb_s,
            target_tdb_s,
            computed_from_tdb_s,
            begun: Instant::now(),
            announced: Instant::now(),
            notices: Vec::new(),
            long,
        });
        self.push(HostNotice::Progress {
            replay_fraction: 0.0,
        });
    }

    /// Une tranche de l'avance en cours.
    pub(super) fn advance_step(&mut self) {
        let Some(mut advance) = self.advance.take() else {
            return;
        };
        let shared = Arc::clone(&self.shared);
        let mut world = lock(&shared.world);
        let from_tdb_s = world.time_tdb_s();
        if from_tdb_s < advance.target_tdb_s {
            let begun = Instant::now();
            match world.advance_to(advance.target_tdb_s.min(from_tdb_s + SLICE_MAX_S)) {
                Ok(report) => {
                    world.account_compute(begun.elapsed().as_secs_f64());
                    let kept = &mut advance.notices;
                    kept.extend(report.applied.into_iter().map(HostNotice::EventApplied));
                    kept.extend(
                        report
                            .reports
                            .into_iter()
                            .map(|(id, r)| HostNotice::Report(id, r)),
                    );
                    kept.extend(report.skipped.into_iter().map(|(event, reason)| {
                        HostNotice::EventSkipped {
                            event,
                            key: MessageKey::from_static(reason.key),
                            args: reason.args,
                        }
                    }));
                    let excess = kept.len().saturating_sub(MAX_PENDING_NOTICES);
                    kept.drain(..excess);
                }
                Err(e) => {
                    // Le monde est revenu à l'état d'avant la tranche : l'avance s'arrête là, production coupée.
                    self.halted = true;
                    // Aucun état suspendu ne reste affiché.
                    let woken = advance
                        .long
                        .map_or(Ok(()), |id| world.stop_long_advance(id).map(drop));
                    drop(world);
                    self.finish_advance(advance, false);
                    if let Err(woken) = woken {
                        self.reject(&woken);
                    }
                    // En dernier : la file bornée évince les plus anciennes, l'erreur doit arriver à l'utilisateur.
                    let (key, args) = notice_key(&e);
                    self.push(HostNotice::Fatal { key, args });
                    return;
                }
            }
        }
        let reached_tdb_s = world.time_tdb_s();
        drop(world);
        if reached_tdb_s >= advance.target_tdb_s {
            self.finish_advance(advance, false);
            return;
        }
        let done_s = reached_tdb_s - advance.computed_from_tdb_s;
        let remaining_s = (done_s > 0.0).then(|| {
            advance.begun.elapsed().as_secs_f64() * (advance.target_tdb_s - reached_tdb_s) / done_s
        });
        let reached_tdb_s = reached_tdb_s.max(advance.start_tdb_s);
        *lock(&self.shared.advance) = Some(AdvanceStatus {
            start_tdb_s: advance.start_tdb_s,
            target_tdb_s: advance.target_tdb_s,
            reached_tdb_s,
            remaining_s,
        });
        if advance.announced.elapsed() >= PROGRESS_PERIOD {
            advance.announced = Instant::now();
            self.push(HostNotice::Progress {
                replay_fraction: (reached_tdb_s - advance.start_tdb_s)
                    / (advance.target_tdb_s - advance.start_tdb_s),
            });
        }
        self.advance = Some(advance);
        if self.shared.presenter_waiting.load(Ordering::Acquire) {
            std::thread::sleep(super::YIELD_TO_PRESENTER);
        }
    }

    /// `StopAdvance` : sans avance en cours, sans effet.
    pub(super) fn stop_advance(&mut self) {
        if let Some(mut advance) = self.advance.take() {
            if let Some(id) = advance.long {
                let shared = Arc::clone(&self.shared);
                let stopped = lock(&shared.world).stop_long_advance(id);
                match stopped {
                    // Annoncé par `finish_advance`, après l'horloge et la vue (ADR-0033, amendement 2).
                    Ok(report) => advance.notices.extend(super::report_notices(&report)),
                    Err(e) => {
                        self.halted = true;
                        self.reject(&e);
                    }
                }
            }
            self.finish_advance(advance, true);
        }
    }

    /// Arrivée ou arrêt : horloge en pause à la date atteinte, vue, puis rapport ; `Progress` 1,0 clôt toujours. L'horloge
    /// d'abord : l'ancienne vue sert son dernier instant sans notice à une date qui la dépasse, alors que la nouvelle ne
    /// contient plus forcément l'ancienne date.
    fn finish_advance(&mut self, advance: Advance, stopped: bool) {
        let shared = Arc::clone(&self.shared);
        let world = lock(&shared.world);
        let reached_tdb_s = reached(&world, &advance);
        let wall_s = self.wall_s();
        self.set_clock(
            self.clock
                .paused(wall_s, true)
                .jumped_to(wall_s, reached_tdb_s),
        );
        self.refresh(&world);
        self.publish_events(&world);
        drop(world);
        self.settle(pacing::Change::Timeline);
        *lock(&self.shared.advance) = None;
        advance.notices.into_iter().for_each(|n| self.push(n));
        self.push(HostNotice::Progress {
            replay_fraction: 1.0,
        });
        if stopped {
            self.push(HostNotice::Notice {
                key: MessageKey::from_static(NOTICE_ADVANCE_STOPPED),
                args: vec![("t_tdb_s".to_owned(), format!("{reached_tdb_s:e}"))],
            });
        }
    }
}

/// Date de la partie à la fin : la cible à l'arrivée (le monde, en avance sur la date présentée, peut l'avoir dépassée),
/// sinon l'instant du monde.
fn reached(world: &World, advance: &Advance) -> f64 {
    world
        .time_tdb_s()
        .max(advance.start_tdb_s)
        .min(advance.target_tdb_s)
}
