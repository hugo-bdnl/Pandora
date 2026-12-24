//! E2.1, lot 3b : un météore suivi frappe la Lune sur un hôte réel. Le suivi et la sélection passent à la Lune, sans saut
//! dans son repère, jusqu'à la voir en entier.

mod support;

use std::path::Path;
use std::time::{Duration, Instant};

use egui_winit::egui;
use pandora_app::dispatch::{DispatchState, TimeContext, dispatch};
use pandora_app::product_camera::{initial_rig, nav_targets};
use pandora_app::product_events::EventsCache;
use pandora_app::product_ui::{KeptSelection, SelectedCache};
use pandora_app::survivor::{hand_over, lost_body};
use pandora_coords::UniversePos;
use pandora_i18n::{Catalog, Lang};
use pandora_model::{ObjectId, Selection};
use pandora_navigation::{CameraMode, CameraRig, KeyState, NavInput};
use pandora_render::markers::apparent_diameter_px;
use pandora_ui::panels::event_form::spawn::{self, SpawnState};
use pandora_ui::panels::event_form::when::PauseInfo;
use pandora_ui::panels::inspector;
use pandora_ui::{Ui, UiCommand};
use pandora_world::{FrameState, HostHandle};
use support::{Fixture, MOON, Scene};

const TIMEOUT: Duration = Duration::from_secs(120);
const METEOR: ObjectId = ObjectId(1 << 32);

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

fn route(host: &HostHandle, command: UiCommand) {
    let time = TimeContext {
        present_tdb_s: host.present_tdb_s().0,
        earliest_tdb_s: host.earliest_tdb_s(),
    };
    let done = dispatch(&DispatchState::default(), command, Path::new("user"), &time);
    assert!(done.notices.is_empty(), "{:?}", done.notices);
    for order in done.host {
        host.send(order).expect("ordre");
    }
}

fn try_frame(host: &HostHandle) -> Option<FrameState> {
    let mut frame = FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    };
    host.view()?
        .publish(host.present_tdb_s().0, &mut frame)
        .ok()?;
    Some(frame)
}

fn step(rig: &CameraRig, frame: &FrameState) -> CameraRig {
    let input = NavInput {
        drag_px: [0.0; 2],
        pan_px: [0.0; 2],
        scroll: 0.0,
        keys: KeyState::default(),
        click_px: None,
        viewport_px: [1920, 1080],
        cancel: false,
    };
    rig.update(&input, &nav_targets(frame, 1.0).0, &[], 1.0 / 60.0)
        .0
}

fn position(frame: &FrameState, id: ObjectId) -> Option<UniversePos> {
    frame
        .objects
        .iter()
        .find(|o| o.id == id)
        .map(|o| o.position)
}

#[test]
fn the_follow_passes_to_the_moon_when_the_followed_meteor_hits_it() {
    let fx = Fixture::load();
    let host = fx.host(false);
    host.send(pandora_world::HostCommand::Pause(false))
        .expect("reprise");
    until("le monde calcule en avance", || {
        !host.clock().is_paused() && host.time_tdb_s() > host.present_tdb_s().0 + 0.05
    });
    route(&host, UiCommand::Pause(true));
    until("pause", || host.clock().is_paused());

    let catalog = Catalog::new(Lang::En).expect("catalogue");
    let (t, _) = host.present_tdb_s();
    let mut scene = Scene::new(&fx, host.objects(), host.regions(), t);
    scene.paused = true;
    let view = scene.view(Some(MOON));
    let state = SpawnState::aimed_at(&view, MOON).with_default_name(&catalog);
    let not_running = PauseInfo {
        running: false,
        paused_by_form: false,
    };
    for command in spawn::commands(&state, &view, not_running).expect("tir visé") {
        route(&host, command);
    }
    until("météore publié", || {
        try_frame(&host).is_some_and(|f| position(&f, METEOR).is_some())
    });

    // Le météore est suivi et sélectionné.
    let mut events = EventsCache::ready(&fx.data);
    let mut last = try_frame(&host).expect("image");
    let start = initial_rig(&last, 1.0).expect("vue de départ");
    let mut rig = step(&start, &last).fly_to(METEOR);
    for _ in 0..600 {
        rig = step(&rig, &last);
    }
    assert_eq!(rig.mode(), CameraMode::Follow { target: METEOR });
    let mut selected = Some(Selection::Object(METEOR));

    // La vraie `Ui`, ses commandes appliquées comme dans `product.rs`.
    let mut ui = Ui::new(Catalog::new(Lang::En).expect("catalogue"));
    let ctx = egui::Context::default();
    let mut cache = SelectedCache::default();
    let mut ahead = 0;
    let mut kept = KeptSelection::default();
    // Comme le produit : l'image est échantillonnée une image avant la lecture de la table d'objets.
    let mut sampled = last.clone();

    route(&host, UiCommand::SetWarp(86_400.0));
    route(&host, UiCommand::Pause(false));
    let begun = Instant::now();
    let mut after = 0;
    let mut handed_at = None;
    while after < 600 {
        assert!(begun.elapsed() < TIMEOUT, "pas d'impact");
        std::thread::sleep(Duration::from_millis(16));
        let notices = host.notices();
        events = events.refreshed(&host, &fx.data, &notices);
        let Some(next_sample) = try_frame(&host) else {
            continue;
        };
        let frame = std::mem::replace(&mut sampled, next_sample);
        // Comme le produit : un astre visé disparu fait relire le journal.
        if lost_body(&rig, selected, &frame).is_some() {
            events = events.reread(&host, &fx.data);
        }
        let targets = nav_targets(&frame, 1.0).0;
        let (next, chosen) = hand_over(
            &rig,
            selected,
            &frame,
            &targets,
            &events.log,
            &events.statuses,
        );
        let next = step(&next, &frame);
        selected = chosen;
        if position(&frame, METEOR).is_none() {
            after += 1;
            assert_ne!(next.mode(), CameraMode::Free, "caméra abandonnée");
            // Sans saut dans le repère de la Lune : ni position, ni regard.
            let moon_before = position(&last, MOON).expect("Lune");
            let moon_now = position(&frame, MOON).expect("Lune");
            let before = UniversePos::delta_m(moon_before, rig.view().position);
            let now = UniversePos::delta_m(moon_now, next.view().position);
            let turn = rig
                .view()
                .orientation
                .angle_between(next.view().orientation);
            assert!(
                (now - before).length() < 0.25 * before.length(),
                "saut : {before:?} -> {now:?}"
            );
            assert!(turn < 0.2, "regard tourné de {turn} rad en une image");
            handed_at.get_or_insert(after);
        }
        // La fiche, sur la table d'objets de l'hôte, en avance sur l'image.
        let objects = host.objects();
        let in_image = position(&frame, METEOR).is_some();
        if in_image && objects.get(METEOR).is_none() {
            ahead += 1;
        }
        let id = match selected {
            Some(Selection::Object(id)) => Some(id),
            _ => None,
        };
        let fetched = id.and_then(|id| host.state_of(id, frame.t_tdb_s));
        let (next_cache, state) = cache.resolve(selected, fetched);
        cache = next_cache;
        let (next_kept, objects) =
            kept.resolve(objects, &fx.registries.categories, selected, &frame);
        kept = next_kept;
        let mut scene = Scene::new(&fx, objects, host.regions(), frame.t_tdb_s);
        scene.events.log = events.log.clone();
        scene.events.statuses = events.statuses.clone();
        scene.selected_state = state.map(|(state, _)| state);
        let view = scene.view(id);
        let mut commands = Vec::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |root| {
            commands = ui.frame(root.ctx(), &view);
        });
        output.textures_delta.clear();
        let sheet = inspector::rows(&view, &Catalog::new(Lang::En).expect("catalogue"));
        if in_image {
            let sheet = sheet.expect("fiche du météore tant que l'image le montre");
            assert_eq!(sheet.object, METEOR);
            assert_eq!(sheet.rows.len(), 5, "{:?}", sheet.rows);
        } else {
            assert_eq!(sheet.expect("fiche du survivant").object, MOON);
        }
        for command in commands {
            if let UiCommand::Select(chosen) = command {
                selected = chosen;
            }
        }
        rig = next;
        last = frame;
    }
    assert!(handed_at.is_some());
    assert!(ahead > 0, "le monde n'a jamais été en avance sur l'image");
    assert_eq!(selected, Some(Selection::Object(MOON)));
    assert_eq!(rig.mode(), CameraMode::Follow { target: MOON });
    let moon = last.objects.iter().find(|o| o.id == MOON).expect("Lune");
    let px = apparent_diameter_px(&rig.view(), moon.position, moon.radius_m, 1080);
    assert!((200.0..800.0).contains(&px), "Lune en entier : {px} px");
}
