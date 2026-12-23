//! Lot 3g d'E1.2 (D136, CA-128) : les consommateurs de l'orientation PUBLIÉE par le monde emploient `orientation * Y` comme pôle.
//! Image réelle du monde du produit (2026-07-01 12:00 TT), 26 corps ; contrôle négatif : la même image avec `DQuat::IDENTITY`
//! (l'état d'avant le lot) change chaque résultat.
//!
//! | Consommateur | Test |
//! |---|---|
//! | pont `FrameState` -> `BodyDraw` (rendu, anneaux, ombres planète / anneaux, atmosphère : ils lisent `BodyDraw::orientation`) | `the_bridge_hands_the_published_orientation_to_the_render` |
//! | navigation : distance à l'ellipsoïde, altitude minimale (`NavTarget::shape.pole`) | `navigation_targets_take_their_pole_from_the_published_orientation` |
//! | sélection (`pick`) | `a_click_just_outside_the_polar_limb_misses_saturn_only_with_the_published_pole` |
//! | marqueurs (`is_occluded`) | `a_marker_beside_the_polar_limb_is_hidden_only_with_the_identity` |
//! | étiquette « non cartographié » (`largest_unmapped_zone`) | `the_unmapped_label_follows_the_published_pole` |
//! | ombres entre corps (`ShadowPlan`) | `the_shadow_plan_holds_the_published_pole` |
//!
//! Le rendu GPU lui-même (forme, anneaux, deux ombres, atmosphère, éclipse) est prouvé par `crates/render/tests/e12_3g_one_pole.rs`.

#![allow(clippy::disallowed_methods)] // crate hôte hors chemin déterministe (clippy.toml) : trigonométrie des vues

mod support;

use pandora_app::bridge::{ShapeTable, bridge};
use pandora_app::product_camera::nav_targets_with;
use pandora_app::unmapped::{ScreenView, largest_unmapped_zone};
use pandora_coords::glam::{DQuat, DVec3};
use pandora_coords::{CameraView, DEFAULT_FOV_Y_RAD, UniversePos};
use pandora_navigation::pick::pick;
use pandora_render::frame::RenderFrame;
use pandora_render::markers::{is_occluded, project_to_px};
use pandora_render::planet::body_textures::CoverageMask;
use pandora_render::shadows::{ShadowPlan, ShadowSources};
use pandora_render::{BodyDraw, MaterialKey};
use pandora_world::{FrameState, ObjectSample, World};
use support::Fixture;

/// 2026-07-01 12:00 TT.
const T_TDB_S: f64 = 836_179_200.0;
const VIEWPORT: [u32; 2] = [1920, 1080];

struct Scene {
    world: World,
    shapes: ShapeTable,
    real: FrameState,
    identity: FrameState,
}

fn scene() -> Scene {
    let fx = Fixture::load();
    let world = fx.world_at(false, T_TDB_S);
    let real = fx.frame_of(&world, T_TDB_S);
    let mut identity = real.clone();
    for o in &mut identity.objects {
        o.orientation = DQuat::IDENTITY;
    }
    let shapes = ShapeTable::from_data(&fx.data);
    Scene {
        world,
        shapes,
        real,
        identity,
    }
}

fn sample<'a>(frame: &'a FrameState, horizons_id: &str) -> &'a ObjectSample {
    frame
        .objects
        .iter()
        .find(|o| o.horizons_id.as_deref() == Some(horizons_id))
        .unwrap_or_else(|| panic!("{horizons_id} absent"))
}

fn draw<'a>(bodies: &'a [BodyDraw], frame: &FrameState, horizons_id: &str) -> &'a BodyDraw {
    let id = sample(frame, horizons_id).id;
    bodies
        .iter()
        .find(|b| b.key == id.0)
        .expect("corps dessiné")
}

fn pos_plus(base: UniversePos, offset: DVec3) -> UniversePos {
    base.try_add(offset).expect("position")
}

#[test]
fn the_bridge_hands_the_published_orientation_to_the_render() {
    let s = scene();
    let bridged = bridge(&s.real, &s.shapes);
    assert_eq!(bridged.bodies.len(), 26);
    for body in &bridged.bodies {
        let object = s
            .real
            .objects
            .iter()
            .find(|o| o.id.0 == body.key)
            .expect("objet");
        assert_eq!(
            body.orientation.to_array().map(f64::to_bits),
            object.orientation.to_array().map(f64::to_bits),
            "{:?}",
            object.horizons_id
        );
        assert_ne!(
            body.orientation,
            DQuat::IDENTITY,
            "{:?}",
            object.horizons_id
        );
    }
    // Saturne : son pôle n'est pas +Y ICRF (85,8 degrés d'écart au moins, `TOL-80` (d)).
    let saturn = draw(&bridged.bodies, &s.real, "699");
    assert!(
        (saturn.orientation * DVec3::Y)
            .angle_between(DVec3::Y)
            .to_degrees()
            > 85.0
    );
}

#[test]
fn navigation_targets_take_their_pole_from_the_published_orientation() {
    let s = scene();
    for scale in [1.0, 20.0] {
        let (targets, _) = nav_targets_with(&s.real, scale, &s.shapes);
        let (identity_targets, _) = nav_targets_with(&s.identity, scale, &s.shapes);
        let mut shaped = 0;
        for (target, identity) in targets.iter().zip(&identity_targets) {
            let Some(shape) = target.shape else { continue };
            let object = s.real.objects.iter().find(|o| o.id == target.id).unwrap();
            let published = object.orientation * DVec3::Y;
            assert_eq!(shape.pole, published, "{:?} x{scale}", object.horizons_id);
            // Le pôle du zonal (collision, `World::zonal_pole`) : le même vecteur.
            let zonal = DVec3::from_array(
                s.world
                    .zonal_pole(target.id, T_TDB_S)
                    .expect("pôle")
                    .expect("corps aplati"),
            );
            assert!(shape.pole.angle_between(zonal) <= 1.0e-12);
            // Contrôle négatif : avec l'identité, le pôle serait +Y ICRF.
            assert_eq!(identity.shape.expect("forme").pole, DVec3::Y);
            shaped += 1;
        }
        assert_eq!(
            shaped, 7,
            "Mercure, Terre, Mars, Jupiter, Saturne, Uranus, Neptune"
        );
    }
}

/// Caméra à `distance_m` de Saturne dans la direction `towards` (unitaire), regardant son centre.
fn camera_on(saturn: &BodyDraw, towards: DVec3, distance_m: f64, up_hint: DVec3) -> CameraView {
    let position = pos_plus(saturn.position, towards * distance_m);
    let forward = UniversePos::delta_m(position, saturn.position).normalize();
    CameraView::looking_along(position, forward, up_hint, DEFAULT_FOV_Y_RAD)
}

/// Géométrie commune : Saturne vue par le travers du pôle (`v` perpendiculaire au pôle publié), point `rho_m` au-dessus du centre
/// selon ce pôle, entre le demi-axe polaire et le demi-axe équatorial.
struct Limb {
    saturn: BodyDraw,
    view: CameraView,
    point_on_limb: UniversePos,
    point_behind: UniversePos,
}

fn limb(s: &Scene) -> Limb {
    let bridged = bridge(&s.real, &s.shapes);
    let saturn = draw(&bridged.bodies, &s.real, "699").clone();
    let pole = saturn.orientation * DVec3::Y;
    let across = pole.cross(DVec3::X).normalize();
    let view = camera_on(&saturn, across, 7.0e8, DVec3::Z);
    // Demi-axes de pck00011 : 60 268 et 54 364 km.
    let rho = 0.5 * (60_268.0e3 + 54_364.0e3);
    Limb {
        point_on_limb: pos_plus(saturn.position, pole * rho),
        // Derrière Saturne (2e8 m), décalé selon le pôle de sorte que le segment depuis la caméra (à 7e8 m) passe à `rho` du centre.
        point_behind: pos_plus(saturn.position, pole * (rho * 9.0 / 7.0) - across * 2.0e8),
        saturn,
        view,
    }
}

#[test]
fn a_click_just_outside_the_polar_limb_misses_saturn_only_with_the_published_pole() {
    let s = scene();
    let l = limb(&s);
    let saturn = sample(&s.real, "699").id;
    let click = project_to_px(&l.view, l.point_on_limb, VIEWPORT).expect("devant la caméra");
    let (targets, _) = nav_targets_with(&s.real, 1.0, &s.shapes);
    let (identity_targets, _) = nav_targets_with(&s.identity, 1.0, &s.shapes);
    let center = project_to_px(&l.view, l.saturn.position, VIEWPORT).expect("centre");
    let radius_px = f64::from((click[0] - center[0]).hypot(click[1] - center[1]));
    assert!(radius_px > 40.0, "disque résolu : {radius_px} px");
    assert_ne!(
        pick(&l.view, VIEWPORT, click, &targets),
        Some(saturn),
        "le clic est hors de l'ellipsoïde du pôle publié"
    );
    // Avec l'identité, le demi-axe équatorial passerait par ce point : Saturne serait sélectionnée.
    assert_eq!(
        pick(&l.view, VIEWPORT, click, &identity_targets),
        Some(saturn)
    );
    // Au centre du disque, la sélection tient dans les deux cas.
    assert_eq!(pick(&l.view, VIEWPORT, center, &targets), Some(saturn));
}

#[test]
fn a_marker_beside_the_polar_limb_is_hidden_only_with_the_identity() {
    let s = scene();
    let l = limb(&s);
    let real = bridge(&s.real, &s.shapes).bodies;
    let identity = bridge(&s.identity, &s.shapes).bodies;
    assert!(
        !is_occluded(&l.view, l.point_behind, &real, 1.0),
        "le segment passe hors de l'ellipsoïde du pôle publié"
    );
    assert!(
        is_occluded(&l.view, l.point_behind, &identity, 1.0),
        "contrôle négatif : l'identité mettrait le point derrière le disque"
    );
}

const COLS: u32 = 128;
const ROWS: u32 = 64;

/// Masque dont la calotte de demi-angle `half_angle_rad` autour de +Y (pôle nord du repère du corps) n'est pas cartographiée.
fn north_cap_mask(half_angle_rad: f64) -> CoverageMask {
    let mapped = (0..ROWS)
        .flat_map(|r| (0..COLS).map(move |c| (c, r)))
        .map(|(_, r)| {
            let lat = (0.5 - (f64::from(r) + 0.5) / f64::from(ROWS)) * std::f64::consts::PI;
            lat < std::f64::consts::FRAC_PI_2 - half_angle_rad
        })
        .collect();
    CoverageMask::new(COLS, ROWS, mapped).expect("masque")
}

#[test]
fn the_unmapped_label_follows_the_published_pole() {
    let s = scene();
    let bridged = bridge(&s.real, &s.shapes);
    let identity = bridge(&s.identity, &s.shapes).bodies;
    let saturn = draw(&bridged.bodies, &s.real, "699").clone();
    let saturn_identity = draw(&identity, &s.identity, "699").clone();
    let pole = saturn.orientation * DVec3::Y;
    // Caméra au-dessus du pôle nord publié, Soleil derrière la caméra : tout le visible est éclairé.
    let view = camera_on(&saturn, pole, 4.0e8, DVec3::X);
    let sun = pos_plus(saturn.position, pole * 1.0e12);
    let screen = ScreenView {
        camera: &view,
        viewport_px: VIEWPORT,
        scale: 1.0,
        sun: Some(sun),
    };
    let mask = north_cap_mask(25.0_f64.to_radians());
    let zone = largest_unmapped_zone(&screen, &saturn, std::slice::from_ref(&saturn), &mask, None)
        .expect("la calotte nord est visible au-dessus du pôle publié");
    // Calotte de 25 degrés vue d'au-dessus : sin^2(25 degrés) = 18 % du disque, ancre au centre de l'image, direction ~ +Y.
    assert!((0.12..0.25).contains(&zone.fraction), "{}", zone.fraction);
    assert!(zone.dir.y > 0.9, "{:?}", zone.dir);
    assert!(
        (zone.px[0] - 960.0).abs() < 60.0 && (zone.px[1] - 540.0).abs() < 60.0,
        "{:?}",
        zone.px
    );
    // Contrôle négatif : avec l'identité, +Y du corps est +Y ICRF, au limbe vu de cette caméra.
    let with_identity = largest_unmapped_zone(
        &screen,
        &saturn_identity,
        std::slice::from_ref(&saturn_identity),
        &mask,
        None,
    );
    assert!(
        with_identity.is_none_or(|z| z.fraction < 0.5 * zone.fraction),
        "{with_identity:?}"
    );
}

#[test]
fn the_shadow_plan_holds_the_published_pole() {
    let s = scene();
    for (frame, expect_published) in [(&s.real, true), (&s.identity, false)] {
        let mut bodies = bridge(frame, &s.shapes).bodies;
        let saturn = draw(&bodies, frame, "699").clone();
        let sun = sample(frame, "10").position;
        // Récepteur synthétique dans l'ombre de Saturne, 5e8 m derrière elle sur l'axe Soleil -> Saturne.
        let away = UniversePos::delta_m(sun, saturn.position).normalize();
        bodies.push(BodyDraw {
            key: 9_999,
            position: pos_plus(saturn.position, away * 5.0e8),
            radius_m: 1.5e6,
            orientation: DQuat::IDENTITY,
            material: MaterialKey("moon".to_owned()),
            shape: None,
            emission: None,
            tint: None,
        });
        let receiver = bodies.len() - 1;
        let render = RenderFrame {
            camera: CameraView::looking_along(UniversePos::ORIGIN, DVec3::X, DVec3::Z, 1.0),
            lights: &[pandora_render::LightSource::sun(sun)],
            bodies: &bodies,
            points: &[],
            markers: &[],
            radius_scale: 1.0,
            t_tdb_s: T_TDB_S,
            light_time: None,
        };
        let sources = ShadowSources { frame: &render };
        let mut plan = ShadowPlan::default();
        plan.build(&sources);
        let (set, _) = plan.set_for(&sources, receiver, DQuat::IDENTITY, None);
        assert!(set.count() >= 1, "Saturne occulte le récepteur");
        let saturn_slot = (0..set.count())
            .find(|&i| set.pole[i][3] < 1.0)
            .expect("l'occultant aplati");
        let pole = DVec3::new(
            f64::from(set.pole[saturn_slot][0]),
            f64::from(set.pole[saturn_slot][1]),
            f64::from(set.pole[saturn_slot][2]),
        );
        let published = saturn.orientation * DVec3::Y;
        assert!(
            pole.angle_between(published) < 1.0e-6,
            "{pole:?} {published:?}"
        );
        assert_eq!(expect_published, published.angle_between(DVec3::Y) > 1.0);
    }
}
