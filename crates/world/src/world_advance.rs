//! Boucle d'avance du monde (lot P6c2 ; ADR-0021 règle 2, ADR-0022, ADR-0023 point 1) : événements du journal à leur
//! instant exact, survenues des régions (contacts) converties en événements `impact` d'origine `Simulation`.
//!
//! ```text
//! advance_to(t) :
//!   boucle :
//!     e = next_due(journal, curseur, t)            // relu à chaque tour : des impacts s'insèrent
//!     horizon = époque de e, ou t sans e (inclus)
//!     advance_regions(horizon) :
//!       Atteint      -> e présent : apply_event(e) ; sinon rendre le rapport
//!       Contact(c)   -> record_impact(c)           // appliqué au tour suivant (époque t_c <= horizon)
//! ```
//!
//! `advance_regions` demande à chaque région ses survenues d'instant dans `[instant, horizon]` SANS changer son
//! instant (`occurrences_until`), retient la plus précoce (instant, puis rang de la région, puis `ObjectId`), la fait
//! résoudre par SA région (règle 5), amène les autres régions au même instant et rend le contact confirmé. Un contact
//! qui « disparaît » à la coupe relance le balayage. À époque égale à celle d'un événement du journal, l'événement
//! passe d'abord (les survenues sont cherchées strictement avant l'horizon), puis le monde rebalaye : un recouvrement
//! créé par l'événement devient un impact à `t_e` (levée de la décision O-2).
//!
//! Mémoire (lot P6c2, MJ2) : le balayage en avance épingle les blocs de masses-tests entre l'instant de la région et la
//! fin du balayage. Le monde le borne à `RegionPropagator::sweep_window_s` (`retained_spans` blocs) par tour : sans
//! survenue dans la fenêtre il engage les régions à la fin de la fenêtre puis reboucle. Les blocs et les pas étant ceux
//! de la grille, le résultat ne dépend pas de la longueur des fenêtres (mêmes bits qu'un balayage d'un seul tenant).
//!
//! Remise en état (lot P6c2, MJ1) : la copie du monde est PARESSEUSE, prise par `World::ensure_backup` juste avant la
//! première modification que seule une restauration défait : horizon d'un événement (qui engage les régions avant que
//! l'événement ne les modifie), résolution d'un contact, engagement d'une fenêtre intermédiaire. Jusque-là le balayage
//! ne change ni l'instant du monde ni celui des régions (il ne remplit que des caches) : la copie tardive est donc celle
//! de l'état d'avant l'appel. Une avance sans survenue qui tient dans une fenêtre ne copie rien (garantie en cas
//! d'échec : voir `World::advance_to`).

use std::collections::BTreeMap;

use pandora_events::{EventLog, next_due};
use pandora_model::{DynamicsRole, EventId, ObjectId};
use pandora_sim::Contact;

use crate::error::WorldError;
use crate::event_status::EventStatus;
use crate::region::{Occurrence, check_advance, invalid};
use crate::snapshots::WorldSnapshot;
use crate::world::{AdvanceReport, World};

/// Issue de [`World::advance_regions`].
enum Advanced {
    /// Toutes les régions sont à l'horizon.
    Reached,
    /// Contact confirmé dans la région de rang `rank` ; les régions sont à son instant.
    Contact { rank: usize, contact: Contact },
}

/// L'état d'avant l'avance, pris à la demande (`World::ensure_backup`) : monde, journal, statuts et créations.
struct Backup {
    snapshot: WorldSnapshot,
    log: EventLog,
    statuses: BTreeMap<EventId, EventStatus>,
    creations: BTreeMap<ObjectId, EventId>,
}

/// Un contact candidat : région, contact, et clé d'ordre `(instant, rang, id massif ou plus petit id massif, autre id)`.
struct Candidate {
    rank: usize,
    contact: Contact,
    ids: (ObjectId, ObjectId),
}

impl Candidate {
    fn order(&self, other: &Self) -> std::cmp::Ordering {
        self.contact
            .t_tdb_s
            .total_cmp(&other.contact.t_tdb_s)
            .then(self.rank.cmp(&other.rank))
            .then(self.ids.cmp(&other.ids))
    }
}

impl World {
    /// Avance toutes les régions jusqu'à `t_tdb_s`, dans l'ordre de `RegionId`, en appliquant chaque événement du
    /// journal à son instant exact (ADR-0021 règle 2, ADR-0022) : de clé > curseur et d'époque <= `t_tdb_s`, dans
    /// l'ordre des clés ; l'état à `t_e` est APRÈS l'événement. Les contacts rendus par les régions deviennent des
    /// événements `impact` d'origine `Simulation` (`AdvanceReport::contacts`), appliqués à `t_c` dans la même avance.
    /// Erreur si `t_tdb_s` n'est pas fini ou précède l'instant courant (le retour en arrière passe par `rewind_to`,
    /// `time_travel.rs`).
    ///
    /// Un événement devenu inapplicable est ignoré (`Skipped`, signalé dans le rapport) : jamais d'arrêt, sauf un impact
    /// ignoré dont la paire est redétectée au même instant (`ImpactFailed`).
    ///
    /// Un échec en cours d'avance (propagateur, impact irrésoluble) remet le monde EXACTEMENT dans l'état d'avant
    /// l'appel : régions, magasin, instant, curseur, journal (impacts de l'avance retirés), statuts et créations. Les
    /// compteurs d'identifiants ne reculent pas (ADR-0021 règle 7) et les snapshots pris pendant l'avance sont oubliés.
    ///
    /// Exception, sans copie du monde : une avance SANS événement, sans contact et qui tient dans une fenêtre de
    /// balayage (un seul engagement des régions à `t_tdb_s`). Son échec laisse inchangés l'instant du monde, le curseur,
    /// le journal, les statuts, les créations, le magasin et les snapshots (rien de cela n'a été touché) ; chaque région
    /// garde son contrat propre (`RegionPropagator::advance_to`) : la région N-corps garde son instant et ses états
    /// lisibles, avec en plus des blocs de masses-tests validés en avance (un cache : aucun hachage ni état lu ne
    /// change, et la nouvelle avance repart de là aux mêmes bits). Dans un monde à plusieurs régions, celles déjà
    /// engagées avant la région qui échoue restent à `t_tdb_s` (non couvert par un test : le produit n'a qu'une région
    /// qui avance).
    pub fn advance_to(&mut self, t_tdb_s: f64) -> Result<AdvanceReport, WorldError> {
        check_advance(self.time_tdb_s, t_tdb_s)?;
        let mut backup = None;
        let result = self.advance_loop(t_tdb_s, &mut backup);
        if result.is_err()
            && let Some(saved) = backup
        {
            self.log = saved.log;
            self.statuses = saved.statuses;
            let restored = self.restore_snapshot(&saved.snapshot);
            self.creations = saved.creations;
            self.snapshots.truncate_after(saved.snapshot.t_tdb_s);
            restored?;
        }
        result
    }

    /// Prend la copie d'avant l'avance, une seule fois : à appeler avant toute modification de l'instant du monde ou
    /// des régions (voir l'en-tête du fichier).
    fn ensure_backup(&self, backup: &mut Option<Backup>) {
        if backup.is_none() {
            *backup = Some(Backup {
                snapshot: self.capture(),
                log: self.log.clone(),
                statuses: self.statuses.clone(),
                creations: self.creations.clone(),
            });
        }
    }

    fn advance_loop(
        &mut self,
        t_tdb_s: f64,
        backup: &mut Option<Backup>,
    ) -> Result<AdvanceReport, WorldError> {
        let mut report = AdvanceReport::default();
        loop {
            // Copie de l'enveloppe : `apply_event` modifie `self`, donc le journal.
            let due = next_due(&self.log, self.applied, t_tdb_s).cloned();
            if let Some(event) = &due
                && event.epoch_tdb_s < self.time_tdb_s
            {
                return Err(WorldError::OutOfRange(event.epoch_tdb_s));
            }
            let (horizon_tdb_s, inclusive) = match &due {
                Some(event) => (event.epoch_tdb_s, false),
                None => (t_tdb_s, true),
            };
            if due.is_some() {
                // L'horizon d'un événement engage les régions, puis l'événement les modifie : copie d'abord.
                self.ensure_backup(backup);
            }
            match self.advance_regions(horizon_tdb_s, inclusive, backup)? {
                Advanced::Reached => match due {
                    Some(event) => self.apply_event(&event, &mut report)?,
                    None => return Ok(report),
                },
                Advanced::Contact { rank, contact } => {
                    self.record_impact(rank, contact, &mut report)?;
                }
            }
        }
    }

    /// Amène toutes les régions à `horizon_tdb_s`, en s'arrêtant au contact le plus précoce d'instant `< horizon`
    /// (`<=` si `inclusive`). Le balayage avance par fenêtres de `sweep_window_s` (MJ2).
    fn advance_regions(
        &mut self,
        horizon_tdb_s: f64,
        inclusive: bool,
        backup: &mut Option<Backup>,
    ) -> Result<Advanced, WorldError> {
        let mut vanished: Option<(usize, u64)> = None;
        loop {
            let window_end = self.window_end_tdb_s(horizon_tdb_s);
            let candidate = match window_end {
                // Fenêtre intermédiaire : survenues strictement avant sa fin (la suivante commence à cet instant).
                Some(end) => self.earliest_contact(end, false)?,
                None => self.earliest_contact(horizon_tdb_s, inclusive)?,
            };
            let Some(candidate) = candidate else {
                if let Some(end) = window_end {
                    self.ensure_backup(backup);
                    self.advance_all_to(end)?;
                    continue;
                }
                self.advance_all_to(horizon_tdb_s)?;
                return Ok(Advanced::Reached);
            };
            self.ensure_backup(backup);
            let (rank, t_c) = (candidate.rank, candidate.contact.t_tdb_s);
            if let Some(contact) = self.resolve_candidate(&candidate)? {
                return Ok(Advanced::Contact { rank, contact });
            }
            // Le contact a disparu à la coupe : la région repart de la coupe. Le même contact qui disparaît deux fois de
            // suite ne se résoudra jamais : garde contre la boucle infinie.
            if vanished == Some((rank, t_c.to_bits())) {
                return Err(invalid(
                    "contact détecté puis infirmé deux fois de suite au même instant",
                ));
            }
            vanished = Some((rank, t_c.to_bits()));
        }
    }

    /// Fait résoudre le candidat par sa région (règle 5), amène les autres régions à l'instant retenu et rend le
    /// contact confirmé le plus précoce ; `None` si le contact a disparu à la coupe.
    fn resolve_candidate(&mut self, candidate: &Candidate) -> Result<Option<Contact>, WorldError> {
        let rank = candidate.rank;
        let resolution = self.engines[rank]
            .propagator
            .resolve_contact(candidate.contact.t_tdb_s)?;
        for (other, engine) in self.engines.iter_mut().enumerate() {
            if other != rank && engine.propagator.time_tdb_s() < resolution.t_tdb_s {
                engine.propagator.advance_to(resolution.t_tdb_s)?;
            }
        }
        self.time_tdb_s = resolution.t_tdb_s;
        let mut confirmed = Vec::with_capacity(resolution.contacts.len());
        for contact in &resolution.contacts {
            let ids = self.contact_key_ids(rank, contact)?;
            confirmed.push(Candidate {
                rank,
                contact: *contact,
                ids,
            });
        }
        Ok(confirmed
            .into_iter()
            .min_by(Candidate::order)
            .map(|first| first.contact))
    }

    /// Fin de la fenêtre de balayage de ce tour : instant du monde + `sweep_window_s` (le plus petit des régions) si
    /// elle tombe avant l'horizon, `None` sinon (le balayage va alors jusqu'à l'horizon).
    fn window_end_tdb_s(&self, horizon_tdb_s: f64) -> Option<f64> {
        let window_s = self
            .engines
            .iter()
            .filter_map(|e| e.propagator.sweep_window_s())
            .min_by(f64::total_cmp)?;
        let end = self.time_tdb_s + window_s;
        (end > self.time_tdb_s && end < horizon_tdb_s).then_some(end)
    }

    /// Contact candidat le plus précoce de toutes les régions, d'instant `< horizon` (`<=` si `inclusive`) ; les
    /// régions ne changent pas d'instant. Une entrée de Roche (lot P6e2) n'est pas un contact : ignorée ici.
    fn earliest_contact(
        &mut self,
        horizon_tdb_s: f64,
        inclusive: bool,
    ) -> Result<Option<Candidate>, WorldError> {
        if horizon_tdb_s == self.time_tdb_s && !inclusive {
            return Ok(None);
        }
        // Un contact à `h = 0` (départ en recouvrement, recouvrement créé à `t_e`) n'est vu que pour un instant demandé
        // strictement supérieur à celui de la région : à l'horizon égal on regarde un ulp au-delà et on filtre.
        let scan_tdb_s = if horizon_tdb_s > self.time_tdb_s {
            horizon_tdb_s
        } else if self.time_tdb_s == self.anchor_tdb_s() {
            // Monde jamais propagé : l'anneau d'éphéméride est vide, il n'y a rien à balayer en place ; le premier
            // horizon strictement postérieur verra le recouvrement de départ.
            return Ok(None);
        } else {
            horizon_tdb_s.next_up()
        };
        let mut best: Option<Candidate> = None;
        for rank in 0..self.engines.len() {
            let occurrences = self.engines[rank]
                .propagator
                .occurrences_until(scan_tdb_s)?;
            for occurrence in occurrences {
                let Occurrence::Contact(contact) = occurrence else {
                    continue;
                };
                let within = if inclusive {
                    contact.t_tdb_s <= horizon_tdb_s
                } else {
                    contact.t_tdb_s < horizon_tdb_s
                };
                if !within {
                    continue;
                }
                let ids = self.contact_key_ids(rank, &contact)?;
                let candidate = Candidate { rank, contact, ids };
                if best.as_ref().is_none_or(|b| candidate.order(b).is_lt()) {
                    best = Some(candidate);
                }
            }
        }
        Ok(best)
    }

    /// `(id massif ou plus petit id massif, autre id)` d'un contact (ADR-0023 point 1).
    fn contact_key_ids(
        &self,
        rank: usize,
        contact: &Contact,
    ) -> Result<(ObjectId, ObjectId), WorldError> {
        let (a, b) = self.contact_objects(rank, contact)?;
        let massive = |id: ObjectId| {
            self.store
                .get(id)
                .and_then(|o| self.categories.get(&o.category))
                .is_some_and(|c| c.dynamics_role() == DynamicsRole::Massive)
        };
        Ok(if massive(a) && massive(b) && b < a {
            (b, a)
        } else {
            (a, b)
        })
    }

    /// Amène toutes les régions à `t_tdb_s`, sans survenue.
    fn advance_all_to(&mut self, t_tdb_s: f64) -> Result<(), WorldError> {
        if t_tdb_s == self.time_tdb_s {
            return Ok(());
        }
        for engine in &mut self.engines {
            engine.propagator.advance_to(t_tdb_s)?;
        }
        self.time_tdb_s = t_tdb_s;
        Ok(())
    }
}
