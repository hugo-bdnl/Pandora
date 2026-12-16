//! Lot 3f d'E1.2 (EF-46 (1), CA-140) : les motifs de refus d'un fichier d'E1.1, `save-pre-moons` et `scenario-pre-moons`, ont
//! leur texte en français et en anglais. Le message dit ce qui se passe (« fichier antérieur aux lunes ») et ce qu'il faut
//! faire (le fichier ne se convertit pas : relancer Pandora ou ouvrir un fichier d'une version qui a les lunes).

use pandora_i18n::{Arg, Catalog, Lang, keys};

const PRE_MOONS_KEYS: [&str; 2] = ["save-pre-moons", "scenario-pre-moons"];

#[test]
fn the_keys_are_registered() {
    assert_eq!(keys::save::PRE_MOONS, "save-pre-moons");
    assert_eq!(keys::scenario::PRE_MOONS, "scenario-pre-moons");
    for key in PRE_MOONS_KEYS {
        assert!(keys::ALL.contains(&key), "{key} absent de keys::ALL");
    }
}

#[test]
fn the_french_message_names_the_cause_and_the_remedy() {
    let catalog = Catalog::new(Lang::Fr).expect("catalogue");
    for key in PRE_MOONS_KEYS {
        let text = catalog.tr(key, &[("version", Arg::Str("1"))]);
        assert!(!text.contains('⟦'), "{key} : {text}");
        assert!(text.contains("antérieur aux lunes"), "{key} : {text}");
        assert!(text.contains("ne peut pas être convert"), "{key} : {text}");
        assert!(text.contains("version qui a les lunes"), "{key} : {text}");
        assert!(text.contains("Relancez Pandora"), "{key} : {text}");
        assert!(text.contains('1'), "la version lue est affichée : {text}");
    }
}

#[test]
fn the_english_message_names_the_cause_and_the_remedy() {
    let catalog = Catalog::new(Lang::En).expect("catalogue");
    for key in PRE_MOONS_KEYS {
        let text = catalog.tr(key, &[("version", Arg::Str("1"))]);
        assert!(!text.contains('⟦'), "{key} : {text}");
        assert!(text.contains("predates the moons"), "{key} : {text}");
        assert!(text.contains("cannot be converted"), "{key} : {text}");
        assert!(text.contains("version with the moons"), "{key} : {text}");
        assert!(text.contains("Restart Pandora"), "{key} : {text}");
        assert!(text.contains('1'), "the version read is shown: {text}");
    }
}
