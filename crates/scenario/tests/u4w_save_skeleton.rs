//! Lot U4w (A-41) : contrat de la couture de `pandora_scenario::save` (constantes, clés et arguments des erreurs).
//! Le comportement du conteneur est dans `u4_save_container.rs` (U4i).

use pandora_scenario::save::{
    MAX_SAVE_BYTES, MAX_SAVE_HEADER_BYTES, SAVE_FORMAT_ID, SAVE_VERSION, SaveError,
};

#[test]
fn constants_match_adr_0027() {
    assert_eq!(SAVE_FORMAT_ID, "pandora-save");
    assert_eq!(SAVE_VERSION, 2);
    assert_eq!(MAX_SAVE_BYTES, 32_000_000);
    assert_eq!(MAX_SAVE_HEADER_BYTES, 16_000_000);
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
        (SaveError::PreMoons(1), "save-pre-moons", vec!["version"]),
        (SaveError::PreBarycentreGm, "save-pre-barycentre-gm", vec![]),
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
    let args = SaveError::VersionUnsupported(3).message_args();
    assert!(args.contains(&("version".to_owned(), "3".to_owned())));
    assert!(args.contains(&("current".to_owned(), "2".to_owned())));
    let args = SaveError::TooLarge.message_args();
    assert_eq!(args, vec![("max_bytes".to_owned(), "32000000".to_owned())]);
}
