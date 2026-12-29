//! Lot A3b d'E2.2a, de bout en bout sur le VRAI hôte, sans fenêtre ni GPU : « Forcer la rupture… » depuis la fiche,
//! prévision du moteur, bandeau, rapport, puis « Annuler » au journal. Les boutons sont pressés comme le fait un lecteur
//! d'écran (AccessKit) : ce que le test ne voit pas, l'utilisateur ne peut pas le faire.

mod support;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui_winit::egui;
use egui_winit::egui::accesskit::{Action, ActionRequest, NodeId, TreeId};

use pandora_app::advance_host::AdvanceHost;
use pandora_app::creator_host::{CreatorHost, FrameInput};
use pandora_app::dispatch::{DispatchState, TimeContext, dispatch};
use pandora_app::notice_queue;
use pandora_app::product_events::EventsCache;
use pandora_app::product_file::scenario_config;
use pandora_i18n::{Catalog, Lang};
use pandora_model::{ObjectId, PropertyKey, Selection};
use pandora_ui::names::{display_name, fragment_of, is_cluster};
use pandora_ui::{HostNoticeView, Ui, UiCommand};
use pandora_world::{HostCommand, HostHandle};
use support::{Fixture, Scene};

const TIMEOUT: Duration = Duration::from_secs(120);

fn until(what: &str, mut condition: impl FnMut() -> bool) {
    let begun = Instant::now();
    while begun.elapsed() < TIMEOUT {
        if condition() {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("condition jamais atteinte : {what}");
}

struct Product<'a> {
    fx: &'a Fixture,
    host: HostHandle,
    ui: Ui,
    ctx: egui::Context,
    creator: CreatorHost,
    advance: AdvanceHost,
    events: EventsCache,
    selected: Option<ObjectId>,
    notices: Vec<HostNoticeView>,
    /// Textes à l'écran à la dernière image, et le nœud de chacun.
    screen: Vec<(String, NodeId)>,
}

impl<'a> Product<'a> {
    fn paused(fx: &'a Fixture) -> Self {
        let host = fx.host(false);
        host.set_scenario_config(scenario_config());
        host.send(HostCommand::Pause(false)).expect("reprise");
        until("le monde calcule en avance", || {
            !host.clock().is_paused() && host.time_tdb_s() > host.present_tdb_s().0 + 0.05
        });
        host.send(HostCommand::Pause(true)).expect("pause");
        until("pause", || host.clock().is_paused());
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        Self {
            fx,
            host,
            ui: Ui::new(Catalog::new(Lang::En).expect("catalogue")),
            ctx,
            creator: CreatorHost::new(Arc::clone(&fx.registries)),
            advance: AdvanceHost::default(),
            events: fx.events_cache(),
            selected: None,
            notices: Vec::new(),
            screen: Vec::new(),
        }
    }

    fn route(&mut self, commands: Vec<UiCommand>) {
        let time = TimeContext {
            present_tdb_s: self.host.present_tdb_s().0,
            earliest_tdb_s: self.host.earliest_tdb_s(),
        };
        for command in commands {
            match &command {
                UiCommand::Select(Some(Selection::Object(id))) => self.selected = Some(*id),
                UiCommand::Select(_) => self.selected = None,
                _ => {}
            }
            let done = dispatch(&DispatchState::default(), command, Path::new("user"), &time);
            assert!(done.notices.is_empty(), "{:?}", done.notices);
            for order in done.host {
                self.host.send(order).expect("ordre");
            }
        }
    }

    /// Une image, comme `ProductSource` : notices routées, journal relu, interface, commandes.
    fn frame_with(&mut self, input_events: Vec<egui::Event>) {
        let incoming = self.host.notices();
        self.events =
            std::mem::take(&mut self.events).refreshed(&self.host, &self.fx.data, &incoming);
        for notice in &incoming {
            notice_queue::route(
                &mut self.ui,
                &mut self.advance,
                &mut self.notices,
                &self.events.log,
                Vec::new(),
                notice,
            );
        }
        let t = self.host.present_tdb_s().0;
        let mut scene = Scene::new(self.fx, self.host.objects(), self.host.regions(), t);
        scene.events = EventsCache::default();
        scene.events.log = self.events.log.clone();
        scene.events.statuses = self.events.statuses.clone();
        scene.events.limits = self.events.limits;
        scene.selected_state = self
            .selected
            .and_then(|id| self.host.state_of(id, t))
            .map(|(state, _)| state);
        scene.paused = self.host.clock().is_paused();
        let mut view = scene.view(self.selected);
        view.notices = &self.notices;
        let input = FrameInput {
            view: self.host.view(),
            t_tdb_s: t,
            selected: self.selected.map(Selection::Object),
            log: &self.events.log,
            statuses: &self.events.statuses,
        };
        self.creator.before_ui(&mut self.ui, &input, None);
        self.ui
            .set_expected_system_reports(Arc::clone(&self.events.expected_reports));
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1536.0, 864.0),
            )),
            events: input_events,
            ..egui::RawInput::default()
        };
        let mut commands = Vec::new();
        let mut output = self.ctx.run_ui(raw, |ui| {
            commands = self.ui.frame(ui.ctx(), &view);
        });
        output.textures_delta.clear();
        if let Some(update) = output.platform_output.accesskit_update {
            self.screen = update
                .nodes
                .iter()
                .filter_map(|(id, node)| {
                    let text = node.label().or_else(|| node.value())?;
                    Some((text.replace(['\u{2068}', '\u{2069}'], ""), *id))
                })
                .collect();
        }
        self.creator.after_ui(&self.ui, &input);
        self.route(commands);
        std::thread::sleep(Duration::from_millis(1));
    }

    fn frame(&mut self) {
        self.frame_with(Vec::new());
    }

    fn tr(&self, key: &str) -> String {
        Catalog::new(Lang::En)
            .expect("catalogue")
            .tr(key, &[])
            .replace(['\u{2068}', '\u{2069}'], "")
    }

    fn shows(&self, fragment: &str) -> bool {
        self.screen.iter().any(|(text, _)| text.contains(fragment))
    }

    /// Des images jusqu'à ce que `fragment` soit à l'écran.
    fn wait_for(&mut self, fragment: &str) {
        let begun = Instant::now();
        while !self.shows(fragment) {
            assert!(
                begun.elapsed() < TIMEOUT,
                "jamais à l'écran : {fragment} ; vu : {:#?}",
                self.screen.iter().map(|(t, _)| t).collect::<Vec<_>>()
            );
            self.frame();
        }
    }

    fn click(&mut self, label: &str) {
        self.wait_for(label);
        let target = self
            .screen
            .iter()
            .find(|(text, _)| text == label)
            .unwrap_or_else(|| panic!("bouton {label}"))
            .1;
        self.frame_with(vec![egui::Event::AccessKitActionRequest(ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: target,
            data: None,
        })]);
        self.frame();
    }

    fn category(&self, id: ObjectId) -> String {
        self.host
            .objects()
            .get(id)
            .expect("objet")
            .category
            .0
            .clone()
    }

    fn clusters(&self) -> Vec<ObjectId> {
        self.host
            .objects()
            .iter()
            .filter(|o| is_cluster(o))
            .map(|o| o.id)
            .collect()
    }
}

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
