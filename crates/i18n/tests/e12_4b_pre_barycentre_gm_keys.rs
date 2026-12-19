//! Lot 4b d'E1.2 : le refus d'une partie d'avant le correctif des masses des systèmes de lunes, `save-pre-barycentre-gm`, a
//! son texte en français et en anglais (cause, impossibilité de charger, recréer la partie).

use pandora_i18n::{Catalog, Lang, keys};

#[test]
fn the_key_is_registered() {
    assert_eq!(keys::save::PRE_BARYCENTRE_GM, "save-pre-barycentre-gm");
    assert!(keys::ALL.contains(&"save-pre-barycentre-gm"));
}

#[test]
fn the_messages_name_the_cause_and_the_remedy() {
    for (lang, expected) in [
        (
            Lang::Fr,
            [
                "correction des masses des systèmes de lunes",
                "ne peut pas être chargée",
                "recréer",
            ],
        ),
        (
            Lang::En,
            [
                "correction of the masses of moon systems",
                "cannot be loaded",
                "recreated",
            ],
        ),
    ] {
        let text = Catalog::new(lang)
            .expect("catalogue")
            .tr(keys::save::PRE_BARYCENTRE_GM, &[]);
        assert!(!text.contains('⟦'), "{lang:?} : {text}");
        for part in expected {
            assert!(text.contains(part), "{lang:?} : {text}");
        }
    }
}
