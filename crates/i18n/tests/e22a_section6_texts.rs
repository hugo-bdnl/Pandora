//! CA-253 (lot A6 d'E2.2a) : le catalogue porte, mot pour mot en FR et en EN, les textes du § 6 de la spec 006. La spec est
//! relue à l'exécution : elle reste la source. L'affichage « dans son cas, et pas en dehors » est vérifié par les tests des
//! lots (`crates/ui/tests/e22a_*`, `crates/app/tests/e22a_*`).
//!
//! Hors de ce test, parce que le texte n'est pas un message entier : TX-36 (mots accordés dans la fiche, `e22a_section6` de
//! `ui`), TX-38 (pluriels, `tx38_*`) et TX-39 (un message par verdict, `ef66_every_verdict_*`).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const KEYS: [(u32, &[&str]); 44] = [
    (22, &["ui-time-go-hint"]),
    (23, &["ui-advance-hint"]),
    (24, &["ui-date-advance"]),
    (25, &["ui-advance-wait"]),
    (
        26,
        &[
            "ui-advance-tracked",
            "ui-advance-kept",
            "ui-advance-unmeasured",
            "ui-advance-not-tracked",
        ],
    ),
    (27, &["ui-advance-follow-moons"]),
    (28, &["ui-advance-running"]),
    (29, &["world-advance-in-progress"]),
    (30, &["world-advance-stopped"]),
    (31, &["world-advance-inside"]),
    (32, &["world-advance-erased"]),
    (33, &["ui-time-sim-limit"]),
    (34, &["ui-precision-error"]),
    (35, &["ui-precision-modified"]),
    (37, &["ui-date-extended"]),
    (40, &["ui-system-footer"]),
    (41, &["event-warning-disruption-dispersal"]),
    (42, &["event-warning-disruption-two-clusters"]),
    (43, &["ui-journal-tidal-group"]),
    (44, &["event-warning-supernova-advanced"]),
    (45, &["event-warning-supernova-off-model"]),
    (46, &["event-warning-supernova-below-threshold"]),
    (47, &["event-warning-supernova-direct-collapse"]),
    (48, &["event-warning-supernova-forced-wind"]),
    (49, &["event-warning-supernova-estimates"]),
    (
        50,
        &["ui-supernova-energy-caption", "ui-supernova-energy-limits"],
    ),
    (51, &["event-supernova-destruction-possible"]),
    (52, &["event-warning-supernova-black-hole"]),
    (53, &["event-warning-star-merger"]),
    (54, &["event-supernova-inside-max-radius"]),
    (55, &["ui-visitor-solution"]),
    (56, &["ui-visitor-debated"]),
    (57, &["ui-visitor-recomputed"]),
    (58, &["ui-visitor-without-planets"]),
    (59, &["event-visitor-too-slow"]),
    (60, &["ui-visitor-unbound"]),
    (61, &["event-visitor-impact-expected"]),
    (62, &["ui-visitor-absent"]),
    (63, &["impact-visitor-mass-unknown"]),
    (64, &["ui-visitor-estimated-position"]),
    (65, &["event-warning-supernova-kick-chosen"]),
    (66, &["event-warning-remnant-merger"]),
    (67, &["event-warning-fidelity-non-gravity"]),
    (68, &["event-visitor-not-modelled"]),
];

/// `{ … }` remplacé par `{}`, apostrophes et espaces unifiés.
fn pattern(text: &str) -> String {
    let mut out = String::new();
    let mut depth = 0_u32;
    for ch in text.chars() {
        match ch {
            '{' => {
                if depth == 0 {
                    out.push_str("{}");
                }
                depth += 1;
            }
            '}' => depth = depth.saturating_sub(1),
            '\u{2019}' if depth == 0 => out.push('\''),
            '\u{a0}' | '\u{202f}' if depth == 0 => out.push(' '),
            c if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.trim().to_owned()
}

/// Messages d'une langue : identifiant vers motif (première ligne et lignes de continuation).
fn messages(lang: &str) -> BTreeMap<String, String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("locales")
        .join(lang);
    let mut out = BTreeMap::new();
    for entry in fs::read_dir(dir).expect("dossier de langue") {
        let text = fs::read_to_string(entry.expect("fichier").path()).expect("ftl");
        let mut current: Option<String> = None;
        for line in text.lines() {
            if line.starts_with(|c: char| c.is_ascii_alphabetic()) {
                let Some((id, value)) = line.split_once('=') else {
                    continue;
                };
                current = Some(id.trim().to_owned());
                out.insert(id.trim().to_owned(), value.trim().to_owned());
            } else if let (Some(id), true) = (&current, line.starts_with(' ')) {
                let value: &mut String = out.get_mut(id).expect("message");
                value.push(' ');
                value.push_str(line.trim());
            } else {
                current = None;
            }
        }
    }
    out
}

/// Ligne du tableau du § 6 : (français, anglais).
fn spec_rows() -> BTreeMap<u32, (String, String)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/specs/006-e2.2a-evenements-avance.md");
    fs::read_to_string(path)
        .expect("spec 006")
        .lines()
        .filter(|l| l.starts_with("| TX-"))
        .map(|l| {
            let cells: Vec<&str> = l.split('|').map(str::trim).collect();
            let number = cells[1].trim_start_matches("TX-").parse().expect("numéro");
            (number, (cells[3].to_owned(), cells[4].to_owned()))
        })
        .collect()
}

#[test]
fn ca253_every_text_of_section_6_is_in_the_catalogue_in_both_languages() {
    let rows = spec_rows();
    assert_eq!(
        rows.keys().copied().collect::<Vec<_>>(),
        (22..=68).collect::<Vec<_>>()
    );
    let (fr, en) = (messages("fr"), messages("en"));
    let mut failures = Vec::new();
    for (number, keys) in KEYS {
        let (want_fr, want_en) = &rows[&number];
        for (lang, catalogue, want) in [("fr", &fr, want_fr), ("en", &en, want_en)] {
            let parts: Vec<&str> = if keys.len() > 1 {
                want.split(" / ").collect()
            } else {
                vec![want.as_str()]
            };
            assert_eq!(parts.len(), keys.len(), "TX-{number}");
            for (key, part) in keys.iter().zip(parts) {
                let got = catalogue.get(*key).map(|v| pattern(v)).unwrap_or_default();
                // TX-43 : la ligne groupée (D75) ajoute « (entrées : n, dernière le …) » avant le point final.
                let ok = if number == 43 {
                    got.starts_with(pattern(part).trim_end_matches('.'))
                } else {
                    got == pattern(part)
                };
                if !ok {
                    failures.push(format!(
                        "TX-{number} {lang} {key} : « {got} » au lieu de « {part} »"
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
