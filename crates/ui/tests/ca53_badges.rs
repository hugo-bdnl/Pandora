//! CA-53, EF-44, ADR-0020 : chaque valeur du panneau porte un badge et une origine consultable (lot U2c, c1 à c6).

#[allow(dead_code)]
mod support;

use std::sync::Arc;

use pandora_i18n::keys::ui;
use pandora_i18n::{Catalog, Lang};
use pandora_model::{
    BadgeKind, DerivedInput, EventId, Fidelity, MessageKey, ModelId, Original, PropertyKey,
    Provenance, Quantity, SelectedState, SourceId, keys,
};
use pandora_ui::format::{badge, badge_detail};
use pandora_ui::panels::inspector::{self, Row};
use support::{Scene, catalog, fake_utc};

const NAME: usize = 0;
const MASS: usize = 1;
const SPEED: usize = 3;
const DISTANCE: usize = 4;

fn rows_of(scene: &Scene, id: pandora_model::ObjectId, c: &Catalog) -> Vec<Row> {
    inspector::rows(&scene.view_of(id), c)
        .expect("panneau")
        .rows
}

#[test]
fn ca53_every_panel_value_has_a_badge_in_both_languages() {
    let scene = Scene::reference();
    for lang in [Lang::En, Lang::Fr] {
        let c = catalog(lang);
        assert_eq!(scene.ids().len(), 14);
        for id in scene.ids() {
            let rows = rows_of(&scene, id, &c);
            assert_eq!(rows.len(), 5, "{id:?} {lang:?}");
            for row in rows {
                for text in [&row.label, &row.value, &row.badge, &row.detail] {
                    assert!(!text.is_empty(), "{id:?} {lang:?} {row:?}");
                    assert!(!text.contains('⟦'), "{id:?} {lang:?} {row:?}");
                }
            }
        }
    }
}

#[test]
fn ef44_earth_mass_at_launch_is_real_with_a_consultable_source() {
    let scene = Scene::reference();
    let c = catalog(Lang::En);
    let rows = rows_of(&scene, scene.earth(), &c);
    let mass = &rows[MASS];
    assert_eq!(mass.kind, BadgeKind::Real);
    assert_eq!(mass.badge, c.tr(ui::BADGE_REAL, &[]));
    let earth = scene.objects.get(scene.earth()).expect("Terre");
    let Provenance::Real { source } = &earth.properties[&PropertyKey::new(keys::GM)].provenance
    else {
        panic!("le GM de la Terre est réel");
    };
    let source = scene.sources.get(*source).expect("source du GM");
    assert!(mass.detail.contains(&source.citation), "{}", mass.detail);
    assert!(mass.detail.contains(&source.url), "{}", mass.detail);
    assert!(mass.detail.contains(&source.licence), "{}", mass.detail);
}

#[test]
fn ef44_after_modify_body_the_mass_is_modified_by_event_n_with_origin_and_source() {
    let mut scene = Scene::reference();
    let earth = scene.earth();
    let key = PropertyKey::new(keys::GM);
    let original = scene.objects.get(earth).expect("Terre").properties[&key].clone();
    let Provenance::Real { source } = original.provenance else {
        panic!("GM réel");
    };
    let modified = Quantity {
        value_si: original.value_si * 2.0,
        unit: original.unit,
        provenance: Provenance::Modified {
            event: EventId(3),
            original: Arc::new(Original::Quantity(original.clone())),
            rule: None,
        },
    };
    scene.objects = scene
        .objects
        .with_property(earth, key, modified, &scene.categories)
        .expect("modification");
    let citation = scene.sources.get(source).expect("source").citation.clone();
    for (lang, event, origin) in [
        (Lang::En, "event 3", "5.972 × 10²⁴ kg"),
        (Lang::Fr, "événement 3", "5,972 × 10²⁴ kg"),
    ] {
        let c = catalog(lang);
        let mass = &rows_of(&scene, earth, &c)[MASS];
        assert_eq!(mass.kind, BadgeKind::Modified);
        assert!(mass.detail.contains(event), "{}", mass.detail);
        assert!(mass.detail.contains(origin), "{}", mass.detail);
        assert!(mass.detail.contains(&citation), "{}", mass.detail);
        let doubled = 2.0 * original.value_si / support::G;
        let shown = mass.value_si.expect("masse");
        assert!(((shown - doubled) / doubled).abs() < 1e-15);
    }
}

fn detail(p: &Provenance, scene: &Scene, c: &Catalog) -> String {
    badge_detail(p, &scene.sources, c, fake_utc)
}

#[test]
fn ef44_badges_for_created_estimated_generated_and_speculative() {
    let scene = Scene::reference();
    let created = Provenance::Created { event: EventId(7) };
    let estimated = Provenance::Estimated {
        model: ModelId("impact-geometry".to_owned()),
    };
    let generated = Provenance::Generated {
        generator: "procgen-disk".to_owned(),
        version: 2,
        seed: 424_242,
    };
    let speculative = Provenance::Speculative {
        model: ModelId("stellar-eker-2018".to_owned()),
        reason: MessageKey::from_static(ui::PROVENANCE_REASON_STAR_MASS_OUT_OF_RANGE),
    };
    assert_eq!(badge(&created), ui::BADGE_CREATED);
    assert_eq!(badge(&estimated), ui::BADGE_ESTIMATED);
    assert_eq!(badge(&generated), ui::BADGE_GENERATED);
    assert_eq!(badge(&speculative), ui::BADGE_SPECULATIVE);

    let en = catalog(Lang::En);
    assert!(detail(&created, &scene, &en).contains("event 7"));
    assert!(
        detail(&estimated, &scene, &en).contains("Impact geometry"),
        "libellé traduit du modèle (clé ui-model-impact-geometry, U3b)"
    );
    let generated_text = detail(&generated, &scene, &en);
    assert!(generated_text.contains("424242"), "{generated_text}");
    assert!(generated_text.contains("procgen-disk"));
    let spec_en = detail(&speculative, &scene, &en);
    assert!(
        spec_en.contains("Outside the domain of validity"),
        "{spec_en}"
    );
    assert!(spec_en.contains("0.179 to 31"), "{spec_en}");
    assert!(spec_en.contains("Eker et al. 2018"), "{spec_en}");

    let fr = catalog(Lang::Fr);
    let spec_fr = detail(&speculative, &scene, &fr);
    assert!(spec_fr.contains("Hors domaine de validité"), "{spec_fr}");
    assert!(spec_fr.contains("0,179 à 31"), "{spec_fr}");
    for p in [&created, &estimated, &generated, &speculative] {
        for c in [&en, &fr] {
            assert!(!detail(p, &scene, c).contains('⟦'));
        }
    }
}

#[test]
fn ef44_each_region_shows_its_fidelity() {
    let expected = [
        (Fidelity::NBody, ui::FIDELITY_NBODY),
        (Fidelity::Analytic, ui::FIDELITY_ANALYTIC),
        (Fidelity::Frozen, ui::FIDELITY_FROZEN),
    ];
    for lang in [Lang::En, Lang::Fr] {
        let c = catalog(lang);
        let mut seen = Vec::new();
        for (fidelity, key) in expected {
            let scene = Scene::reference().with_fidelity(fidelity);
            let model = inspector::rows(&scene.view_of(scene.earth()), &c).expect("panneau");
            assert_eq!(model.fidelity, c.tr(key, &[]));
            assert!(!model.fidelity.contains('⟦'));
            seen.push(model.fidelity);
        }
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), 3, "{lang:?}");
    }
    let scene = Scene::reference().with_fidelity(Fidelity::NBody);
    let model =
        inspector::rows(&scene.view_of(scene.earth()), &catalog(Lang::Fr)).expect("panneau");
    assert_eq!(model.fidelity, "N-corps");
}

fn derived_state(scene: &Scene, epoch_tdb_s: f64) -> SelectedState {
    let mut state = scene.states[&scene.earth()].clone();
    state.provenance = Provenance::Derived {
        model: ModelId("kepler-conic".to_owned()),
        inputs: vec![DerivedInput::SourceState {
            object: scene.earth(),
            epoch_tdb_s,
            source: SourceId(8),
        }],
    };
    state
}

#[test]
fn adr0020_derived_test_mass_state_names_the_epoch_and_the_anchor() {
    let scene = Scene::reference();
    let state = derived_state(&scene, 864_000.0);
    let earth = scene.earth();
    let view = scene.view(Some(earth), Some(&state), true);
    for (lang, epoch) in [(Lang::En, "epoch"), (Lang::Fr, "époque")] {
        let c = catalog(lang);
        let model = inspector::rows(&view, &c).expect("panneau");
        for index in [SPEED, DISTANCE] {
            let row = &model.rows[index];
            assert_eq!(row.kind, BadgeKind::Derived);
            assert!(row.detail.contains(epoch), "{}", row.detail);
            assert!(row.detail.contains("2000-01-11 12:00:00"), "{}", row.detail);
            // Ancre : nœud de grille Horizons à 00:00 TDB, avant J2000 (12:00).
            assert_eq!(scene.grid_epoch_tdb_s, -43_200.0);
            assert!(row.detail.contains("2000-01-01 00:00:00"), "{}", row.detail);
            assert!(!row.detail.contains('⟦'), "{}", row.detail);
        }
    }
}

#[test]
fn adr0020_exact_test_mass_state_is_real() {
    let scene = Scene::reference();
    let c = catalog(Lang::En);
    let earth = scene.earth();
    let state = &scene.states[&earth];
    assert_eq!(badge(&state.provenance), ui::BADGE_REAL);
    let Provenance::Real { source } = &state.provenance else {
        panic!("état réel");
    };
    let source = scene.sources.get(*source).expect("source");
    let rows = rows_of(&scene, earth, &c);
    assert!(
        rows[SPEED].detail.contains(&source.citation),
        "{}",
        rows[SPEED].detail
    );
    assert!(
        rows[SPEED].detail.contains(&source.url),
        "{}",
        rows[SPEED].detail
    );
    assert!(!rows[SPEED].detail.contains("Derived from Horizons"));
    assert_eq!(rows[NAME].kind, BadgeKind::Real);
}

const RADIUS: usize = 2;

/// ADR-0024 : un rayon recalculé après un changement de masse reste « modifié par l'événement n », dit sa loi et
/// garde sa valeur d'origine consultable avec sa source.
#[test]
fn ef44_a_radius_recomputed_after_a_mass_change_shows_the_event_the_law_and_the_original() {
    let mut scene = Scene::reference();
    let earth = scene.earth();
    let key = PropertyKey::new(keys::RADIUS);
    let original = scene.objects.get(earth).expect("Terre").properties[&key].clone();
    let Provenance::Real { source } = original.provenance else {
        panic!("rayon réel");
    };
    let rule = Provenance::Derived {
        model: ModelId("radius-constant-density".to_owned()),
        inputs: vec![DerivedInput::Quantity(pandora_model::QuantityRef {
            object: earth,
            key: PropertyKey::new(keys::GM),
        })],
    };
    let recomputed = Quantity {
        value_si: original.value_si * 1.26,
        unit: original.unit,
        provenance: Provenance::Modified {
            event: EventId(3),
            original: Arc::new(Original::Quantity(original.clone())),
            rule: Some(Box::new(rule)),
        },
    };
    scene.objects = scene
        .objects
        .with_property(earth, key, recomputed, &scene.categories)
        .expect("rayon");
    let citation = scene.sources.get(source).expect("source").citation.clone();
    for (lang, event, law, origin) in [
        (
            Lang::En,
            "event 3",
            "Radius at constant density",
            "6,371.0 km",
        ),
        (
            Lang::Fr,
            "événement 3",
            "Rayon à densité constante",
            "6\u{202f}371,0 km",
        ),
    ] {
        let c = catalog(lang);
        let radius = &rows_of(&scene, earth, &c)[RADIUS];
        assert_eq!(radius.kind, BadgeKind::Modified);
        assert!(radius.detail.contains(event), "{}", radius.detail);
        assert!(radius.detail.contains(law), "{}", radius.detail);
        assert!(radius.detail.contains(origin), "{}", radius.detail);
        assert!(radius.detail.contains(&citation), "{}", radius.detail);
        assert!(!radius.detail.contains('⟦'), "{}", radius.detail);
        assert!(!radius.detail.contains(".."), "{}", radius.detail);
    }
}

/// ADR-0024, fusion : `rule.inputs` désigne la valeur fusionnée elle-même ; l'original affiché vient d'`original`.
#[test]
fn ef44_a_merged_gm_shows_the_original_from_original_not_from_the_rule_inputs() {
    let scene = Scene::reference();
    let c = catalog(Lang::En);
    let earth = scene.earth();
    let key = PropertyKey::new(keys::GM);
    let original = scene.objects.get(earth).expect("Terre").properties[&key].clone();
    let merged = Provenance::Modified {
        event: EventId(7),
        original: Arc::new(Original::Quantity(original.clone())),
        rule: Some(Box::new(Provenance::Derived {
            model: ModelId("merge".to_owned()),
            inputs: vec![DerivedInput::Quantity(pandora_model::QuantityRef {
                object: earth,
                key,
            })],
        })),
    };
    let text = badge_detail(&merged, &scene.sources, &c, fake_utc);
    assert!(text.contains("event 7"), "{text}");
    assert!(text.contains("merge"), "{text}");
    assert!(text.contains("Original value:"), "{text}");
    assert!(text.contains("Source:"), "{text}");
}
