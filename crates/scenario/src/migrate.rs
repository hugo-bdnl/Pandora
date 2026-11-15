//! Migrations de versions du format de scénario (plan P8 § 2.1, règle de migration).
//!
//! Une version ancienne `v` est lue en `serde_json::Value`, puis les fonctions `v_k_to_v_k+1` sont appliquées dans
//! l'ordre jusqu'à `CURRENT_VERSION`, enfin la lecture typée a lieu. En v1 la table est vide : `CURRENT_VERSION` = 1 et
//! la version 0 est refusée avant d'arriver ici. Chaque migration ajoutée vient avec un fichier figé
//! `tests/fixtures/v<k>.pandora.json`, gardé pour toujours, et un test qui l'importe.

use serde_json::Value;

use crate::error::ImportError;
use crate::format::CURRENT_VERSION;

/// Une étape : la version `from` vers `from + 1`. Aucune n'existe en v1.
fn step(from: u32, _v: Value) -> Result<Value, ImportError> {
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
    fn a_version_without_a_migration_step_is_refused() {
        // Garde-fou : tant que la table est vide, une version inférieure à la courante n'a pas de chemin.
        assert_eq!(
            migrate(Value::Null, 0),
            Err(ImportError::UnsupportedVersion(0))
        );
    }
}
