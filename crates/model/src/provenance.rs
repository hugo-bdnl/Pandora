//! Provenance des valeurs (ADR-0012), lot P7.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::ids::{EventId, MessageKey, ModelId, ObjectId, SourceId};
use crate::quantity::{Quantity, QuantityRef, Unit};
use crate::source::SourceTable;
use crate::state_vector::StateVector;

/// Valeur d'avant la modification, avec sa provenance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Original {
    Quantity(Quantity),
    State {
        state: StateVector,
        epoch_tdb_s: f64,
        provenance: Box<Provenance>,
    },
}

/// Entrée d'une provenance `Derived` (ADR-0012, précisé par ADR-0020).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum DerivedInput {
    /// Une grandeur courante du magasin.
    Quantity(QuantityRef),
    /// L'état de `object` lu dans les données de `source` à l'époque `epoch_tdb_s` (état dérivé par propagation).
    SourceState {
        object: ObjectId,
        epoch_tdb_s: f64,
        source: SourceId,
    },
    /// Une valeur nommée d'une source qui n'est la grandeur d'aucun objet du magasin (ADR-0029 § 6 : GM d'une lune
    /// repliée dans sa planète, GM de la planète seule). Écrite par le chargement des données (lot 1a d'E1.2).
    SourceValue {
        name: String,
        value_si: f64,
        unit: Unit,
        source: SourceId,
    },
}

impl DerivedInput {
    /// Une `Quantity` est toujours consultable ; un `SourceState` exige une époque finie et une source de la table.
    pub fn is_complete(&self, sources: &SourceTable) -> bool {
        match self {
            Self::Quantity(_) => true,
            Self::SourceState {
                epoch_tdb_s,
                source,
                ..
            } => epoch_tdb_s.is_finite() && sources.get(*source).is_some(),
            Self::SourceValue {
                name,
                value_si,
                source,
                ..
            } => !name.is_empty() && value_si.is_finite() && sources.get(*source).is_some(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Provenance {
    Real {
        source: SourceId,
    },
    Derived {
        model: ModelId,
        inputs: Vec<DerivedInput>,
    },
    Generated {
        generator: String,
        version: u32,
        seed: u64,
    },
    Created {
        event: EventId,
    },
    /// Valeur modifiée par un événement (ADR-0012), d'avant et de source consultables. Construite par
    /// [`Provenance::modified`] : `original` est la première valeur, la chaîne ne s'allonge pas.
    ///
    /// `rule` (ADR-0024) : comment la nouvelle valeur a été obtenue quand une loi l'a recalculée (`Derived` ou
    /// `Speculative`, dont la marque « hors domaine », D27). `None` : valeur saisie. Posée par le noyau, comme la
    /// provenance d'un `SetState`. Absente de la forme sérialisée quand elle est `None`.
    Modified {
        event: EventId,
        original: Arc<Original>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rule: Option<Box<Provenance>>,
    },
    Estimated {
        model: ModelId,
    },
    Speculative {
        model: ModelId,
        reason: MessageKey,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeKind {
    Real,
    Derived,
    Generated,
    Created,
    Modified,
    Estimated,
    Speculative,
}

impl Provenance {
    /// Badge affiché (EF-44) : une variante, un badge.
    pub fn badge(&self) -> BadgeKind {
        match self {
            Self::Real { .. } => BadgeKind::Real,
            Self::Derived { .. } => BadgeKind::Derived,
            Self::Generated { .. } => BadgeKind::Generated,
            Self::Created { .. } => BadgeKind::Created,
            Self::Modified { .. } => BadgeKind::Modified,
            Self::Estimated { .. } => BadgeKind::Estimated,
            Self::Speculative { .. } => BadgeKind::Speculative,
        }
    }

    /// Provenance d'une valeur que l'événement `event` substitue à `replaced` : le SEUL constructeur d'un `Modified`
    /// dans le produit.
    ///
    /// Si `replaced` est elle-même `Modified`, la nouvelle provenance porte son original PREMIER ([`Self::origin`]) :
    /// les étapes intermédiaires restent au journal. La chaîne imbriquerait sinon un niveau par modification, et
    /// `serde_json` refuse de relire au-delà de 128 niveaux (partie perdue). Une chaîne imbriquée déjà enregistrée
    /// s'aplatit ainsi à la modification suivante.
    pub fn modified(event: EventId, replaced: Original, rule: Option<Box<Provenance>>) -> Self {
        let earlier = match &replaced {
            Original::Quantity(q) => &q.provenance,
            Original::State { provenance, .. } => provenance.as_ref(),
        };
        let original = match earlier.first_original() {
            Some(first) => Arc::clone(first),
            None => Arc::new(replaced),
        };
        Self::Modified {
            event,
            original,
            rule,
        }
    }

    /// Première valeur de la chaîne de modifications : `None` si la provenance n'est pas `Modified`.
    ///
    /// Une modification chaînée (`Modified` dont l'original est lui-même `Modified`) est suivie jusqu'à la valeur
    /// qui n'a jamais été modifiée (ADR-0012).
    pub fn origin(&self) -> Option<&Original> {
        self.first_original().map(Arc::as_ref)
    }

    fn first_original(&self) -> Option<&Arc<Original>> {
        let Self::Modified { original, .. } = self else {
            return None;
        };
        let earlier = match original.as_ref() {
            Original::Quantity(q) => &q.provenance,
            Original::State { provenance, .. } => provenance.as_ref(),
        };
        earlier.first_original().or(Some(original))
    }

    /// Contrôle de complétude (ENF-24, CA-53) : la provenance renvoie à quelque chose de consultable. `Real` cite une
    /// source de la table ; `Derived` nomme son modèle et ses entrées (`SourceState` : époque finie, source de la table) ; `Estimated`, `Speculative` nomment leur modèle (et leur motif) ; `Generated`
    /// nomme son générateur ; `Modified` est complète si sa valeur d'origine l'est (récursivement) et, quand elle est présente, sa loi (`rule`).
    pub fn is_complete(&self, sources: &SourceTable) -> bool {
        match self {
            Self::Real { source } => sources.get(*source).is_some(),
            Self::Derived { model, inputs } => {
                !model.0.is_empty() && inputs.iter().all(|i| i.is_complete(sources))
            }
            Self::Estimated { model } => !model.0.is_empty(),
            Self::Speculative { model, reason } => !model.0.is_empty() && !reason.0.is_empty(),
            Self::Generated { generator, .. } => !generator.is_empty(),
            Self::Created { .. } => true,
            Self::Modified { original, rule, .. } => {
                let original_complete = match original.as_ref() {
                    Original::Quantity(q) => q.provenance.is_complete(sources),
                    Original::State { provenance, .. } => provenance.is_complete(sources),
                };
                original_complete && rule.as_ref().is_none_or(|r| r.is_complete(sources))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table_with(id: u32) -> SourceTable {
        SourceTable::from_sources([crate::source::Source {
            id: SourceId(id),
            citation: "c".to_owned(),
            url: "u".to_owned(),
            retrieved_utc: "2026-10-20".to_owned(),
            licence: "l".to_owned(),
        }])
        .expect("table")
    }

    #[test]
    fn a_source_value_input_needs_a_name_a_finite_value_and_a_known_source() {
        let sources = table_with(1);
        let value = |name: &str, v: f64, source: u32| DerivedInput::SourceValue {
            name: name.to_owned(),
            value_si: v,
            unit: Unit::M3PerS2,
            source: SourceId(source),
        };
        assert!(value("folded:514", 1.0e8, 1).is_complete(&sources));
        assert!(!value("", 1.0e8, 1).is_complete(&sources));
        assert!(!value("n", f64::NAN, 1).is_complete(&sources));
        assert!(!value("n", 1.0, 2).is_complete(&sources));
        let derived = Provenance::Derived {
            model: ModelId("effective-gm".to_owned()),
            inputs: vec![value("host", 1.0e17, 1), value("folded:514", 1.0e8, 1)],
        };
        assert!(derived.is_complete(&sources));
        assert_eq!(derived.badge(), BadgeKind::Derived);
    }

    #[test]
    fn badge_kind_is_copy_and_comparable() {
        let b = Provenance::Created { event: EventId(1) }.badge();
        assert_eq!(b, BadgeKind::Created);
    }
}
