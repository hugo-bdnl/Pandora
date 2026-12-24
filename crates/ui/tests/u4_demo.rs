//! U4e (plan U4 § 4, tests e1, e2, e4) : le directeur de démonstration sur une vue simulée. Le monde est un petit
//! modèle de l'hôte : un tir « maintenant » entre au journal à l'image suivante, la pause à l'impact vient de
//! l'interface (ici simulée), le rapport s'ouvre à l'impact.

#[allow(dead_code)]
mod support;

use pandora_events::{EventEnvelope, EventKind, EventLog, EventOrigin};
use pandora_i18n::Lang;
use pandora_i18n::keys::ui;
use pandora_model::{EventId, MessageKey, ObjectId, Selection};
use pandora_ui::demo::{
    ARRIVAL_GUARD_S, CRUISE_WARP_S_PER_S, DEMO_FALLBACK_IMPACT_DAYS, DEMO_IMPACT_DAYS,
    DemoDirector, DemoInput, FINAL_LEAD_S, FINAL_WARP_S_PER_S,
};
use pandora_ui::panels::event_form::{ImpactWatch, aimed_shot};
use pandora_ui::{
    EventIndex, EventLimits, HostNoticeView, NoticeSeverity, SpawnKindView, SpawnPreset, UiCommand,
};
use support::{Scene, catalog};

const DAY_S: f64 = 86_400.0;
const METEOR: ObjectId = ObjectId(900);

fn scene() -> Scene {
    let mut scene = Scene::reference();
    scene.events.limits = EventLimits {
        mass_max_kg: 1.0e33,
        massive_mass_min_kg: 1.0,
        radius_max_m: 1.0e12,
        position_max_m: 1.0e15,
        speed_max_m_per_s: 0.1 * 299_792_458.0,
        massive_threshold_kg: 1.0e16,
        impact_parameter_max: 0.9,
        aim_span_max_s: 365.25 * DAY_S,
        star_domain_solar: (0.179, 31.0),
        solar_mass_kg: 1.988_4e30,
        name_max_chars: 64,
    };
    scene.events.presets = [
        (SpawnKindView::Meteor, 1.2e7, 10.0),
        (SpawnKindView::Asteroid, 1.2e13, 1_000.0),
        (SpawnKindView::Planet, 5.972e24, 6.371e6),
        (SpawnKindView::Star, 1.988_4e30, 6.957e8),
    ]
    .map(|(kind, mass_kg, radius_m)| SpawnPreset {
        kind,
        mass_kg,
        radius_m,
    })
    .to_vec();
    scene
}

fn notice(key: &'static str, severity: NoticeSeverity, event: Option<EventId>) -> HostNoticeView {
    HostNoticeView {
        key: MessageKey::from_static(key),
        args: Vec::new(),
        severity,
        report: None,
        event,
    }
}

fn loaded() -> HostNoticeView {
    notice(ui::NOTICE_GAME_LOADED, NoticeSeverity::Info, None)
}

fn rejected() -> HostNoticeView {
    notice("world-event-rejected", NoticeSeverity::Warning, None)
}

/// Le monde et l'hôte simulés.
struct Sim {
    scene: Scene,
    notices: Vec<HostNoticeView>,
    envelopes: Vec<EventEnvelope>,
    t_tdb_s: f64,
    paused: bool,
    warp: f64,
    report_open: Option<EventId>,
    /// Tir reçu, appliqué (ou refusé) à l'image suivante.
    shot: Option<serde_json::Value>,
    /// Les `n` premiers tirs sont refusés par le solveur.
    refuse_shots: u32,
    watch: Option<ImpactWatch>,
    /// Compteur `FileView::refused_ops` de `app` : refus attribués à une opération de fichier.
    file_refusals: u64,
    frame: usize,
    trace: Vec<(usize, f64, UiCommand)>,
}

impl Sim {
    fn new(notices: Vec<HostNoticeView>) -> Self {
        let scene = scene();
        let t_tdb_s = scene.t_tdb_s;
        Self {
            scene,
            notices,
            envelopes: Vec::new(),
            t_tdb_s,
            paused: true,
            warp: 3_600.0,
            report_open: None,
            shot: None,
            refuse_shots: 0,
            watch: None,
            file_refusals: 0,
            frame: 0,
            trace: Vec::new(),
        }
    }

    fn moon(&self) -> ObjectId {
        self.scene
            .objects
            .iter()
            .find(|o| o.name == "Moon")
            .expect("Lune")
            .id
    }

    /// L'hôte traite le tir de l'image précédente.
    fn host_turn(&mut self) {
        let Some(payload) = self.shot.take() else {
            return;
        };
        if self.refuse_shots > 0 {
            self.refuse_shots -= 1;
            self.notices.push(rejected());
            return;
        }
        let id = EventId(77 + self.envelopes.len() as u64);
        let name = payload["name"].as_str().expect("nom").to_owned();
        self.envelopes.push(EventEnvelope {
            id,
            seq: id.0,
            epoch_tdb_s: self.t_tdb_s,
            kind: EventKind("spawn-body".to_owned()),
            schema_version: 1,
            origin: EventOrigin::User,
            payload,
        });
        self.scene.events.log = EventLog::from_envelopes(self.envelopes.clone()).expect("journal");
        let mut object = self.scene.objects.get(self.moon()).expect("Lune").clone();
        object.id = METEOR;
        object.name = name;
        self.scene.objects = self
            .scene
            .objects
            .with_objects([object], &self.scene.categories)
            .expect("objet");
        self.notices.push(notice(
            ui::NOTICE_EVENT_APPLIED,
            NoticeSeverity::Info,
            Some(id),
        ));
    }

    /// Une image : le directeur, puis le monde.
    fn step(
        &mut self,
        director: DemoDirector,
        arrived: Option<ObjectId>,
        dt_s: f64,
    ) -> Option<DemoDirector> {
        self.host_turn();
        let catalog = catalog(Lang::En);
        let index = EventIndex::of(&self.scene.events.log);
        let mut view = self.scene.view(None, None, true);
        view.t_tdb_s = self.t_tdb_s;
        view.paused = self.paused;
        view.warp_s_per_s = self.warp;
        view.notices = &self.notices;
        view.file.refused_ops = self.file_refusals;
        let input = DemoInput {
            t_tdb_s: self.t_tdb_s,
            view: &view,
            notices: &self.notices,
            index: &index,
            camera_arrived: arrived,
            wall_dt_s: dt_s,
            catalog: &catalog,
            report_open: self.report_open,
        };
        let (next, commands, watch) = director.step(&input);
        if let Some(watch) = watch {
            self.watch = Some(watch);
        }
        for command in commands {
            match &command {
                UiCommand::Pause(p) => self.paused = *p,
                UiCommand::SetWarp(w) => self.warp = *w,
                UiCommand::SubmitNow { payload, .. } => self.shot = Some(payload.clone()),
                _ => {}
            }
            self.trace.push((self.frame, self.t_tdb_s, command));
        }
        if !self.paused {
            self.t_tdb_s += self.warp * dt_s;
        }
        self.impact_pause();
        self.frame += 1;
        next
    }

    /// L'interface met le temps en pause à l'impact (Q4) et ouvre le rapport pour la démonstration.
    fn impact_pause(&mut self) {
        let Some(impact) = self.watch.as_ref().and_then(|w| w.impact_epoch_tdb_s) else {
            return;
        };
        if self.paused || self.envelopes.is_empty() || self.t_tdb_s < impact {
            return;
        }
        self.paused = true;
        let id = self.envelopes[0].id;
        self.report_open = Some(id);
    }

    fn commands(&self) -> Vec<&UiCommand> {
        self.trace.iter().map(|(_, _, c)| c).collect()
    }
}

/// Fait tourner la démonstration à `fps` images par seconde jusqu'à sa fin.
fn play(sim: &mut Sim, fps: f64) {
    let dt = 1.0 / fps;
    let mut director = Some(DemoDirector::started());
    let mut flying_for = 0.0;
    let mut arrived_after = None;
    let mut frames = 0;
    while let Some(d) = director.take() {
        frames += 1;
        assert!(frames < 2_000_000, "la démonstration ne finit pas");
        // Chargement : la notice arrive après 10 images ; l'arrivée de la caméra, 2 s après l'ordre de vol.
        if sim.frame == 10 {
            sim.notices.push(loaded());
        }
        let flying = sim
            .trace
            .iter()
            .any(|(_, _, c)| matches!(c, UiCommand::FlyTo(_)));
        if flying {
            flying_for += dt;
            if flying_for >= 2.0 && arrived_after.is_none() {
                arrived_after = Some(sim.frame);
            }
        }
        let arrived = (arrived_after == Some(sim.frame)).then(|| sim.moon());
        director = sim.step(d, arrived, dt);
    }
}

fn of_kind(trace: &[(usize, f64, UiCommand)], pick: impl Fn(&UiCommand) -> bool) -> Vec<usize> {
    trace
        .iter()
        .filter(|(_, _, c)| pick(c))
        .map(|(frame, _, _)| *frame)
        .collect()
}

#[test]
fn e1_the_director_plays_load_shot_appearance_impact_report() {
    for fps in [30.0, 60.0, 165.0] {
        let mut sim = Sim::new(vec![rejected()]);
        let moon = sim.moon();
        let t0 = sim.t_tdb_s;
        play(&mut sim, fps);
        let what = format!("{fps} i/s");
        let c = sim.commands();
        // L'ancien refus, déjà au bandeau avant la démonstration, n'arrête rien. Suite exacte des commandes.
        let [
            UiCommand::Select(None),
            UiCommand::FlyTo(fly),
            UiCommand::SubmitNow { kind, payload },
            UiCommand::SetWarp(cruise),
            UiCommand::Pause(false),
            UiCommand::Select(Some(Selection::Object(created))),
            UiCommand::SetWarp(last),
            UiCommand::Select(Some(Selection::Object(end))),
        ] = c.as_slice()
        else {
            panic!("{what} : suite inattendue {c:#?}");
        };
        assert_eq!(*fly, moon, "{what}");
        assert_eq!(kind, "spawn-body");
        assert_eq!(*created, METEOR, "{what}");
        assert_eq!(*cruise, CRUISE_WARP_S_PER_S);
        assert_eq!(*last, FINAL_WARP_S_PER_S);
        assert_eq!(*end, moon);
        let impact = payload["trajectory"]["impact_epoch_tdb_s"]
            .as_f64()
            .expect("date d'impact");
        assert_eq!(impact, t0 + DEMO_IMPACT_DAYS * DAY_S, "{what}");
        // Tir en pause, à la date de chargement ; vol d'abord, tir après l'arrivée (2 s simulées).
        let frames = |pick: fn(&UiCommand) -> bool| of_kind(&sim.trace, pick);
        let fly_frame = frames(|c| matches!(c, UiCommand::FlyTo(_)))[0];
        let shot_frame = frames(|c| matches!(c, UiCommand::SubmitNow { .. }))[0];
        assert!(
            (shot_frame - fly_frame) as f64 / fps >= 2.0 - 1e-9
                && ((shot_frame - fly_frame) as f64 / fps) < ARRIVAL_GUARD_S,
            "{what} : tir {} s après le vol",
            (shot_frame - fly_frame) as f64 / fps
        );
        // Le ralentissement part au premier instant qui franchit le seuil, pas avant, pas après.
        let threshold = impact - FINAL_LEAD_S;
        let slow = sim
            .trace
            .iter()
            .find(|(_, _, c)| *c == UiCommand::SetWarp(FINAL_WARP_S_PER_S))
            .expect("ralentissement");
        assert!(
            slow.1 >= threshold,
            "{what} : trop tôt ({} < {threshold})",
            slow.1
        );
        let step_s = CRUISE_WARP_S_PER_S / fps;
        assert!(slow.1 - step_s < threshold, "{what} : trop tard");
        // Pause à l'impact : au plus deux images après.
        assert!(sim.paused, "{what}");
        let overshoot = sim.t_tdb_s - impact;
        assert!(
            (0.0..=2.0 * FINAL_WARP_S_PER_S / fps + 1e-6).contains(&overshoot),
            "{what} : pause {overshoot} s après l'impact"
        );
    }
}

#[test]
fn the_demo_waits_for_the_load_and_never_fires_early() {
    let mut sim = Sim::new(Vec::new());
    let mut director = DemoDirector::started();
    for _ in 0..300 {
        director = sim
            .step(director, Some(sim.moon()), 1.0 / 60.0)
            .expect("toujours en attente du chargement");
    }
    assert!(sim.trace.is_empty(), "{:?}", sim.trace);
}

#[test]
fn e2_the_demo_shot_is_the_form_shot() {
    let sim = Sim::new(Vec::new());
    let moon = sim.moon();
    let mut view = sim.scene.view(None, None, true);
    view.paused = true;
    let catalog = catalog(Lang::En);
    let (command, watch) = aimed_shot(&view, &catalog, moon, DEMO_IMPACT_DAYS).expect("tir");
    // Même constructeur que le bouton « Tirer » : le formulaire de tir visé, jours réglés, validé.
    let mut form = pandora_ui::panels::event_form::FormState::default();
    form.open(
        pandora_ui::panels::event_form::FormRequest::Aim(moon),
        &view,
        &catalog,
    );
    let Some(pandora_ui::panels::event_form::Form::Spawn(state)) = form.form_mut() else {
        panic!("formulaire de tir");
    };
    state.impact_days = format!("{DEMO_IMPACT_DAYS}");
    // La démonstration coche la case elle-même (demande de l'owner du 2026-12-24 : décochée d'office).
    state.pause_at_impact = true;
    let by_button = form.submit(&view).expect("commandes du formulaire");
    assert_eq!(by_button, vec![command]);
    assert_eq!(form.impact_watches(), std::slice::from_ref(&watch));
    assert_eq!(
        watch.impact_epoch_tdb_s,
        Some(view.t_tdb_s + DEMO_IMPACT_DAYS * DAY_S)
    );
    // Temps en marche : refus, comme le formulaire.
    view.paused = false;
    assert!(aimed_shot(&view, &catalog, moon, DEMO_IMPACT_DAYS).is_err());
}

#[test]
fn e4_a_refused_load_stops_the_director_without_time_commands() {
    let mut sim = Sim::new(Vec::new());
    let mut director = Some(DemoDirector::started());
    for frame in 0..40 {
        if frame == 5 {
            sim.notices.push(rejected());
        }
        if let Some(d) = director.take() {
            director = sim.step(d, None, 1.0 / 60.0);
        }
    }
    assert!(director.is_none(), "directeur arrêté");
    assert!(sim.trace.is_empty(), "aucune commande : {:?}", sim.trace);
}

#[test]
fn e4_a_load_with_warnings_is_still_a_load() {
    let mut sim = Sim::new(Vec::new());
    let mut director = Some(DemoDirector::started());
    for frame in 0..10 {
        if frame == 3 {
            sim.notices.extend([rejected(), loaded()]);
        }
        director = director.take().and_then(|d| sim.step(d, None, 1.0 / 60.0));
    }
    assert!(director.is_some());
    assert!(sim.commands().contains(&&UiCommand::Select(None)));
}

#[test]
fn a_shot_refused_by_the_solver_falls_back_to_one_day_then_stops() {
    // Un refus : repli à 1 jour, et la démonstration va jusqu'au bout.
    let mut sim = Sim::new(Vec::new());
    sim.refuse_shots = 1;
    play(&mut sim, 60.0);
    let shots: Vec<_> = sim
        .commands()
        .into_iter()
        .filter_map(|c| match c {
            UiCommand::SubmitNow { payload, .. } => {
                payload["trajectory"]["impact_epoch_tdb_s"].as_f64()
            }
            _ => None,
        })
        .collect();
    let t0 = sim.scene.t_tdb_s;
    assert_eq!(
        shots,
        vec![
            t0 + DEMO_IMPACT_DAYS * DAY_S,
            t0 + DEMO_FALLBACK_IMPACT_DAYS * DAY_S
        ]
    );
    // Le temps ne repart qu'après le dernier tir (le seul accepté).
    let last_shot = sim
        .trace
        .iter()
        .rposition(|(_, _, c)| matches!(c, UiCommand::SubmitNow { .. }))
        .expect("tir");
    let resume = sim
        .trace
        .iter()
        .position(|(_, _, c)| matches!(c, UiCommand::Pause(false)))
        .expect("reprise du temps");
    assert!(resume > last_shot);

    // Deux refus : arrêt, jamais de commande de temps.
    let mut sim = Sim::new(Vec::new());
    sim.refuse_shots = 2;
    let mut director = Some(DemoDirector::started());
    for frame in 0..4_000 {
        if frame == 10 {
            sim.notices.push(loaded());
        }
        if let Some(d) = director.take() {
            let arrived = (frame == 200).then(|| sim.moon());
            director = sim.step(d, arrived, 1.0 / 60.0);
        }
    }
    assert!(director.is_none());
    assert!(
        !sim.commands()
            .iter()
            .any(|c| matches!(c, UiCommand::Pause(_) | UiCommand::SetWarp(_))),
        "{:?}",
        sim.commands()
    );
}

/// Image par image jusqu'au tir ; rend le tir en attente de l'hôte (retenu : l'hôte ne l'a pas encore traité).
fn until_shot_is_sent(sim: &mut Sim, director: DemoDirector) -> DemoDirector {
    let mut director = Some(director);
    for frame in 0..4_000 {
        if frame == 10 {
            sim.notices.push(loaded());
        }
        let d = director.take().expect("directeur vivant");
        let arrived = (frame == 200).then(|| sim.moon());
        director = sim.step(d, arrived, 1.0 / 60.0);
        if sim.shot.is_some() {
            return director.expect("directeur après le tir");
        }
    }
    panic!("le tir n'est jamais parti");
}

fn shots_sent(sim: &Sim) -> usize {
    sim.commands()
        .iter()
        .filter(|c| matches!(c, UiCommand::SubmitNow { .. }))
        .count()
}

#[test]
fn a_foreign_refusal_during_the_shot_is_not_the_shots_refusal() {
    let mut sim = Sim::new(Vec::new());
    let mut director = until_shot_is_sent(&mut sim, DemoDirector::started());
    // L'hôte n'a pas encore traité le tir : un refus de fichier arrive d'abord (compteur de `app` à l'appui).
    let held = sim.shot.take();
    sim.notices.push(rejected());
    sim.file_refusals += 1;
    for _ in 0..3 {
        director = sim
            .step(director, None, 1.0 / 60.0)
            .expect("toujours au tir");
    }
    assert_eq!(shots_sent(&sim), 1, "aucun repli : {:?}", sim.commands());
    // Le tir est ensuite accepté : la démonstration va jusqu'au bout avec un seul tir.
    sim.shot = held;
    let mut director = Some(director);
    for _ in 0..200_000 {
        let Some(d) = director.take() else { break };
        director = sim.step(d, None, 1.0 / 60.0);
    }
    assert!(director.is_none(), "démonstration terminée");
    assert_eq!(shots_sent(&sim), 1);
}

#[test]
fn a_refusal_of_the_shot_still_falls_back_next_to_a_foreign_one() {
    let mut sim = Sim::new(Vec::new());
    let mut director = until_shot_is_sent(&mut sim, DemoDirector::started());
    let held = sim.shot.take();
    // Un refus de fichier et le refus du tir dans la même image : un seul est étranger.
    sim.notices.extend([rejected(), rejected()]);
    sim.file_refusals += 1;
    director = sim.step(director, None, 1.0 / 60.0).expect("repli");
    assert_eq!(shots_sent(&sim), 2, "{:?}", sim.commands());
    drop((held, director));
}
