//! Partie instantanée (lot U4j, ADR-0027, A-39, EF-31b, D82) : `to_game` écrit l'univers tel qu'il est, `from_game`
//! le reconstruit SANS rejeu et rend un monde dont la suite est bit-identique à celle de la simulation non interrompue
//! (même binaire, ADR-0027 point 5).
//!
//! `to_game` prend un snapshot du monde (`capture`, ADR-0015) et lui joint ce que le monde garde hors snapshot : journal,
//! statuts, `creations`, compteurs, origine rejouable, empreintes (ADR-0027 point 2). [`GameSource`] est la même
//! capture, détachée du monde vivant : l'hôte la clone sous le verrou puis travaille hors du verrou (point 4).
//!
//! `from_game` est un constructeur : il ne touche aucun monde existant, donc un refus laisse tout intact (ENF-19). Il
//! enchaîne les contrôles du point 7 que le conteneur (`pandora_scenario::save`) ne connaît pas : plage de dates, types
//! d'événements et charges utiles, clés de message, provenance, codecs et cohérence des régions ; puis `instantiate`
//! par région et `World::from_parts` à l'instant enregistré, qui devient l'ancre de retour arrière.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use pandora_data::FIRST_RUNTIME_OBJECT_ID;
use pandora_events::{
    EventContext, EventEnvelope, EventKey, EventLog, EventOrigin, Registries, StateLookup,
};
use pandora_model::{
    DynamicsRole, EventId, FileDigest, Object, ObjectId, ObjectStore, Original, Provenance,
};
use pandora_scenario::save::{
    SAVE_FORMAT_ID, SAVE_VERSION, SaveCreation, SaveEventKey, SaveEventStatus, SaveFile,
    SaveHeader, SaveOrigin, SaveSection, SaveStatus, check_known_codecs,
};
use pandora_scenario::{
    ImportError, ImportWarning, Settings, TestMassSetName, ViewState, check_identifier,
};

use crate::error::WorldError;
use crate::event_status::{EventStatus, SkipReason};
use crate::region::codec::{KNOWN_CODECS, decode_snapshot};
use crate::region::{PropagatorSnapshot, RebuildContext, ReplayBudget};
use crate::snapshots::WorldSnapshot;
use crate::solar_build::SolarBuild;
use crate::time::{T0_MIN_TDB_S, check_sim_range_tdb_s, check_start_range_tdb_s};
use crate::world::{Origin, RegionSlot, World};
use crate::world_scenario::check_long_advances;
use crate::world_scenario::{check_log_identifiers, set_name};

/// Ce que le monde ne connaît pas et que l'hôte fournit à l'enregistrement (A-39).
#[derive(Debug, Clone)]
pub struct GameMeta {
    pub app_version: String,
    /// Commit du build ; `""` : fichier non lié à un build (partie de démo).
    pub build_id: String,
    /// Réglages du temps de l'horloge de l'hôte (`solar_1pn` est écrit à `true` : le monde l'impose en E1.1).
    pub settings: Settings,
    pub view: Option<ViewState>,
}

/// Ce que `to_game` lit d'un monde : un snapshot et les parties du monde hors snapshot.
struct Parts<'a> {
    snapshot: &'a WorldSnapshot,
    log: &'a EventLog,
    statuses: &'a BTreeMap<EventId, EventStatus>,
    creations: &'a BTreeMap<ObjectId, EventId>,
    /// `next_event_id`, `next_seq`, `next_runtime_object_id`, `next_simulation_seq`.
    counters: [u64; 4],
    next_region_id: u32,
    origin: &'a Origin,
    grid_epoch_tdb_s: f64,
    digests: &'a [FileDigest],
    test_mass_set: Option<TestMassSetName>,
}

fn skip_to_save(status: &EventStatus) -> SaveStatus {
    match status {
        EventStatus::Skipped(reason) => SaveStatus::Skipped {
            key: reason.key.to_owned(),
            args: reason.args.clone(),
        },
        EventStatus::Applied | EventStatus::Pending => SaveStatus::Applied,
    }
}

/// Le fichier de la partie : l'en-tête décrit, les sections encodent. Les événements de simulation de clé > `applied`
/// sont retirés (ADR-0021 règle 8), avec les statuts et créations des événements non traités.
fn file_from_parts(p: &Parts<'_>, meta: &GameMeta) -> Result<SaveFile, WorldError> {
    let snapshot = p.snapshot;
    let applied = snapshot.applied;
    let processed = |id: &EventId| {
        p.log
            .get(*id)
            .is_some_and(|e| applied.is_some_and(|a| EventKey::from(e) <= a))
    };
    let events: Vec<EventEnvelope> = p
        .log
        .iter()
        .filter(|e| {
            e.origin == EventOrigin::User || applied.is_some_and(|a| EventKey::from(*e) <= a)
        })
        .cloned()
        .collect();
    let statuses = p
        .statuses
        .iter()
        .filter(|(id, status)| processed(id) && !matches!(status, EventStatus::Pending))
        .map(|(id, status)| SaveEventStatus {
            event: *id,
            status: skip_to_save(status),
        })
        .collect();
    let creations = p
        .creations
        .iter()
        // Un objet retiré depuis sa création n'est plus au magasin : son entrée ne servirait plus (les dates antérieures
        // à l'ancre ne sont plus joignables) et le conteneur la refuse.
        .filter(|(object, event)| processed(event) && snapshot.store.get(**object).is_some())
        .map(|(object, event)| SaveCreation {
            object: *object,
            event: *event,
        })
        .collect();
    let mut sections = Vec::with_capacity(snapshot.propagators.len());
    let mut descriptions = Vec::with_capacity(snapshot.propagators.len());
    for (region, propagator) in snapshot.regions.iter().zip(&snapshot.propagators) {
        let (codec, version) = propagator
            .codec()
            .ok_or(WorldError::SaveMismatch { what: "regions" })?;
        propagator.check_writable()?;
        let mut bytes = Vec::new();
        propagator.encode(&mut bytes);
        descriptions.push(SaveSection::describe(region.id, codec, version, &bytes));
        sections.push(bytes);
    }
    let [
        next_event_id,
        next_seq,
        next_runtime_object_id,
        next_simulation_seq,
    ] = p.counters;
    let header = SaveHeader {
        format: SAVE_FORMAT_ID.to_owned(),
        version: SAVE_VERSION,
        app_version: meta.app_version.clone(),
        build_id: meta.build_id.clone(),
        present_tdb_s: snapshot.t_tdb_s,
        origin: SaveOrigin {
            t0_tdb_s: p.origin.t0_tdb_s,
            regions: p.origin.regions.as_ref().clone(),
        },
        data_digests: p.digests.to_vec(),
        test_mass_set: p.test_mass_set,
        settings: Settings {
            solar_1pn: true,
            ..meta.settings
        },
        view: meta.view,
        grid_epoch_tdb_s: p.grid_epoch_tdb_s,
        applied: applied.map(|k| SaveEventKey {
            epoch_tdb_s: k.epoch_tdb_s,
            seq: k.seq,
        }),
        next_event_id,
        next_seq,
        next_runtime_object_id,
        next_simulation_seq,
        // Écrit seulement si une région a été créée : une partie sans région créée est celle d'E1.2, octet pour octet.
        next_region_id: (p.next_region_id > 1).then_some(p.next_region_id),
        regions: snapshot.regions.as_ref().clone(),
        locals: snapshot.locals.iter().map(|l| l.as_ref().clone()).collect(),
        store: snapshot.store.iter().cloned().collect(),
        events,
        statuses,
        creations,
        sections: descriptions,
    };
    Ok(SaveFile { header, sections })
}

/// Une capture du monde à `present_tdb_s`, détachée du monde vivant (ADR-0027 point 4) : le snapshot (`Arc`), le journal,
/// les statuts, les créations et les compteurs, clonés sous le verrou. [`Self::to_file`] en fait un fichier de partie,
/// que `World::from_game` charge en monde temporaire ; l'hôte l'avance jusqu'à la date présentée, puis `to_game`.
pub struct GameSource {
    snapshot: Arc<WorldSnapshot>,
    log: EventLog,
    statuses: BTreeMap<EventId, EventStatus>,
    creations: BTreeMap<ObjectId, EventId>,
    counters: [u64; 4],
    next_region_id: u32,
    origin: Origin,
    grid_epoch_tdb_s: f64,
    digests: Vec<FileDigest>,
    test_mass_set: Option<TestMassSetName>,
}

impl GameSource {
    /// Instant du snapshot retenu, s TDB (<= la date demandée).
    pub fn snapshot_tdb_s(&self) -> f64 {
        self.snapshot.t_tdb_s
    }

    /// Monde temporaire à `snapshot_tdb_s`, de confiance (voir `World::from_game_with`) ; l'hôte l'avance ensuite
    /// jusqu'à la date présentée.
    ///
    /// # Errors
    /// Celles de `to_file` et de `World::from_game`.
    pub fn into_world(
        &self,
        reg: Arc<Registries>,
        build: &SolarBuild<'_>,
        meta: &GameMeta,
    ) -> Result<World, WorldError> {
        let file = self.to_file(meta)?;
        World::from_game_with(reg, build, &file, None).map(|(w, _)| w)
    }

    /// Le fichier de partie de cette capture (à `snapshot_tdb_s`, sans écrire de fichier).
    ///
    /// # Errors
    /// `SaveMismatch { regions }` : un propagateur sans codec.
    pub fn to_file(&self, meta: &GameMeta) -> Result<SaveFile, WorldError> {
        file_from_parts(
            &Parts {
                snapshot: &self.snapshot,
                log: &self.log,
                statuses: &self.statuses,
                creations: &self.creations,
                counters: self.counters,
                next_region_id: self.next_region_id,
                origin: &self.origin,
                grid_epoch_tdb_s: self.grid_epoch_tdb_s,
                digests: &self.digests,
                test_mass_set: self.test_mass_set,
            },
            meta,
        )
    }
}

impl World {
    fn game_parts<'a>(&'a self, snapshot: &'a WorldSnapshot) -> Parts<'a> {
        Parts {
            snapshot,
            log: &self.log,
            statuses: &self.statuses,
            creations: &self.creations,
            counters: [
                self.next_event_id,
                self.next_seq,
                self.next_runtime_object_id,
                self.next_simulation_seq,
            ],
            next_region_id: self.next_region_id,
            origin: &self.origin,
            grid_epoch_tdb_s: self.grid_epoch_tdb_s,
            digests: &self.data_digests,
            test_mass_set: self.test_mass_index.as_ref().map(|i| set_name(i.set)),
        }
    }

    /// Partie de l'état courant (A-39) : le monde doit être à l'instant voulu (l'hôte l'appelle sur le monde temporaire).
    /// Lecture seule.
    ///
    /// # Errors
    /// `SaveMismatch { regions }` : un propagateur sans codec (région de test).
    pub fn to_game(&self, meta: &GameMeta) -> Result<SaveFile, WorldError> {
        if self.suspension.is_some() {
            return Err(WorldError::AdvanceInProgress);
        }
        let snapshot = self.capture();
        file_from_parts(&self.game_parts(&snapshot), meta)
    }

    /// Capture détachée pour la date `present_tdb_s` (ADR-0027 point 4) : une capture du monde vivant s'il est exactement
    /// à cette date, sinon le snapshot le plus récent d'instant <= la date (l'ancre au pire). Lecture seule.
    ///
    /// # Errors
    /// Celles de `check_rewind` : date hors plage, avant l'ancre ou après l'instant du monde.
    pub fn game_source(&self, present_tdb_s: f64) -> Result<GameSource, WorldError> {
        self.check_rewind(present_tdb_s)?;
        if present_tdb_s == self.time_tdb_s && self.suspension.is_some() {
            return Err(WorldError::AdvanceInProgress);
        }
        let snapshot = if present_tdb_s == self.time_tdb_s {
            Arc::new(self.capture())
        } else {
            self.snapshots
                .latest_before(present_tdb_s)
                .ok_or(WorldError::RewindBeforeAnchor {
                    t_tdb_s: present_tdb_s,
                    anchor_tdb_s: self.anchor_tdb_s(),
                })?
        };
        let parts = self.game_parts(&snapshot);
        let counters = parts.counters;
        Ok(GameSource {
            log: self.log.clone(),
            statuses: self.statuses.clone(),
            creations: self.creations.clone(),
            counters,
            next_region_id: self.next_region_id,
            origin: self.origin.clone(),
            grid_epoch_tdb_s: self.grid_epoch_tdb_s,
            digests: self.data_digests.clone(),
            test_mass_set: parts.test_mass_set,
            snapshot,
        })
    }

    /// Monde neuf à `file.header.present_tdb_s`, qui est son ancre ; `build.test_masses` est le jeu nommé par le fichier,
    /// chargé sans repli (ADR-0019 point 5). Aucun rejeu : la reprise est bit-identique pour le même binaire.
    ///
    /// Les avertissements sont ceux des empreintes de `data/` qui diffèrent. `known_message_keys` : `i18n::keys::ALL`
    /// côté application ; vide : aucune clé de message n'est acceptée dans la partie.
    ///
    /// # Errors
    /// `SaveMismatch` (`test-mass-set`, `regions`, `locals`, `journal`), `SaveSimulationEvent`, `SaveProvenance`,
    /// `Save(Section)` (codec inconnu), `Scenario` (date hors plage, clé de message inconnue, identifiant hors borne),
    /// `Event` (type d'événement inconnu, charge utile invalide), `Sim` (section illisible), `Model` (objet invalide),
    /// ou une erreur de `instantiate` et de `from_parts`.
    pub fn from_game(
        reg: Arc<Registries>,
        build: &SolarBuild<'_>,
        file: &SaveFile,
        known_message_keys: &[&str],
    ) -> Result<(World, Vec<ImportWarning>), WorldError> {
        Self::from_game_with(reg, build, file, Some(known_message_keys))
    }

    /// `from_game`, `None` : fichier de confiance, produit à l'instant par `to_file` (monde temporaire de
    /// l'enregistrement) ; les clés de message et les charges utiles, déjà acceptées par le monde vivant, ne sont pas
    /// revérifiées. Les contrôles de structure et de cohérence restent faits.
    pub(crate) fn from_game_with(
        reg: Arc<Registries>,
        build: &SolarBuild<'_>,
        file: &SaveFile,
        known_message_keys: Option<&[&str]>,
    ) -> Result<(World, Vec<ImportWarning>), WorldError> {
        let h = &file.header;
        let built_set = build.test_masses.as_ref().map(|i| set_name(i.set));
        if h.test_mass_set != built_set {
            return Err(WorldError::SaveMismatch {
                what: "test-mass-set",
            });
        }
        check_dates(h)?;
        check_known_codecs(file, KNOWN_CODECS).map_err(WorldError::Save)?;
        let log = check_journal(h, &reg, known_message_keys)?;
        let statuses = statuses_of(h, known_message_keys)?;
        let store = store_of(h, &reg, build, &log, known_message_keys)?;
        let (slots, oblate, systems, flat_planets) = slots_of(file, &reg, build)?;
        let mut world = World::from_restored_parts(
            reg.categories.clone(),
            store,
            slots,
            h.present_tdb_s,
            build.cfg.clone(),
        )?
        .with_registries(reg);
        if world.regions.as_slice() != h.regions.as_slice() {
            return Err(WorldError::SaveMismatch { what: "regions" });
        }
        let applied = h.applied.map(|k| EventKey::new(k.epoch_tdb_s, k.seq));
        world.oblate = oblate;
        // Éléments de rotation du jeu de données (lot 3g) : l'orientation publiée ne dépend que de (corps, t), jamais du fichier.
        world.set_orientations(Arc::new(
            crate::orientation::OrientationTable::from_dataset(build.ds)?,
        ));
        // Constantes des sous-systèmes (lot 1d d'E1.2) : journalisation d'une dissolution, restauration des snapshots, niveau
        // analytique d'un membre. Sans elles un monde rechargé ignorerait la hiérarchie de sa propre région.
        world.systems = systems;
        world.flat_planets = flat_planets;
        world.log = log;
        world.applied = applied;
        world.statuses = statuses;
        world.creations = h.creations.iter().map(|c| (c.object, c.event)).collect();
        world.invalidate_read_plan();
        world.next_event_id = h.next_event_id;
        world.next_seq = h.next_seq;
        world.next_runtime_object_id = h.next_runtime_object_id;
        world.next_simulation_seq = h.next_simulation_seq;
        world.next_region_id = next_region_id_of(h, &world)?;
        world.origin = Origin {
            t0_tdb_s: h.origin.t0_tdb_s,
            regions: Arc::new(h.origin.regions.clone()),
        };
        world.grid_epoch_tdb_s = h.grid_epoch_tdb_s;
        world.data_digests = h.data_digests.clone();
        world.test_mass_index = build.test_masses.clone();
        if !world.snapshots.set_anchor_applied(applied) {
            return Err(WorldError::SaveMismatch { what: "counters" });
        }
        let warnings = digest_warnings(build, &h.data_digests);
        Ok((world, warnings))
    }
}

/// Prochain `RegionId` d'une partie : celui du fichier, sinon le plus grand identifiant connu (régions et événements) + 1.
/// Un champ qui ne dépasse pas ces identifiants est refusé (ADR-0030 point 8).
fn next_region_id_of(h: &SaveHeader, world: &World) -> Result<u32, WorldError> {
    let registries = world
        .registries
        .as_ref()
        .ok_or(WorldError::EventsUnavailable)?;
    let journal = world.log.iter().flat_map(|e| {
        registries
            .events
            .get(&e.kind)
            .map_or_else(Vec::new, |t| t.created_region_ids(&e.payload))
    });
    let highest = h
        .regions
        .iter()
        .map(|r| r.id.0)
        .chain(journal)
        .max()
        .unwrap_or(0);
    match h.next_region_id {
        None => Ok(highest.saturating_add(1)),
        Some(next) if next > highest => Ok(next),
        Some(_) => Err(WorldError::SaveMismatch { what: "counters" }),
    }
}

/// Dates finies et dans leur plage (origine : plage de départ ; présent : plage de simulation ; ancre : de `T0_MIN_TDB_S` à
/// l'origine) ; origine <= présent (déjà contrôlé par le conteneur, défense en profondeur).
fn check_dates(h: &SaveHeader) -> Result<(), WorldError> {
    let out_of_range = |t| WorldError::Scenario(ImportError::EpochOutOfRange(t));
    let t0 = h.origin.t0_tdb_s;
    check_start_range_tdb_s(t0).map_err(|_| out_of_range(t0))?;
    let present = h.present_tdb_s;
    check_sim_range_tdb_s(present).map_err(|_| out_of_range(present))?;
    // L'ancre est le nœud de la grille des données : dans la plage de départ, jamais après T0.
    let grid = h.grid_epoch_tdb_s;
    if !(T0_MIN_TDB_S..=t0).contains(&grid) {
        return Err(out_of_range(grid));
    }
    if h.origin.t0_tdb_s > h.present_tdb_s {
        return Err(WorldError::SaveMismatch { what: "regions" });
    }
    Ok(())
}

/// Import sans objet ni état : les charges utiles se valident sans le monde (le monde valide les références à
/// l'application, comme à l'import d'un scénario).
struct NoStates;

impl StateLookup for NoStates {
    fn state(&self, _: ObjectId) -> Option<pandora_model::StateVector> {
        None
    }
}

/// Journal de la partie : types connus de schéma courant, charges utiles valides, identifiants bornés, événements de
/// simulation de clé <= `applied`.
fn check_journal(
    h: &SaveHeader,
    reg: &Registries,
    known_message_keys: Option<&[&str]>,
) -> Result<EventLog, WorldError> {
    let applied = h.applied.map(|k| EventKey::new(k.epoch_tdb_s, k.seq));
    let empty = ObjectStore::empty().with_min_next_id(FIRST_RUNTIME_OBJECT_ID);
    for e in &h.events {
        if check_sim_range_tdb_s(e.epoch_tdb_s).is_err() {
            return Err(WorldError::Scenario(ImportError::EpochOutOfRange(
                e.epoch_tdb_s,
            )));
        }
        if e.origin == EventOrigin::Simulation && applied.is_none_or(|a| EventKey::from(e) > a) {
            return Err(WorldError::SaveSimulationEvent(e.id));
        }
        // `dissolve-subsystem` (lot 1d d'E1.2) est natif du monde et absent des registres : conséquence de simulation seulement,
        // jamais un événement d'utilisateur (le contrôle d'origine d'au-dessus ne couvre que ceux d'après `applied`).
        if e.kind.0 == crate::world_contacts::DISSOLVE_KIND {
            if e.origin != EventOrigin::Simulation {
                return Err(pandora_events::EventError::UnknownKind(e.kind.clone()).into());
            }
            continue;
        }
        let t = reg
            .events
            .get(&e.kind)
            .ok_or_else(|| pandora_events::EventError::UnknownKind(e.kind.clone()))?;
        if e.schema_version != t.schema_version() {
            return Err(pandora_events::EventError::UnsupportedVersion {
                kind: e.kind.clone(),
                version: e.schema_version,
            }
            .into());
        }
        let Some(known_message_keys) = known_message_keys else {
            continue;
        };
        let ctx = EventContext {
            t_tdb_s: e.epoch_tdb_s,
            event: e.id,
            objects: &empty,
            states: &NoStates,
            categories: &reg.categories,
            first_runtime_object_id: FIRST_RUNTIME_OBJECT_ID,
            known_message_keys,
        };
        t.validate(&e.payload, &ctx)?;
    }
    let log = EventLog::from_envelopes(h.events.clone())?;
    check_log_identifiers(&log, Some(reg))?;
    check_long_advances(log.iter(), h.present_tdb_s)?;
    Ok(log)
}

static SKIP_KEYS: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());

/// La clé `'static` d'un motif d'événement ignoré. Seules les clés que l'appelant a déclarées connues arrivent ici : leur
/// nombre est borné par celui des messages de l'application, la mémoire retenue ne croît donc pas avec les chargements.
fn intern(key: &str) -> &'static str {
    let mut set = SKIP_KEYS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    match set.get(key) {
        Some(known) => known,
        None => {
            let leaked: &'static str = Box::leak(key.to_owned().into_boxed_str());
            set.insert(leaked);
            leaked
        }
    }
}

fn check_message_key(key: &str, known: Option<&[&str]>) -> Result<(), WorldError> {
    if known.is_none_or(|k| k.contains(&key)) {
        Ok(())
    } else {
        Err(WorldError::Scenario(ImportError::UnknownMessageKey(
            key.to_owned(),
        )))
    }
}

fn statuses_of(
    h: &SaveHeader,
    known_message_keys: Option<&[&str]>,
) -> Result<BTreeMap<EventId, EventStatus>, WorldError> {
    h.statuses
        .iter()
        .map(|s| {
            let status = match &s.status {
                SaveStatus::Applied => EventStatus::Applied,
                SaveStatus::Skipped { key, args } => {
                    check_message_key(key, known_message_keys)?;
                    EventStatus::Skipped(SkipReason {
                        key: intern(key),
                        args: args.clone(),
                    })
                }
            };
            Ok((s.event, status))
        })
        .collect()
}

/// Les événements que cite une provenance (`Created`, `Modified`, y compris l'original et la règle), les clés de message
/// d'une provenance spéculative.
fn provenance_refs<'a>(p: &'a Provenance, events: &mut Vec<EventId>, keys: &mut Vec<&'a str>) {
    match p {
        Provenance::Created { event } => events.push(*event),
        Provenance::Modified {
            event,
            original,
            rule,
        } => {
            events.push(*event);
            match original.as_ref() {
                Original::Quantity(q) => provenance_refs(&q.provenance, events, keys),
                Original::State { provenance, .. } => provenance_refs(provenance, events, keys),
            }
            if let Some(rule) = rule {
                provenance_refs(rule, events, keys);
            }
        }
        Provenance::Speculative { reason, .. } => keys.push(reason.0.as_ref()),
        Provenance::Derived { .. }
        | Provenance::Real { .. }
        | Provenance::Generated { .. }
        | Provenance::Estimated { .. } => {}
    }
}

fn check_object_provenance(
    o: &Object,
    log: &EventLog,
    known_message_keys: Option<&[&str]>,
) -> Result<(), WorldError> {
    let (mut events, mut keys) = (Vec::new(), Vec::new());
    provenance_refs(&o.provenance, &mut events, &mut keys);
    provenance_refs(&o.state_provenance, &mut events, &mut keys);
    for q in o.properties.values() {
        provenance_refs(&q.provenance, &mut events, &mut keys);
    }
    if events.iter().any(|e| !log.contains(*e)) {
        return Err(WorldError::SaveProvenance(o.id));
    }
    keys.into_iter()
        .try_for_each(|k| check_message_key(k, known_message_keys))
}

/// Le magasin : objets valides pour le registre, provenance complète et qui cite le journal ; le prochain identifiant
/// d'exécution est celui du fichier (`with_min_next_id` : un identifiant supprimé ne se réattribue jamais).
fn store_of(
    h: &SaveHeader,
    reg: &Registries,
    build: &SolarBuild<'_>,
    log: &EventLog,
    known_message_keys: Option<&[&str]>,
) -> Result<ObjectStore, WorldError> {
    for o in &h.store {
        check_object_provenance(o, log, known_message_keys)?;
    }
    let store = ObjectStore::empty()
        .with_min_next_id(h.next_runtime_object_id)
        .with_objects(h.store.iter().cloned(), &reg.categories)
        .map_err(WorldError::Model)?;
    if let Some((object, _)) = store.provenance_gaps(&build.ds.sources).first() {
        return Err(WorldError::SaveProvenance(*object));
    }
    for o in &h.store {
        if o.id.0 >= FIRST_RUNTIME_OBJECT_ID {
            check_identifier("object-id", o.id.0).map_err(WorldError::Scenario)?;
        }
    }
    Ok(store)
}

type Restored = (
    Vec<RegionSlot>,
    Arc<Vec<pandora_data::OblateBody>>,
    Option<Arc<crate::solar_systems::SystemsContext>>,
    Arc<Vec<crate::solar_systems::FlatPlanet>>,
);

/// Une région par section : décodage, `instantiate` (propagateur neuf, déjà restauré à l'instant du snapshot), contrôles de
/// cohérence avec la région et ses objets ; puis les corps aplatis et les constantes des sous-systèmes du jeu de données.
fn slots_of(
    file: &SaveFile,
    reg: &Registries,
    build: &SolarBuild<'_>,
) -> Result<Restored, WorldError> {
    let h = &file.header;
    // Corps aplatis du jeu de données : pour `zonal_constants` seulement (valeurs sourcées). Le champ zonal courant de chaque
    // région vient du fichier (codec `nbody-ias15` version 2, lot 1g), non de ces constantes.
    let oblate = Arc::new(pandora_data::oblate::oblate_bodies(build.ds).map_err(WorldError::Data)?);
    let systems = crate::solar_systems::systems_context(build.ds)?;
    let flat_planets = crate::solar_systems::flat_planets_for(build.ds, systems.as_deref())?;
    let ctx = RebuildContext {
        flat_planets: Arc::clone(&flat_planets),
        oblate: Arc::clone(&oblate),
        debris: h
            .store
            .iter()
            .filter(|o| {
                o.properties.contains_key(&pandora_model::PropertyKey::new(
                    pandora_events::DEBRIS_PROPERTY,
                ))
            })
            .map(|o| o.id)
            .collect(),
        local_ids: Vec::new(),
        shards: build.cfg.threads,
        systems: systems.clone(),
        test_mass_categories: reg
            .categories
            .iter()
            .filter(|c| c.dynamics_role() == DynamicsRole::TestMass)
            .map(|c| c.id())
            .collect(),
    };
    // UN budget de rejeu par chargement de fichier, partagé par toutes les sections (`region/nbody_replay.rs`).
    let budget = ReplayBudget::for_file_load();
    let mut slots = Vec::with_capacity(h.regions.len());
    for ((region, locals), (entry, bytes)) in h
        .regions
        .iter()
        .zip(&h.locals)
        .zip(h.sections.iter().zip(&file.sections))
    {
        let snapshot: Box<dyn PropagatorSnapshot> =
            decode_snapshot(&entry.codec, entry.codec_version, bytes, &budget)?;
        if snapshot.fidelity() != Some(region.fidelity) {
            return Err(WorldError::SaveMismatch { what: "regions" });
        }
        let region_ctx = RebuildContext {
            local_ids: locals.clone(),
            ..ctx.clone()
        };
        let propagator = snapshot.instantiate(&region_ctx)?;
        // Aucun objet de plus dans la région que dans `locals` : l'indice suivant ne doit pas exister.
        if propagator.state(locals.len(), h.present_tdb_s).is_ok() {
            return Err(WorldError::SaveMismatch { what: "locals" });
        }
        slots.push(RegionSlot {
            region: region.clone(),
            propagator,
            locals: locals.clone(),
        });
    }
    Ok((slots, oblate, systems, flat_planets))
}

/// Empreintes des fichiers de `data/` que la partie a lues et que ce build connaît (sources, corps, index du jeu) :
/// celles qui diffèrent. Les fichiers par année des éphémérides ne sont pas relus au chargement.
fn digest_warnings(build: &SolarBuild<'_>, saved: &[FileDigest]) -> Vec<ImportWarning> {
    let mut current: Vec<&FileDigest> = build.ds.digests.iter().collect();
    if let Some(index) = &build.test_masses {
        current.push(&index.digest);
    }
    // Les visiteurs ne sont comparés que si la partie les a : une partie d'avant leur ajout n'est pas différente.
    if let Some(set) = &build.ds.visitors
        && crate::visitors::built_with_visitors(saved)
    {
        current.push(&set.digest);
    }
    let mut paths: Vec<&str> = Vec::new();
    for d in current {
        let differs = saved
            .iter()
            .find(|s| s.path == d.path)
            .is_none_or(|s| s.sha256 != d.sha256);
        if differs && !paths.contains(&d.path.as_str()) {
            paths.push(&d.path);
        }
    }
    paths.sort_unstable();
    paths
        .into_iter()
        .map(|p| ImportWarning::DataDigestMismatch { path: p.to_owned() })
        .collect()
}
