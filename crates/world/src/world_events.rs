//! Événements du monde (lot P5a, ADR-0021 et ADR-0022) : saisie, annulation, application à l'instant exact et
//! reconstruction après un changement du passé. Méthodes de [`World`] ; le fichier est séparé de `world.rs`.
//!
//! Le journal est une entrée du monde, pas un état : l'état est une fonction pure de (ancre, journal), quel que soit le
//! cache de snapshots. `rebuild` est l'unique primitive qui change le passé (`cancel`, `submit` rétroactif).

use std::collections::BTreeMap;
use std::sync::Arc;

use pandora_data::FIRST_RUNTIME_OBJECT_ID;
use pandora_events::{
    AimQuery, Change, EventContext, EventEnvelope, EventError, EventKey, EventKind, EventLog,
    EventOrigin, EventOutcome, MAX_CREATED_REGIONS, StateLookup,
};
use pandora_model::{
    EventId, ObjectId, ObjectStore, Original, PropertyKey, Provenance, Quantity, Region, RegionId,
    StateVector,
};
use pandora_scenario::check_identifier;

use crate::classify::{EventClass, classify};
use crate::error::WorldError;
use crate::event_status::{EventStatus, ReplaySlice, SkipReason};
use crate::host::SLICE_MAX_S;
use crate::region::invalid;
use crate::time::SIM_MAX_TDB_S;
use crate::view_states::pole_radec_rad;
use crate::world::{AdvanceReport, World};
use crate::world_regions::region_offset_m;
use crate::world_scenario::{check_log_identifiers, check_region_identifier};
use crate::world_suspend::LONG_ADVANCE_KIND;

/// Grandeur à écrire dans le magasin pour un `SetProperty` de l'événement `event` (ADR-0024, précise ADR-0012).
///
/// Si l'objet a déjà la grandeur et que la provenance reçue n'est pas `Modified` (la saisie, `modify.rs`, l'a déjà
/// posée), le noyau écrit `Modified { event, Original::Quantity(ancienne), rule: Some(reçue) }` : la valeur d'origine,
/// sa source, l'événement et la loi (dont la marque « hors domaine », D27) restent consultables, comme pour un
/// `SetState`. Grandeur absente : la provenance reçue est gardée (`Created`, `Derived`, `Speculative`). La provenance
/// est hors du hachage D7 (ADR-0020 point 4).
pub(crate) fn recorded_quantity(
    store: &ObjectStore,
    id: ObjectId,
    key: &PropertyKey,
    received: &Quantity,
    event: EventId,
) -> Quantity {
    if matches!(received.provenance, Provenance::Modified { .. }) {
        return received.clone();
    }
    match store.get(id).and_then(|o| o.properties.get(key)) {
        Some(previous) => Quantity {
            provenance: Provenance::modified(
                event,
                Original::Quantity(previous.clone()),
                Some(Box::new(received.provenance.clone())),
            ),
            ..received.clone()
        },
        None => received.clone(),
    }
}

/// États des objets à un instant, lus dans les polynômes et les sorties denses (repère local de la région).
struct WorldStates<'a> {
    world: &'a World,
    t_tdb_s: f64,
}

impl StateLookup for WorldStates<'_> {
    fn state(&self, id: ObjectId) -> Option<StateVector> {
        self.world
            .local_state(id, self.t_tdb_s)
            .ok()
            .map(|(_, state)| state)
    }

    fn epoch_of_states(&self) -> Option<f64> {
        Some(self.t_tdb_s)
    }

    fn pole_radec_rad(&self, id: ObjectId) -> Option<(f64, f64)> {
        let horizons_id = self.world.store.get(id)?.horizons_id.as_deref()?;
        let pole = self.world.orientations.get(horizons_id)?;
        Some(pole_radec_rad(pole, self.t_tdb_s))
    }

    fn primary(&self, region: RegionId) -> Option<ObjectId> {
        self.world.regions.iter().find(|r| r.id == region)?.primary
    }

    fn regions(&self) -> Vec<Region> {
        self.world.regions.as_ref().clone()
    }

    fn region_offset_m(&self, region: RegionId) -> Option<[f64; 3]> {
        region_offset_m(&self.world.regions, region)
    }

    /// Visée (lot P6d2, ADR-0023 point 5) : bac à sable de la région de la cible à `t_e`, voir `world_aim.rs`. Un
    /// échec de visée ou du bac à sable est `AimFailed(motif)` : l'événement est ignoré avec son motif.
    fn aimed_state(&self, query: &AimQuery) -> Result<StateVector, EventError> {
        self.world
            .aimed_state(query, self.t_tdb_s)
            .map_err(|e| match e {
                WorldError::Event(event) => event,
                WorldError::Model(model) => EventError::Model(model),
                other => EventError::AimFailed(other.to_string()),
            })
    }
}

/// Vue du journal et des statuts des événements (A-23), détachée du monde : l'hôte la publie à chaque changement et
/// l'interface la lit sans attendre le verrou du monde. Le journal est une copie d'`Arc` (O(1)) ; le statut se déduit du
/// curseur (clé <= curseur : traité) et des seuls événements ignorés (copie en O(nombre d'ignorés)), au lieu de copier
/// un statut par événement. `status` rend la même chose que [`World::event_status`] (invariant : un événement de clé <=
/// curseur est traité, donc appliqué ou ignoré).
#[derive(Debug, Clone, PartialEq)]
pub struct EventsView {
    pub log: EventLog,
    /// Clé du dernier événement traité ; `None` : aucun.
    pub applied: Option<EventKey>,
    /// Événements traités mais ignorés, avec leur motif.
    pub skipped: BTreeMap<EventId, SkipReason>,
}

impl EventsView {
    /// Statut d'un événement du journal ; `None` s'il n'y est pas.
    pub fn status(&self, id: EventId) -> Option<EventStatus> {
        let envelope = self.log.get(id)?;
        if let Some(reason) = self.skipped.get(&id) {
            return Some(EventStatus::Skipped(reason.clone()));
        }
        let treated = self
            .applied
            .is_some_and(|cursor| EventKey::from(envelope) <= cursor);
        Some(if treated {
            EventStatus::Applied
        } else {
            EventStatus::Pending
        })
    }
}

/// Issue d'un événement atteint par le curseur.
pub(crate) enum Processed {
    Applied(Option<pandora_events::Report>),
    Skipped(SkipReason),
}

/// Rappel de rejeu par défaut : aucune durée mesurée, jamais d'arrêt.
fn no_progress(_fraction: f64) -> ReplaySlice {
    ReplaySlice::default()
}

impl World {
    /// Le journal du monde : passé et futur planifié, dans l'ordre des clés. `Rewind` ne le change pas.
    pub fn event_log(&self) -> &EventLog {
        &self.log
    }

    /// Clé du dernier événement traité (appliqué ou ignoré) ; `None` : aucun.
    pub fn applied_cursor(&self) -> Option<EventKey> {
        self.applied
    }

    /// Un événement non traité attend-il à l'instant du monde ou avant ?
    pub(crate) fn has_due_event(&self) -> bool {
        self.log
            .due_in(self.applied, self.time_tdb_s())
            .next()
            .is_some()
    }

    /// Statut d'un événement du journal ; `None` s'il n'y est pas.
    pub fn event_status(&self, id: EventId) -> Option<EventStatus> {
        if !self.log.contains(id) {
            return None;
        }
        Some(
            self.statuses
                .get(&id)
                .cloned()
                .unwrap_or(EventStatus::Pending),
        )
    }

    /// Vue du journal et des statuts, détachée du monde (A-23) : copie d'`Arc` du journal et des seuls ignorés.
    pub fn events_view(&self) -> EventsView {
        let skipped = self
            .statuses
            .iter()
            .filter_map(|(id, status)| match status {
                EventStatus::Skipped(reason) => Some((*id, reason.clone())),
                _ => None,
            })
            .collect();
        EventsView {
            log: self.log.clone(),
            applied: self.applied,
            skipped,
        }
    }

    /// Prochain identifiant libre pour un objet créé à l'exécution (monotone, jamais restauré).
    pub fn next_runtime_object_id(&self) -> u64 {
        self.next_runtime_object_id
    }

    /// Efface les statuts des événements retirés du journal ou de clé > curseur (ADR-0021 règle 6).
    pub(crate) fn prune_statuses(&mut self) {
        let (log, applied) = (&self.log, self.applied);
        let processed = |id: &EventId| {
            log.get(*id)
                .is_some_and(|e| applied.is_some_and(|a| EventKey::from(e) <= a))
        };
        self.statuses.retain(|id, _| processed(id));
        self.creations.retain(|_, event| processed(event));
        self.invalidate_read_plan();
    }

    // ------------------------------------------------------------------------------------------------ saisie

    /// Saisit un événement de l'utilisateur à l'époque `epoch_tdb_s` (EF-14). `t_e` >= instant du monde : ajout au
    /// journal seul, l'événement sera appliqué à son instant exact par `advance_to`. `t_e` antérieur : le passé change,
    /// `rebuild` (snapshot qui précède, rejeu). `t_e` avant l'ancre : refus. Les `ObjectId` des objets créés sont
    /// attribués ici et portés par la charge utile (ADR-0021 règle 7).
    ///
    /// # Errors
    /// Pas de registres d'événements, type inconnu, charge utile invalide, époque non finie ou antérieure à l'ancre,
    /// échec du rejeu (le monde et son journal reviennent à l'état d'avant).
    pub fn submit(
        &mut self,
        kind: EventKind,
        epoch_tdb_s: f64,
        payload: serde_json::Value,
    ) -> Result<EventId, WorldError> {
        self.submit_with_progress(kind, epoch_tdb_s, payload, &mut no_progress)
            .map(|(id, _)| id)
    }

    /// Comme [`Self::submit`] avec le rappel du rejeu (fraction en entrée ; durée de calcul et arrêt en sortie) et le
    /// rapport du rejeu (événements ignorés compris).
    ///
    /// # Errors
    /// Voir [`Self::submit`] ; `ReplayStopped` si le rappel a demandé l'arrêt.
    pub fn submit_with_progress(
        &mut self,
        kind: EventKind,
        epoch_tdb_s: f64,
        payload: serde_json::Value,
        progress: &mut dyn FnMut(f64) -> ReplaySlice,
    ) -> Result<(EventId, AdvanceReport), WorldError> {
        let registries = self
            .registries
            .clone()
            .ok_or(WorldError::EventsUnavailable)?;
        // Même borne haute qu'au chargement (`world_save`) : aucune partie enregistrée n'est illisible (ADR-0033 § 2).
        // Avant l'ancre, le refus reste le sien, plus bas.
        if !epoch_tdb_s.is_finite() || epoch_tdb_s > SIM_MAX_TDB_S {
            return Err(WorldError::OutOfRange(epoch_tdb_s));
        }
        // `-0.0` désigne le même instant que `0.0` mais se trie avant lui (`total_cmp`) : on normalise.
        let epoch_tdb_s = epoch_tdb_s + 0.0;
        let anchor_tdb_s = self.anchor_tdb_s();
        if epoch_tdb_s < anchor_tdb_s {
            return Err(WorldError::EventBeforeAnchor {
                epoch_tdb_s,
                anchor_tdb_s,
            });
        }
        self.check_outside_long_advance(epoch_tdb_s)?;
        let event_type = registries
            .events
            .get(&kind)
            .ok_or_else(|| WorldError::Event(EventError::UnknownKind(kind.clone())))?;
        let id = EventId(self.next_event_id);
        let seq = self.next_seq;
        let first_free = self.next_runtime_object_id.max(FIRST_RUNTIME_OBJECT_ID);
        let (payload, next_free) = event_type
            .assign_object_ids(payload, first_free)
            .map_err(WorldError::Event)?;
        let (payload, next_region) = event_type
            .assign_region_id(payload, self.next_region_id)
            .map_err(WorldError::Event)?;
        if next_region > self.next_region_id && self.region_creations() >= MAX_CREATED_REGIONS {
            return Err(WorldError::TooManyRegions {
                max: MAX_CREATED_REGIONS,
            });
        }
        if next_region > self.next_region_id {
            check_region_identifier(next_region - 1)?;
        }
        // Bornes des identifiants de l'utilisateur (un import peut amener un compteur à 2^62 : `with_event_log`) : refus avant
        // toute modification, les compteurs restent à 2^62 (borne inclusive du fichier, `save/check.rs`).
        check_identifier("event-id", id.0).map_err(WorldError::Scenario)?;
        check_identifier("event-seq", seq).map_err(WorldError::Scenario)?;
        if next_free > first_free {
            check_identifier("object-id", next_free - 1).map_err(WorldError::Scenario)?;
        }
        let payload = {
            let states = WorldStates {
                world: self,
                t_tdb_s: self.time_tdb_s,
            };
            let ctx = self.event_context(id, epoch_tdb_s, &states);
            event_type
                .complete(payload, &ctx)
                .map_err(WorldError::Event)?
        };
        {
            let states = WorldStates {
                world: self,
                t_tdb_s: self.time_tdb_s,
            };
            let ctx = self.event_context(id, epoch_tdb_s, &states);
            event_type
                .validate(&payload, &ctx)
                .map_err(WorldError::Event)?;
        }
        let envelope = EventEnvelope {
            id,
            seq,
            epoch_tdb_s,
            kind,
            schema_version: event_type.schema_version(),
            origin: EventOrigin::User,
            payload,
        };
        let new_log = self.log.with(envelope.clone()).map_err(WorldError::Event)?;
        // Les compteurs ne reculent jamais, même si le rejeu échoue ensuite (ADR-0021 règle 7).
        self.next_event_id = id.0.saturating_add(1);
        self.next_seq = seq.saturating_add(1);
        self.next_runtime_object_id = self.next_runtime_object_id.max(next_free);
        self.next_region_id = self.next_region_id.max(next_region);
        // Passé du monde : une époque antérieure, ou une clé que le curseur a déjà dépassée (à époque égale, un événement
        // de simulation de `seq` haut déjà appliqué passe après lui : l'utilisateur d'abord, ADR-0023 point 4).
        let in_the_past = epoch_tdb_s < self.time_tdb_s
            || self
                .applied
                .is_some_and(|applied| EventKey::from(&envelope) <= applied);
        if !in_the_past {
            self.log = new_log;
            return Ok((id, AdvanceReport::default()));
        }
        let report = self.rebuild(EventKey::from(&envelope), new_log, progress)?;
        Ok((id, report))
    }

    /// EF-15 : annule un événement de l'utilisateur. Un événement pas encore appliqué est seulement retiré du journal
    /// (aucun rejeu) ; un événement appliqué ou ignoré passe par `rebuild`. Les événements suivants restent au journal :
    /// ceux devenus impossibles sont ignorés et signalés dans le rapport (ADR-0021 règle 6). Toujours possible, jamais
    /// refusé pour une raison de cache (le coût dépend de l'âge de l'événement).
    ///
    /// # Errors
    /// `EventNotFound`, `EventNotCancellable` (événement de simulation, D54), échec du rejeu.
    pub fn cancel(&mut self, id: EventId) -> Result<AdvanceReport, WorldError> {
        self.cancel_with_progress(id, &mut no_progress)
    }

    /// Comme [`Self::cancel`] avec le rappel du rejeu (progression, durée de calcul, arrêt).
    ///
    /// # Errors
    /// Voir [`Self::cancel`] ; `ReplayStopped` si le rappel a demandé l'arrêt (le monde revient à l'état d'avant).
    pub fn cancel_with_progress(
        &mut self,
        id: EventId,
        progress: &mut dyn FnMut(f64) -> ReplaySlice,
    ) -> Result<AdvanceReport, WorldError> {
        let envelope = self.log.get(id).ok_or(WorldError::EventNotFound(id))?;
        if envelope.origin != EventOrigin::User {
            return Err(WorldError::EventNotCancellable(id));
        }
        let key = EventKey::from(envelope);
        // Historique d'une partie chargée (ADR-0027 point 10) : aucun snapshot ne précède cet événement, le refus est
        // explicite plutôt qu'une reconstruction vaine.
        if self.history_until().is_some_and(|until| key <= until) {
            return Err(WorldError::EventHistorical(id));
        }
        // Annuler une avance longue, c'est revenir à son départ (D184).
        if envelope.kind.0 == LONG_ADVANCE_KIND && self.applied.is_some_and(|a| key <= a) {
            self.rewind_to(key.epoch_tdb_s)?;
            return Ok(AdvanceReport::default());
        }
        let new_log = self.log.without(id);
        if self.applied.is_none_or(|applied| key > applied) {
            self.log = new_log;
            self.statuses.remove(&id);
            return Ok(AdvanceReport::default());
        }
        self.rebuild(key, new_log, progress)
    }

    // ----------------------------------------------------------------------------------------- reconstruction

    /// Primitive unique qui change le passé (ADR-0021 règle 5), de cible l'instant courant du monde : capture de secours,
    /// restauration du snapshot le plus récent qui précède `key` (l'ancre au pire), journal modifié, invalidation des
    /// snapshots qui ne précèdent pas `key`, puis avance par tranches de `SLICE_MAX_S` au plus. Après chaque tranche,
    /// `progress(fraction)` rend la durée de calcul mesurée (comptée par `account_compute`, sinon un `Cancel` long vide
    /// le cache) et l'arrêt éventuel. Au moindre échec, retour à la capture de secours, à l'ancien journal et aux
    /// anciens statuts : les snapshots retirés sont perdus (c'est un cache).
    fn rebuild(
        &mut self,
        key: EventKey,
        new_log: EventLog,
        progress: &mut dyn FnMut(f64) -> ReplaySlice,
    ) -> Result<AdvanceReport, WorldError> {
        let target_tdb_s = self.time_tdb_s;
        let backup = self.capture();
        let old_log = self.log.clone();
        let old_statuses = self.statuses.clone();
        let old_creations = self.creations.clone();
        match self.rebuild_from_snapshot(key, new_log, target_tdb_s, progress) {
            Ok(report) => Ok(report),
            Err(e) => {
                self.log = old_log;
                let restored = self.restore_snapshot(&backup);
                self.statuses = old_statuses;
                self.creations = old_creations;
                self.invalidate_read_plan();
                // Les snapshots pris pendant le rejeu raté supposaient le journal modifié.
                self.snapshots.invalidate_from(key);
                restored?;
                Err(e)
            }
        }
    }

    fn rebuild_from_snapshot(
        &mut self,
        key: EventKey,
        new_log: EventLog,
        target_tdb_s: f64,
        progress: &mut dyn FnMut(f64) -> ReplaySlice,
    ) -> Result<AdvanceReport, WorldError> {
        let mut last_refusal = None;
        let mut restored = false;
        for candidate in self.snapshots.candidates_preceding(key) {
            match self.restore_snapshot(&candidate) {
                Ok(()) => {
                    restored = true;
                    break;
                }
                Err(e) => last_refusal = Some(e),
            }
        }
        if !restored {
            return Err(
                last_refusal.unwrap_or_else(|| invalid("aucun snapshot ne précède l'événement"))
            );
        }
        self.log = new_log;
        // Les événements de simulation d'après le curseur restauré sont des conséquences d'un état qui change : retirés,
        // redétectés par la ré-avance (ADR-0021 règle 8).
        self.prune_simulation_events();
        self.prune_statuses();
        self.snapshots.invalidate_from(key);
        let from_tdb_s = self.time_tdb_s;
        let mut report = AdvanceReport::default();
        loop {
            let slice_end = target_tdb_s.min(self.time_tdb_s + SLICE_MAX_S);
            let slice_report = self.advance_to(slice_end)?;
            report.applied.extend(slice_report.applied);
            report.reports.extend(slice_report.reports);
            report.contacts.extend(slice_report.contacts);
            report.skipped.extend(slice_report.skipped);
            let span = target_tdb_s - from_tdb_s;
            let fraction = if span > 0.0 {
                ((self.time_tdb_s - from_tdb_s) / span).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let slice = progress(fraction);
            self.account_compute(slice.compute_s);
            if slice.stop {
                return Err(WorldError::ReplayStopped);
            }
            if self.time_tdb_s >= target_tdb_s {
                return Ok(report);
            }
        }
    }

    // ----------------------------------------------------------------------------------------- application

    fn event_context<'a>(
        &'a self,
        event: EventId,
        t_tdb_s: f64,
        states: &'a dyn StateLookup,
    ) -> EventContext<'a> {
        EventContext {
            t_tdb_s,
            event,
            objects: &self.store,
            states,
            categories: &self.categories,
            first_runtime_object_id: FIRST_RUNTIME_OBJECT_ID,
            known_message_keys: &[],
        }
    }

    /// Applique `envelope` à son instant exact (ADR-0022 point 3) ; le monde est déjà à `t_e`. Le curseur passe, que
    /// l'événement soit appliqué ou ignoré. Seule une erreur de restauration est fatale.
    pub(crate) fn apply_event(
        &mut self,
        envelope: &EventEnvelope,
        report: &mut AdvanceReport,
    ) -> Result<(), WorldError> {
        // Un événement d'une avance longue s'applique à un monde complet (ADR-0033 § 3) ; la boucle rendort ensuite.
        // Une suspension arrivée à sa fin se ferme avant l'événement de même date (avances enchaînées).
        if self
            .suspension
            .as_ref()
            .is_some_and(|s| s.until_tdb_s <= envelope.epoch_tdb_s)
        {
            self.end_suspension()?;
        }
        if envelope.kind.0 != LONG_ADVANCE_KIND {
            self.wake()?;
        }
        let processed = self.process_event(envelope)?;
        // Un événement peut changer l'éclat du Soleil, donc la force des visiteurs réels.
        self.sync_non_gravity()?;
        self.applied = Some(EventKey::from(envelope));
        match processed {
            Processed::Applied(event_report) => {
                self.statuses.insert(envelope.id, EventStatus::Applied);
                report.applied.push(envelope.id);
                if let Some(r) = event_report {
                    report.reports.push((envelope.id, r));
                }
            }
            Processed::Skipped(reason) => {
                self.discard_record(envelope)?;
                self.statuses
                    .insert(envelope.id, EventStatus::Skipped(reason.clone()));
                report.skipped.push((envelope.id, reason));
            }
        }
        Ok(())
    }

    /// `dissolve-subsystem` (natif, lot 1d) : coupe dure à l'instant de l'événement puis repli du système en un bloc, dans
    /// chaque région N-corps qui le porte. Un snapshot « événement » est pris avant (retour arrière, CA-106).
    fn process_dissolve(&mut self, envelope: &EventEnvelope) -> Result<Processed, WorldError> {
        // Notification « lune non liée » sans dissolution (D137) : seule trace au journal, rien à replier.
        if crate::world_contacts::is_moon_notice(&envelope.payload) {
            return Ok(Processed::Applied(None));
        }
        let planet = envelope
            .payload
            .get("system")
            .and_then(serde_json::Value::as_u64)
            .map(ObjectId);
        let rank = planet.and_then(|p| self.systems.as_ref().and_then(|s| s.system_of_planet(p)));
        let Some(rank) = rank else {
            return Ok(Processed::Skipped(SkipReason::of(&invalid(
                "dissolve-subsystem : système inconnu",
            ))));
        };
        // Retrait de la planète ou de la dernière lune (EF-20, lot 1f) : le système a déjà été replié par l'événement utilisateur à
        // cet instant, qui a journalisé celui-ci ; il n'y a plus rien à replier. L'événement n'est pas ignoré : il est la
        // trace de la dissolution (source d'EF-45).
        let removal_motif = envelope
            .payload
            .get("motif")
            .and_then(serde_json::Value::as_str)
            .and_then(pandora_sim::subsystem::BreakMotif::from_label)
            .is_some_and(|m| {
                matches!(
                    m,
                    pandora_sim::subsystem::BreakMotif::PlanetRemoved
                        | pandora_sim::subsystem::BreakMotif::LastMoonRemoved
                        | pandora_sim::subsystem::BreakMotif::Disrupted
                )
            });
        let alive = self.engines.iter().any(|e| {
            e.propagator.fidelity() == pandora_model::Fidelity::NBody
                && e.propagator.has_live_subsystem(rank)
        });
        if removal_motif && !alive {
            return Ok(Processed::Applied(None));
        }
        let before = Arc::new(self.capture());
        self.snapshots.record_event_shared(Arc::clone(&before));
        let mut dissolved = false;
        // Seules les régions N-corps qui portent ce système vivant le dissolvent : une autre région N-corps (sans sous-systèmes,
        // ou qui l'a déjà replié) n'a rien à faire et ne doit pas refuser l'événement (revue m1).
        for engine in &mut self.engines {
            if engine.propagator.fidelity() == pandora_model::Fidelity::NBody
                && engine.propagator.has_live_subsystem(rank)
            {
                engine
                    .propagator
                    .dissolve_subsystem(envelope.epoch_tdb_s, rank)?;
                dissolved = true;
            }
        }
        if !dissolved {
            self.restore_snapshot(&before)?;
            return Ok(Processed::Skipped(SkipReason::of(&invalid(
                "dissolve-subsystem : aucune région N-corps",
            ))));
        }
        self.time_tdb_s = self.time_tdb_s.max(envelope.epoch_tdb_s);
        Ok(Processed::Applied(None))
    }

    fn process_event(&mut self, envelope: &EventEnvelope) -> Result<Processed, WorldError> {
        fn skip(e: &WorldError) -> Result<Processed, WorldError> {
            Ok(Processed::Skipped(SkipReason::of(e)))
        }
        if envelope.kind.0 == crate::world_contacts::DISSOLVE_KIND {
            return self.process_dissolve(envelope);
        }
        let Some(registries) = self.registries.clone() else {
            return skip(&WorldError::EventsUnavailable);
        };
        let Some(event_type) = registries.events.get(&envelope.kind) else {
            return skip(&WorldError::Event(EventError::UnknownKind(
                envelope.kind.clone(),
            )));
        };
        let t_e = envelope.epoch_tdb_s;
        let mut payload = envelope.payload.clone();
        if envelope.schema_version != event_type.schema_version() {
            match event_type.migrate(envelope.schema_version, payload) {
                Ok(migrated) => payload = migrated,
                Err(e) => return skip(&WorldError::Event(e)),
            }
        }
        // `apply` à blanc : fonction pure des états à `t_e` lus dans les polynômes (ADR-0005).
        let (outcome, marks, recorded) = {
            let states = WorldStates {
                world: self,
                t_tdb_s: t_e,
            };
            let ctx = self.event_context(envelope.id, t_e, &states);
            (
                event_type.apply(&payload, &ctx),
                event_type.system_marks(&payload, &ctx),
                event_type.record(&payload, &ctx),
            )
        };
        let outcome = match outcome {
            Ok(outcome) => outcome,
            Err(e) => return skip(&WorldError::Event(e)),
        };
        // Pas de place pour un corps de plus : le même événement, sans ce corps.
        let (outcome, marks, recorded) = if self.adds_beyond_the_cap(&payload, &outcome.changes) {
            let Some(fewer) = event_type.with_fewer_bodies(&payload) else {
                return skip(&invalid(
                    "région N-corps : plafond de corps massifs atteint",
                ));
            };
            let states = WorldStates {
                world: self,
                t_tdb_s: t_e,
            };
            let ctx = self.event_context(envelope.id, t_e, &states);
            match event_type.apply(&fewer, &ctx) {
                Ok(outcome) => (
                    outcome,
                    event_type.system_marks(&fewer, &ctx),
                    event_type.record(&fewer, &ctx),
                ),
                Err(e) => return skip(&WorldError::Event(e)),
            }
        } else {
            (outcome, marks, recorded)
        };
        // Rapport de système (EF-66) : lecture avant, puis après.
        let watch = self.watch_system(&outcome.changes, marks, t_e);
        let processed = self.apply_outcome(envelope, outcome, t_e)?;
        if let (Processed::Applied(_), Some(payload)) = (&processed, recorded) {
            // Même clé : la place au journal et le curseur ne changent pas.
            self.log = self.log.without(envelope.id).with(EventEnvelope {
                payload,
                schema_version: event_type.schema_version(),
                ..envelope.clone()
            })?;
        }
        Ok(self.conclude_system(envelope.id, watch, processed))
    }

    /// Une rupture qui ajoute un corps à une région qui ne peut plus le porter.
    fn adds_beyond_the_cap(&self, payload: &serde_json::Value, changes: &[Change]) -> bool {
        let adds = changes
            .iter()
            .any(|c| matches!(c, Change::AddObject { .. }));
        let split = payload
            .get("object")
            .and_then(serde_json::Value::as_u64)
            .filter(|_| {
                changes
                    .iter()
                    .any(|c| matches!(c, Change::SetCategory { .. }))
            });
        match split.and_then(|id| self.index.get(&ObjectId(id))) {
            Some(&(rank, local)) if adds => !self.engines[rank].propagator.fits_a_fragment(local),
            _ => false,
        }
    }

    /// Un événement ignoré ne garde au journal aucune donnée d'une application passée (rejeu, import).
    fn discard_record(&mut self, envelope: &EventEnvelope) -> Result<(), WorldError> {
        let payload = self
            .registries
            .as_ref()
            .and_then(|r| r.events.get(&envelope.kind))
            .and_then(|t| t.discard_record(&envelope.payload));
        if let Some(payload) = payload {
            self.log = self.log.without(envelope.id).with(EventEnvelope {
                payload,
                ..envelope.clone()
            })?;
        }
        Ok(())
    }

    /// Applique le résultat d'`apply`, selon sa nature.
    fn apply_outcome(
        &mut self,
        envelope: &EventEnvelope,
        outcome: EventOutcome,
        t_e: f64,
    ) -> Result<Processed, WorldError> {
        fn skip(e: &WorldError) -> Result<Processed, WorldError> {
            Ok(Processed::Skipped(SkipReason::of(e)))
        }
        if let [
            Change::Suspend {
                until_tdb_s,
                follow_moons,
                ..
            },
        ] = outcome.changes[..]
        {
            return Ok(self.process_suspend(envelope, until_tdb_s, follow_moons));
        }
        let class = match classify(self, &outcome.changes) {
            Ok(class) => class,
            Err(e) => return skip(&e),
        };
        // Création d'une région (ADR-0030) : chemin propre, avant le classement (la région n'existe pas encore).
        if outcome
            .changes
            .iter()
            .any(|c| matches!(c, Change::AddRegion { .. }))
        {
            return self.process_add_region(envelope, outcome, t_e);
        }
        // Le primaire d'une région analytique ou figée ne se retire pas (celui d'une région N-corps, si : spec § 5.3).
        if let Err(e) = self.check_primary_kept(&outcome.changes) {
            return skip(&e);
        }
        // Changement de niveau (lot P5d) : chemin propre, `plan_massive` n'est pas atteint par `SetFidelity`.
        if outcome
            .changes
            .iter()
            .any(|c| matches!(c, Change::SetFidelity { .. }))
        {
            return self.process_fidelity(outcome, t_e);
        }
        // Classe `Massif` (lot P5b) : coupe exacte, plan et refus avant toute coupe, recouvrement sur l'état exact.
        if class == EventClass::Massive {
            return self.process_massive(envelope, outcome, t_e);
        }
        // Snapshot « événement » : curseur avant E, en un point de synchronisation (ADR-0022 point 3.3).
        let before = Arc::new(self.capture());
        self.snapshots.record_event_shared(Arc::clone(&before));
        let mut mutated = false;
        for change in &outcome.changes {
            if let Err(e) = self.apply_change(change, envelope, t_e) {
                if mutated {
                    // Changement partiel : retour à l'état d'avant l'événement (ADR-0021 règle 6).
                    self.restore_snapshot(&before)?;
                }
                return skip(&e);
            }
            mutated = true;
        }
        Ok(Processed::Applied(outcome.report))
    }

    /// Aucun changement ne retire le primaire d'une région qui n'est pas N-corps.
    pub(crate) fn check_primary_kept(&self, changes: &[Change]) -> Result<(), WorldError> {
        for change in changes {
            if let Change::RemoveObject { id } = change
                && let Some(&(rank, _)) = self.index.get(id)
                && self.regions[rank].fidelity != pandora_model::Fidelity::NBody
                && self.regions[rank].primary == Some(*id)
            {
                return Err(WorldError::EventRemovesPrimary(*id));
            }
        }
        Ok(())
    }

    fn locate(&self, id: ObjectId) -> Result<(usize, usize), WorldError> {
        self.index.get(&id).copied().ok_or(WorldError::Model(
            pandora_model::ModelError::UnknownObject(id),
        ))
    }

    /// Un changement de masse-test (ou de région sans synchronisation) : propagateur, magasin, `locals`, `index`,
    /// provenance. Le magasin est validé avant de toucher le propagateur, et n'est écrit qu'après lui.
    pub(crate) fn apply_change(
        &mut self,
        change: &Change,
        envelope: &EventEnvelope,
        t_e: f64,
    ) -> Result<(), WorldError> {
        match change {
            Change::AddObject { object, .. } => {
                let rank = self
                    .regions
                    .iter()
                    .position(|r| r.id == object.region)
                    .ok_or_else(|| invalid(format!("région {} inconnue", object.region.0)))?;
                let store = self.store.with_object(object.clone(), &self.categories)?;
                let view = self.region_view(rank, change);
                self.engines[rank].propagator.apply(&view, None)?;
                let locals = Arc::make_mut(&mut self.engines[rank].locals);
                locals.push(object.id);
                self.index.insert(object.id, (rank, locals.len() - 1));
                self.store = store;
                // Un `AddObject` rejoué ou importé porte le compteur à max(valeur, id + 1) (ADR-0021 règle 7).
                self.next_runtime_object_id = self
                    .next_runtime_object_id
                    .max(object.id.0.saturating_add(1));
                self.creations.insert(object.id, envelope.id);
                self.invalidate_read_plan();
            }
            Change::RemoveObject { id } => {
                let (rank, local) = self.locate(*id)?;
                let store = self.store.without(*id)?;
                self.engines[rank].propagator.apply(change, Some(local))?;
                Arc::make_mut(&mut self.engines[rank].locals).remove(local);
                self.store = store;
                self.rebuild_index();
            }
            Change::SetState { id, .. } => {
                let (rank, local) = self.locate(*id)?;
                let (_, previous) = self.local_state(*id, t_e)?;
                let object = self.store.get(*id).ok_or(WorldError::Model(
                    pandora_model::ModelError::UnknownObject(*id),
                ))?;
                // ADR-0020 : la provenance d'origine (dont l'époque d'un état `Derived`) survit dans `Original::State`.
                let replaced = Original::State {
                    state: previous,
                    epoch_tdb_s: t_e,
                    provenance: Box::new(object.state_provenance.clone()),
                };
                let provenance = Provenance::modified(envelope.id, replaced, None);
                let store = self.store.with_state_provenance(*id, provenance)?;
                self.engines[rank].propagator.apply(change, Some(local))?;
                self.store = store;
                self.invalidate_read_plan();
            }
            Change::SetProperty { id, key, quantity } => {
                let (rank, local) = self.locate(*id)?;
                // ADR-0024 : une grandeur recalculée par une loi garde son origine et la loi.
                let recorded = recorded_quantity(&self.store, *id, key, quantity, envelope.id);
                let store =
                    self.store
                        .with_property(*id, key.clone(), recorded, &self.categories)?;
                let view = self.region_view(rank, change);
                self.engines[rank].propagator.apply(&view, Some(local))?;
                self.store = store;
                self.invalidate_read_plan();
                // Rayon ou masse d'une masse-test : copie vers la détection de contact (C4 du plan P6).
                self.sync_contact_props_of(*id)?;
            }
            Change::Kick { .. } => {
                return Err(invalid(
                    "Kick : corps massif d'une région N-corps seulement",
                ));
            }
            Change::SetCategory { .. } => {
                return Err(invalid(
                    "SetCategory : corps massif d'une région N-corps seulement",
                ));
            }
            Change::AddRegion { .. } => {
                return Err(invalid(
                    "AddRegion : traité par process_add_region, jamais par apply_change",
                ));
            }
            Change::Suspend { .. } => {
                return Err(invalid(
                    "Suspend : traité par process_suspend, jamais par apply_change",
                ));
            }
            Change::SetFidelity { .. } => {
                return Err(invalid(
                    "SetFidelity : traité par process_fidelity, jamais par apply_change",
                ));
            }
        }
        Ok(())
    }
}

impl World {
    /// Remplace le journal d'un monde neuf (importé : lot P8, ou référence d'un test d'annulation) : mêmes enveloppes,
    /// ids et `seq` conservés (ADR-0021, preuves : jamais une seconde saisie). Les compteurs passent au-delà des
    /// identifiants du journal. Le monde doit être à son ancre, sans événement traité.
    ///
    /// # Errors
    /// Monde déjà avancé ou journal non vide ; événement antérieur à l'ancre ; événement de simulation
    /// (`SimulationEventImported`, ADR-0021 règle 8 : une conséquence se redétecte, elle ne s'importe pas) ; `EventId`, `seq` ou
    /// `ObjectId` créé au-delà de `MAX_USER_IDENTIFIER` (`Scenario(LimitExceeded)`, revue P8 M1).
    pub fn with_event_log(mut self, log: EventLog) -> Result<Self, WorldError> {
        if !self.log.is_empty() || self.applied.is_some() || self.time_tdb_s != self.anchor_tdb_s()
        {
            return Err(invalid(
                "journal importé : le monde doit être à son ancre, sans événement",
            ));
        }
        let anchor_tdb_s = self.anchor_tdb_s();
        // Époques normalisées (`-0.0` -> `0.0`) : mêmes clés qu'à la saisie. En O(n log n) (`from_envelopes`) : des `with`
        // successifs recopieraient tout le vecteur à chaque insertion (O(n²), plan P8 E6).
        let log = EventLog::from_envelopes(log.iter().cloned().collect())?;
        check_log_identifiers(&log, self.registries.as_deref())?;
        for e in log.iter() {
            if e.origin == EventOrigin::Simulation {
                return Err(WorldError::SimulationEventImported(e.id));
            }
            if e.epoch_tdb_s < anchor_tdb_s {
                return Err(WorldError::EventBeforeAnchor {
                    epoch_tdb_s: e.epoch_tdb_s,
                    anchor_tdb_s,
                });
            }
            self.next_event_id = self.next_event_id.max(e.id.0.saturating_add(1));
            self.next_seq = self.next_seq.max(e.seq.saturating_add(1));
        }
        // Les identifiants que les événements créent (ADR-0021 règle 7) : ils ne doivent pas être réattribués à une
        // saisie ultérieure, même si l'événement n'est pas encore appliqué.
        if let Some(registries) = self.registries.clone() {
            for e in log.iter() {
                if let Some(event_type) = registries.events.get(&e.kind) {
                    for id in event_type.created_object_ids(&e.payload) {
                        self.next_runtime_object_id =
                            self.next_runtime_object_id.max(id.saturating_add(1));
                    }
                    for id in event_type.created_region_ids(&e.payload) {
                        self.next_region_id = self.next_region_id.max(id.saturating_add(1));
                    }
                }
            }
        }
        self.log = log;
        Ok(self)
    }

    /// État de l'objet dans le repère LOCAL de sa région à `t_tdb_s` (celui des `StateVector` des événements).
    pub fn local_state_of(&self, id: ObjectId, t_tdb_s: f64) -> Option<StateVector> {
        self.local_state(id, t_tdb_s).ok().map(|(_, s)| s)
    }

    /// Classe d'un ensemble de changements (ADR-0022 point 1), sans rien appliquer.
    ///
    /// # Errors
    /// Cible ou catégorie inconnue.
    pub fn classify_changes(&self, changes: &[Change]) -> Result<EventClass, WorldError> {
        classify(self, changes)
    }

    /// Classe, instant et curseur de chaque place de snapshot (diagnostic et tests, ADR-0021 règle 4).
    pub fn snapshot_cursors(&self) -> Vec<(crate::SnapshotClass, f64, Option<EventKey>)> {
        self.snapshots.cursors()
    }

    /// Statuts de tous les événements du journal, dans l'ordre des identifiants.
    pub fn event_statuses(&self) -> BTreeMap<EventId, EventStatus> {
        self.log
            .iter()
            .map(|e| {
                (
                    e.id,
                    self.statuses
                        .get(&e.id)
                        .cloned()
                        .unwrap_or(EventStatus::Pending),
                )
            })
            .collect()
    }
}
