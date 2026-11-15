//! Lot U3f, test d4 (`ca44_a_real_impact_report_renders_every_item_in_both_languages`) : le rapport réel de
//! `content::impact::report::impact_report` (météore sur la Lune, impact rasant, cible sans surface), mis en modèle par
//! `ui` : chaque ligne a un badge, aucun texte ne contient `⟦`, ni en anglais ni en français. Ce test vit dans `app`
//! parce que `ui` ne dépend pas de `content`.

mod support;

use std::collections::BTreeMap;

use pandora_content::impact::report::{ImpactInputs, impact_mass_m3_per_s2, impact_report};
use pandora_events::Report;
use pandora_i18n::{Catalog, Lang};
use pandora_model::{
    CategoryId, EventId, Object, ObjectId, PropertyKey, Provenance, Quantity, RegionId,
    StateVector, Unit,
};
use pandora_sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 as G;
use pandora_sim::det_math;
use pandora_ui::panels::impact_report::{ReportModel, model};
use support::{Fixture, Scene};

const METEOR_RADIUS_M: f64 = 10.0;
const METEOR_DENSITY_KG_M3: f64 = 3_000.0;
const IMPACT_SPEED_M_PER_S: f64 = 20_000.0;

fn meteor() -> Object {
    let mass = METEOR_DENSITY_KG_M3 * 4.0 / 3.0
        * std::f64::consts::PI
        * METEOR_RADIUS_M
        * METEOR_RADIUS_M
        * METEOR_RADIUS_M;
    let quantity = |value_si, unit| Quantity {
        value_si,
        unit,
        provenance: Provenance::Created { event: EventId(1) },
    };
    Object {
        id: ObjectId(1_000_000),
        category: CategoryId::new("test_mass"),
        name: "Meteor".to_owned(),
        horizons_id: None,
        region: RegionId(0),
        provenance: Provenance::Created { event: EventId(1) },
        state_provenance: Provenance::Created { event: EventId(1) },
        properties: BTreeMap::from([
            (PropertyKey::new("mass"), quantity(mass, Unit::Kg)),
            (
                PropertyKey::new("radius"),
                quantity(METEOR_RADIUS_M, Unit::M),
            ),
        ]),
    }
}

fn property(object: &Object, key: &str) -> f64 {
    object.properties[&PropertyKey::new(key)].value_si
}

/// Rapport d'un météore qui touche `target` à `theta_rad` de l'horizontale.
fn report_on(target: &Object, theta_rad: f64) -> Report {
    let projectile = meteor();
    let radius_t = property(target, "radius");
    let sum = radius_t + METEOR_RADIUS_M;
    let at_rest = StateVector {
        position_m: [0.0; 3],
        velocity_m_per_s: [0.0; 3],
    };
    let moving = StateVector {
        position_m: [sum, 0.0, 0.0],
        velocity_m_per_s: [
            -IMPACT_SPEED_M_PER_S * det_math::sin(theta_rad),
            0.0,
            IMPACT_SPEED_M_PER_S * det_math::cos(theta_rad),
        ],
    };
    let gm = property(target, "gm");
    impact_report(&ImpactInputs {
        survivor: target,
        absorbed: &projectile,
        survivor_state: at_rest,
        absorbed_state: moving,
        mu_survivor_m3_per_s2: Some(gm),
        mu_absorbed_m3_per_s2: impact_mass_m3_per_s2(&projectile),
        r_survivor_m: radius_t,
        r_absorbed_m: METEOR_RADIUS_M,
        third_body_energy_j: 0.0,
        event: EventId(7),
    })
}

fn body<'a>(objects: &'a pandora_model::ObjectStore, name: &str) -> &'a Object {
    objects
        .iter()
        .find(|o| o.name == name)
        .unwrap_or_else(|| panic!("corps {name}"))
}

fn assert_clean(model: &ReportModel, what: &str) {
    assert!(!model.rows.is_empty(), "{what} : aucune ligne");
    let mut texts = vec![model.title.clone(), model.heading.clone()];
    texts.extend(model.warnings.iter().cloned());
    for row in &model.rows {
        assert!(!row.badge.is_empty(), "{what} : ligne sans badge {row:?}");
        texts.extend([
            row.label.clone(),
            row.value.clone(),
            row.badge.clone(),
            row.detail.clone(),
        ]);
    }
    for text in texts {
        assert!(!text.contains('⟦'), "{what} : clé sans texte dans {text:?}");
        assert!(!text.is_empty(), "{what} : texte vide");
    }
}

#[test]
fn ca44_a_real_impact_report_renders_every_item_in_both_languages() {
    let fixture = Fixture::load();
    let world = fixture.world(false);
    let scene = Scene::of_world(&fixture, &world, None);
    let moon = body(&scene.objects, "Moon");
    let jupiter = body(&scene.objects, "Jupiter");
    assert!(property(moon, "gm") / G > 0.0);
    let cases = [
        ("Lune, 45°", report_on(moon, std::f64::consts::FRAC_PI_4)),
        ("Lune, rasant", report_on(moon, 10.0_f64.to_radians())),
        (
            "Jupiter, sans surface",
            report_on(jupiter, std::f64::consts::FRAC_PI_4),
        ),
    ];
    let warning = |report: &Report, key: &str| report.warnings.iter().any(|w| w.0 == key);
    assert!(warning(&cases[1].1, "impact-grazing-unreliable"));
    assert!(warning(
        &cases[2].1,
        "impact-crater-not-applicable-no-solid-surface"
    ));
    for lang in [Lang::En, Lang::Fr] {
        let catalog = Catalog::new(lang).expect("catalogue").with_lang(lang);
        for (what, report) in &cases {
            let view = scene.view(None);
            let modelled = model(EventId(7), report, &view, &catalog);
            assert_eq!(modelled.rows.len(), report.items.len());
            assert_eq!(modelled.warnings.len(), report.warnings.len());
            assert_clean(&modelled, &format!("{what} ({lang:?})"));
        }
    }
}
