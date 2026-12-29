//! Lot A3r d'E2.2a (CA-236, D186) : un astre rompu est dessiné comme un amas, corps gris et mat, et plus du tout comme avant.
//! Chaîne réelle : `disruption` -> monde -> pont -> rendu (et caméra).

#![allow(clippy::disallowed_methods)]

mod support;

use pandora_app::bridge::{Bridged, ShapeTable, bridge, markers, radius_scale};
use pandora_app::product_camera::nav_targets_with;
use pandora_coords::glam::DVec3;
use pandora_coords::{CameraView, UniversePos};
use pandora_events::EventKind;
use pandora_model::{EventId, ObjectId};
use pandora_render::{BodyDraw, MaterialKey};
use pandora_ui::ScaleMode;
use pandora_world::World;
use support::{EARTH, Fixture, MOON, SUN};

const DEBRIS_MATERIAL: &str = "debris_cluster";

fn saturn(fx: &Fixture) -> ObjectId {
    fx.data
        .bodies
        .iter()
        .find(|b| b.horizons_id == "699")
        .expect("Saturne")
        .id
}

fn submit(world: &mut World, kind: &str, payload: serde_json::Value) -> EventId {
    let at = world.time_tdb_s();
    let id = world
        .submit(EventKind(kind.to_owned()), at, payload)
        .expect(kind);
    world.advance_to(at + 60.0).expect("avance");
    id
}

fn destroy(world: &mut World, id: ObjectId) -> EventId {
    submit(
        world,
        "disruption",
        serde_json::json!({ "object": id.0, "cause": "destroy" }),
    )
}

/// Planète créée à surface générée ; rend son identifiant.
fn create_planet(world: &mut World) -> ObjectId {
    submit(
        world,
        "create-body",
        serde_json::json!({
            "object": 0, "region": 0, "name": "Roc", "body": "planet", "mass_kg": 5.9722e24,
            "ice_fraction": 0.02, "gas_fraction": 0.0, "surface_seed": 11,
            "trajectory": { "frame": "orbital", "center": { "body": SUN.0 }, "plane": "ecliptic_j2000",
                "elements": { "semi_major_axis_m": 1.3 * 149_597_870_700.0_f64, "eccentricity": 0.0,
                    "inclination_rad": 0.0, "ascending_node_rad": 0.0, "arg_periapsis_rad": 0.0,
                    "mean_anomaly_rad": 1.0 } }
        }),
    );
    world
        .objects()
        .iter()
        .find(|o| o.name == "Roc")
        .expect("Roc")
        .id
}

fn drawn(fx: &Fixture, world: &World) -> Bridged {
    let frame = fx.frame_of(world, world.time_tdb_s());
    bridge(&frame, &ShapeTable::from_data(&fx.data))
}

fn body(b: &Bridged, id: ObjectId) -> &BodyDraw {
    b.bodies
        .iter()
        .find(|x| x.key == id.0)
        .expect("corps dessiné")
}

/// Tout ce qui choisit l'aspect d'un corps (la position, elle, suit la dynamique).
fn aspect(b: &Bridged, id: ObjectId) -> String {
    let d = body(b, id);
    let surface = b
        .surfaces
        .iter()
        .find(|s| s.key == id.0)
        .map(|s| (s.generator.clone(), s.params()));
    format!(
        "{:?} {:?} {:?} {:?} {:?} {surface:?}",
        d.material, d.shape, d.tint, d.emission, d.radius_m
    )
}

fn assert_cluster(b: &Bridged, id: ObjectId, what: &str) {
    let d = body(b, id);
    assert_eq!(
        d.material,
        MaterialKey(DEBRIS_MATERIAL.to_owned()),
        "{what}"
    );
    assert!(d.shape.is_none(), "{what} : sphère");
    assert!(d.emission.is_none(), "{what}");
    let [r, g, bl] = d.tint.expect("gris").reflectance();
    assert!(
        (r - g).abs() < 1e-6 && (g - bl).abs() < 1e-6,
        "{what} : gris neutre, lu {r} {g} {bl}"
    );
    assert!(b.surfaces.iter().all(|s| s.key != id.0), "{what} : surface");
}

#[test]
fn a_destroyed_real_planet_a_moon_and_a_created_planet_are_grey_spheres() {
    let fx = Fixture::load();
    let mut world = fx.world(false);
    let roc = create_planet(&mut world);
    let before = drawn(&fx, &world);
    assert!(body(&before, EARTH).shape.is_some(), "Terre aplatie avant");
    assert!(before.surfaces.iter().any(|s| s.key == roc.0));
    let targets = [
        (EARTH, "Terre"),
        (saturn(&fx), "Saturne"),
        (MOON, "Lune"),
        (roc, "planète créée"),
    ];
    for (id, _) in targets {
        destroy(&mut world, id);
    }
    let after = drawn(&fx, &world);
    let greys: Vec<_> = targets
        .iter()
        .map(|&(id, what)| {
            assert_cluster(&after, id, what);
            body(&after, id).tint
        })
        .collect();
    assert!(greys.windows(2).all(|w| w[0] == w[1]), "un seul gris");
}

#[test]
fn cancelling_or_going_back_before_the_breakup_gives_the_old_aspect_back() {
    let fx = Fixture::load();
    let mut world = fx.world(false);
    let roc = create_planet(&mut world);
    let t_before = world.time_tdb_s();
    for id in [EARTH, saturn(&fx), MOON, roc] {
        let before = aspect(&drawn(&fx, &world), id);
        let event = destroy(&mut world, id);
        assert_ne!(aspect(&drawn(&fx, &world), id), before);
        world.cancel(event).expect("annulation");
        assert_eq!(aspect(&drawn(&fx, &world), id), before, "annulation");
    }
    let before = aspect(&drawn(&fx, &world), roc);
    destroy(&mut world, roc);
    world.rewind_to(t_before).expect("retour");
    assert_eq!(aspect(&drawn(&fx, &world), roc), before, "retour arrière");
}

/// La caméra (altitude, sélection, occultation) voit la même sphère que le rendu.
#[test]
fn the_camera_sees_a_sphere_too() {
    let fx = Fixture::load();
    let mut world = fx.world(false);
    let id = saturn(&fx);
    let shapes = ShapeTable::from_data(&fx.data);
    let target = |world: &World| {
        let frame = fx.frame_of(world, world.time_tdb_s());
        nav_targets_with(&frame, 1.0, &shapes)
            .0
            .into_iter()
            .find(|t| t.id == id)
            .expect("cible")
    };
    assert!(target(&world).shape.is_some());
    destroy(&mut world, id);
    let cluster = target(&world);
    assert!(cluster.shape.is_none());
    assert!((cluster.min_altitude_m / (0.1 * cluster.radius_m) - 1.0).abs() < 1e-12);
}

/// EF-11 : sous 2 px, l'amas garde son marqueur, sélectionnable (`MarkerSource` porte son identifiant).
#[test]
fn a_far_cluster_keeps_its_marker() {
    let fx = Fixture::load();
    let mut world = fx.world(false);
    destroy(&mut world, MOON);
    let b = drawn(&fx, &world);
    let moon = *b
        .marker_sources
        .iter()
        .find(|m| m.id == MOON)
        .expect("candidat au marqueur");
    let from = UniversePos::delta_m(UniversePos::ORIGIN, moon.position) + DVec3::X * 1.0e10;
    let camera = CameraView::looking_along(
        UniversePos::try_from_meters(from).expect("finie"),
        DVec3::NEG_X,
        DVec3::Z,
        std::f64::consts::FRAC_PI_3,
    );
    let marks = markers(
        &camera,
        [1920, 1080],
        radius_scale(ScaleMode::Real),
        &[moon],
        Some(MOON),
    );
    assert_eq!(marks.len(), 1);
    assert!(marks[0].selected);
}
