//! Contacts du monde (lot P6c2 ; ADR-0023 points 1 et 4, ADR-0021 règle 8, ADR-0022 point 1) : rôle de survie des deux
//! corps d'un contact, insertion de l'événement `impact` d'origine `Simulation`, insertion des événements
//! `tidal-warning` des entrées sous la limite de Roche (lot P6e2, EF-29b), retrait des événements de simulation au retour
//! arrière, copie des propriétés de contact des masses-tests vers le propagateur. Méthodes de [`World`].
//!
//! Un événement de simulation est une CONSÉQUENCE, pas une entrée : l'état reste une fonction pure de (ancre, journal
//! de l'utilisateur). Il est inséré quand la région rend un contact confirmé (`record_impact`), appliqué au tour
//! suivant de la boucle d'avance (`world_advance.rs`), retiré avec tout ce qui le suit quand le monde revient avant lui
//! (`prune_simulation_events`) puis redétecté à la ré-avance. Son `seq` est dans la bande haute (`SIMULATION_SEQ_BASE`) :
//! à époque égale l'utilisateur passe d'abord.

use pandora_events::{Change, EventEnvelope, EventKey, EventKind, EventOrigin, TidalAction};
use pandora_model::{CategoryId, DynamicsRole, EventId, Fidelity, ObjectId, PropertyKey, keys};
use pandora_sim::Contact;
use pandora_sim::testmass::TestMassProps;
use pandora_sim::tidal::impact_mass_m3_per_s2;

use crate::error::WorldError;
use crate::event_status::EventStatus;
use crate::region::{contact_props_of, invalid};
use crate::world::{AdvanceReport, World};
use crate::world_advance::{MoonCandidate, TidalCandidate};
use pandora_sim::subsystem::BreakMotif;

/// Début de la bande des `seq` des événements de simulation (ADR-0023 point 4) : l'utilisateur passe d'abord à époque
/// égale (le `seq` de l'utilisateur part de 0 et reste sous cette borne).
pub const SIMULATION_SEQ_BASE: u64 = 1 << 63;
/// `EventKind` de l'événement d'impact (`pandora_content::events::impact::KIND`) ; `world` n'importe pas `content`.
const IMPACT_KIND: &str = "impact";
/// Version du schéma de la charge utile quand aucun registre n'est branché.
const IMPACT_SCHEMA_VERSION_FALLBACK: u32 = 1;
/// `EventKind` de l'avertissement de Roche (`pandora_content::events::tidal_warning::KIND`).
const TIDAL_KIND: &str = "tidal-warning";
/// Type de l'événement de simulation d'une dissolution de sous-système (lot 1d d'E1.2, ADR-0029 § 4) : natif du monde, absent
/// des registres de contenu (rapport, notification EF-45 et clés i18n : lot 1f).
pub(crate) const DISSOLVE_KIND: &str = "dissolve-subsystem";
/// Champ de charge utile d'un `dissolve-subsystem` qui ne dissout rien : la notification « lune non liée » d'une lune du global
/// (Lune terrestre, lune libérée au même instant qu'une autre, ancien membre d'un système dissous ; D137).
pub(crate) const NOTICE_FIELD: &str = "notice";
/// Version du schéma de sa charge utile quand aucun registre n'est branché.
const TIDAL_SCHEMA_VERSION_FALLBACK: u32 = 1;

/// Ce qui ordonne les deux corps d'un contact pour le rôle de survie.
struct SurvivalRank {
    id: ObjectId,
    primary: bool,
    massive: bool,
    /// Masse d'impact, m^3/s^2 ; 0 si inconnue.
    mu: f64,
}

impl SurvivalRank {
    /// Vrai si `self` survit face à `other` : primaire, puis massif devant masse-test, puis `μ` le plus grand, puis plus
    /// petit `ObjectId` (impacts.md § Rôles et masse d'impact).
    fn survives(&self, other: &Self) -> bool {
        if self.primary != other.primary {
            return self.primary;
        }
        if self.massive != other.massive {
            return self.massive;
        }
        match self.mu.total_cmp(&other.mu) {
            std::cmp::Ordering::Equal => self.id < other.id,
            std::cmp::Ordering::Greater => true,
            std::cmp::Ordering::Less => false,
        }
    }
}

impl World {
    fn survival_rank(&self, rank: usize, id: ObjectId) -> Result<SurvivalRank, WorldError> {
        let object = self.store.get(id).ok_or(WorldError::Model(
            pandora_model::ModelError::UnknownObject(id),
        ))?;
        let massive = self
            .categories
            .get(&object.category)
            .is_some_and(|c| c.dynamics_role() == DynamicsRole::Massive);
        let quantity = |key: &str| {
            object
                .properties
                .get(&PropertyKey::new(key))
                .map_or(0.0, |q| q.value_si)
        };
        Ok(SurvivalRank {
            id,
            primary: self.regions[rank].primary == Some(id),
            massive,
            mu: impact_mass_m3_per_s2(quantity(keys::GM), quantity(keys::MASS)).unwrap_or(0.0),
        })
    }

    /// Rôle de SURVIE (C9, A3, impacts.md § Rôles) : `(survivant = Payload.target, absorbé = Payload.projectile)`.
    /// Primaire, puis massif face à masse-test, puis `μ` le plus grand, puis plus petit `ObjectId`. La cible des LOIS
    /// est choisie par `impact_report` (lot P6a), pas ici.
    ///
    /// # Errors
    /// Un des deux objets n'est pas au magasin.
    pub(crate) fn impact_roles(
        &self,
        rank: usize,
        a: ObjectId,
        b: ObjectId,
    ) -> Result<(ObjectId, ObjectId), WorldError> {
        let (ra, rb) = (self.survival_rank(rank, a)?, self.survival_rank(rank, b)?);
        Ok(if ra.survives(&rb) { (a, b) } else { (b, a) })
    }

    /// Les `ObjectId` d'un contact de la région `rank` (indices locaux `a` et `b`).
    pub(crate) fn contact_objects(
        &self,
        rank: usize,
        contact: &Contact,
    ) -> Result<(ObjectId, ObjectId), WorldError> {
        let locals = &self.engines[rank].locals;
        match (locals.get(contact.a), locals.get(contact.b)) {
            (Some(a), Some(b)) => Ok((*a, *b)),
            _ => Err(invalid("contact : indice local hors de la région")),
        }
    }

    /// Un impact de la même paire, au même instant, déjà ignoré : le même contact ne se résoudra pas (ADR-0023
    /// point 4, corps interpénétrés).
    fn failed_impact_of(&self, t_c: f64, pair: (ObjectId, ObjectId)) -> Option<EventId> {
        let same_pair = |e: &EventEnvelope| {
            let read = |field: &str| e.payload.get(field).and_then(serde_json::Value::as_u64);
            matches!(
                (read("target"), read("projectile")),
                (Some(x), Some(y)) if (x, y) == (pair.0.0, pair.1.0) || (x, y) == (pair.1.0, pair.0.0)
            )
        };
        self.log
            .iter()
            .find(|e| {
                e.origin == EventOrigin::Simulation
                    && e.kind.0 == IMPACT_KIND
                    && e.epoch_tdb_s.to_bits() == t_c.to_bits()
                    && same_pair(e)
                    && matches!(self.statuses.get(&e.id), Some(EventStatus::Skipped(_)))
            })
            .map(|e| e.id)
    }

    /// Insère l'enveloppe `impact` (origine `Simulation`, époque `t_c`, `seq` de simulation) ; elle est appliquée au
    /// tour suivant de la boucle d'avance.
    ///
    /// # Errors
    /// `ImpactFailed` : la même paire, au même instant, a déjà été ignorée ; `Model` : objet inconnu.
    pub(crate) fn record_impact(
        &mut self,
        rank: usize,
        contact: Contact,
        report: &mut AdvanceReport,
    ) -> Result<EventId, WorldError> {
        let pair = self.contact_objects(rank, &contact)?;
        // Normalisation de `-0.0` : même clé qu'à la saisie d'un événement de l'utilisateur.
        let t_c = contact.t_tdb_s + 0.0;
        if let Some(event) = self.failed_impact_of(t_c, pair) {
            return Err(WorldError::ImpactFailed { event });
        }
        let (survivor, absorbed) = self.impact_roles(rank, pair.0, pair.1)?;
        let kind = EventKind(IMPACT_KIND.to_owned());
        let schema_version = self
            .registries
            .as_ref()
            .and_then(|r| r.events.get(&kind))
            .map_or(IMPACT_SCHEMA_VERSION_FALLBACK, |t| t.schema_version());
        let id = EventId(self.next_event_id);
        let seq = SIMULATION_SEQ_BASE.saturating_add(self.next_simulation_seq);
        let envelope = EventEnvelope {
            id,
            seq,
            epoch_tdb_s: t_c,
            kind,
            schema_version,
            origin: EventOrigin::Simulation,
            payload: serde_json::json!({ "target": survivor.0, "projectile": absorbed.0 }),
        };
        self.log = self.log.with(envelope)?;
        // Les compteurs ne reculent jamais (ADR-0021 règle 7).
        self.next_event_id = id.0.saturating_add(1);
        self.next_simulation_seq = self.next_simulation_seq.saturating_add(1);
        report.contacts.push(id);
        Ok(id)
    }

    /// Vrai si le journal porte déjà l'avertissement de cette entrée (même instant au bit près, même paire), appliqué
    /// ou ignoré. Seule une entrée de l'instant du monde peut y être : le monde ne dépasse jamais une entrée sans la
    /// journaliser, et la région la rend tant que son instant n'a pas avancé.
    pub(crate) fn tidal_journaled(&self, entry: &TidalCandidate) -> bool {
        // Même normalisation de `-0.0` qu'à l'insertion.
        let epoch_bits = (entry.t_tdb_s + 0.0).to_bits();
        if entry.t_tdb_s != self.time_tdb_s {
            return false;
        }
        self.log.iter().any(|e| {
            let read = |field: &str| e.payload.get(field).and_then(serde_json::Value::as_u64);
            // L'avertissement de cette paire, ou l'événement qui le remplace (il nomme l'astre par `object`).
            let same = if e.kind.0 == TIDAL_KIND {
                read("primary") == Some(entry.primary.0)
                    && read("secondary") == Some(entry.secondary.0)
            } else {
                e.kind.0 != DISSOLVE_KIND && read("object") == Some(entry.secondary.0)
            };
            e.epoch_tdb_s.to_bits() == epoch_bits && e.origin == EventOrigin::Simulation && same
        })
    }

    /// Ce que devient l'entrée : sans politique enregistrée, un avertissement.
    pub(crate) fn tidal_action(&self, entry: &TidalCandidate) -> TidalAction {
        self.registries
            .as_ref()
            .and_then(|r| r.events.tidal_policy())
            .map_or(TidalAction::Warn, |p| {
                p.on_entry(&self.store, entry.primary, entry.secondary)
            })
    }

    /// Insère une enveloppe `tidal-warning` par entrée (origine `Simulation`, époque de l'entrée, `seq` de simulation,
    /// dans l'ordre reçu) ; elles sont appliquées aux tours suivants de la boucle d'avance. Aucun `Change` : classe
    /// `Aucune`, aucune trajectoire ne change.
    ///
    /// # Errors
    /// Refus du journal (identifiant en double : jamais, par construction).
    pub(crate) fn record_tidal(&mut self, entries: &[TidalCandidate]) -> Result<(), WorldError> {
        // Un astre n'est remplacé qu'une fois, même passé sous deux limites au même instant.
        let mut replaced = std::collections::BTreeSet::new();
        for entry in entries {
            let (kind, payload) = match self.tidal_action(entry) {
                TidalAction::Ignore => continue,
                TidalAction::Warn => (
                    EventKind(TIDAL_KIND.to_owned()),
                    serde_json::json!({
                        "primary": entry.primary.0,
                        "secondary": entry.secondary.0,
                    }),
                ),
                TidalAction::Replace { kind, payload } => {
                    if !replaced.insert(entry.secondary) {
                        continue;
                    }
                    (kind, payload)
                }
            };
            let schema_version = self
                .registries
                .as_ref()
                .and_then(|r| r.events.get(&kind))
                .map_or(TIDAL_SCHEMA_VERSION_FALLBACK, |t| t.schema_version());
            let id = EventId(self.next_event_id);
            let envelope = EventEnvelope {
                id,
                seq: SIMULATION_SEQ_BASE.saturating_add(self.next_simulation_seq),
                // Normalisation de `-0.0` : même clé qu'à la saisie d'un événement de l'utilisateur.
                epoch_tdb_s: entry.t_tdb_s + 0.0,
                kind,
                schema_version,
                origin: EventOrigin::Simulation,
                payload,
            };
            self.log = self.log.with(envelope)?;
            // Les compteurs ne reculent jamais (ADR-0021 règle 7).
            self.next_event_id = id.0.saturating_add(1);
            self.next_simulation_seq = self.next_simulation_seq.saturating_add(1);
        }
        Ok(())
    }

    /// La lune de rang d'origine `member_rank` (1..) du système `system` ; `None` pour le rang 0 ou un rang inconnu.
    pub(crate) fn moon_of_system(&self, system: usize, member_rank: usize) -> Option<ObjectId> {
        let def = self.systems.as_ref()?.defs.get(system)?;
        def.members.get(member_rank.checked_sub(1)?).copied()
    }

    /// Journalise la dissolution d'un sous-système (`dissolve-subsystem`, origine Simulation) : un événement de simulation à
    /// l'instant de la rupture, rendu par `apply_event` (qui replie le système). Charge : planète du système et motif.
    ///
    /// # Errors
    /// Refus du journal, système sans définition.
    pub(crate) fn record_hierarchy(
        &mut self,
        candidate: &crate::world_advance::HierarchyCandidate,
    ) -> Result<(), WorldError> {
        let planet = self
            .systems
            .as_ref()
            .and_then(|s| s.defs.get(candidate.system))
            .map(|d| d.planet)
            .ok_or_else(|| invalid("rupture de hiérarchie : système sans définition"))?;
        let id = EventId(self.next_event_id);
        let envelope = EventEnvelope {
            id,
            seq: SIMULATION_SEQ_BASE.saturating_add(self.next_simulation_seq),
            epoch_tdb_s: candidate.t_tdb_s + 0.0,
            kind: EventKind(DISSOLVE_KIND.to_owned()),
            schema_version: 1,
            origin: EventOrigin::Simulation,
            // `member` : le membre en cause (lune non liée, ou dernière lune retirée), nul pour une intrusion ou une planète retirée ;
            // la notification EF-45 (D75 : une ligne par membre et par type) en a besoin. Ajouté au lot 1f.
            payload: serde_json::json!({
                "system": planet.0,
                "motif": candidate.motif.label(),
                "member": candidate.moon.map(|m| m.0),
            }),
        };
        self.log = self.log.with(envelope)?;
        self.next_event_id = id.0.saturating_add(1);
        self.next_simulation_seq = self.next_simulation_seq.saturating_add(1);
        // Les autres lunes libérées au même instant (D137, EF-45) : une notification chacune, sans autre effet que la trace.
        let others = [
            (candidate.others_unbound_ranks, BreakMotif::Unbound),
            (candidate.others_hill_exit_ranks, BreakMotif::HillExit),
        ];
        let mut notices: Vec<(usize, BreakMotif)> = others
            .iter()
            .flat_map(|(mask, motif)| {
                (1..64)
                    .filter(move |r| mask >> r & 1 == 1)
                    .map(move |r| (r, *motif))
            })
            .collect();
        notices.sort_unstable_by_key(|(rank, _)| *rank);
        for (rank, motif) in notices {
            if let Some(moon) = self.moon_of_system(candidate.system, rank) {
                self.record_moon_notice(candidate.t_tdb_s, planet, moon, motif)?;
            }
        }
        Ok(())
    }

    /// Journalise « lune non liée » (D137, EF-45) : un événement `dissolve-subsystem` de simulation à `charge.notice = true`, qui
    /// ne dissout rien (`process_dissolve` le constate seulement) : même type, même charge (`system` = planète, `member` = lune,
    /// `motif`), donc la notification, son regroupement (D75) et le journal de l'interface sont ceux d'une lune d'un système
    /// dissous. Aucune trajectoire ne change.
    ///
    /// # Errors
    /// Refus du journal (identifiant en double : jamais, par construction).
    pub(crate) fn record_moon_notice(
        &mut self,
        t_tdb_s: f64,
        planet: ObjectId,
        moon: ObjectId,
        motif: BreakMotif,
    ) -> Result<(), WorldError> {
        let id = EventId(self.next_event_id);
        let envelope = EventEnvelope {
            id,
            seq: SIMULATION_SEQ_BASE.saturating_add(self.next_simulation_seq),
            epoch_tdb_s: t_tdb_s + 0.0,
            kind: EventKind(DISSOLVE_KIND.to_owned()),
            schema_version: 1,
            origin: EventOrigin::Simulation,
            payload: serde_json::json!({
                "system": planet.0,
                "motif": motif.label(),
                "member": moon.0,
                NOTICE_FIELD: true,
            }),
        };
        self.log = self.log.with(envelope)?;
        self.next_event_id = id.0.saturating_add(1);
        self.next_simulation_seq = self.next_simulation_seq.saturating_add(1);
        Ok(())
    }

    /// Journalise les franchissements `candidates` (même instant, triés), un par lune.
    ///
    /// # Errors
    /// Refus du journal.
    pub(crate) fn record_moons(&mut self, candidates: &[MoonCandidate]) -> Result<(), WorldError> {
        for c in candidates {
            self.record_moon_notice(c.t_tdb_s, c.planet, c.moon, c.motif)?;
        }
        Ok(())
    }

    /// Vrai si le journal porte déjà la notification de ce franchissement (même instant au bit près, même couple). Seul un
    /// franchissement de l'instant du monde peut y être : le monde ne dépasse jamais un franchissement sans le journaliser,
    /// et la région le rend tant que son instant n'a pas avancé (comme [`Self::tidal_journaled`]).
    pub(crate) fn moon_journaled(&self, candidate: &MoonCandidate) -> bool {
        if candidate.t_tdb_s != self.time_tdb_s {
            return false;
        }
        let epoch_bits = (candidate.t_tdb_s + 0.0).to_bits();
        self.log.iter().any(|e| {
            let read = |field: &str| e.payload.get(field).and_then(serde_json::Value::as_u64);
            e.epoch_tdb_s.to_bits() == epoch_bits
                && e.origin == EventOrigin::Simulation
                && e.kind.0 == DISSOLVE_KIND
                && is_moon_notice(&e.payload)
                && read("system") == Some(candidate.planet.0)
                && read("member") == Some(candidate.moon.0)
        })
    }

    /// Règle, pour chaque région, les couples (planète, lune) en indices locaux que sa région N-corps observe (D137) : ceux de
    /// `SystemsContext::moon_pairs` dont les deux corps sont dans la région. Observation seule.
    pub(crate) fn set_moon_watches(&mut self) {
        let Some(systems) = self.systems.clone() else {
            return;
        };
        let pairs = systems.moon_pairs();
        for rank in 0..self.engines.len() {
            let local = pairs
                .iter()
                .filter_map(
                    |(planet, moon)| match (self.index.get(planet), self.index.get(moon)) {
                        (Some(&(rp, lp)), Some(&(rm, lm))) if rp == rank && rm == rank => {
                            Some((lp, lm))
                        }
                        _ => None,
                    },
                )
                .collect::<Vec<_>>();
            self.engines[rank].propagator.set_moon_watch(&local);
        }
    }

    /// Retire du journal les événements de simulation de clé > curseur (`rewind_to`, `rebuild_from_snapshot` ; jamais
    /// `restore_snapshot` seul) : ce sont des conséquences d'un état qui n'existe plus, la ré-avance les redétecte.
    pub(crate) fn prune_simulation_events(&mut self) {
        let applied = self.applied;
        let doomed: Vec<EventId> = self
            .log
            .iter()
            .filter(|e| {
                e.origin == EventOrigin::Simulation
                    && applied.is_none_or(|a| EventKey::from(*e) > a)
            })
            .map(|e| e.id)
            .collect();
        for id in doomed {
            self.log = self.log.without(id);
            self.statuses.remove(&id);
        }
    }

    /// Copie vers le propagateur de la région `rank` le rayon et la masse d'impact (A5) de chaque masse-test du magasin
    /// (C4 du plan P6) : sans cela une masse-test est un point de masse inconnue. Les masses-tests sans rayon ni masse
    /// ne sont pas écrites (propriétés par défaut du propagateur). Aucune trajectoire ne change.
    ///
    /// # Errors
    /// Refus du propagateur.
    pub(crate) fn sync_contact_props(&mut self, rank: usize) -> Result<(), WorldError> {
        let locals = std::sync::Arc::clone(&self.engines[rank].locals);
        for (local, id) in locals.iter().enumerate() {
            if let Some(props) = self.test_mass_props(*id)
                && props != TestMassProps::default()
            {
                self.engines[rank]
                    .propagator
                    .set_contact_props(local, props)?;
            }
        }
        Ok(())
    }

    /// Comme [`Self::sync_contact_props`] pour une seule masse-test (après un événement qui la change).
    ///
    /// # Errors
    /// Refus du propagateur.
    pub(crate) fn sync_contact_props_of(&mut self, id: ObjectId) -> Result<(), WorldError> {
        let (Some(&(rank, local)), Some(props)) = (self.index.get(&id), self.test_mass_props(id))
        else {
            return Ok(());
        };
        self.engines[rank]
            .propagator
            .set_contact_props(local, props)
    }

    /// Le changement tel que la région de rang `rank` doit le voir : hors région N-corps, le GM d'un objet de rôle
    /// masse-test n'entre jamais dans une trajectoire (ADR-0022 point 1 : il ne sert qu'aux contacts, et seul le
    /// propagateur N-corps les détecte). `modify-body mass` couple `mass` et `gm` d'une masse-test (A5) : sans ce
    /// filtre, la région analytique ferait de ce GM le GM d'un orbiteur et changerait l'orbite de la masse-test. Le
    /// magasin garde le GM ; la région analytique ou figée reçoit un GM nul.
    pub(crate) fn region_view(&self, rank: usize, change: &Change) -> Change {
        if self.engines[rank].propagator.fidelity() == Fidelity::NBody {
            return change.clone();
        }
        let is_test_mass = |category: &CategoryId| {
            self.categories
                .get(category)
                .is_some_and(|c| c.dynamics_role() == DynamicsRole::TestMass)
        };
        match change {
            Change::AddObject {
                object,
                state: Some(state),
            } if is_test_mass(&object.category) => {
                let mut object = object.clone();
                object.properties.remove(&PropertyKey::new(keys::GM));
                Change::AddObject {
                    object,
                    state: Some(*state),
                }
            }
            Change::SetProperty { id, key, quantity }
                if key.0 == keys::GM
                    && self
                        .store
                        .get(*id)
                        .is_some_and(|o| is_test_mass(&o.category)) =>
            {
                let mut quantity = quantity.clone();
                quantity.value_si = 0.0;
                Change::SetProperty {
                    id: *id,
                    key: key.clone(),
                    quantity,
                }
            }
            other => other.clone(),
        }
    }

    /// Propriétés de contact de l'objet s'il est une masse-test du magasin.
    fn test_mass_props(&self, id: ObjectId) -> Option<TestMassProps> {
        let object = self.store.get(id)?;
        let role = self.categories.get(&object.category)?.dynamics_role();
        (role == DynamicsRole::TestMass).then(|| contact_props_of(object))
    }
}

/// Vrai si la charge d'un `dissolve-subsystem` est une notification sans dissolution (voir [`NOTICE_FIELD`]).
pub(crate) fn is_moon_notice(payload: &serde_json::Value) -> bool {
    payload
        .get(NOTICE_FIELD)
        .and_then(serde_json::Value::as_bool)
        == Some(true)
}
