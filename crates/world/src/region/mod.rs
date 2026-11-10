//! Propagateurs de région par niveau de fidélité (ADR-0013).

pub mod analytic;
pub mod frozen;
pub mod nbody;
pub mod testmass_start;

use pandora_events::Change;
use pandora_model::{CategoryId, Fidelity, ModelId, StateVector};
use pandora_sim::{Contact, SimError};
use sha2::Digest;

use crate::error::WorldError;

pub use analytic::AnalyticRegion;
pub use frozen::FrozenRegion;
pub use nbody::{NBodyRegion, NBodySnapshot, RebuildableIntegrator};

/// Un changement d'un corps massif d'une région N-corps (lot P5b, evenements-corps-massifs.md § 2), désigné par son
/// indice local AVANT l'événement. Plusieurs changements d'un même événement forment UNE coupe.
#[derive(Debug, Clone, PartialEq)]
pub enum MassiveEdit {
    /// Nouveau GM, m^3/s^2 (fini, > 0). Position et vitesse inchangées (règle de la vitesse conservée, § 4.1).
    SetGm { local: usize, gm_m3_per_s2: f64 },
    /// Nouveau rayon, m (fini, > 0). La force ne change pas.
    SetRadius { local: usize, radius_m: f64 },
    /// Nouvel état, repère local de la région.
    SetState { local: usize, state: StateVector },
    /// Retrait du corps, sans redistribution ni recentrage.
    Remove { local: usize },
}

/// Ce que l'application d'un événement massif apprend à l'appelant (le monde met à jour magasin, `locals`, index).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MassiveApplied {
    /// `(indice local, état exact à t_e avant le changement)` pour chaque `SetState`, dans l'ordre des changements.
    pub previous_states: Vec<(usize, StateVector)>,
    /// Indices locaux retirés, croissants.
    pub removed_locals: Vec<usize>,
    /// Le primaire de la région a été retiré : la région n'en a plus (1PN coupé).
    pub primary_removed: bool,
    /// Corps massifs après l'événement (S'), dans l'ordre de l'état massif : sert au marquage « hors domaine » (D27).
    pub bodies_after: Vec<pandora_sim::BodyState>,
    /// Indice du primaire dans `bodies_after`.
    pub primary_after: Option<usize>,
    /// Indices (dans `bodies_after`) des corps modifiés par l'événement et non retirés, croissants.
    pub changed_after: Vec<usize>,
}

/// Les copies du champ massif d'une région N-corps (evenements-corps-massifs.md § 6.2) : état de l'intégrateur,
/// table du propagateur de masses-tests et gabarit, chacune en `(GM, rayon)` par corps massif dans l'ordre de l'état.
/// Une seule source (`S'`), trois copies faites à la même étape : elles doivent être égales bit à bit.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldReport {
    pub state: Vec<(f64, f64)>,
    pub table: Vec<(f64, f64)>,
    pub template: Vec<(f64, f64)>,
    /// Primaire de la table du propagateur, et son 1PN.
    pub primary: Option<usize>,
    pub table_1pn: bool,
    /// 1PN du modèle de forces du massif.
    pub forces_1pn: bool,
}

/// Ce que le monde fournit pour recréer un propagateur depuis un snapshot ([`PropagatorSnapshot::instantiate`]) : ce
/// qui ne dépend pas de l'état sauvegardé mais de l'hôte (`WorldConfig::threads`, registre de catégories).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebuildContext {
    /// Fragments de masses-tests (le résultat n'en dépend pas, D5).
    pub shards: usize,
    /// Catégories à rôle de masse-test, admises par `AddObject`.
    pub test_mass_categories: Vec<CategoryId>,
}

pub trait RegionPropagator: Send {
    fn fidelity(&self) -> Fidelity;
    /// Pour `Provenance::Derived` des états.
    fn model(&self) -> ModelId;
    fn time_tdb_s(&self) -> f64;
    fn advance_to(&mut self, t_tdb_s: f64) -> Result<Vec<Contact>, WorldError>;
    /// Repère local de la région.
    fn state(&self, local: usize, t_tdb_s: f64) -> Result<StateVector, WorldError>;
    fn apply(&mut self, change: &Change, local: Option<usize>) -> Result<(), WorldError>;
    /// Synchronisation dure à `t_e` (le monde y est déjà) et changements de corps massifs, en une seule coupe
    /// (evenements-corps-massifs.md § 2). Par défaut : refus (régions analytique et figée).
    ///
    /// # Errors
    /// Demande invalide (avant toute coupe : la région est inchangée) ; échec numérique (après la coupe : l'appelant
    /// restaure un snapshot).
    fn apply_massive(
        &mut self,
        t_e_tdb_s: f64,
        edits: &[MassiveEdit],
    ) -> Result<MassiveApplied, WorldError> {
        let _ = (t_e_tdb_s, edits);
        Err(invalid(
            "région sans corps massif dynamique : changement d'un corps massif refusé",
        ))
    }
    /// États de tous les objets locaux à `t_e`, EXACTS : le monde est déjà à `t_e` (changement de niveau, ADR-0013).
    /// N-corps : synchronisation dure à `t_e` (coupe, pas la sortie dense) puis lecture ; analytique et figé : `state`.
    /// Par défaut : refus (un propagateur de test qui ne sait pas lire à l'instant exact).
    ///
    /// # Errors
    /// Instant antérieur à celui de la région, échec numérique ; la région N-corps est alors à reprendre par `restore`.
    fn exact_states_at(&mut self, t_e_tdb_s: f64) -> Result<Vec<StateVector>, WorldError> {
        let _ = t_e_tdb_s;
        Err(invalid("lecture exacte à t_e non prise en charge"))
    }
    fn snapshot(&self) -> Box<dyn PropagatorSnapshot>;
    fn restore(&mut self, s: &dyn PropagatorSnapshot) -> Result<(), WorldError>;
    /// Vérifie, sans rien modifier, que `restore(s)` serait accepté (type du snapshot, cohérence avec la région).
    /// `World::rewind_to` l'appelle sur toutes les régions avant de restaurer la première : un refus ne change rien.
    /// Par défaut, accepte (le propagateur détecte alors son refus dans `restore`).
    fn can_restore(&self, s: &dyn PropagatorSnapshot) -> Result<(), WorldError> {
        let _ = s;
        Ok(())
    }
    fn hash_into(&self, h: &mut sha2::Sha256);
    /// Copies du champ massif, pour le contrôle de cohérence (T15) ; `None` hors région N-corps.
    fn field_report(&self) -> Option<FieldReport> {
        None
    }
    /// Plus ancien instant dont `state` sait rendre l'état (début des sorties denses retenues). Après une
    /// synchronisation dure l'anneau est vidé : c'est `t_e` (ADR-0022, « Effets » ; l'hôte y ramène l'horloge). `None` :
    /// pas de limite connue (régions analytique et figée, lisibles partout).
    fn earliest_readable_tdb_s(&self) -> Option<f64> {
        None
    }
    /// Indice local du primaire pour un propagateur qui en a un en propre (région analytique) ; `None` sinon.
    /// Sert à `World::from_parts` pour vérifier la cohérence avec `Region::primary`.
    fn primary_local(&self) -> Option<usize> {
        None
    }
}

pub trait PropagatorSnapshot: Send + Sync {
    fn bytes(&self) -> usize;
    fn as_any(&self) -> &dyn std::any::Any;
    /// Niveau du propagateur qui a produit ce snapshot ; `None` : inconnu (snapshot de test), le monde restaure alors
    /// sur le propagateur vivant comme avant le lot P5d.
    fn fidelity(&self) -> Option<Fidelity> {
        None
    }
    /// Propagateur NEUF de la forme de ce snapshot, déjà restauré à l'instant du snapshot (ADR-0021, préalables P5d) :
    /// paramètres portés par le snapshot, jamais pris par défaut ; `ctx` ne donne que ce qui vient de l'hôte.
    ///
    /// # Errors
    /// Snapshot incohérent ou non instanciable (par défaut : refus).
    fn instantiate(&self, ctx: &RebuildContext) -> Result<Box<dyn RegionPropagator>, WorldError> {
        let _ = ctx;
        Err(invalid("snapshot : instanciation non prise en charge"))
    }
}

/// Erreur d'entrée invalide d'un propagateur (message technique, clé i18n `sim-invalid`).
pub(crate) fn invalid(what: impl Into<String>) -> WorldError {
    WorldError::Sim(SimError::Invalid(what.into()))
}

/// Un état dont une composante n'est pas finie est refusé à la frontière du propagateur.
pub(crate) fn check_finite_state(s: &StateVector) -> Result<(), WorldError> {
    let finite = s
        .position_m
        .iter()
        .chain(s.velocity_m_per_s.iter())
        .all(|c| c.is_finite());
    if finite {
        Ok(())
    } else {
        Err(invalid("état non fini"))
    }
}

/// Avancer : l'instant cible est fini et n'est pas antérieur à l'instant courant (le retour en arrière passe par
/// `restore`, jamais par `advance_to`).
pub(crate) fn check_advance(current_tdb_s: f64, target_tdb_s: f64) -> Result<(), WorldError> {
    if target_tdb_s.is_finite() && target_tdb_s >= current_tdb_s {
        Ok(())
    } else {
        Err(WorldError::OutOfRange(target_tdb_s))
    }
}

/// Accumulation d'octets dans un hachage : toujours little-endian, ordre fixe (D7).
pub(crate) fn hash_f64(h: &mut sha2::Sha256, v: f64) {
    h.update(v.to_bits().to_le_bytes());
}

pub(crate) fn hash_u64(h: &mut sha2::Sha256, v: u64) {
    h.update(v.to_le_bytes());
}

pub(crate) fn hash_state(h: &mut sha2::Sha256, s: &StateVector) {
    for v in s.position_m.iter().chain(s.velocity_m_per_s.iter()) {
        hash_f64(h, *v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advance_target_must_be_finite_and_not_in_the_past() {
        assert!(check_advance(1.0, 1.0).is_ok());
        assert!(check_advance(1.0, 2.0).is_ok());
        assert!(matches!(
            check_advance(1.0, 0.5),
            Err(WorldError::OutOfRange(_))
        ));
        assert!(matches!(
            check_advance(1.0, f64::NAN),
            Err(WorldError::OutOfRange(_))
        ));
        assert!(matches!(
            check_advance(1.0, f64::INFINITY),
            Err(WorldError::OutOfRange(_))
        ));
    }

    #[test]
    fn non_finite_states_are_refused() {
        let ok = StateVector {
            position_m: [1.0; 3],
            velocity_m_per_s: [0.0; 3],
        };
        assert!(check_finite_state(&ok).is_ok());
        let bad = StateVector {
            velocity_m_per_s: [0.0, f64::NAN, 0.0],
            ..ok
        };
        assert!(check_finite_state(&bad).is_err());
    }
}
