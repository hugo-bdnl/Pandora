//! Branchement de « Avancer… » au produit (lot A1.5) : attente estimée sans bloquer l'image, avance en cours, et dates
//! de l'avance ajoutées au refus TX-31 pour ses deux boutons.

use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use pandora_events::EventLog;
use pandora_i18n::keys::world as world_keys;
use pandora_ui::panels::notices::{INSIDE_START_ARG, INSIDE_TARGET_ARG};
use pandora_ui::{AdvanceFeed, AdvanceProgress, Estimates, HostNoticeView, Wait};
use pandora_world::{HostHandle, HostNotice, LONG_ADVANCE_KIND};

/// Entre deux estimations d'une même arrivée quand la date présentée change.
const REFRESH: Duration = Duration::from_secs(1);
/// Après un « pas d'estimation » (monde occupé) : nouveaux essais, leur espacement.
const RETRIES: u8 = 3;
const RETRY_AFTER: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct AdvanceHost {
    estimates: Option<Estimates>,
    /// Estimation demandée, pas encore reçue : lunes suivies ou non. Une seule à la fois, elles se gêneraient.
    pending: Option<(bool, Receiver<Option<f64>>)>,
    /// Estimation à demander, pas avant l'instant donné.
    queued: Option<(bool, Instant)>,
    retries: u8,
    /// Date présentée et instant de la dernière série demandée.
    asked: Option<(f64, Instant)>,
    /// Date du retour arrière envoyé à l'hôte, jusqu'à sa première réponse.
    rewound_tdb_s: Option<f64>,
}

impl AdvanceHost {
    pub fn note_rewind(&mut self, t_tdb_s: f64) {
        self.rewound_tdb_s = Some(t_tdb_s);
    }

    /// Une image : `target` est la date du formulaire ouvert, `present_tdb_s` la date affichée.
    pub fn feed(
        &mut self,
        host: &HostHandle,
        target: Option<f64>,
        present_tdb_s: f64,
    ) -> AdvanceFeed {
        self.estimate(target, present_tdb_s, Instant::now(), |t, follow| {
            host.estimate_advance_s(t, follow)
        });
        AdvanceFeed {
            progress: host.advance_status().map(|s| AdvanceProgress {
                reached_tdb_s: s.reached_tdb_s,
                remaining_s: s.remaining_s,
            }),
            estimates: self.estimates,
            departure_tdb_s: target.and_then(|_| departure(host, present_tdb_s)),
        }
    }

    fn estimate(
        &mut self,
        target: Option<f64>,
        present_tdb_s: f64,
        now: Instant,
        ask: impl Fn(f64, bool) -> Receiver<Option<f64>>,
    ) {
        let Some(target) = target else {
            (self.estimates, self.pending, self.queued) = (None, None, None);
            return;
        };
        let same = |e: &Estimates| e.target_tdb_s.to_bits() == target.to_bits();
        let new_target = !self.estimates.as_ref().is_some_and(same);
        // La date présentée a bougé : refaire, au plus une fois par `REFRESH` ; l'ancienne valeur reste affichée.
        let moved = self.pending.is_none()
            && self.queued.is_none()
            && self.asked.is_some_and(|(present, at)| {
                present.to_bits() != present_tdb_s.to_bits()
                    && now.saturating_duration_since(at) >= REFRESH
            });
        if new_target {
            self.estimates = Some(Estimates {
                target_tdb_s: target,
                kept: Wait::Pending,
                followed: Wait::Pending,
            });
        }
        if new_target || moved {
            (self.pending, self.queued, self.retries) = (None, Some((false, now)), 0);
            self.asked = Some((present_tdb_s, now));
        }
        self.collect(now);
        if let Some((follow, not_before)) = self.queued
            && now >= not_before
        {
            (self.pending, self.queued) = (Some((follow, ask(target, follow))), None);
        }
    }

    /// Réponse arrivée : la garder, ou réessayer après un « pas d'estimation ».
    fn collect(&mut self, now: Instant) {
        let Some((follow, receiver)) = &self.pending else {
            return;
        };
        let answer = match receiver.try_recv() {
            Err(TryRecvError::Empty) => return,
            Ok(s) => s.filter(|s| s.is_finite() && *s >= 0.0),
            Err(TryRecvError::Disconnected) => None,
        };
        let follow = *follow;
        self.pending = None;
        if answer.is_none() && self.retries < RETRIES {
            self.retries += 1;
            self.queued = Some((follow, now + RETRY_AFTER));
            return;
        }
        let wait = answer.map_or(Wait::Unknown, Wait::Known);
        if let Some(e) = &mut self.estimates {
            if follow {
                e.followed = wait;
            } else {
                e.kept = wait;
            }
        }
        self.retries = 0;
        self.queued = (!follow).then_some((true, now));
    }

    /// Une notice de l'hôte et son message de bandeau. TX-31 ne porte pas d'argument : le départ de l'avance qui
    /// contient la date refusée est lu au journal. La date demandée ne vaut que pour la première réponse.
    pub fn receive(
        &mut self,
        notice: &HostNotice,
        view: Option<HostNoticeView>,
        log: &EventLog,
    ) -> Option<HostNoticeView> {
        let view = view.map(|v| self.annotate(v, log));
        if matches!(
            notice,
            HostNotice::Rejected { .. } | HostNotice::Progress { .. }
        ) {
            self.rewound_tdb_s = None;
        }
        view
    }

    fn annotate(&self, view: HostNoticeView, log: &EventLog) -> HostNoticeView {
        let Some(t) = self
            .rewound_tdb_s
            .filter(|_| view.key.0 == world_keys::ADVANCE_INSIDE)
        else {
            return view;
        };
        let inside = log.iter().find(|e| {
            e.kind.0 == LONG_ADVANCE_KIND
                && e.epoch_tdb_s < t
                && e.payload
                    .get("until_tdb_s")
                    .and_then(serde_json::Value::as_f64)
                    .is_some_and(|until| t < until)
        });
        let Some(advance) = inside else {
            return view;
        };
        let mut args = view.args.clone();
        args.push((INSIDE_START_ARG.to_owned(), advance.epoch_tdb_s.to_string()));
        args.push((INSIDE_TARGET_ARG.to_owned(), t.to_string()));
        HostNoticeView { args, ..view }
    }
}

/// Date de départ des états du système solaire, lue sur la Lune (la même que sa fiche), à défaut sur un autre corps.
fn departure(host: &HostHandle, present_tdb_s: f64) -> Option<f64> {
    let objects = host.objects();
    let solar = || objects.iter().filter(|o| o.region.0 == 0);
    let moon = solar()
        .find(|o| o.horizons_id.as_deref() == Some("301"))
        .or_else(|| solar().next())?;
    host.state_of(moon.id, present_tdb_s)
        .map(|(state, _)| state.state_anchor_tdb_s)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::sync::mpsc;

    use pandora_events::{EventEnvelope, EventKind, EventOrigin};
    use pandora_model::{EventId, MessageKey};
    use pandora_ui::NoticeSeverity;

    use super::*;

    #[test]
    fn ca223_the_ui_threshold_is_the_engine_threshold() {
        assert_eq!(
            pandora_ui::panels::event_form::advance::LONG_ADVANCE_S,
            pandora_world::LONG_ADVANCE_THRESHOLD_S
        );
    }

    fn advance(id: u64, epoch_tdb_s: f64, until_tdb_s: f64) -> EventEnvelope {
        EventEnvelope {
            id: EventId(id),
            seq: id,
            epoch_tdb_s,
            kind: EventKind(LONG_ADVANCE_KIND.to_owned()),
            schema_version: 1,
            origin: EventOrigin::User,
            payload: serde_json::json!({"until_tdb_s": until_tdb_s}),
        }
    }

    #[test]
    fn ca223_the_tx31_refusal_gets_the_advance_that_holds_the_date_once() {
        let log = EventLog::from_envelopes(vec![advance(1, 10.0, 30.0), advance(2, 50.0, 90.0)])
            .expect("journal");
        let key = MessageKey::from_static(world_keys::ADVANCE_INSIDE);
        let rejected = HostNotice::Rejected {
            key: key.clone(),
            args: Vec::new(),
        };
        let view = HostNoticeView {
            key,
            args: Vec::new(),
            severity: NoticeSeverity::Warning,
            report: None,
            event: None,
        };
        let mut host = AdvanceHost::default();
        let args = |host: &mut AdvanceHost| {
            host.receive(&rejected, Some(view.clone()), &log)
                .expect("notice")
                .args
        };
        assert!(args(&mut host).is_empty());
        for (rewound, start) in [(20.0, "10"), (60.0, "50")] {
            host.note_rewind(rewound);
            let got = args(&mut host);
            assert_eq!(got[0], (INSIDE_START_ARG.to_owned(), start.to_owned()));
            assert_eq!(got[1], (INSIDE_TARGET_ARG.to_owned(), rewound.to_string()));
        }
        // La date est consommée : le refus suivant (un fichier, par exemple) n'est pas annoté.
        assert!(args(&mut host).is_empty());
        host.note_rewind(40.0);
        assert!(args(&mut host).is_empty(), "entre deux avances");
        host.note_rewind(20.0);
        let done = HostNotice::Progress {
            replay_fraction: 0.0,
        };
        assert!(host.receive(&done, None, &log).is_none());
        assert!(args(&mut host).is_empty(), "retour accepté");
    }

    type Asked = RefCell<Vec<(f64, bool, mpsc::Sender<Option<f64>>)>>;

    fn ask(asked: &Asked) -> impl Fn(f64, bool) -> Receiver<Option<f64>> + '_ {
        |t, follow| {
            let (send, receive) = mpsc::channel();
            asked.borrow_mut().push((t, follow, send));
            receive
        }
    }

    fn answer(asked: &Asked, value: Option<f64>) {
        let last = asked.borrow().len() - 1;
        asked.borrow()[last].2.send(value).expect("reçu");
    }

    #[test]
    fn ca223_the_two_waits_are_asked_one_after_the_other_and_never_block() {
        let asked = Asked::default();
        let mut host = AdvanceHost::default();
        let now = Instant::now();
        host.estimate(Some(10.0), 0.0, now, ask(&asked));
        host.estimate(Some(10.0), 0.0, now, ask(&asked));
        assert_eq!(asked.borrow().len(), 1);
        answer(&asked, Some(19.0));
        host.estimate(Some(10.0), 0.0, now, ask(&asked));
        let e = host.estimates.expect("estimation");
        assert_eq!((e.kept, e.followed), (Wait::Known(19.0), Wait::Pending));
        assert!(asked.borrow()[1].1, "puis les lunes suivies");
        host.estimate(Some(11.0), 0.0, now, ask(&asked));
        assert_eq!(asked.borrow().len(), 3);
        host.estimate(None, 0.0, now, ask(&asked));
        assert_eq!(host.estimates, None);
    }

    #[test]
    fn ca223_the_wait_is_asked_again_when_the_present_date_changes_not_each_frame() {
        let asked = Asked::default();
        let mut host = AdvanceHost::default();
        let start = Instant::now();
        host.estimate(Some(10.0), 0.0, start, ask(&asked));
        answer(&asked, Some(19.0));
        host.estimate(Some(10.0), 0.0, start, ask(&asked));
        answer(&asked, Some(60.0));
        host.estimate(Some(10.0), 0.0, start, ask(&asked));
        // Date inchangée : rien, même longtemps après.
        host.estimate(Some(10.0), 0.0, start + 10 * REFRESH, ask(&asked));
        assert_eq!(asked.borrow().len(), 2);
        // Le temps défile : pas avant `REFRESH`, et l'ancienne valeur reste.
        host.estimate(Some(10.0), 1.0, start, ask(&asked));
        assert_eq!(asked.borrow().len(), 2);
        host.estimate(Some(10.0), 2.0, start + REFRESH, ask(&asked));
        assert_eq!(asked.borrow().len(), 3);
        assert_eq!(host.estimates.expect("estimation").kept, Wait::Known(19.0));
    }

    #[test]
    fn ca223_a_passing_none_is_retried_a_bounded_number_of_times() {
        let asked = Asked::default();
        let mut host = AdvanceHost::default();
        let mut now = Instant::now();
        host.estimate(Some(10.0), 0.0, now, ask(&asked));
        for attempt in 1..=usize::from(RETRIES) {
            answer(&asked, None);
            host.estimate(Some(10.0), 0.0, now, ask(&asked));
            assert_eq!(asked.borrow().len(), attempt, "pas tout de suite");
            assert_eq!(host.estimates.expect("estimation").kept, Wait::Pending);
            now += RETRY_AFTER;
            host.estimate(Some(10.0), 0.0, now, ask(&asked));
            assert_eq!(asked.borrow().len(), attempt + 1);
        }
        answer(&asked, None);
        host.estimate(Some(10.0), 0.0, now, ask(&asked));
        assert_eq!(host.estimates.expect("estimation").kept, Wait::Unknown);
    }
}
