//! Lot U3f : contenu du rapport d'impact (plan U3 § 2.6, tests f1 à f6 ; EF-26 à EF-29b, EF-44). Les critères se testent
//! sur le modèle pur `impact_report::model`, en français et en anglais.

#[allow(dead_code)]
mod support;

use pandora_events::Report;
use pandora_i18n::keys::{events, impact, ui};
use pandora_i18n::{Catalog, Lang};
use pandora_model::{EventId, MessageKey, ModelId, Provenance, Quantity, Unit};
use pandora_ui::panels::impact_report::{ReportModel, model};
use support::{Scene, catalog};

fn derived() -> Provenance {
    Provenance::Derived {
        model: ModelId("impact-energy-reduced-mass".to_owned()),
        inputs: Vec::new(),
    }
}

fn estimated() -> Provenance {
    Provenance::Estimated {
        model: ModelId("leinhardt-stewart-2012-regime".to_owned()),
    }
}

fn item(
    key: &'static str,
    value_si: f64,
    unit: Unit,
    provenance: Provenance,
) -> (MessageKey, Quantity) {
    (
        MessageKey::from_static(key),
        Quantity {
            value_si,
            unit,
            provenance,
        },
    )
}

fn warning(key: &'static str) -> MessageKey {
    MessageKey::from_static(key)
}

fn report(
    items: Vec<(MessageKey, Quantity)>,
    warnings: Vec<MessageKey>,
    title: &'static str,
) -> Report {
    Report {
        title: MessageKey::from_static(title),
        items,
        warnings,
        system: None,
    }
}

fn modelled(report: &Report, scene: &Scene, c: &Catalog) -> ReportModel {
    model(EventId(7), report, &scene.view(None, None, true), c)
}

const LANGS: [Lang; 2] = [Lang::En, Lang::Fr];

#[test]
fn ef26_energy_in_joules_and_tnt() {
    let scene = Scene::reference();
    let r = report(
        vec![
            item(impact::IMPACT_ENERGY, 4.2e15, Unit::J, derived()),
            item(impact::IMPACT_ENERGY_TNT, 1.0e12, Unit::Kg, derived()),
        ],
        Vec::new(),
        events::REPORT_IMPACT,
    );
    let en = modelled(&r, &scene, &catalog(Lang::En));
    assert_eq!(en.rows[0].value, "4.20 × 10¹⁵ J");
    assert_eq!(en.rows[1].value, "1.00 × 10⁹ t TNT");
    let fr = modelled(&r, &scene, &catalog(Lang::Fr));
    assert_eq!(fr.rows[0].value, "4,20 × 10¹⁵ J");
    assert_eq!(fr.rows[1].value, "1,00 × 10⁹ t TNT");
}

#[test]
fn ef27_crater_rows_and_atmosphere_mention() {
    let scene = Scene::reference();
    let r = report(
        vec![
            item(impact::CRATER_TRANSIENT_DIAMETER, 15.0, Unit::M, derived()),
            item(impact::CRATER_FINAL_DIAMETER, 12_000.0, Unit::M, derived()),
            item(impact::CRATER_TRANSIENT_VOLUME, 2.0e3, Unit::M3, derived()),
        ],
        vec![warning(impact::IMPACT_ATMOSPHERE_NOT_MODELLED)],
        events::REPORT_IMPACT,
    );
    for (lang, mention) in [
        (Lang::En, "atmosphere not modelled"),
        (Lang::Fr, "atmosphère non modélisée"),
    ] {
        let m = modelled(&r, &scene, &catalog(lang));
        assert!(m.rows[0].value.ends_with(" m"), "{:?}", m.rows[0]);
        assert!(m.rows[1].value.ends_with(" km"), "{:?}", m.rows[1]);
        assert!(m.rows[2].value.ends_with(" m³"), "{:?}", m.rows[2]);
        assert!(
            m.warnings.iter().any(|w| w.contains(mention)),
            "{:?}",
            m.warnings
        );
    }
}

#[test]
fn ef28_regime_is_labelled_estimated_not_simulated() {
    let scene = Scene::reference();
    let r = report(
        vec![item(
            impact::REGIME_SPECIFIC_ENERGY,
            1.0e6,
            Unit::JPerKg,
            estimated(),
        )],
        vec![warning(impact::IMPACT_REGIME_ESTIMATED_NOT_SIMULATED)],
        events::REPORT_IMPACT,
    );
    for (lang, text) in [
        (Lang::En, "estimated regime, not simulated"),
        (Lang::Fr, "régime estimé, non simulé"),
    ] {
        let m = modelled(&r, &scene, &catalog(lang));
        assert!(
            m.warnings.iter().any(|w| w.contains(text)),
            "{:?}",
            m.warnings
        );
        assert!(m.rows[0].value.ends_with(" J/kg"), "{:?}", m.rows[0]);
    }
}

#[test]
fn ef29_every_debris_row_is_estimated() {
    let scene = Scene::reference();
    let r = report(
        vec![
            item(impact::DEBRIS_UNBOUND_MASS, 1.0e9, Unit::Kg, estimated()),
            item(
                impact::DEBRIS_SECOND_REMNANT_MASS,
                1.0e8,
                Unit::Kg,
                estimated(),
            ),
        ],
        Vec::new(),
        events::REPORT_IMPACT,
    );
    for (lang, word) in [(Lang::En, "estimate"), (Lang::Fr, "estimation")] {
        let c = catalog(lang);
        let m = modelled(&r, &scene, &c);
        assert_eq!(m.rows.len(), 2);
        for row in &m.rows {
            assert_eq!(row.badge, c.tr(ui::BADGE_ESTIMATED, &[]));
            assert!(row.label.to_lowercase().contains(word), "{:?}", row.label);
        }
    }
}

#[test]
fn ef29b_roche_mention_inside_the_impact_report() {
    let scene = Scene::reference();
    let r = report(
        vec![item(impact::ROCHE_FLUID_LIMIT, 1.0e7, Unit::M, estimated())],
        vec![warning(impact::IMPACT_TIDAL_DISRUPTION_NOT_SIMULATED)],
        events::REPORT_IMPACT,
    );
    for (lang, text) in [
        (Lang::En, "tidal limit of a fluid body"),
        (Lang::Fr, "limite de marée d'un corps fluide"),
    ] {
        let m = modelled(&r, &scene, &catalog(lang));
        assert!(
            m.warnings.iter().any(|w| w.contains(text)),
            "{:?}",
            m.warnings
        );
    }
}

#[test]
fn ef29b_tidal_report_shows_distance_and_limit() {
    let scene = Scene::reference();
    let r = report(
        vec![
            item(impact::TIDAL_DISTANCE, 3.0e8, Unit::M, derived()),
            item(impact::ROCHE_FLUID_LIMIT, 4.0e8, Unit::M, estimated()),
        ],
        Vec::new(),
        events::REPORT_TIDAL,
    );
    let m = modelled(&r, &scene, &catalog(Lang::En));
    assert_eq!(m.rows[0].value, "300,000.0 km");
    assert_eq!(m.rows[1].value, "400,000.0 km");
}

#[test]
fn ef44_every_report_item_has_a_badge_in_both_languages() {
    let scene = Scene::reference();
    let items = impact::ALL
        .iter()
        .map(|key| item(key, 1.0, Unit::Dimensionless, estimated()))
        .chain([
            item(impact::IMPACT_ANGLE, 0.5, Unit::Rad, derived()),
            item(impact::IMPACT_SPEED, 2.0e4, Unit::MPerS, derived()),
        ])
        .collect();
    let warnings = events::ALL
        .iter()
        .filter(|k| k.starts_with("event-warning-"))
        .map(|k| MessageKey::from_static(k))
        .collect();
    let r = report(items, warnings, events::REPORT_IMPACT);
    for lang in LANGS {
        let c = catalog(lang);
        let m = modelled(&r, &scene, &c);
        assert_eq!(m.rows.len(), r.items.len());
        let angle = m
            .rows
            .iter()
            .find(|row| row.value.ends_with('°'))
            .expect("angle en degrés");
        assert!(angle.value.starts_with("28.6") || angle.value.starts_with("28,6"));
        let mut texts = vec![m.title.clone(), m.heading.clone()];
        texts.extend(m.warnings.iter().cloned());
        for row in &m.rows {
            assert!(!row.badge.is_empty(), "{row:?}");
            assert!(!row.detail.is_empty(), "{row:?}");
            texts.extend([
                row.label.clone(),
                row.value.clone(),
                row.badge.clone(),
                row.detail.clone(),
            ]);
        }
        for text in texts {
            assert!(!text.contains('⟦'), "{lang:?} : {text}");
        }
    }
}

#[test]
fn the_report_heading_names_the_event_and_its_date() {
    let scene = Scene::reference();
    let r = report(Vec::new(), Vec::new(), events::REPORT_SPAWN);
    let m = modelled(&r, &scene, &catalog(Lang::En));
    assert!(m.heading.contains("Event 7"), "{}", m.heading);
    assert!(m.title.contains("creation"), "{}", m.title);
    assert!(m.rows.is_empty());
}
