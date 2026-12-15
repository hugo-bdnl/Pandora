//! Lot 3b d'E1.2 (EF-45, EF-33) : chaque motif de dissolution de la simulation, le type d'événement et les notifications de
//! lunes ont un texte FR et EN.

use pandora_i18n::keys::ui;
use pandora_i18n::{Arg, Catalog, Lang};

#[test]
fn every_dissolution_motif_and_moon_key_has_text_in_both_languages() {
    let mut wanted: Vec<String> = ui::DISSOLVE_MOTIF_VALUES
        .iter()
        .map(|m| format!("ui-dissolve-motif-{m}"))
        .collect();
    wanted.push(ui::EVENT_KIND_DISSOLVE_SUBSYSTEM.to_owned());
    for key in &wanted {
        assert!(ui::ALL.contains(&key.as_str()), "{key} non enregistrée");
    }
    let args = [
        ("moon", Arg::Str("M")),
        ("planet", Arg::Str("P")),
        ("motif", Arg::Str("X")),
        ("count", Arg::Int(2)),
        ("date", Arg::Str("D")),
    ];
    wanted.extend(
        [
            ui::NOTICE_MOON_UNBOUND,
            ui::NOTICE_MOON_COLLISION,
            ui::JOURNAL_DISSOLVE,
            ui::JOURNAL_DISSOLVE_MOON,
        ]
        .map(str::to_owned),
    );
    for lang in [Lang::En, Lang::Fr] {
        let catalog = Catalog::new(lang).expect("catalogue");
        for key in &wanted {
            let text = catalog.tr(key, &args);
            assert!(
                !text.is_empty() && !text.contains('⟦'),
                "{lang:?} {key}: {text}"
            );
        }
    }
}
