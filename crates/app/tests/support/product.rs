//! Le produit sans fenêtre ni GPU : le VRAI hôte, une image d'interface comme `ProductSource` la construit, et des
//! boutons pressés comme le fait un lecteur d'écran (AccessKit). Ce que le test ne voit pas, l'utilisateur ne peut pas
//! le faire.

#![allow(dead_code)]

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui_winit::egui;
use egui_winit::egui::accesskit::{Action, ActionRequest, NodeId, TreeId};

use pandora_app::advance_host::AdvanceHost;
use pandora_app::creator_host::{CreatorHost, FrameInput};
use pandora_app::dispatch::{CameraAction, DispatchState, TimeContext, dispatch};
use pandora_app::notice_queue;
use pandora_app::product_events::EventsCache;
use pandora_app::product_file::scenario_config;
use pandora_app::visitor_line::VisitorLine;
use pandora_i18n::{Catalog, Lang};
use pandora_model::{ObjectId, Selection};
use pandora_ui::names::is_cluster;
use pandora_ui::{HostNoticeView, Ui, UiCommand};
use pandora_world::{HostCommand, HostHandle};

use crate::support::{Fixture, Scene};

pub const TIMEOUT: Duration = Duration::from_secs(120);

pub fn until(what: &str, mut condition: impl FnMut() -> bool) {
    let begun = Instant::now();
    while begun.elapsed() < TIMEOUT {
        if condition() {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("condition jamais atteinte : {what}");
}

pub struct Product<'a> {
    pub fx: &'a Fixture,
    pub host: HostHandle,
    pub ui: Ui,
    pub ctx: egui::Context,
    creator: CreatorHost,
    advance: AdvanceHost,
    pub events: EventsCache,
    pub selected: Option<ObjectId>,
    pub notices: Vec<HostNoticeView>,
    /// Actions demandées à la caméra, dans l'ordre.
    pub camera: Vec<CameraAction>,
    /// La trajectoire du visiteur sélectionné, tenue comme `ProductSource` la tient.
    pub line: VisitorLine,
    /// Textes à l'écran à la dernière image, et le nœud de chacun.
    pub screen: Vec<(String, NodeId)>,
    /// Taille de la fenêtre, points.
    pub size: egui::Vec2,
    /// Bas de chaque nœud, pour viser « le dernier » de deux boutons identiques.
    pub bottoms: std::collections::HashMap<NodeId, f64>,
}

impl<'a> Product<'a> {
    pub fn paused(fx: &'a Fixture) -> Self {
        Self::on(fx, fx.host(false))
    }

    /// [`Self::paused`] sur un hôte déjà lancé.
    pub fn on(fx: &'a Fixture, host: HostHandle) -> Self {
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
            ui: {
                let mut ui = Ui::new(Catalog::new(Lang::En).expect("catalogue"));
                ui.set_visitors(pandora_ui::visitor::catalog(&fx.data));
                ui
            },
            camera: Vec::new(),
            line: VisitorLine::default(),
            ctx,
            creator: CreatorHost::new(Arc::clone(&fx.registries)),
            advance: AdvanceHost::default(),
            events: fx.events_cache(),
            selected: None,
            notices: Vec::new(),
            screen: Vec::new(),
            size: egui::vec2(1536.0, 864.0),
            bottoms: Default::default(),
        }
    }

    pub fn route(&mut self, commands: Vec<UiCommand>) {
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
            self.camera.extend(done.camera);
            for order in done.host {
                self.host.send(order).expect("ordre");
            }
        }
    }

    /// Une image, comme `ProductSource` : notices routées, journal relu, interface, commandes.
    pub fn frame_with(&mut self, input_events: Vec<egui::Event>) {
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
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.size)),
            events: input_events,
            ..egui::RawInput::default()
        };
        let mut commands = Vec::new();
        let mut output = self.ctx.run_ui(raw, |ui| {
            commands = self.ui.frame(ui.ctx(), &view);
        });
        output.textures_delta.clear();
        if let Some(update) = output.platform_output.accesskit_update {
            self.bottoms = update
                .nodes
                .iter()
                .filter_map(|(id, node)| Some((*id, node.bounds()?.y1)))
                .collect();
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
        self.line.update(
            &self.host,
            &self.events.log,
            self.selected.map(Selection::Object),
            t,
            self.ui.creator_open() || self.ui.visitor_form_open(),
        );
        self.route(commands);
        std::thread::sleep(Duration::from_millis(1));
    }

    pub fn frame(&mut self) {
        self.frame_with(Vec::new());
    }

    pub fn tr(&self, key: &str) -> String {
        Catalog::new(Lang::En)
            .expect("catalogue")
            .tr(key, &[])
            .replace(['\u{2068}', '\u{2069}'], "")
    }

    pub fn shows(&self, fragment: &str) -> bool {
        self.screen.iter().any(|(text, _)| text.contains(fragment))
    }

    /// Des images jusqu'à ce que `fragment` soit à l'écran.
    pub fn wait_for(&mut self, fragment: &str) {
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

    pub fn click(&mut self, label: &str) {
        self.wait_for(label);
        let target = self
            .screen
            .iter()
            .find(|(text, _)| text == label)
            .unwrap_or_else(|| panic!("bouton {label}"))
            .1;
        self.press(target);
    }

    /// Presse le plus haut des boutons nommés `label` : la ligne la plus récente du bandeau.
    pub fn click_first(&mut self, label: &str) {
        self.wait_for(label);
        let bottom = |id: &NodeId| self.bottoms.get(id).copied().unwrap_or(f64::MAX);
        let target = self
            .screen
            .iter()
            .filter(|(text, _)| text == label)
            .min_by(|a, b| bottom(&a.1).total_cmp(&bottom(&b.1)))
            .unwrap_or_else(|| panic!("bouton {label}"))
            .1;
        self.press(target);
    }

    /// Presse le plus bas des boutons nommés `label`.
    pub fn click_last(&mut self, label: &str) {
        self.wait_for(label);
        let bottom = |id: &NodeId| self.bottoms.get(id).copied().unwrap_or(0.0);
        let target = self
            .screen
            .iter()
            .filter(|(text, _)| text == label)
            .max_by(|a, b| bottom(&a.1).total_cmp(&bottom(&b.1)))
            .unwrap_or_else(|| panic!("bouton {label}"))
            .1;
        self.press(target);
    }

    fn press(&mut self, target: NodeId) {
        self.frame_with(vec![egui::Event::AccessKitActionRequest(ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: target,
            data: None,
        })]);
        self.frame();
    }

    pub fn category(&self, id: ObjectId) -> String {
        self.host
            .objects()
            .get(id)
            .expect("objet")
            .category
            .0
            .clone()
    }

    pub fn clusters(&self) -> Vec<ObjectId> {
        self.host
            .objects()
            .iter()
            .filter(|o| is_cluster(o))
            .map(|o| o.id)
            .collect()
    }
}
