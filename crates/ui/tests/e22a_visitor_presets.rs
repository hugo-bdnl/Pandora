//! CA-251 : les préréglages de visiteurs valent leur source (`exemples-astres.md` § 1.5) et se nomment « terme
//! technique · astre » ; la saisie est contrôlée à la frontière, avec un message qui nomme le champ.

#[allow(dead_code)]
mod support;

use pandora_i18n::{Catalog, Lang};
use pandora_ui::creator::aid::visitor::{PRESETS, VisitorPreset};

/// Cellules d'une ligne du tableau, sans gras ni mention entre parenthèses.
fn cells(line: &str) -> Vec<String> {
    line.trim_matches('|')
        .split('|')
        .map(|c| c.replace("**", "").trim().to_owned())
        .collect()
}

fn number(text: &str) -> f64 {
    let text = text.split('(').next().unwrap_or_default().trim();
    let (value, factor) = match text.strip_suffix(" km") {
        Some(km) => (km, 1_000.0),
        None => (text.strip_suffix(" m").unwrap_or(text), 1.0),
    };
    value
        .replace([' ', '\u{a0}', '\u{202f}'], "")
        .replace(',', ".")
        .parse::<f64>()
        .unwrap_or_else(|_| panic!("nombre : {text}"))
        * factor
}

fn mark_of(cell: &str) -> &str {
    cell.split_once('(')
        .map_or("", |(_, rest)| rest.trim_end_matches(')'))
}

fn catalog(lang: Lang) -> Catalog {
    Catalog::new(lang).expect("catalogue")
}

fn tr(catalog: &Catalog, key: &str) -> String {
    catalog.tr(key, &[])
}

#[test]
fn ca251_the_three_presets_equal_the_table_of_their_source() {
    let path = support::workspace_root().join("docs/physics/exemples-astres.md");
    let doc = std::fs::read_to_string(path).expect("document");
    let section = doc
        .split("### 1.5 Visiteur interstellaire")
        .nth(1)
        .expect("§ 1.5");
    let rows: Vec<Vec<String>> = section
        .lines()
        .skip_while(|l| !l.starts_with('|'))
        .skip(2)
        .take_while(|l| l.starts_with('|'))
        .map(cells)
        .collect();
    assert_eq!(rows.len(), PRESETS.len());
    let (fr, en) = (catalog(Lang::Fr), catalog(Lang::En));
    for (row, preset) in rows.iter().zip(PRESETS) {
        let VisitorPreset {
            name_key,
            v_inf_km_s,
            longitude_deg,
            latitude_deg,
            periapsis_au,
            side_deg,
            diameter_m,
            diameter_mark,
            density_kg_m3,
        } = preset;
        // L'écran écrit l'okina du document avec U+2018 : aucune police d'egui n'a U+02BB.
        assert_eq!(tr(&fr, name_key), row[0].replace('\u{2bb}', "\u{2018}"));
        assert_eq!(tr(&en, name_key), row[1].replace('\u{2bb}', "\u{2018}"));
        for name in [&row[0], &row[1]] {
            assert!(name.contains(" · ") && !name.contains("comme"), "{name}");
        }
        assert_eq!(v_inf_km_s, number(&row[2]), "{}", row[0]);
        let (lambda, beta) = row[3].split_once(';').expect("λ ; β");
        assert_eq!(
            (longitude_deg, latitude_deg),
            (number(lambda), number(beta))
        );
        assert_eq!(periapsis_au, number(&row[4]));
        assert_eq!(side_deg, number(&row[5]));
        assert!((diameter_m - number(&row[6])).abs() < 1.0e-9, "{}", row[6]);
        assert_eq!(tr(&fr, diameter_mark), mark_of(&row[6]));
        assert_eq!(density_kg_m3, number(&row[7]));
        assert_eq!(mark_of(&row[7]), "supposée");
    }
}
