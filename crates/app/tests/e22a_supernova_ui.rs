//! Lot A4b d'E2.2a, de bout en bout sur le VRAI hôte, sans fenêtre ni GPU : « Forcer une supernova… » depuis la fiche,
//! prévision du moteur, bandeau, rapport, « Détruire… », puis « Annuler » au journal. Les fenêtres sont vérifiées aux
//! trois tailles d'écran de référence.

#[path = "support/product.rs"]
mod product;
mod support;

use std::collections::BTreeMap;

use egui_winit::egui;
use pandora_model::ObjectId;
use pandora_ui::UiCommand;
use product::{Product, until};
use serde_json::{Value, json};
use support::{EARTH, Fixture, SUN};

const SIZES: [[f32; 2]; 3] = [[1536.0, 864.0], [1920.0, 1080.0], [2560.0, 1440.0]];
const AU_M: f64 = 149_597_870_700.0;
const EARTH_MASS_KG: f64 = 5.972e24;

/// La fenêtre `id` tient en entier dans l'écran à chaque taille de référence.
fn fits(product: &mut Product<'_>, id: &str) {
    for [w, h] in SIZES {
        product.size = egui::vec2(w, h);
        for _ in 0..4 {
            product.frame();
        }
        let window = product
            .ctx
            .memory(|m| m.area_rect(egui::Id::new(id)))
            .unwrap_or_else(|| panic!("fenêtre {id}"));
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, product.size);
        assert!(
            screen.contains_rect(window),
            "{id} à {w} x {h} : {window:?}"
        );
    }
    product.size = egui::vec2(SIZES[0][0], SIZES[0][1]);
    product.frame();
}

fn categories(product: &Product<'_>) -> BTreeMap<ObjectId, String> {
    product
        .host
        .objects()
        .iter()
        .map(|o| (o.id, o.category.0.clone()))
        .collect()
}

fn id_of(product: &Product<'_>, name: &str) -> Option<ObjectId> {
    let objects = product.host.objects();
    objects.iter().find(|o| o.name == name).map(|o| o.id)
}

fn open_journal(product: &mut Product<'_>) {
    let events = product.tr("ui-events-button");
    product.click(&events);
    if !product.shows(&product.tr("ui-journal-cancel")) {
        let journal = product.tr("ui-events-tab-journal");
        product.click(&journal);
    }
}

fn payload_of(product: &mut Product<'_>, kind: &str) -> Value {
    until(kind, || {
        product.frame();
        product.events.log.iter().any(|e| e.kind.0 == kind)
    });
    product
        .events
        .log
        .iter()
        .find(|e| e.kind.0 == kind)
        .expect("événement")
        .payload
        .clone()
}

#[test]
fn p2_the_sun_destroyed_sheet_forecast_banner_report_and_cancel() {
    let fx = Fixture::load();
    let mut product = Product::paused(&fx);
    let before = categories(&product);
    product.selected = Some(SUN);
    product.frame();

    // Fiche, puis la prévision avant toute validation : hors modèle, aucun reste, donc pas d'impulsion.
    let open = product.tr("ui-supernova-button");
    product.click(&open);
    let off_model = product.tr("event-warning-supernova-off-model");
    product.wait_for(&off_model);
    product.wait_for(&product.tr("event-warning-supernova-below-threshold"));
    product.wait_for(&product.tr("ui-supernova-remnant-none"));
    assert!(!product.shows(&product.tr("ui-supernova-kick-redraw")));
    assert_eq!(product.host.events().log.len(), 0, "rien avant validation");
    fits(&mut product, "ui-event-form");

    let submit = product.tr("ui-supernova-submit");
    product.click(&submit);
    until("Soleil détruit", || {
        product.host.objects().get(SUN).is_none()
    });
    let payload = payload_of(&mut product, "supernova");
    assert!(payload.get("chosen_speed_m_per_s").is_none(), "{payload}");
    assert!(payload.get("chosen_direction").is_none(), "{payload}");

    // Bandeau (TX-38 et la marque), puis le rapport et ses trois onglets.
    product.wait_for("Supernova: Sun");
    product.wait_for(&off_model);
    let view_report = product.tr("ui-notice-view-report");
    product.click(&view_report);
    product.wait_for(&product.tr("supernova-ejected-mass"));
    product.wait_for(&product.tr("ui-system-footer"));
    fits(&mut product, "ui-supernova-window");
    let energy = product.tr("ui-supernova-tab-energy");
    // TX-50 : la légende et les limites, dans l'onglet « Énergie reçue » seulement.
    let tx50 = ["ui-supernova-energy-caption", "ui-supernova-energy-limits"].map(|k| product.tr(k));
    assert!(!tx50.iter().any(|t| product.shows(t)), "hors de l'onglet");
    product.click(&energy);
    for text in &tx50 {
        product.wait_for(text);
    }
    product.wait_for(&product.tr("event-supernova-destruction-possible"));
    product.wait_for("Destroy Earth…");
    fits(&mut product, "ui-supernova-window");
    let system = product.tr("ui-supernova-tab-system");
    product.click(&system);
    product.wait_for(&product.tr("ui-system-col-verdict"));
    fits(&mut product, "ui-supernova-window");
    let close = product.tr("ui-report-close");
    product.click(&close);

    // Annulation : le Soleil revient, plus aucune ligne ne parle de l'événement.
    open_journal(&mut product);
    product.wait_for(&off_model);
    let cancel = product.tr("ui-journal-cancel");
    product.click(&cancel);
    until("supernova annulée", || categories(&product) == before);
    for _ in 0..30 {
        product.frame();
    }
    assert!(!product.shows("Supernova: Sun"), "bandeau");
    assert!(!product.shows("applied"), "ligne « événement appliqué »");
    product.host.stop().expect("arrêt");
}

/// Une étoile de 15 M☉ et sa planète, loin du Soleil.
fn create_alpha(product: &mut Product<'_>) -> (ObjectId, ObjectId) {
    product.route(vec![UiCommand::SubmitNow {
        kind: "create-system".to_owned(),
        payload: json!({ "name": "Alpha", "mass_solar": 15.0, "longitude_rad": 0.0, "latitude_rad": 0.0 }),
    }]);
    until("étoile créée", || id_of(product, "Alpha").is_some());
    let star = id_of(product, "Alpha").expect("Alpha");
    let elements = json!({ "semi_major_axis_m": 5.0 * AU_M, "eccentricity": 0.0, "inclination_rad": 0.0,
        "ascending_node_rad": 0.0, "arg_periapsis_rad": 0.0, "mean_anomaly_rad": 0.0 });
    let trajectory = json!({ "frame": "orbital", "center": { "body": star.0 }, "plane": "ecliptic_j2000",
        "elements": elements });
    product.route(vec![UiCommand::SubmitNow {
        kind: "create-body".to_owned(),
        payload: json!({ "object": 0, "region": 1, "name": "Beta", "body": "planet", "mass_kg": EARTH_MASS_KG,
            "ice_fraction": 0.0, "gas_fraction": 0.0, "trajectory": trajectory }),
    }]);
    until("planète créée", || id_of(product, "Beta").is_some());
    (star, id_of(product, "Beta").expect("Beta"))
}

#[test]
fn p2_a_15_solar_mass_star_leaves_a_neutron_star_then_destroy_a_planet_and_cancel() {
    let fx = Fixture::load();
    let mut product = Product::paused(&fx);
    let (star, planet) = create_alpha(&mut product);
    product.selected = Some(star);
    product.frame();

    let open = product.tr("ui-supernova-button");
    product.click(&open);
    let advanced = product.tr("event-warning-supernova-advanced");
    let wind = product.tr("event-warning-supernova-forced-wind");
    product.wait_for(&advanced);
    product.wait_for(&wind);
    product.wait_for(&product.tr("event-warning-supernova-estimates"));
    product.wait_for(&product.tr("ui-supernova-remnant-neutron-star"));
    product.wait_for(&product.tr("ui-supernova-kick-redraw"));
    fits(&mut product, "ui-event-form");
    let submit = product.tr("ui-supernova-submit");
    product.click(&submit);
    until("étoile à neutrons", || {
        product.category(star) == "neutron_star"
    });
    assert!(
        payload_of(&mut product, "supernova")
            .get("chosen_speed_m_per_s")
            .is_none()
    );

    // La fiche du reste : son nom, une température à deux chiffres, plus de rotation, plus de bouton de supernova.
    product.wait_for("Neutron star (Alpha)");
    product.wait_for("million K — estimate");
    assert!(!product.shows(&product.tr("ui-creator-rotation")));
    assert!(!product.shows(&open));

    product.wait_for("Supernova: Alpha");
    let view_report = product.tr("ui-notice-view-report");
    product.click_first(&view_report);
    product.wait_for(&wind);
    product.wait_for(&product.tr("supernova-kick-speed"));
    let energy = product.tr("ui-supernova-tab-energy");
    product.click(&energy);
    product.wait_for("Destroy Beta…");
    product.wait_for("Destroy Earth…");

    // La fiche d'une planète citée propose « Détruire… » (PO-9).
    product.selected = Some(planet);
    product.frame();
    product.wait_for(&product.tr("ui-supernova-destroy"));

    product.click("Destroy Beta…");
    let off_model = product.tr("event-warning-disruption-off-model");
    product.wait_for(&off_model);
    product.wait_for(&product.tr("ui-destroy-undo"));
    assert_eq!(
        product.category(planet),
        "planet",
        "rien avant confirmation"
    );
    fits(&mut product, "ui-event-form");
    let destroy = product.tr("ui-destroy-submit");
    product.click(&destroy);
    until("planète détruite", || {
        product.category(planet) == "debris_cluster"
    });
    assert_eq!(payload_of(&mut product, "disruption")["cause"], "destroy");
    let close = product.tr("ui-report-close");
    if product.shows(&close) {
        product.click(&close);
    }

    open_journal(&mut product);
    let cancel = product.tr("ui-journal-cancel");
    product.click_last(&cancel);
    until("destruction annulée", || {
        product.category(planet) == "planet"
    });
    assert_eq!(product.category(star), "neutron_star", "la supernova reste");
    assert!(product.host.objects().get(EARTH).is_some());
    product.host.stop().expect("arrêt");
}
