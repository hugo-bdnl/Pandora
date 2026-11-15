//! Écriture atomique d'un scénario (lot P8a, ADR-0014 point 4) : contrôle des nombres finis et de la taille, puis
//! fichier temporaire du même dossier, `sync_all`, renommage. En cas d'échec, le fichier temporaire est retiré et la
//! cible reste intacte.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::error::ExportError;
use crate::error::ImportError;
use crate::format::{MAX_BYTES, Scenario};
use crate::validate::{check_identifier, limit_violation};

fn finite(field: &str, value: f64) -> Result<(), ExportError> {
    if !value.is_finite() {
        return Err(ExportError::NonFinite(field.to_owned()));
    }
    Ok(())
}

/// Tous les `f64` du scénario sont finis (`serde_json` écrirait `null` pour un NaN : le fichier serait illisible).
fn check_finite(s: &Scenario) -> Result<(), ExportError> {
    finite("t0_tdb_s", s.t0_tdb_s)?;
    finite("present_tdb_s", s.present_tdb_s)?;
    finite("settings.warp_s_per_s", s.settings.warp_s_per_s)?;
    for e in &s.events {
        finite("events.epoch_tdb_s", e.epoch_tdb_s)?;
    }
    for r in &s.regions {
        for c in r.origin.offset_m.to_array() {
            finite("regions.origin.offset_m", c)?;
        }
    }
    if let Some(v) = &s.view {
        for c in v.camera.offset_m.to_array() {
            finite("view.camera.offset_m", c)?;
        }
        for c in v.orientation_xyzw {
            finite("view.orientation_xyzw", c)?;
        }
    }
    Ok(())
}

/// Mêmes bornes qu'à l'import (revue P8, m4) : nombre d'éléments, longueur des textes, `EventId` et `seq` sous
/// `MAX_USER_IDENTIFIER`. Les `ObjectId` créés ne sont pas contrôlés ici (le format ne connaît pas les registres) :
/// `World::to_scenario` ne les produit qu'à partir d'un journal déjà contrôlé par `with_event_log` et `submit`.
fn check_limits(s: &Scenario) -> Result<(), ExportError> {
    if let Some((what, max)) = limit_violation(s) {
        return Err(ExportError::LimitExceeded { what, max });
    }
    for e in &s.events {
        check_identifier("event-id", e.id.0)
            .and_then(|()| check_identifier("event-seq", e.seq))
            .map_err(|refused| match refused {
                ImportError::LimitExceeded { what, max } => {
                    ExportError::LimitExceeded { what, max }
                }
                other => ExportError::Io(other.to_string()),
            })?;
    }
    Ok(())
}

/// Contrôle des nombres finis, des bornes et de la taille (`<= MAX_BYTES`), puis octets du fichier : JSON indenté, clés des
/// charges triées, `f64` en représentation la plus courte relue exactement. Mêmes entrées, mêmes octets.
pub fn to_bytes(s: &Scenario) -> Result<Vec<u8>, ExportError> {
    check_finite(s)?;
    check_limits(s)?;
    let bytes = serde_json::to_vec_pretty(s).map_err(|e| ExportError::Io(e.to_string()))?;
    let len = bytes.len() as u64;
    if len > MAX_BYTES {
        return Err(ExportError::TooLarge { bytes: len });
    }
    Ok(bytes)
}

/// `<fichier>.<pid>.tmp` dans le dossier de la cible (même volume : le renommage est atomique).
fn temp_path(path: &Path) -> Result<PathBuf, ExportError> {
    let name = path
        .file_name()
        .ok_or_else(|| ExportError::Io(format!("{} : nom de fichier absent", path.display())))?;
    Ok(path.with_file_name(format!(
        "{}.{}.tmp",
        name.to_string_lossy(),
        std::process::id()
    )))
}

fn write_temp(tmp: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = File::create(tmp)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Fichier temporaire puis renommage. `std::fs::rename` remplace une cible existante, y compris sous Windows.
pub fn write_file(path: &Path, s: &Scenario) -> Result<(), ExportError> {
    let bytes = to_bytes(s)?;
    let tmp = temp_path(path)?;
    let result = write_temp(&tmp, &bytes).and_then(|()| fs::rename(&tmp, path));
    if let Err(e) = result {
        // Le fichier temporaire peut ne pas exister (création refusée) : l'échec du retrait n'est pas une erreur.
        let _ = fs::remove_file(&tmp);
        return Err(ExportError::Io(format!("{} : {e}", path.display())));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_temporary_file_sits_next_to_the_target() {
        let tmp = temp_path(Path::new("dossier/s.pandora.json")).unwrap();
        assert_eq!(tmp.parent(), Some(Path::new("dossier")));
        let name = tmp.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.starts_with("s.pandora.json.") && name.ends_with(".tmp"));
        assert!(temp_path(Path::new("..")).is_err());
    }
}
