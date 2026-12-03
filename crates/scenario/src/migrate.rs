//! Migrations de versions du format de scénario (plan P8 § 2.1, règle de migration).
//!
//! Une version ancienne `v` est lue en `serde_json::Value`, puis les fonctions `v_k_to_v_k+1` sont appliquées dans
//! l'ordre jusqu'à `CURRENT_VERSION`, enfin la lecture typée a lieu. En E1.2 la table n'a qu'une étape, « E1.1 vers E1.2 »
//! (version 1 vers 2), et elle refuse toujours (`PreMoons`, D108, ADR-0014 amendement) ; `read_header` la devance par le même
//! refus, avant toute lecture du corps. La version 0 est refusée avant d'arriver ici. Chaque migration ajoutée vient avec un fichier figé
//! `tests/fixtures/v<k>.pandora.json`, gardé pour toujours, et un test qui l'importe.

use serde_json::Value;

use crate::error::ImportError;
use crate::format::{CURRENT_VERSION, E11_VERSION};

/// Une étape : la version `from` vers `from + 1`. Seule « E1.1 vers E1.2 » existe, et elle refuse : aucune migration exacte
/// n'est possible (lunes, planètes au lieu des barycentres, empreintes de données différentes).
fn step(from: u32, _v: Value) -> Result<Value, ImportError> {
    if from == E11_VERSION {
        return Err(ImportError::PreMoons(from));
    }
    Err(ImportError::UnsupportedVersion(from))
}

/// Applique les étapes de `from` à `CURRENT_VERSION`. `from` = `CURRENT_VERSION` : le document est rendu tel quel.
pub(crate) fn migrate(v: Value, from: u32) -> Result<Value, ImportError> {
    (from..CURRENT_VERSION).try_fold(v, |doc, k| step(k, doc))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_current_version_is_returned_untouched() {
        let doc = json!({ "format": "pandora-scenario", "version": CURRENT_VERSION });
        assert_eq!(migrate(doc.clone(), CURRENT_VERSION), Ok(doc));
    }

    #[test]
    fn the_e11_to_e12_step_refuses_as_pre_moons() {
        assert_eq!(
            migrate(Value::Null, E11_VERSION),
            Err(ImportError::PreMoons(E11_VERSION))
        );
    }

    #[test]
    fn a_version_without_a_migration_step_is_refused() {
        // Garde-fou : tant que la table est vide, une version inférieure à la courante n'a pas de chemin.
        assert_eq!(
            migrate(Value::Null, 0),
            Err(ImportError::UnsupportedVersion(0))
        );
    }
}
