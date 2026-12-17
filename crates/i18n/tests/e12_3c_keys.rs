//! Lot 3c d'E1.2 (EF-33, EF-11) : les textes des libellés de marqueurs groupés existent en FR et EN.

use pandora_i18n::keys::ui;
use pandora_i18n::{Arg, Catalog, Lang};

#[test]
fn the_marker_group_keys_are_registered_and_translated() {
    for key in [ui::MARKER_GROUP, ui::MARKER_GROUP_HINT] {
        assert!(ui::ALL.contains(&key), "{key} non enregistrée");
    }
    let args = [("name", Arg::Str("Jupiter")), ("count", Arg::Int(4))];
    for lang in [Lang::En, Lang::Fr] {
        let catalog = Catalog::new(lang).expect("catalogue");
        assert_eq!(
            catalog.tr(ui::MARKER_GROUP, &args),
            "Jupiter +4",
            "{lang:?}"
        );
        let hint = catalog.tr(ui::MARKER_GROUP_HINT, &args);
        assert!(hint.contains('4') && !hint.contains('⟦'), "{lang:?} {hint}");
    }
}
