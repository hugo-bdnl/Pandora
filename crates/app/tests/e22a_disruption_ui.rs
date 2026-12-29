//! Lot A3b d'E2.2a, de bout en bout sur le VRAI hôte, sans fenêtre ni GPU : « Forcer la rupture… » depuis la fiche,
//! prévision du moteur, bandeau, rapport, puis « Annuler » au journal. Les boutons sont pressés comme le fait un lecteur
//! d'écran (AccessKit) : ce que le test ne voit pas, l'utilisateur ne peut pas le faire.

#[path = "support/product.rs"]
mod product;
mod support;

use std::collections::BTreeMap;

use pandora_i18n::{Catalog, Lang};
use pandora_model::{ObjectId, PropertyKey};
use pandora_ui::UiCommand;
use pandora_ui::names::{display_name, fragment_of};
use pandora_world::HostHandle;
use product::{Product, until};
use support::Fixture;

#[test]
fn p3_force_disruption_from_the_sheet_then_banner_report_and_cancel() {
    let fx = Fixture::load();
    let mut product = Product::paused(&fx);
    let moon = support::MOON;
    let before: BTreeMap<ObjectId, String> = product
        .host
        .objects()
        .iter()
        .map(|o| (o.id, o.category.0.clone()))
        .collect();
    product.selected = Some(moon);
    product.frame();

    // Fiche, puis le formulaire : la prévision du moteur avant toute validation.
    let open = product.tr("ui-disrupt-button");
    product.click(&open);
    let off_model = product.tr("event-warning-disruption-off-model");
    product.wait_for(&off_model);
    let two = product.shows(&product.tr("ui-disrupt-two-clusters"));
    assert!(two || product.shows(&product.tr("ui-disrupt-one-cluster")));
    assert_eq!(product.host.events().log.len(), 0, "rien avant validation");

    let submit = product.tr("ui-disrupt-submit");
    product.click(&submit);
    until("rupture appliquée", || {
        product.category(moon) == "debris_cluster"
    });
    product.frame();

    // Le nombre annoncé est le nombre appliqué, et le second amas est reconnu par son identifiant.
    let clusters = product.clusters();
    assert_eq!(clusters.len(), if two { 2 } else { 1 }, "{clusters:?}");
    // La fiche est celle d'un amas, sans bouton de rupture.
    product.wait_for(&product.tr("event-warning-disruption-dispersal"));
    assert!(!product.shows(&open));

    // Bandeau (TX-38), puis rapport.
    product.wait_for("Disruption: Moon");
    let view_report = product.tr("ui-notice-view-report");
    product.click(&view_report);
    product.wait_for(&product.tr("ui-system-col-verdict"));
    product.wait_for(&product.tr("ui-system-disrupted"));
    product.wait_for("Debris cluster (Moon)");
    let close = product.tr("ui-report-close");
    product.click(&close);

    // Annulation au journal : la partie retrouve ses astres.
    let events = product.tr("ui-events-button");
    product.click(&events);
    let journal = product.tr("ui-events-tab-journal");
    if !product.shows(&product.tr("ui-journal-cancel")) {
        product.click(&journal);
    }
    let cancel = product.tr("ui-journal-cancel");
    product.click(&cancel);
    until("rupture annulée", || {
        product.category(moon) == before[&moon]
    });
    until("second amas retiré", || product.clusters().is_empty());
    let after: BTreeMap<ObjectId, String> = product
        .host
        .objects()
        .iter()
        .map(|o| (o.id, o.category.0.clone()))
        .collect();
    assert_eq!(after, before);
    product.host.stop().expect("arrêt");
}

/// Une Terre lancée sur une parabole autour du Soleil : deux amas. Le second est reconnu par l'identifiant que le moteur
/// lui donne et porte son propre nom ; absorbé par le Soleil ou présent, ce n'est pas un astéroïde du catalogue.
#[test]
fn h11_two_clusters_are_announced_and_told_apart_by_name() {
    let fx = Fixture::load();
    let mut product = Product::paused(&fx);
    let earth = support::EARTH;
    let t = product.host.present_tdb_s().0;
    let state_of = |host: &HostHandle, id| {
        let mut found = None;
        until("état exact", || {
            found = host.state_of(id, t).filter(|(_, exact)| *exact);
            found.is_some()
        });
        found.expect("état").0.local
    };
    let (sun, body) = (
        state_of(&product.host, support::SUN),
        state_of(&product.host, earth),
    );
    // La part échappée ne vaut entre 1 et 99 % que si la vitesse est celle de la parabole à `R / d` près.
    let gm = |id| {
        product.host.objects().get(id).expect("objet").properties[&PropertyKey::new("gm")].value_si
    };
    let norm = |v: [f64; 3]| v.iter().map(|x| x * x).sum::<f64>().sqrt();
    let r: [f64; 3] = std::array::from_fn(|k| body.position_m[k] - sun.position_m[k]);
    let v: [f64; 3] = std::array::from_fn(|k| body.velocity_m_per_s[k] - sun.velocity_m_per_s[k]);
    let radius = product.host.objects().get(earth).expect("objet").properties
        [&PropertyKey::new("radius")]
        .value_si;
    // Juste sous la parabole (`2 μ / v² = d + R / 2`) : encore liée au Soleil, une part s'échappe.
    let factor = (2.0 * (gm(support::SUN) + gm(earth)) / (norm(r) + 0.5 * radius)).sqrt() / norm(v);
    let velocity: [f64; 3] = std::array::from_fn(|k| sun.velocity_m_per_s[k] + factor * v[k]);
    product.route(vec![UiCommand::SubmitNow {
        kind: "modify-body".to_owned(),
        payload: serde_json::json!({
            "object": earth.0,
            "state": {"position_m": body.position_m, "velocity_m_per_s": velocity},
        }),
    }]);
    until("vitesse posée", || product.host.events().applied.is_some());
    product.selected = Some(earth);
    product.frame();

    let open = product.tr("ui-disrupt-button");
    product.click(&open);
    let announced = product.tr("ui-disrupt-two-clusters");
    product.wait_for(&announced);
    let submit = product.tr("ui-disrupt-submit");
    product.click(&submit);
    until("rupture appliquée", || {
        product.category(earth) == "debris_cluster"
    });
    product.frame();

    let clusters = product.clusters();
    assert_eq!(clusters.len(), 2, "{clusters:?}");
    let second = *clusters
        .iter()
        .find(|id| **id != earth)
        .expect("second amas");
    assert_eq!(fragment_of(second.0), Some(earth.0));
    for (lang, first, other) in [
        (
            Lang::En,
            "Debris cluster (Earth)",
            "Debris cluster 2 (Earth)",
        ),
        (
            Lang::Fr,
            "Amas de débris (Terre)",
            "Amas de débris 2 (Terre)",
        ),
    ] {
        let catalog = Catalog::new(lang).expect("catalogue");
        let name = |id| {
            display_name(product.host.objects().get(id).expect("amas"), &catalog)
                .replace(['\u{2068}', '\u{2069}'], "")
        };
        assert_eq!((name(earth), name(second)), (first.into(), other.into()));
    }
    product.wait_for("Disruption: Earth");
    product.host.stop().expect("arrêt");
}
