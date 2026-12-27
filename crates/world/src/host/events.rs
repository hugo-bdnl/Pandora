//! Commandes d'événement de l'hôte (lot P5d, S4) : `Submit`, `SubmitNow`, `Cancel` (ADR-0021 point 10, ADR-0022 point 5).
//!
//! Un changement du passé passe par les variantes à rappel du monde : le rejeu avance par tranches, et après chaque
//! tranche le rappel mesure sa durée (seule lecture de l'heure murale, exemption D5 du module parent), annonce la
//! progression et teste l'arrêt. Pendant le rejeu l'horloge de simulation est figée à la date présentée ; elle repart à
//! l'heure murale de la fin, avec le facteur et la pause d'avant (comme `Rewind`).

use std::sync::atomic::Ordering;
use std::time::Instant;

use pandora_events::{EventKey, EventKind, EventOrigin};
use pandora_model::{EventId, MessageKey};

use super::{HostNotice, Worker, lock, notice_key};
use crate::error::WorldError;
use crate::event_status::{EventStatus, ReplaySlice};
use crate::world::{AdvanceReport, World};
use crate::world_suspend::LONG_ADVANCE_KIND;

/// Clé de refus : un événement dont l'époque précède la date présentée changerait un passé déjà montré.
const REJECT_BEFORE_PRESENT: &str = "world-event-before-present";

/// Ce que l'opération du monde reçoit pour rendre compte de chaque tranche de rejeu.
type SliceCallback<'a> = &'a mut dyn FnMut(f64) -> ReplaySlice;

impl Worker {
    /// `Submit` : refus avant la date présentée, sinon ajout seul ou rejeu selon l'instant du monde.
    pub(super) fn submit(&mut self, kind: EventKind, epoch_tdb_s: f64, payload: serde_json::Value) {
        let shared = std::sync::Arc::clone(&self.shared);
        let mut world = lock(&shared.world);
        let present_tdb_s = self.presented_tdb_s();
        if epoch_tdb_s < present_tdb_s {
            self.push(HostNotice::Rejected {
                key: MessageKey::from_static(REJECT_BEFORE_PRESENT),
                args: vec![
                    ("epoch_tdb_s".to_owned(), format!("{epoch_tdb_s:e}")),
                    ("present_tdb_s".to_owned(), format!("{present_tdb_s:e}")),
                ],
            });
            return;
        }
        self.submit_at(&mut world, present_tdb_s, kind, epoch_tdb_s, payload);
    }

    /// `SubmitNow` : `t_e` = instant du monde en marche, date présentée en pause (ADR-0022 point 5).
    pub(super) fn submit_now(&mut self, kind: EventKind, payload: serde_json::Value) {
        let shared = std::sync::Arc::clone(&self.shared);
        let mut world = lock(&shared.world);
        // Une seule lecture de la date présentée : celle du choix de `t_e` est aussi celle où l'horloge est figée.
        let present_tdb_s = self.presented_tdb_s();
        let t_e = if self.clock.is_paused() {
            present_tdb_s
        } else {
            world.time_tdb_s()
        };
        self.submit_at(&mut world, present_tdb_s, kind, t_e, payload);
    }

    /// `Cancel` : un événement pas encore appliqué est retiré sans rejeu ; un événement traité passe par le rejeu.
    pub(super) fn cancel(&mut self, id: EventId) {
        let shared = std::sync::Arc::clone(&self.shared);
        let mut world = lock(&shared.world);
        // Annuler une avance longue appliquée, c'est revenir à son départ (CA-222) : horloge comprise, TX-32 compris.
        let departure_tdb_s = world
            .event_log()
            .get(id)
            .filter(|e| {
                e.origin == EventOrigin::User
                    && e.kind.0 == LONG_ADVANCE_KIND
                    && world.event_status(id) == Some(EventStatus::Applied)
                    // Antérieure au chargement : le monde refuse l'annulation (D82).
                    && world.history_until().is_none_or(|until| EventKey::from(*e) > until)
            })
            .map(|e| e.epoch_tdb_s);
        if let Some(t_tdb_s) = departure_tdb_s {
            drop(world);
            self.rewind(t_tdb_s);
            return;
        }
        let present_tdb_s = self.presented_tdb_s();
        let replays = world.event_log().get(id).is_some_and(|e| {
            e.origin == EventOrigin::User
                && world
                    .applied_cursor()
                    .is_some_and(|applied| EventKey::from(e) <= applied)
        });
        self.run_event_op(&mut world, present_tdb_s, replays, |w, progress| {
            w.cancel_with_progress(id, progress)
        });
    }

    fn submit_at(
        &mut self,
        world: &mut World,
        present_tdb_s: f64,
        kind: EventKind,
        epoch_tdb_s: f64,
        payload: serde_json::Value,
    ) {
        let replays = epoch_tdb_s < world.time_tdb_s();
        self.run_event_op(world, present_tdb_s, replays, |w, progress| {
            w.submit_with_progress(kind, epoch_tdb_s, payload, progress)
                .map(|(_, report)| report)
        });
    }

    /// Date présentée maintenant, d'après l'horloge de l'hôte. Lue une seule fois par commande (ADR-0021 point 5).
    fn presented_tdb_s(&self) -> f64 {
        self.clock.bounded_target_tdb_s(self.wall_s()).0
    }

    /// Exécute `op` ; si `replays`, l'horloge est figée à `present_tdb_s` (date présentée lue une fois par l'appelant),
    /// la progression annoncée (0, fractions, 1 toujours clos) et l'arrêt testé entre deux tranches. Une opération qui ne rejoue rien ne touche ni l'horloge ni
    /// la progression. Succès : rapport annoncé, horloge ramenée au premier instant lisible si l'anneau a été vidé
    /// (saut de 32 j au plus, ADR-0022 « Effets »). Échec : refus annoncé, monde et journal d'avant.
    fn run_event_op(
        &mut self,
        world: &mut World,
        present_tdb_s: f64,
        replays: bool,
        op: impl FnOnce(&mut World, SliceCallback<'_>) -> Result<AdvanceReport, WorldError>,
    ) {
        let shared = std::sync::Arc::clone(&self.shared);
        let before = self.clock;
        let begun = Instant::now();
        if replays {
            let wall_s = self.wall_s();
            self.set_clock(before.jumped_to(wall_s, present_tdb_s).paused(wall_s, true));
            self.push(HostNotice::Progress {
                replay_fraction: 0.0,
            });
        }
        let mut slice_begun = begun;
        let result = op(world, &mut |fraction| {
            let compute_s = slice_begun.elapsed().as_secs_f64();
            slice_begun = Instant::now();
            if fraction > 0.0 && fraction < 1.0 {
                super::push_shared(
                    &shared,
                    HostNotice::Progress {
                        replay_fraction: fraction,
                    },
                );
            }
            ReplaySlice {
                compute_s,
                stop: shared.stop.load(Ordering::Acquire),
            }
        });
        // L'horloge est relevée AVANT toute publication : une image prise entre la vue d'après l'événement et une
        // horloge encore derrière son premier instant lisible montrerait l'instant du monde, puis reculerait.
        if replays {
            self.resume_clock(before, world, present_tdb_s);
        }
        match result {
            Ok(report) => self.finish_ok(world, replays, &report, begun),
            Err(e) => {
                let (key, args) = notice_key(&e);
                self.push(HostNotice::Rejected { key, args });
            }
        }
        if replays {
            self.push(HostNotice::Progress {
                replay_fraction: 1.0,
            });
        }
    }

    fn finish_ok(
        &mut self,
        world: &mut World,
        replays: bool,
        report: &AdvanceReport,
        begun: Instant,
    ) {
        if replays {
            world.record_replay_wall_s(begun.elapsed().as_secs_f64());
        }
        // La vue avant la notice qui la décrit.
        if replays {
            self.refresh(world);
        }
        self.announce(report);
    }

    /// Reprise à l'heure murale de la fin : date présentée d'avant, relevée au premier instant lisible du monde si un
    /// événement massif a vidé l'anneau derrière elle. Elle reste tenue sur cet instant jusqu'au réglage de fin de
    /// commande (`Worker::settle`).
    fn resume_clock(&mut self, before: crate::time::SimClock, world: &World, present_tdb_s: f64) {
        let resume_tdb_s = match world.earliest_readable_tdb_s() {
            Some(earliest) if present_tdb_s < earliest => earliest,
            _ => present_tdb_s,
        };
        let wall_s = self.wall_s();
        let resumed = before.jumped_to(wall_s, resume_tdb_s);
        self.set_clock(resumed.paced(wall_s, 0.0, resume_tdb_s, resumed.actual_warp_s_per_s()));
        self.halted = false;
    }
}
