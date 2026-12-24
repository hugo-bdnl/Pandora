//! E2.1, lot 3b : un météore suivi frappe la Lune sur un hôte réel. Le suivi et la sélection passent à la Lune, sans saut
//! dans son repère, jusqu'à la voir en entier.

mod support;

use std::path::Path;
use std::time::{Duration, Instant};

use pandora_app::dispatch::{DispatchState, TimeContext, dispatch};
use pandora_app::product_camera::{initial_rig, nav_targets};
use pandora_app::product_events::EventsCache;
use pandora_app::survivor::{hand_over, lost_body};
use pandora_coords::UniversePos;
use pandora_i18n::{Catalog, Lang};
use pandora_model::{ObjectId, Selection};
use pandora_navigation::{CameraMode, CameraRig, KeyState, NavInput};
use pandora_render::markers::apparent_diameter_px;
use pandora_ui::UiCommand;
use pandora_ui::panels::event_form::spawn::{self, SpawnState};
use pandora_ui::panels::event_form::when::PauseInfo;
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

    route(&host, UiCommand::SetWarp(86_400.0));
    route(&host, UiCommand::Pause(false));
    let begun = Instant::now();
    let mut after = 0;
    let mut handed_at = None;
    while after < 600 {
        assert!(begun.elapsed() < TIMEOUT, "pas d'impact");
        std::thread::sleep(Duration::from_millis(2));
        let notices = host.notices();
        events = events.refreshed(&host, &fx.data, &notices);
        let Some(frame) = try_frame(&host) else {
            continue;
        };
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
        rig = next;
        last = frame;
    }
    assert!(handed_at.is_some());
    assert_eq!(selected, Some(Selection::Object(MOON)));
    assert_eq!(rig.mode(), CameraMode::Follow { target: MOON });
    let moon = last.objects.iter().find(|o| o.id == MOON).expect("Lune");
    let px = apparent_diameter_px(&rig.view(), moon.position, moon.radius_m, 1080);
    assert!((200.0..800.0).contains(&px), "Lune en entier : {px} px");
}
