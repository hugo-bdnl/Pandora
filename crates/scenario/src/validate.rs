//! Validation à la frontière (plan P8 § 2.4, étapes 2, 4, 5 et 7) : en-tête, bornes de taille, nombres, générateurs.
//! Les événements ont leur module (`events_check`). Aucun chemin lu dans un fichier n'est jamais ouvert (ENF-19).

use pandora_model::Region;
use serde::Deserialize;

use crate::error::ImportError;
use crate::format::{
    CURRENT_VERSION, E11_VERSION, FORMAT_ID, ImportLimits, ImportWarning, MAX_DIGESTS, MAX_EVENTS,
    MAX_GENERATORS, MAX_REGIONS, MAX_TEXT_CHARS, MAX_USER_IDENTIFIER, QUATERNION_NORM_TOLERANCE,
    Scenario, ViewState,
};

/// En-tête : lu avant tout le reste, les autres champs sont ignorés (la forme du reste dépend de la version).
#[derive(Deserialize)]
struct Header {
    format: String,
    version: u32,
}

pub(crate) fn syntax(e: &serde_json::Error) -> ImportError {
    ImportError::Syntax(e.to_string())
}

/// Étape 2 : `Syntax`, `UnknownFormat`, `UnsupportedVersion`, `PreMoons`. Rend la version du fichier (de 2 à
/// `CURRENT_VERSION`). La version 1 (E1.1) est refusée ici, avant toute lecture typée : l'étape de migration « E1.1 vers E1.2 »
/// refuse toujours (D108).
pub(crate) fn read_header(bytes: &[u8]) -> Result<u32, ImportError> {
    let header: Header = serde_json::from_slice(bytes).map_err(|e| syntax(&e))?;
    if header.format != FORMAT_ID {
        return Err(ImportError::UnknownFormat);
    }
    if header.version == 0 || header.version > CURRENT_VERSION {
        return Err(ImportError::UnsupportedVersion(header.version));
    }
    if header.version == E11_VERSION {
        return Err(ImportError::PreMoons(header.version));
    }
    Ok(header.version)
}

/// Un identifiant (`EventId`, `seq`, `ObjectId` créé) strictement sous `MAX_USER_IDENTIFIER` (revue P8, M1).
/// `LimitExceeded` : c'est une borne du format, comme les nombres d'éléments ; `max` est le dernier identifiant permis.
/// Public : `World::with_event_log` et `World::from_scenario` l'appliquent aussi (défense en profondeur).
///
/// # Errors
/// `LimitExceeded { what, .. }` si `value >= MAX_USER_IDENTIFIER`.
pub fn check_identifier(what: &'static str, value: u64) -> Result<(), ImportError> {
    if value >= MAX_USER_IDENTIFIER {
        return Err(ImportError::LimitExceeded {
            what,
            max: usize::try_from(MAX_USER_IDENTIFIER - 1).unwrap_or(usize::MAX),
        });
    }
    Ok(())
}

/// Première borne de taille dépassée : `(what, max)`. Commune à l'import (`LimitExceeded`) et à l'export (revue P8, m4).
pub(crate) fn limit_violation(s: &Scenario) -> Option<(&'static str, usize)> {
    let counts = [
        ("events", s.events.len(), MAX_EVENTS),
        ("data-digests", s.data_digests.len(), MAX_DIGESTS),
        ("generators", s.generators.len(), MAX_GENERATORS),
        ("regions", s.regions.len(), MAX_REGIONS),
    ];
    if let Some((what, _, max)) = counts.into_iter().find(|(_, n, max)| n > max) {
        return Some((what, max));
    }
    // `nth` s'arrête au 257e caractère : le coût ne dépend pas de la longueur d'un texte hostile.
    let too_long = |t: &str| t.chars().nth(MAX_TEXT_CHARS).is_some();
    let texts = [&s.app_version, &s.build_id]
        .into_iter()
        .chain(s.data_digests.iter().map(|d| &d.path))
        .chain(s.generators.iter().map(|(name, _)| name))
        .chain(s.regions.iter().map(|r| &r.name));
    texts
        .into_iter()
        .any(|t| too_long(t))
        .then_some(("text", MAX_TEXT_CHARS))
}

/// Étape 4 : nombre d'éléments de chaque liste, puis longueur de chaque texte.
pub(crate) fn check_limits(s: &Scenario) -> Result<(), ImportError> {
    match limit_violation(s) {
        Some((what, max)) => Err(ImportError::LimitExceeded { what, max }),
        None => Ok(()),
    }
}

pub(crate) fn finite(field: &str, value: f64) -> Result<(), ImportError> {
    if !value.is_finite() {
        return Err(ImportError::NonFinite(field.to_owned()));
    }
    Ok(())
}

fn finite_all(field: &str, values: &[f64]) -> Result<(), ImportError> {
    values.iter().try_for_each(|v| finite(field, *v))
}

fn in_range(t: f64, min: f64, max: f64) -> Result<(), ImportError> {
    if t < min || t > max {
        return Err(ImportError::EpochOutOfRange(t));
    }
    Ok(())
}

fn check_view(v: &ViewState) -> Result<(), ImportError> {
    finite_all("view.camera.offset_m", &v.camera.offset_m.to_array())?;
    finite_all("view.orientation_xyzw", &v.orientation_xyzw)?;
    let norm = v.orientation_xyzw.iter().map(|c| c * c).sum::<f64>().sqrt();
    if (norm - 1.0).abs() > QUATERNION_NORM_TOLERANCE {
        return Err(ImportError::Invalid(format!(
            "view.orientation_xyzw : norme {norm} au lieu de 1"
        )));
    }
    Ok(())
}

fn check_regions(regions: &[Region]) -> Result<(), ImportError> {
    for r in regions {
        finite_all("regions.origin.offset_m", &r.origin.offset_m.to_array())?;
    }
    if regions.windows(2).any(|w| w[0].id >= w[1].id) {
        return Err(ImportError::Invalid(
            "regions : identifiants strictement croissants attendus".to_owned(),
        ));
    }
    Ok(())
}

/// Étape 5 : nombres finis, réglages, plages de dates, vue et régions. Les époques des événements : `events_check`.
pub(crate) fn check_numbers(s: &Scenario, lim: &ImportLimits<'_>) -> Result<(), ImportError> {
    finite("t0_tdb_s", s.t0_tdb_s)?;
    finite("present_tdb_s", s.present_tdb_s)?;
    finite("settings.warp_s_per_s", s.settings.warp_s_per_s)?;
    if s.settings.warp_s_per_s <= 0.0 {
        return Err(ImportError::Invalid(format!(
            "settings.warp_s_per_s : {} n'est pas strictement positif",
            s.settings.warp_s_per_s
        )));
    }
    in_range(s.t0_tdb_s, lim.t_min_tdb_s, lim.t0_max_tdb_s)?;
    in_range(s.present_tdb_s, s.t0_tdb_s, lim.t_max_tdb_s)?;
    if let Some(view) = &s.view {
        check_view(view)?;
    }
    check_regions(&s.regions)?;
    for e in &s.events {
        finite("events.epoch_tdb_s", e.epoch_tdb_s)?;
        in_range(e.epoch_tdb_s, s.t0_tdb_s, lim.t_max_tdb_s)?;
    }
    Ok(())
}

/// Étape 7 : générateurs inconnus (refus), autre version (avertissement), autre build (avertissement).
pub(crate) fn check_generators(
    s: &Scenario,
    lim: &ImportLimits<'_>,
) -> Result<Vec<ImportWarning>, ImportError> {
    let mut warnings = Vec::new();
    for (name, saved) in &s.generators {
        let Some((_, current)) = lim.known_generators.iter().find(|(id, _)| id == name) else {
            return Err(ImportError::UnknownGenerator(name.clone()));
        };
        if current != saved {
            warnings.push(ImportWarning::GeneratorVersion {
                generator: name.clone(),
                saved: *saved,
                current: *current,
            });
        }
    }
    if !s.build_id.is_empty() && s.build_id != lim.current_build_id {
        warnings.push(ImportWarning::OtherBuild {
            saved: s.build_id.clone(),
        });
    }
    Ok(warnings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_header_ignores_every_other_field() {
        let bytes = br#"{"format":"pandora-scenario","version":2,"anything":[1,{"a":null}]}"#;
        assert_eq!(read_header(bytes), Ok(2));
    }

    #[test]
    fn text_limit_counts_characters_not_bytes() {
        let with = |name: String| Scenario {
            app_version: name,
            ..minimal()
        };
        assert!(limit_violation(&with("é".repeat(MAX_TEXT_CHARS))).is_none());
        assert!(limit_violation(&with("é".repeat(MAX_TEXT_CHARS + 1))).is_some());
        assert!(limit_violation(&with(String::new())).is_none());
    }

    fn minimal() -> Scenario {
        Scenario {
            format: FORMAT_ID.into(),
            version: CURRENT_VERSION,
            app_version: String::new(),
            build_id: String::new(),
            t0_tdb_s: 0.0,
            present_tdb_s: 0.0,
            data_digests: Vec::new(),
            test_mass_set: None,
            universe_seed: 0,
            generators: Vec::new(),
            settings: crate::format::Settings {
                solar_1pn: true,
                warp_s_per_s: 1.0,
                paused: false,
            },
            regions: Vec::new(),
            events: Vec::new(),
            view: None,
        }
    }
}
