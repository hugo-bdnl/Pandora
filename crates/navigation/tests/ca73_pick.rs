//! Lot U2b : sélection au clic (CA-73, CA-65, EF-10, EF-11), tests pk1 à pk7 du plan U2.
#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests projettent des disques
mod support;

use glam::DVec3;
use pandora_coords::{CameraView, UniversePos};
use pandora_model::Selection;
use pandora_model::galactic::solar_system_origin;
use pandora_navigation::pick::{MARKER_PICK_RADIUS_PX, pick};
use pandora_navigation::{CameraMode, NavInput, NavTarget};
use support::*;

/// Position (m) de la cible par rapport à l'origine du système solaire.
fn offset_of(t: &NavTarget) -> DVec3 {
    UniversePos::delta_m(solar_system_origin(), t.position)
}

/// Direction radiale (depuis le Soleil) du corps : perpendiculaire à sa vitesse sur l'orbite circulaire.
fn radial(t: &NavTarget) -> DVec3 {
    offset_of(t).normalize()
}

fn click_input(click: [f32; 2]) -> NavInput {
    NavInput {
        click_px: Some(click),
        ..neutral_input()
    }
}

/// Rayon apparent (px) d'un disque centré dans l'image.
fn disc_radius_px(view: &CameraView, t: &NavTarget) -> f64 {
    let d = distance_m(view, t);
    let tan_a = t.radius_m / (d * d - t.radius_m * t.radius_m).sqrt();
    0.5 * f64::from(VIEWPORT_PX[1]) * tan_a / (view.fov_y_rad * 0.5).tan()
}

fn earth_only(targets: &[NavTarget]) -> Vec<NavTarget> {
    targets.iter().copied().filter(|t| t.id == EARTH).collect()
}

/// Pixel à `(dx, dy)` du centre de l'écran.
fn click_at(dx: f64, dy: f64) -> [f32; 2] {
    [
        (f64::from(VIEWPORT_PX[0]) * 0.5 + dx) as f32,
        (f64::from(VIEWPORT_PX[1]) * 0.5 + dy) as f32,
    ]
}

#[test]
fn ca73_click_on_a_body_disc_selects_it() {
    let targets = Sky::solar_system().targets(0.0);
    let earth = target_of(&targets, EARTH);
    let view = camera_near(&earth, radial(&earth), 36.0e6).view();
    let r = disc_radius_px(&view, &earth);
    assert!(r > 100.0, "disque résolu attendu, rayon {r} px");
    let only = earth_only(&targets);
    let at = |dx, dy| pick(&view, VIEWPORT_PX, click_at(dx, dy), &only);
    assert_eq!(at(0.0, 0.0), Some(EARTH));
    assert_eq!(at(0.9 * r, 0.0), Some(EARTH));
    assert_eq!(at(0.0, -0.9 * r), Some(EARTH));
    assert_eq!(at(r + 2.0 * MARKER_PICK_RADIUS_PX, 0.0), None);
}

#[test]
fn ca65_click_on_a_marker_selects_the_body() {
    let targets = Sky::solar_system().targets(0.0);
    let saturn = target_of(&targets, SATURN);
    let view = camera_near(&saturn, -radial(&saturn), 9.0 * AU_M).view();
    assert!(
        2.0 * disc_radius_px(&view, &saturn) < 2.0,
        "corps sous 2 px attendu"
    );
    let at = |dx, dy| pick(&view, VIEWPORT_PX, click_at(dx, dy), &targets);
    assert_eq!(at(7.0, 0.0), Some(SATURN));
    assert_eq!(at(0.0, 7.0), Some(SATURN));
    assert_eq!(at(9.0, 0.0), None);
    assert_eq!(at(0.0, -9.0), None);
}

#[test]
fn ca73_the_nearest_disc_wins_when_discs_overlap() {
    let targets = Sky::solar_system().targets(0.0);
    let earth = target_of(&targets, EARTH);
    let moon = target_of(&targets, MOON);
    let axis = (offset_of(&moon) - offset_of(&earth)).normalize();
    // Caméra, Lune puis Terre alignées : la Lune masque le centre de la Terre.
    let view = camera_near(&earth, axis, 384_400.0e3 + 500.0e6).view();
    assert!(distance_m(&view, &moon) < distance_m(&view, &earth));
    let moon_r = disc_radius_px(&view, &moon);
    // Lune : disque de 3 px de rayon devant la Terre (6,7 px), plus grande à l'écran malgré la distance.
    let earth_r = disc_radius_px(&view, &earth);
    assert!(2.0 < 2.0 * moon_r && moon_r < earth_r);
    for order in [[earth, moon], [moon, earth]] {
        let at = |dx, dy| pick(&view, VIEWPORT_PX, click_at(dx, dy), &order);
        assert_eq!(at(0.0, 0.0), Some(MOON));
        // Hors du disque de la Lune, dans celui de la Terre (le disque prime sur la tolérance d'un marqueur).
        assert_eq!(at(0.5 * (moon_r + earth_r), 0.0), Some(EARTH));
    }
}

#[test]
fn ca73_click_on_empty_space_picks_nothing() {
    let targets = Sky::solar_system().targets(0.0);
    let earth = target_of(&targets, EARTH);
    let view = camera_near(&earth, radial(&earth), 36.0e6).view();
    let only = earth_only(&targets);
    for corner in [[5.0, 5.0], [1915.0, 5.0], [5.0, 1075.0], [1915.0, 1075.0]] {
        assert_eq!(pick(&view, VIEWPORT_PX, corner, &only), None);
    }
    assert_eq!(pick(&view, VIEWPORT_PX, [100.0, 100.0], &[]), None);
}

#[test]
fn bodies_behind_the_camera_are_never_picked() {
    let targets = Sky::solar_system().targets(0.0);
    let earth = target_of(&targets, EARTH);
    let only = earth_only(&targets);
    let v = camera_near(&earth, radial(&earth), 36.0e6).view();
    // Même position, orientation retournée : la Terre est derrière.
    let back = CameraView::looking_along(v.position, radial(&earth), ecliptic_north(), v.fov_y_rad);
    for dx in [0.0, 50.0, -300.0] {
        assert_eq!(pick(&back, VIEWPORT_PX, click_at(dx, 0.0), &only), None);
    }
}

#[test]
fn ca73_the_click_uses_the_image_shown() {
    let sky = Sky::solar_system();
    let t0 = sky.targets(0.0);
    let earth0 = target_of(&t0, EARTH);
    let rig = camera_near(&earth0, radial(&earth0), 36.0e6);
    // 1 an/s à 60 images/s : 1/60 an de mouvement de la Terre par image.
    let t1 = sky.targets(YEAR_S / 60.0);
    let (only0, only1) = (earth_only(&t0), earth_only(&t1));
    let (rig, _) = rig.update(&neutral_input(), &only0, &[], 1.0 / 60.0);
    assert_eq!(rig.mode(), CameraMode::Free);
    let shown = project_px(&rig.view(), earth0.position, VIEWPORT_PX).expect("devant");
    let click = [shown[0] as f32, shown[1] as f32];
    // Avec les cibles de l'image suivante, le clic manquerait la Terre.
    assert_eq!(pick(&rig.view(), VIEWPORT_PX, click, &only1), None);
    let (_, out) = rig.update(&click_input(click), &only1, &[], 1.0 / 60.0);
    assert_eq!(out.picked, Some(Selection::Object(EARTH)));
}

#[test]
fn a_click_during_a_flight_interrupts_it_and_selects() {
    let targets = Sky::solar_system().targets(0.0);
    let earth = target_of(&targets, EARTH);
    let rig = camera_near(&earth, radial(&earth), 36.0e6).fly_to(SATURN);
    let (rig, out) = rig.update(&neutral_input(), &targets, &[], 1.0 / 60.0);
    assert_eq!(out.picked, None);
    assert_eq!(rig.mode(), CameraMode::FlyTo { target: SATURN });
    let shown = project_px(&rig.view(), earth.position, VIEWPORT_PX).expect("devant");
    let click = [shown[0] as f32, shown[1] as f32];
    let (rig, out) = rig.update(&click_input(click), &targets, &[], 1.0 / 60.0);
    assert_eq!(rig.mode(), CameraMode::Free);
    assert_eq!(out.picked, Some(Selection::Object(EARTH)));
}

#[test]
fn invalid_click_or_viewport_never_panics() {
    let targets = Sky::solar_system().targets(0.0);
    let earth = target_of(&targets, EARTH);
    let rig = camera_near(&earth, radial(&earth), 36.0e6);
    let bad = [
        [f32::NAN, 10.0],
        [10.0, f32::NAN],
        [f32::INFINITY, 0.0],
        [f32::NEG_INFINITY, f32::INFINITY],
    ];
    for click in bad {
        assert_eq!(pick(&rig.view(), VIEWPORT_PX, click, &targets), None);
        let (_, out) = rig.update(&click_input(click), &targets, &[], 0.016);
        assert_eq!(out.picked, None);
    }
    for viewport in [[0, 0], [0, 1080], [1920, 0]] {
        assert_eq!(pick(&rig.view(), viewport, [0.0, 0.0], &targets), None);
        let input = NavInput {
            viewport_px: viewport,
            ..click_input([0.0, 0.0])
        };
        let (_, out) = rig.update(&input, &targets, &[], 0.016);
        assert_eq!(out.picked, None);
    }
    // Cible et vue invalides : aucune panique, aucune sélection.
    let mut broken = targets.clone();
    broken[0].radius_m = f64::NAN;
    broken[1].position.offset_m = DVec3::NAN;
    let _ = pick(&rig.view(), VIEWPORT_PX, [960.0, 540.0], &broken);
    let mut view = rig.view();
    view.fov_y_rad = f64::NAN;
    assert_eq!(pick(&view, VIEWPORT_PX, [960.0, 540.0], &targets), None);
}
