//! Lot A4r d'E2.2a (CA-244, `evenements-astres.md` § 1.3 et § 1.8) : après une supernova forcée, l'image montre ce que le
//! moteur calcule. Chaîne réelle : `supernova` -> monde -> pont -> marqueurs et caméra. Les pixels sont prouvés dans
//! `crates/render/tests/e22a_a4r_remnant.rs`.

#![allow(clippy::disallowed_methods)]

mod support;

use pandora_app::bridge::{Bridged, ShapeTable, bridge, markers, radius_scale};
use pandora_app::product_camera::{initial_rig, nav_targets_with};
use pandora_content::end_of_life::{Nature, remnant};
use pandora_coords::glam::DVec3;
use pandora_coords::{CameraView, UniversePos};
use pandora_events::EventKind;
use pandora_model::{EventId, ObjectId};
use pandora_navigation::{CameraMode, CameraModeRequest, CameraRig, NavInput, NavTarget};
use pandora_render::light::{is_extrapolated, rho_v};
use pandora_render::photometry::{SUN_ABSOLUTE_MAGNITUDE_V, SUN_RADIUS_M, sun_disc_mean_luminance};
use pandora_render::{BodyDraw, LightSource, TintClass};
use pandora_sim::constants::GM_SUN_NOMINAL_M3_PER_S2 as GM_SUN;
use pandora_ui::ScaleMode;
use pandora_world::{FrameState, World};
use support::{EARTH, Fixture, SUN};

/// Masses (M☉) du tableau d'EVA § 1.3 : étoile à neutrons, trou noir.
const GIVES_NEUTRON_STAR: f64 = 15.0;
const GIVES_BLACK_HOLE: f64 = 40.0;
const VIEWPORT: [u32; 2] = [1920, 1080];

fn submit(world: &mut World, kind: &str, payload: serde_json::Value) -> EventId {
    let at = world.time_tdb_s();
    let id = world
        .submit(EventKind(kind.to_owned()), at, payload)
        .expect(kind);
    world.advance_to(at + 60.0).expect("avance");
    id
}

/// Le Soleil porté à `solar` M☉ (`None` : tel quel), sans encore exploser.
fn world_with_sun(fx: &Fixture, solar: Option<f64>) -> World {
    let mut world = fx.world(false);
    if let Some(m) = solar {
        submit(
            &mut world,
            "modify-body",
            serde_json::json!({ "object": SUN.0,
                "properties": [ { "key": "gm", "value_si": m * GM_SUN, "unit": "M3PerS2" } ] }),
        );
    }
    world
}

fn explode(world: &mut World) -> EventId {
    submit(
        world,
        "supernova",
        serde_json::json!({ "object": SUN.0, "seed": 5 }),
    )
}

fn exploded(fx: &Fixture, solar: Option<f64>) -> World {
    let mut world = world_with_sun(fx, solar);
    explode(&mut world);
    world
}

fn frame(fx: &Fixture, world: &World) -> FrameState {
    fx.frame_of(world, world.time_tdb_s())
}

fn drawn(fx: &Fixture, world: &World) -> Bridged {
    bridge(&frame(fx, world), &ShapeTable::from_data(&fx.data))
}

fn body(b: &Bridged, id: ObjectId) -> Option<&BodyDraw> {
    b.bodies.iter().find(|x| x.key == id.0)
}

fn targets(fx: &Fixture, state: &FrameState) -> Vec<NavTarget> {
    nav_targets_with(state, 1.0, &ShapeTable::from_data(&fx.data)).0
}

fn target(fx: &Fixture, world: &World, id: ObjectId) -> NavTarget {
    targets(fx, &frame(fx, world))
        .into_iter()
        .find(|t| t.id == id)
        .expect("cible")
}

#[test]
fn a_neutron_star_is_drawn_with_the_radius_temperature_and_light_of_the_engine() {
    let fx = Fixture::load();
    let world = exploded(&fx, Some(GIVES_NEUTRON_STAR));
    let state = frame(&fx, &world);
    let sample = state.objects.iter().find(|o| o.id == SUN).expect("reste");
    assert_eq!(sample.horizons_id.as_deref(), Some("10"), "même identité");
    let emission = sample.emission.expect("émission");
    let b = drawn(&fx, &world);
    let d = body(&b, SUN).expect("corps");
    assert_eq!(d.material.0, "neutron_star");
    assert_eq!(d.radius_m, remnant::NEUTRON_STAR_RADIUS_M);
    assert!(d.shape.is_none() && d.tint.is_none());
    let light = d.emission.expect("émet");
    assert!(!light.reference_white, "plus jamais le blanc du Soleil");
    assert_eq!(light.temperature_k, emission.effective_temperature_k);
    assert_eq!(
        light.luminance_cd_m2,
        sun_disc_mean_luminance() * rho_v(emission.effective_temperature_k)
    );
    let [r, _, blue] = light.rgb();
    assert!(blue > r, "blanc bleuté : {:?}", light.rgb());
    assert_eq!(
        b.lights,
        vec![LightSource::new(SUN.0, d.position, d.radius_m, &light)]
    );
    assert_eq!(b.sun, Some(d.position));
    assert!(pandora_render::atmosphere::def_for(&d.material.0).is_none());
    assert!(pandora_render::rings::spec_for(&d.material.0).is_none());
    assert!(b.surfaces.iter().all(|s| s.key != SUN.0));
    assert!(target(&fx, &world, SUN).is_light_source);
}

#[test]
fn a_black_hole_is_black_emits_nothing_and_no_light_is_invented() {
    let fx = Fixture::load();
    let world = exploded(&fx, Some(GIVES_BLACK_HOLE));
    let b = drawn(&fx, &world);
    let d = body(&b, SUN).expect("corps : il cache ce qui est derrière");
    assert_eq!(d.material.0, "black_hole");
    assert!(d.emission.is_none() && d.shape.is_none());
    let tint = d.tint.expect("teinte");
    assert_eq!(tint.class, TintClass::BlackHole);
    assert_eq!(tint.reflectance(), [0.0; 3], "ne renvoie rien non plus");
    let horizon = remnant::values(Nature::BlackHole, 5.923_078 * GM_SUN).radius_m;
    assert!((d.radius_m / horizon - 1.0).abs() < 1e-5, "{}", d.radius_m);
    assert!(b.lights.is_empty(), "aucune source : {:?}", b.lights);
    assert_eq!(b.sun, None);
    let t = target(&fx, &world, SUN);
    assert!(!t.is_light_source, "le suivi ne part pas d'un trou noir");
    assert!(t.shape.is_none());
}

#[test]
fn a_destroyed_sun_leaves_neither_body_nor_light_nor_marker() {
    let fx = Fixture::load();
    let world = exploded(&fx, None);
    let b = drawn(&fx, &world);
    assert!(body(&b, SUN).is_none());
    assert!(b.marker_sources.iter().all(|m| m.id != SUN));
    assert!(b.lights.is_empty());
    assert_eq!(b.sun, None);
    assert!(b.bodies.iter().all(|d| d.emission.is_none()));
    assert!(body(&b, EARTH).is_some(), "les planètes restent");
    let state = frame(&fx, &world);
    assert!(targets(&fx, &state).iter().all(|t| !t.is_light_source));
    let rig = initial_rig(&state, 1.0).expect("vue de départ sans Soleil");
    assert!(rig.view().position.offset_m.is_finite());
}

/// Tableau d'EVA § 1.8 : `(M en M☉, L en L☉, T en K, rho_V, E/E☉, magnitude absolue V)`.
const EVA_1_8: [(f64, f64, f64, f64, f64, f64); 4] = [
    (
        1.107_936,
        2.141_443,
        1_650_552.0,
        4_863.146,
        1.557_442e-6,
        19.33,
    ),
    (
        1.314_028,
        2.399_384,
        1_698_156.0,
        5_004.508,
        1.602_714e-6,
        19.30,
    ),
    (
        1.701_225,
        2.850_173,
        1_772_844.0,
        5_226.297,
        1.673_743e-6,
        19.25,
    ),
    (
        1.896_497,
        3.064_301,
        1_805_242.0,
        5_322.507,
        1.704_555e-6,
        19.23,
    ),
];

#[test]
fn tol99_a_the_light_of_a_neutron_star_matches_the_table_of_eva_1_8() {
    for (mass, l, t_doc, rho_doc, ratio_doc, magnitude) in EVA_1_8 {
        let v = remnant::values(Nature::NeutronStar, mass * GM_SUN);
        let t = v.temperature_k;
        let radius = v.radius_m / SUN_RADIUS_M;
        let rho = rho_v(t);
        let ratio = rho * radius * radius;
        let m_v = SUN_ABSOLUTE_MAGNITUDE_V - 2.5 * ratio.log10();
        println!(
            "TOL-99 (a) M = {mass} : T = {t:.0} K, rho_V = {rho:.3} ({rho_doc}), E/E☉ = {ratio:.6e} ({ratio_doc:e}), \
             M_V = {m_v:.2}"
        );
        assert!((v.luminosity_w / 3.828e26 / l - 1.0).abs() < 1e-6);
        assert!((t / t_doc - 1.0).abs() < 1e-6);
        assert!((rho / rho_doc - 1.0).abs() < 1e-6);
        assert!((ratio / ratio_doc - 1.0).abs() < 1e-6);
        assert!((m_v - magnitude).abs() < 0.006);
        assert!(is_extrapolated(t), "TX-14 : extrapolé");
    }
}

fn camera_from(position: UniversePos, distance_m: f64) -> CameraView {
    CameraView::looking_along(
        position
            .try_add(DVec3::X * distance_m)
            .expect("position finie"),
        DVec3::NEG_X,
        DVec3::Z,
        std::f64::consts::FRAC_PI_3,
    )
}

/// Aucune action de l'utilisateur.
fn idle() -> NavInput {
    NavInput {
        drag_px: [0.0; 2],
        pan_px: [0.0; 2],
        scroll: 0.0,
        keys: Default::default(),
        click_px: None,
        viewport_px: VIEWPORT,
        cancel: false,
    }
}

fn click() -> NavInput {
    NavInput {
        click_px: Some([960.0, 540.0]),
        ..idle()
    }
}

#[test]
fn ef11_both_remnants_keep_a_clickable_marker_under_2_px() {
    let fx = Fixture::load();
    for solar in [GIVES_NEUTRON_STAR, GIVES_BLACK_HOLE] {
        let world = exploded(&fx, Some(solar));
        let b = drawn(&fx, &world);
        let source = *b
            .marker_sources
            .iter()
            .find(|m| m.id == SUN)
            .expect("candidat");
        let camera = camera_from(source.position, 1.0e10);
        let marks = markers(
            &camera,
            VIEWPORT,
            radius_scale(ScaleMode::Real),
            &[source],
            Some(SUN),
        );
        assert_eq!(marks.len(), 1, "{solar}");
        let rig = CameraRig::new(camera);
        let (_, out) = rig.update(&click(), &targets(&fx, &frame(&fx, &world)), &[], 0.016);
        assert_eq!(
            out.picked,
            Some(pandora_model::Selection::Object(SUN)),
            "{solar}"
        );
    }
}

/// Tout ce qui choisit l'aspect et la lumière (la position, elle, suit la dynamique).
fn aspect(b: &Bridged) -> String {
    let d = body(b, SUN).expect("Soleil");
    let lights: Vec<_> = b
        .lights
        .iter()
        .map(|l| (l.key, l.radius_m, l.luminance_cd_m2, l.rgb))
        .collect();
    format!(
        "{:?} {:?} {:?} {:?} {:?} {lights:?}",
        d.material, d.shape, d.tint, d.emission, d.radius_m
    )
}

#[test]
fn cancelling_or_going_back_before_the_supernova_gives_the_old_aspect_back() {
    let fx = Fixture::load();
    for solar in [None, Some(GIVES_NEUTRON_STAR), Some(GIVES_BLACK_HOLE)] {
        let mut world = world_with_sun(&fx, solar);
        let before = aspect(&drawn(&fx, &world));
        let t_before = world.time_tdb_s();
        let event = explode(&mut world);
        world.cancel(event).expect("annulation");
        assert_eq!(aspect(&drawn(&fx, &world)), before, "annulation {solar:?}");
        explode(&mut world);
        world.rewind_to(t_before).expect("retour");
        assert_eq!(aspect(&drawn(&fx, &world)), before, "retour {solar:?}");
    }
}

fn distance(rig: &CameraRig, t: &NavTarget) -> f64 {
    UniversePos::delta_m(t.position, rig.view().position).length()
}

fn step(rig: &CameraRig, scroll: f32, targets: &[NavTarget]) -> CameraRig {
    let input = NavInput { scroll, ..idle() };
    rig.update(&input, targets, &[], 0.1).0
}

#[test]
fn the_camera_keeps_its_place_at_the_explosion_then_flies_to_the_remnant_and_back() {
    let fx = Fixture::load();
    for solar in [GIVES_NEUTRON_STAR, GIVES_BLACK_HOLE] {
        let mut world = world_with_sun(&fx, Some(solar));
        let before = frame(&fx, &world);
        let sun = target(&fx, &world, SUN);
        for mode in [CameraModeRequest::Orbit, CameraModeRequest::Follow] {
            let rig =
                CameraRig::restored(camera_from(sun.position, 5.0e9), Some(SUN)).with_mode(mode);
            let rig = step(&rig, 0.0, &targets(&fx, &before));
            let was = distance(&rig, &sun);
            let mut after_world = world_with_sun(&fx, Some(solar));
            explode(&mut after_world);
            let after = frame(&fx, &after_world);
            let rig = step(&rig, 0.0, &targets(&fx, &after));
            let remnant_target = target(&fx, &after_world, SUN);
            let now = distance(&rig, &remnant_target);
            assert!((now / was - 1.0).abs() < 1e-9, "{mode:?} : {was} -> {now}");
        }

        explode(&mut world);
        let state = frame(&fx, &world);
        let scene = targets(&fx, &state);
        let reste = target(&fx, &world, SUN);
        assert!(
            (3.0e3..2.0e4).contains(&reste.radius_m),
            "{}",
            reste.radius_m
        );
        let mut rig = CameraRig::new(camera_from(reste.position, 1.5e11)).fly_to(SUN);
        let mut steps = 0;
        while matches!(rig.mode(), CameraMode::FlyTo { .. }) || steps == 0 {
            rig = step(&rig, 0.0, &scene);
            assert!(rig.view().position.offset_m.is_finite());
            assert!(distance(&rig, &reste) >= reste.radius_m);
            steps += 1;
            assert!(steps < 10_000, "vol sans fin");
        }
        // Zoom jusqu'à l'altitude minimale, puis retour à 1 au : aucune perte de précision, aucun saut.
        for _ in 0..200 {
            rig = step(&rig, 1.0, &scene);
        }
        let closest = reste.radius_m + reste.min_altitude_m;
        assert!((distance(&rig, &reste) / closest - 1.0).abs() < 1e-6);
        let mut last = distance(&rig, &reste);
        for _ in 0..200 {
            rig = step(&rig, -1.0, &scene);
            let d = distance(&rig, &reste);
            assert!(d >= last * (1.0 - 1e-9) && d <= last * 1.3, "{last} -> {d}");
            last = d;
        }
        assert!(last > 1.0e11, "{last}");
    }
}
