//! Provenance des valeurs (ADR-0012), lot P7.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::ids::{EventId, MessageKey, ModelId, SourceId};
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Provenance {
    Real {
        source: SourceId,
    },
    Derived {
        model: ModelId,
        inputs: Vec<QuantityRef>,
    },
    Generated {
        generator: String,
        version: u32,
        seed: u64,
    },
    Created {
        event: EventId,
    },
    Modified {
        event: EventId,
        original: Arc<Original>,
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
    /// source de la table ; `Derived`, `Estimated`, `Speculative` nomment leur modèle (et leur motif) ; `Generated`
    /// nomme son générateur ; `Modified` est complète si sa valeur d'origine l'est (récursivement).
    pub fn is_complete(&self, sources: &SourceTable) -> bool {
        match self {
            Self::Real { source } => sources.get(*source).is_some(),
            Self::Derived { model, .. } | Self::Estimated { model } => !model.0.is_empty(),
            Self::Speculative { model, reason } => !model.0.is_empty() && !reason.0.is_empty(),
            Self::Generated { generator, .. } => !generator.is_empty(),
            Self::Created { .. } => true,
            Self::Modified { original, .. } => match original.as_ref() {
                Original::Quantity(q) => q.provenance.is_complete(sources),
                Original::State { provenance, .. } => provenance.is_complete(sources),
            },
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
