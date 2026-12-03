//! Lot 1g d'E1.2 (EF-46, CA-140 volet format, CA-141, ADR-0014 et ADR-0027 amendements D108) : les deux formats passent à une
//! version E1.2 distincte ; l'étape de migration « E1.1 vers E1.2 » refuse toujours, avec un motif typé (`scenario-pre-moons`,
//! `save-pre-moons`), sans panique ; un fichier E1.2 n'est jamais refusé comme antérieur aux lunes.
//!
//! | Test | Contrôle |
//! |---|---|
//! | `the_e12_versions_are_distinct_from_e11` | `CURRENT_VERSION` et `SAVE_VERSION` valent 2 (E1.1 : 1) |
//! | `an_e11_scenario_is_refused_as_pre_moons` | version 1 : `ImportError::PreMoons(1)`, clé `scenario-pre-moons` |
//! | `an_e12_scenario_is_never_refused_as_pre_moons` | version 2 : jamais `PreMoons` ; 0 et 3 gardent leur refus |
//! | `an_e11_save_is_refused_as_pre_moons_before_its_header_is_read` | version 1 du conteneur : `SaveError::PreMoons(1)`, clé `save-pre-moons`, même avec un en-tête illisible |
//! | `an_e12_save_is_never_refused_as_pre_moons` | version 2 : jamais `PreMoons` ; 0 et 3 gardent leur refus |

mod support;

use pandora_scenario::save::{SAVE_VERSION, SaveError, parse_save};
use pandora_scenario::{CURRENT_VERSION, ImportError, parse};
use support::{limits, registries};

fn scenario_with_version(version: u32) -> Vec<u8> {
    format!(r#"{{"format":"pandora-scenario","version":{version}}}"#).into_bytes()
}

fn save_with_version(version: u32, header: &[u8]) -> Vec<u8> {
    let mut out = b"PNDRSAVE".to_vec();
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(&(header.len() as u32).to_le_bytes());
    out.extend_from_slice(header);
    out
}

#[test]
fn the_e12_versions_are_distinct_from_e11() {
    assert_eq!(CURRENT_VERSION, 2);
    assert_eq!(SAVE_VERSION, 2);
}

#[test]
fn an_e11_scenario_is_refused_as_pre_moons() {
    let err = parse(&scenario_with_version(1), &registries(), &limits()).unwrap_err();
    assert_eq!(err, ImportError::PreMoons(1));
    assert_eq!(err.message_key(), "scenario-pre-moons");
    assert_eq!(
        err.message_args(),
        vec![("version".to_owned(), "1".to_owned())]
    );
}

#[test]
fn an_e12_scenario_is_never_refused_as_pre_moons() {
    let err = parse(&scenario_with_version(2), &registries(), &limits()).unwrap_err();
    assert!(!matches!(err, ImportError::PreMoons(_)), "{err:?}");
    for (version, expected) in [(0, 0), (3, 3)] {
        assert_eq!(
            parse(&scenario_with_version(version), &registries(), &limits()).unwrap_err(),
            ImportError::UnsupportedVersion(expected)
        );
    }
}

#[test]
fn an_e11_save_is_refused_as_pre_moons_before_its_header_is_read() {
    for header in [&b"{}"[..], b"pas du json", b""] {
        let err = parse_save(&save_with_version(1, header)).unwrap_err();
        assert_eq!(err, SaveError::PreMoons(1));
        assert_eq!(err.message_key(), "save-pre-moons");
        assert_eq!(
            err.message_args(),
            vec![("version".to_owned(), "1".to_owned())]
        );
    }
}

#[test]
fn an_e12_save_is_never_refused_as_pre_moons() {
    let err = parse_save(&save_with_version(2, b"{}")).unwrap_err();
    assert!(!matches!(err, SaveError::PreMoons(_)), "{err:?}");
    assert_eq!(
        parse_save(&save_with_version(0, b"{}")).unwrap_err(),
        SaveError::VersionUnsupported(0)
    );
    assert_eq!(
        parse_save(&save_with_version(3, b"{}")).unwrap_err(),
        SaveError::VersionUnsupported(3)
    );
}
