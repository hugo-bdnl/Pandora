//! Provenance des valeurs (ADR-0012), lot P7.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::ids::{EventId, MessageKey, ModelId, ObjectId, SourceId};
use crate::quantity::{Quantity, QuantityRef};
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
    /// Valeur modifiée par un événement (ADR-0012), d'avant et de source consultables.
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

    /// Première valeur de la chaîne de modifications : `None` si la provenance n'est pas `Modified`.
    ///
    /// Une modification chaînée (`Modified` dont l'original est lui-même `Modified`) est suivie jusqu'à la valeur
    /// qui n'a jamais été modifiée (ADR-0012).
    pub fn origin(&self) -> Option<&Original> {
        let Self::Modified { original, .. } = self else {
            return None;
        };
        let earlier = match original.as_ref() {
            Original::Quantity(q) => &q.provenance,
            Original::State { provenance, .. } => provenance.as_ref(),
        };
        earlier.origin().or(Some(original.as_ref()))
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

    #[test]
    fn badge_kind_is_copy_and_comparable() {
        let b = Provenance::Created { event: EventId(1) }.badge();
        assert_eq!(b, BadgeKind::Created);
    }
}
