//! Erreur du monde (lot P7). Fichier interne ajouté par L0.

use std::fmt;

use pandora_data::DataError;
use pandora_events::EventError;
use pandora_model::{EventId, Fidelity, ModelError, ObjectId, RegionId};
use pandora_scenario::save::SaveError;
use pandora_scenario::{ExportError, ImportError};
use pandora_sim::SimError;

use crate::event_status::JumpLoss;
use crate::time::TimeError;

#[derive(Debug)]
pub enum WorldError {
    Sim(SimError),
    Event(EventError),
    Model(ModelError),
    Data(DataError),
    /// Scénario refusé à l'import (lot P8b) : erreur d'analyse ou de validation de `pandora-scenario`.
    Scenario(ImportError),
    /// Export refusé ou impossible (lot P8b).
    Export(ExportError),
    /// Export d'un monde qui n'a pas été construit depuis `data/` (empreintes absentes ou régions autres que la région
    /// solaire de l'ancre) : le format de scénario ne sait pas le décrire.
    ScenarioUnsupported,
    /// Import : le fichier désigne autre chose que ce que le monde construit sait reproduire (`what` : `regions`,
    /// `solar-1pn` ou `test-mass-set`). Jamais de repli.
    ScenarioMismatch {
        what: &'static str,
    },
    Time(TimeError),
    OutOfRange(f64),
    /// Retour arrière avant l'ancre (T0 ou dernier saut de date, EF-07 / EF-08) : aucun snapshot n'existe avant elle.
    RewindBeforeAnchor {
        t_tdb_s: f64,
        anchor_tdb_s: f64,
    },
    /// `Rewind(t)` vers le futur (t postérieur à l'instant courant) : le futur passe par l'horloge ou par un saut.
    RewindToFuture {
        t_tdb_s: f64,
        time_tdb_s: f64,
    },
    /// Saut de date refusé (I5) : le monde contient des masses-tests qu'aucun index ne permet de recréer (monde non
    /// construit par `World::new_solar` avec un index de masses-tests).
    JumpWithTestMasses,
    /// Saut de date sans confirmation alors qu'il perdrait des changements (D57) : événements du journal ou objets
    /// ajoutés à l'exécution. Le monde est inchangé ; `JumpConfirmed` (hôte) ou `jump_to_confirmed` repart des données.
    /// `target_tdb_s` : la date visée par le saut refusé (la notice la porte, la confirmation vise cette date).
    /// Plus de `max` systèmes isolés créés (ADR-0030 point 2).
    TooManyRegions {
        max: usize,
    },
    JumpDropsChanges {
        loss: JumpLoss,
        target_tdb_s: f64,
    },
    /// Événement inconnu du journal.
    EventNotFound(EventId),
    /// Seul un événement de l'utilisateur s'annule (D54) : on annule la cause d'un événement de simulation.
    EventNotCancellable(EventId),
    /// Événement antérieur à l'ancre : aucun snapshot ne le précède.
    EventBeforeAnchor {
        epoch_tdb_s: f64,
        anchor_tdb_s: f64,
    },
    /// Un impact de simulation n'a pas pu être appliqué et la même paire est redétectée au même instant (ADR-0023
    /// point 4) : corps interpénétrés, aucune suite physique. Fatal : l'hôte s'arrête (`HostNotice::Fatal`).
    ImpactFailed {
        event: EventId,
    },
    /// `with_event_log` : le journal importé contient un événement de simulation (ADR-0021 règle 8) ; une conséquence
    /// ne s'importe pas, elle se redétecte.
    SimulationEventImported(EventId),
    /// Retrait du primaire d'une région ANALYTIQUE ou FIGÉE : refusé (le primaire porte la région). Dans une région
    /// N-corps le retrait du primaire est valide depuis le lot P5b (région sans primaire, spec § 5.3).
    EventRemovesPrimary(ObjectId),
    /// Retrait du dernier corps massif d'une région : refusé (la région n'aurait plus de champ ni d'objet dynamique,
    /// evenements-corps-massifs.md § 5.1). Le retrait du primaire, lui, est valide (région sans primaire, § 5.3).
    EventRemovesLastMassive(ObjectId),
    /// `set-fidelity` refusé avant toute écriture (lot P5d, ADR-0013) : l'événement est ignoré, le monde est intact.
    FidelityRefused(FidelityRefusal),
    /// Le monde n'a pas de registres d'événements (`World::with_registries`).
    EventsUnavailable,
    /// Partie instantanée refusée ou illisible (U4i, ADR-0027) : une clé `save-*`.
    Save(SaveError),
    /// `cancel` d'un événement de clé <= `history_until` (A-40, ADR-0027 point 10) : il date d'avant le chargement de la
    /// partie, il reste visible mais ne s'annule plus.
    EventHistorical(EventId),
    /// La partie est incohérente avec ce monde ou avec elle-même (`what` : `locals`, `counters`, `regions`,
    /// `test-mass-set`, `journal`, `section`).
    SaveMismatch {
        what: &'static str,
    },
    /// Provenance incomplète d'un objet, ou qui cite un événement absent du journal de la partie.
    SaveProvenance(ObjectId),
    /// La partie contient un événement de simulation de clé postérieure au curseur `applied`.
    SaveSimulationEvent(EventId),
    /// La simulation est arrêtée sur une erreur : la partie ne peut pas être enregistrée.
    SaveHalted,
    /// Le rappel d'un rejeu a demandé l'arrêt : le monde est revenu à l'état d'avant l'opération.
    ReplayStopped,
    /// Commande refusée pendant une avance (TX-29) : seuls l'arrêt et la fermeture sont acceptés.
    AdvanceInProgress,
    /// Date à l'intérieur d'une avance longue : son état n'a pas été gardé (D184, TX-31).
    InsideLongAdvance {
        start_tdb_s: f64,
        until_tdb_s: f64,
    },
    /// La date demandée pour une avance n'est pas après la date présentée.
    AdvanceNotFuture {
        t_tdb_s: f64,
        present_tdb_s: f64,
    },
    Channel,
}

/// Pourquoi un changement de niveau est refusé (lot P5d, plan-p5d.md § S3 point 1). Chaque motif a sa clé i18n.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FidelityRefusal {
    /// Aucune région de cet identifiant.
    UnknownRegion(RegionId),
    /// Le niveau demandé est déjà celui de la région.
    Unchanged { region: RegionId, level: Fidelity },
    /// `SetFidelity` accompagné d'un autre changement dans le même événement : l'événement est refusé en entier.
    NotAlone,
    /// Vers l'analytique : la région n'a pas de primaire.
    NoPrimary(RegionId),
    /// Vers l'analytique : l'orbite de cet objet autour du primaire n'est pas liée (`modele-dynamique.md`).
    UnboundOrbit(ObjectId),
    /// Vers N-corps : la région n'a aucun corps massif.
    NoMassiveBody(RegionId),
    /// Vers N-corps : cet objet est statique (sans dynamique propre).
    StaticObject(ObjectId),
    /// Vers N-corps : le primaire n'est pas à l'indice local 0 (aucun réordonnancement silencieux).
    PrimaryNotFirst(ObjectId),
}

impl FidelityRefusal {
    fn message_key(self) -> &'static str {
        match self {
            Self::UnknownRegion(_) => "world-fidelity-unknown-region",
            Self::Unchanged { .. } => "world-fidelity-unchanged",
            Self::NotAlone => "world-fidelity-not-alone",
            Self::NoPrimary(_) => "world-fidelity-no-primary",
            Self::UnboundOrbit(_) => "world-fidelity-unbound-orbit",
            Self::NoMassiveBody(_) => "world-fidelity-no-massive-body",
            Self::StaticObject(_) => "world-fidelity-static-object",
            Self::PrimaryNotFirst(_) => "world-fidelity-primary-not-first",
        }
    }

    fn message_args(self) -> Vec<(String, String)> {
        let arg = |k: &str, v: String| (k.to_string(), v);
        match self {
            Self::UnknownRegion(r) | Self::NoPrimary(r) | Self::NoMassiveBody(r) => {
                vec![arg("region", r.0.to_string())]
            }
            Self::Unchanged { region, level } => vec![
                arg("region", region.0.to_string()),
                arg("level", format!("{level:?}")),
            ],
            Self::NotAlone => Vec::new(),
            Self::UnboundOrbit(o) | Self::StaticObject(o) | Self::PrimaryNotFirst(o) => {
                vec![arg("object", o.0.to_string())]
            }
        }
    }
}

impl fmt::Display for WorldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for WorldError {}

impl From<ModelError> for WorldError {
    fn from(e: ModelError) -> Self {
        Self::Model(e)
    }
}

impl From<EventError> for WorldError {
    fn from(e: EventError) -> Self {
        Self::Event(e)
    }
}

impl WorldError {
    /// Clé i18n du message : celle de l'erreur enveloppée pour `Sim`, `Event`, `Model`, `Data`, `Scenario`, `Export` et `Time`
    /// (chaque crate fournit la sienne) ; `world-out-of-range`, `world-rewind-before-anchor` et `world-channel` pour
    /// les variantes propres (`world-fidelity-*` pour un changement de niveau refusé).
    pub fn message_key(&self) -> &'static str {
        match self {
            Self::Sim(e) => e.message_key(),
            Self::Event(e) => e.message_key(),
            Self::Model(e) => e.message_key(),
            Self::Data(e) => e.message_key(),
            Self::Scenario(e) => e.message_key(),
            Self::Export(e) => e.message_key(),
            Self::ScenarioUnsupported => "world-scenario-unsupported",
            Self::ScenarioMismatch { .. } => "world-scenario-mismatch",
            Self::Time(e) => e.message_key(),
            Self::OutOfRange(_) => "world-out-of-range",
            Self::RewindBeforeAnchor { .. } => "world-rewind-before-anchor",
            Self::RewindToFuture { .. } => "world-rewind-to-future",
            Self::JumpWithTestMasses => "world-jump-with-test-masses",
            Self::JumpDropsChanges { .. } => "world-jump-drops-runtime-objects",
            Self::TooManyRegions { .. } => "world-too-many-regions",
            Self::EventNotFound(_) => "world-event-not-found",
            Self::EventNotCancellable(_) => "world-event-not-cancellable",
            Self::EventBeforeAnchor { .. } => "world-event-before-anchor",
            Self::ImpactFailed { .. } => "world-impact-failed",
            Self::SimulationEventImported(_) => "world-simulation-event-imported",
            Self::EventRemovesPrimary(_) => "world-event-removes-primary",
            Self::EventRemovesLastMassive(_) => "world-event-removes-last-massive",
            Self::FidelityRefused(r) => r.message_key(),
            Self::EventsUnavailable => "world-events-unavailable",
            Self::ReplayStopped => "world-replay-stopped",
            Self::AdvanceInProgress => "world-advance-in-progress",
            Self::InsideLongAdvance { .. } => "world-advance-inside",
            Self::AdvanceNotFuture { .. } => "world-advance-not-future",
            Self::Save(e) => e.message_key(),
            Self::EventHistorical(_) => "world-event-historical",
            Self::SaveMismatch { .. } => "world-save-mismatch",
            Self::SaveProvenance(_) => "world-save-provenance",
            Self::SaveSimulationEvent(_) => "world-save-simulation-event",
            Self::SaveHalted => "world-save-halted",
            Self::Channel => "world-channel",
        }
    }

    /// Arguments du message : ceux de l'erreur enveloppée, `t_tdb_s` pour `OutOfRange`, `t_tdb_s` et `anchor_tdb_s`
    /// pour `RewindBeforeAnchor`.
    pub fn message_args(&self) -> Vec<(String, String)> {
        match self {
            Self::Sim(e) => e.message_args(),
            Self::Event(e) => e.message_args(),
            Self::Model(e) => e.message_args(),
            Self::Data(e) => e.message_args(),
            Self::Scenario(e) => e.message_args(),
            Self::Export(e) => e.message_args(),
            Self::Save(e) => e.message_args(),
            Self::SaveProvenance(object) => vec![("object".to_string(), object.0.to_string())],
            Self::SaveHalted | Self::AdvanceInProgress | Self::InsideLongAdvance { .. } => {
                Vec::new()
            }
            Self::AdvanceNotFuture {
                t_tdb_s,
                present_tdb_s,
            } => vec![
                ("t_tdb_s".to_string(), format!("{t_tdb_s:e}")),
                ("present_tdb_s".to_string(), format!("{present_tdb_s:e}")),
            ],
            Self::SaveMismatch { what } | Self::ScenarioMismatch { what } => {
                vec![("what".to_string(), (*what).to_string())]
            }
            Self::Time(e) => e.message_args(),
            Self::OutOfRange(t) => vec![("t_tdb_s".to_string(), format!("{t:e}"))],
            Self::RewindBeforeAnchor {
                t_tdb_s,
                anchor_tdb_s,
            } => vec![
                ("t_tdb_s".to_string(), format!("{t_tdb_s:e}")),
                ("anchor_tdb_s".to_string(), format!("{anchor_tdb_s:e}")),
            ],
            Self::RewindToFuture {
                t_tdb_s,
                time_tdb_s,
            } => vec![
                ("t_tdb_s".to_string(), format!("{t_tdb_s:e}")),
                ("time_tdb_s".to_string(), format!("{time_tdb_s:e}")),
            ],
            Self::JumpWithTestMasses
            | Self::EventsUnavailable
            | Self::ReplayStopped
            | Self::ScenarioUnsupported
            | Self::Channel => Vec::new(),
            Self::TooManyRegions { max } => vec![("max".to_string(), max.to_string())],
            Self::JumpDropsChanges { loss, target_tdb_s } => vec![
                (
                    "applied_events".to_string(),
                    loss.applied_events.to_string(),
                ),
                (
                    "pending_events".to_string(),
                    loss.pending_events.to_string(),
                ),
                (
                    "runtime_objects".to_string(),
                    loss.runtime_objects.to_string(),
                ),
                (
                    "created_regions".to_string(),
                    loss.created_regions.to_string(),
                ),
                ("target_tdb_s".to_string(), format!("{target_tdb_s:e}")),
            ],
            Self::EventRemovesPrimary(object) | Self::EventRemovesLastMassive(object) => {
                vec![("object".to_string(), object.0.to_string())]
            }
            Self::FidelityRefused(r) => r.message_args(),
            Self::EventNotFound(id)
            | Self::EventNotCancellable(id)
            | Self::SimulationEventImported(id)
            | Self::EventHistorical(id)
            | Self::SaveSimulationEvent(id)
            | Self::ImpactFailed { event: id } => {
                vec![("event".to_string(), id.0.to_string())]
            }
            Self::EventBeforeAnchor {
                epoch_tdb_s,
                anchor_tdb_s,
            } => vec![
                ("epoch_tdb_s".to_string(), format!("{epoch_tdb_s:e}")),
                ("anchor_tdb_s".to_string(), format!("{anchor_tdb_s:e}")),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pandora_model::ObjectId;

    #[test]
    fn own_variants_have_world_keys() {
        assert_eq!(
            WorldError::OutOfRange(1.0).message_key(),
            "world-out-of-range"
        );
        assert_eq!(WorldError::OutOfRange(1.0).message_args()[0].0, "t_tdb_s");
        assert_eq!(WorldError::Channel.message_key(), "world-channel");
    }

    #[test]
    fn event_and_jump_errors_have_world_keys_and_named_arguments() {
        let loss = JumpLoss {
            applied_events: 2,
            pending_events: 1,
            runtime_objects: 3,
            created_regions: 1,
        };
        let e = WorldError::JumpDropsChanges {
            loss,
            target_tdb_s: 86_400.0,
        };
        assert_eq!(e.message_key(), "world-jump-drops-runtime-objects");
        assert_eq!(
            e.message_args(),
            vec![
                ("applied_events".to_string(), "2".to_string()),
                ("pending_events".to_string(), "1".to_string()),
                ("runtime_objects".to_string(), "3".to_string()),
                ("created_regions".to_string(), "1".to_string()),
                ("target_tdb_s".to_string(), "8.64e4".to_string()),
            ]
        );
        let id = EventId(7);
        for (e, key) in [
            (WorldError::EventNotFound(id), "world-event-not-found"),
            (
                WorldError::EventNotCancellable(id),
                "world-event-not-cancellable",
            ),
            (
                WorldError::EventBeforeAnchor {
                    epoch_tdb_s: 1.0,
                    anchor_tdb_s: 2.0,
                },
                "world-event-before-anchor",
            ),
            (WorldError::EventsUnavailable, "world-events-unavailable"),
            (
                WorldError::ImpactFailed { event: id },
                "world-impact-failed",
            ),
            (
                WorldError::SimulationEventImported(id),
                "world-simulation-event-imported",
            ),
            (WorldError::ReplayStopped, "world-replay-stopped"),
        ] {
            assert_eq!(e.message_key(), key);
        }
    }

    #[test]
    fn every_fidelity_refusal_has_its_own_key_and_names_its_target() {
        let (region, object) = (RegionId(2), ObjectId(7));
        let refusals = [
            FidelityRefusal::UnknownRegion(region),
            FidelityRefusal::Unchanged {
                region,
                level: Fidelity::Frozen,
            },
            FidelityRefusal::NotAlone,
            FidelityRefusal::NoPrimary(region),
            FidelityRefusal::UnboundOrbit(object),
            FidelityRefusal::NoMassiveBody(region),
            FidelityRefusal::StaticObject(object),
            FidelityRefusal::PrimaryNotFirst(object),
        ];
        let mut keys: Vec<&str> = refusals
            .iter()
            .map(|r| WorldError::FidelityRefused(*r).message_key())
            .collect();
        assert!(keys.iter().all(|k| k.starts_with("world-fidelity-")));
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), refusals.len(), "une clé par motif");
        let args = WorldError::FidelityRefused(FidelityRefusal::Unchanged {
            region,
            level: Fidelity::Frozen,
        })
        .message_args();
        assert_eq!(
            args,
            vec![
                ("region".to_string(), "2".to_string()),
                ("level".to_string(), "Frozen".to_string()),
            ]
        );
        assert!(
            WorldError::FidelityRefused(FidelityRefusal::NotAlone)
                .message_args()
                .is_empty()
        );
    }

    #[test]
    fn wrapped_errors_keep_the_key_of_their_crate() {
        let model = WorldError::Model(ModelError::UnknownObject(ObjectId(3)));
        assert_eq!(model.message_key(), "model-unknown-object");
        assert_eq!(
            model.message_args(),
            vec![("object".to_string(), "3".to_string())]
        );
        let sim = WorldError::Sim(SimError::PrimaryWithoutMass);
        assert_eq!(sim.message_key(), "sim-primary-without-mass");
    }
}
