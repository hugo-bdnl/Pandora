//! Lot U4w (A-41) : squelette de `pandora_scenario::save`. Les fonctions n'encodent rien encore : elles rendent
//! `SaveError::Invalid` (jamais `unimplemented!`). U4i les remplace ; ce test ne garde que le contrat de la couture.

use std::path::Path;

use pandora_scenario::Settings;
use pandora_scenario::save::{
    MAX_SAVE_BYTES, MAX_SAVE_HEADER_BYTES, SAVE_FORMAT_ID, SAVE_VERSION, SaveError, SaveFile,
    SaveHeader, parse_save, read_save, write_save,
};

#[test]
fn constants_match_adr_0027() {
    assert_eq!(SAVE_FORMAT_ID, "pandora-save");
    assert_eq!(SAVE_VERSION, 1);
    assert_eq!(MAX_SAVE_BYTES, 32_000_000);
    assert_eq!(MAX_SAVE_HEADER_BYTES, 16_000_000);
}

fn empty_file() -> SaveFile {
    SaveFile {
        header: SaveHeader {
            format: SAVE_FORMAT_ID.to_owned(),
            version: SAVE_VERSION,
            app_version: String::new(),
            build_id: String::new(),
            present_tdb_s: 0.0,
            settings: Settings {
                solar_1pn: false,
                warp_s_per_s: 1.0,
                paused: true,
            },
            view: None,
        },
        sections: Vec::new(),
    }
}

#[test]
fn the_skeleton_functions_refuse_instead_of_panicking() {
    let path = Path::new("never-written.pandora-save");
    assert!(matches!(read_save(path), Err(SaveError::Invalid(_))));
    assert!(matches!(
        parse_save(b"PNDRSAVE"),
        Err(SaveError::Invalid(_))
    ));
    assert!(matches!(
        write_save(path, &empty_file()),
        Err(SaveError::Invalid(_))
    ));
    assert!(!path.exists());
}

#[test]
fn every_error_has_a_save_key_and_its_arguments() {
    let cases: Vec<(SaveError, &str, Vec<&str>)> = vec![
        (SaveError::Io("x".into()), "save-io", vec!["detail"]),
        (SaveError::TooLarge, "save-too-large", vec!["max_bytes"]),
        (SaveError::Signature, "save-signature", vec![]),
        (
            SaveError::VersionUnsupported(2),
            "save-version-unsupported",
            vec!["version", "current"],
        ),
        (
            SaveError::StateObsolete(0),
            "save-state-obsolete",
            vec!["version"],
        ),
        (SaveError::Syntax("x".into()), "save-syntax", vec!["detail"]),
        (
            SaveError::Invalid("x".into()),
            "save-invalid",
            vec!["detail"],
        ),
        (
            SaveError::Section { what: "digest" },
            "save-section",
            vec!["what"],
        ),
    ];
    for (error, key, names) in cases {
        assert_eq!(error.message_key(), key);
        let got: Vec<String> = error.message_args().into_iter().map(|(n, _)| n).collect();
        assert_eq!(got, names, "{key}");
    }
    let args = SaveError::VersionUnsupported(2).message_args();
    assert!(args.contains(&("version".to_owned(), "2".to_owned())));
    assert!(args.contains(&("current".to_owned(), "1".to_owned())));
    let args = SaveError::TooLarge.message_args();
    assert_eq!(args, vec![("max_bytes".to_owned(), "32000000".to_owned())]);
}
