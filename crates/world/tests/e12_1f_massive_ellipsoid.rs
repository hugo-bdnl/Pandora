//! Lot 1f d'E1.2, passe 3, point 2 : contact MASSIF-MASSIF sur l'ellipsoïde de la planète aplatie (EF-04 (4), D104, EF-24 ;
//! lunes-et-aplatissement.md § 10).
//!
//! Un astéroïde massif (2e16 kg, au-dessus du seuil de 1e16 kg) visé (`frame: aimed`) sur Saturne, au pôle puis à l'équateur. Le
//! tir est accepté (il était refusé tant que le contact massif-massif était sphérique, au rayon moyen) : le système de Saturne se
//! dissout à l'intrusion de l'astéroïde dans sa sphère de Hill (ADR-0029 § 4), Saturne est alors un corps du global et le
//! contact a lieu sur son ellipsoïde (`pck00011`, 60 268 / 54 364 km). Contrôles :
//! - `TOL-24` : `|t_c - t_i| <= 10 s` ;
//! - `TOL-78` (a) : `|(x^2 + y^2)/a^2 + z^2/c^2 - 1| <= 1e-9` au contact, projectile de rayon négligeable (1 mm), position lue un
//!   ulp de `t` avant l'instant de l'impact (le projectile est absorbé à `t_c`) ;
//! - la sphère de rayon moyen n'est pas la surface : l'écart au pôle (3 868 km, 64 s à 60 km/s) est tenu.
//!
//! | Test | Contrôle |
//! |---|---|
//! | `a_massive_asteroid_aimed_at_the_pole_of_saturn_touches_the_ellipsoid` | pôle : `TOL-24`, `TOL-78` (a) |
//! | `a_massive_asteroid_aimed_at_the_equator_of_saturn_touches_the_ellipsoid` | équateur : `TOL-24`, `TOL-78` (a) |
//! | `the_massive_impact_is_deterministic_and_replays` | 1, 2 et 6 fils ; retours arrière, rechargement, annulation |

mod e12_1d_common;

use e12_1d_common::{T0_TDB_S, product_world, real};
use pandora_events::{EventKind, EventOrigin};
use pandora_model::ObjectId;
use pandora_model::galactic::solar_system_origin;
use pandora_scenario::Settings;
use pandora_sim::constants::DAY_S;
use pandora_sim::ellipsoid::Ellipsoid;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::solar_systems::systems_context;
use pandora_world::{EventStatus, GameMeta, SolarBuild, World, WorldConfig};
use serde_json::json;
use std::sync::Arc;

/// `TOL-24` : `|t_c - t_i|`, s.
const TOL_24_S: f64 = 10.0;
/// `TOL-78` (a) : `|implicite - 1|` au contact.
const TOL_78_A: f64 = 1.0e-9;
const OBJECT_PLACEHOLDER: u64 = 1 << 32;
const SATURN: ObjectId = ObjectId(7);
/// Masse de l'astéroïde (au-dessus du seuil massif de 1e16 kg) et rayon (négligeable : critère de `TOL-78` (a)).
const ASTEROID_MASS_KG: f64 = 2.0e16;
const ASTEROID_RADIUS_M: f64 = 1.0e-3;
const SPEED_M_PER_S: f64 = 60_000.0;

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

fn saturn_shape() -> (Ellipsoid, pandora_sim::IauPole) {
    let (_, ds) = real();
    let context = systems_context(&ds).expect("contexte").expect("systèmes");
    let def = context
        .defs
        .iter()
        .find(|d| d.planet == SATURN)
        .expect("système de Saturne");
    let (a, c) = def.equatorial_polar_m.expect("ellipsoïde de Saturne");
    assert_eq!((a, c), (60_268.0e3, 54_364.0e3), "pck00011");
    (Ellipsoid::new(a, c).expect("ellipsoïde"), def.pole.clone())
}

fn unit(v: [f64; 3]) -> [f64; 3] {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    v.map(|c| c / n)
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn hash_hex(world: &World) -> String {
    world
        .state_hash()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn events(world: &World, kind: &str) -> Vec<(f64, serde_json::Value)> {
    world
        .event_log()
        .iter()
        .filter(|e| e.origin == EventOrigin::Simulation && e.kind.0 == kind)
        .map(|e| (e.epoch_tdb_s, e.payload.clone()))
        .collect()
}

fn pole_arrival(pole: [f64; 3]) -> [f64; 3] {
    pole.map(|c| -c)
}

fn equator_arrival(pole: [f64; 3]) -> [f64; 3] {
    unit(cross(pole, [1.0, 0.0, 0.0])).map(|c| -c)
}

/// Monde à `threads` fils où l'astéroïde est tiré à `t_e = t(5)` pour toucher Saturne à `t_i = t_e + 3 j` ; rend le monde et
/// l'événement saisi (le monde n'est pas avancé).
fn shot(threads: usize, arrival: &dyn Fn([f64; 3]) -> [f64; 3]) -> (World, pandora_model::EventId) {
    let (_, pole_model) = saturn_shape();
    let (t_e, t_i) = (t(5.0), t(5.0) + 3.0 * DAY_S);
    let payload = json!({
        "object": OBJECT_PLACEHOLDER, "kind": "asteroid", "name": "Astéroïde", "region": 0,
        "mass_kg": ASTEROID_MASS_KG, "radius_m": ASTEROID_RADIUS_M,
        "trajectory": { "frame": "aimed", "target": SATURN.0, "impact_epoch_tdb_s": t_i,
            "impact_speed_m_per_s": SPEED_M_PER_S, "arrival_direction": arrival(pole_model.direction_at(t_i)),
            "impact_parameter": 0.0, "azimuth_rad": 0.0 },
    });
    let mut world = product_world(true, false, threads);
    let spawn = world
        .submit(EventKind("spawn-body".to_owned()), t_e, payload)
        .expect("saisie du tir");
    (world, spawn)
}

/// `(t_c - t_i, |implicite - 1|)` d'un tir d'arrivée `arrival`.
fn measure(arrival: &dyn Fn([f64; 3]) -> [f64; 3]) -> (f64, f64) {
    let (ellipsoid, pole_model) = saturn_shape();
    let (t_e, t_i) = (t(5.0), t(5.0) + 3.0 * DAY_S);
    let (mut world, spawn) = shot(2, arrival);
    world.advance_to(t_i + 3600.0).expect("avance");
    assert_eq!(world.event_status(spawn), Some(EventStatus::Applied));
    let impacts = events(&world, "impact");
    assert_eq!(impacts.len(), 1, "{impacts:?}");
    let (t_c, payload) = &impacts[0];
    assert_eq!(payload["target"], json!(SATURN.0), "Saturne survit");
    let projectile = ObjectId(payload["projectile"].as_u64().expect("projectile"));
    assert!(
        !events(&world, "dissolve-subsystem").is_empty(),
        "l'astéroïde massif dissout le système de Saturne avant le contact"
    );
    // Position au contact : un ulp de `t` avant `t_c`, dans un monde rejoué jusque-là.
    let before = t_c.next_down();
    world.rewind_to(t_e + 1.0).expect("retour");
    world
        .advance_to(before)
        .expect("avance jusqu'avant le contact");
    let (p, s) = (
        world
            .local_state_of(projectile, before)
            .expect("projectile"),
        world.local_state_of(SATURN, before).expect("Saturne"),
    );
    let rel: [f64; 3] = std::array::from_fn(|c| p.position_m[c] - s.position_m[c]);
    let (rho, z) = Ellipsoid::meridian_coordinates(rel, pole_model.direction_at(before));
    ((t_c - t_i), (ellipsoid.implicit([rho, 0.0, z]) - 1.0).abs())
}

#[test]
fn a_massive_asteroid_aimed_at_the_pole_of_saturn_touches_the_ellipsoid() {
    let (dt, implicit) = measure(&pole_arrival);
    println!(
        "CA-113 astéroïde massif, pôle : t_c - t_i = {dt:.6} s (TOL-24 = {TOL_24_S} s), |implicite - 1| = {implicit:e} (TOL-78 (a) = {TOL_78_A:e})"
    );
    assert!(dt.abs() <= TOL_24_S, "TOL-24 : {dt} s");
    assert!(implicit <= TOL_78_A, "TOL-78 (a) : {implicit:e}");
}

#[test]
fn a_massive_asteroid_aimed_at_the_equator_of_saturn_touches_the_ellipsoid() {
    let (dt, implicit) = measure(&equator_arrival);
    println!(
        "CA-113 astéroïde massif, équateur : t_c - t_i = {dt:.6} s (TOL-24 = {TOL_24_S} s), |implicite - 1| = {implicit:e} (TOL-78 (a) = {TOL_78_A:e})"
    );
    assert!(dt.abs() <= TOL_24_S, "TOL-24 : {dt} s");
    assert!(implicit <= TOL_78_A, "TOL-78 (a) : {implicit:e}");
}

fn reload(world: &World, threads: usize) -> World {
    let (root, ds) = real();
    let build = SolarBuild {
        root: &root,
        ds: &ds,
        test_masses: None,
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads,
        },
    };
    let meta = GameMeta {
        app_version: "0.0.0-test".to_owned(),
        build_id: "test-build".to_owned(),
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 86_400.0,
            paused: true,
        },
        view: None,
    };
    let file = world.to_game(&meta).expect("partie");
    let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
    World::from_game(registries, &build, &file, &[])
        .expect("chargement")
        .0
}

#[test]
fn the_massive_impact_is_deterministic_and_replays() {
    let end = t(5.0) + 3.0 * DAY_S + 3600.0;
    let mut runs = Vec::new();
    for threads in [1, 2, 6] {
        let (mut world, _) = shot(threads, &pole_arrival);
        world.advance_to(end).expect("avance");
        let impacts = events(&world, "impact");
        assert_eq!(impacts.len(), 1, "{threads} fils");
        runs.push((hash_hex(&world), impacts[0].0.to_bits()));
    }
    assert_eq!(runs[0], runs[1], "1 fil contre 2");
    assert_eq!(runs[0], runs[2], "1 fil contre 6");

    let (mut world, spawn) = shot(2, &pole_arrival);
    world.advance_to(end).expect("avance");
    let direct = hash_hex(&world);
    let t_c = events(&world, "impact")[0].0;
    let t_d = events(&world, "dissolve-subsystem")[0].0;
    let loaded = reload(&world, 2);
    assert_eq!(hash_hex(&loaded), direct, "rechargement");
    for back in [
        t(4.0),
        t(5.0) + 1.0,
        t_d.next_down(),
        t_d,
        t_c.next_down(),
        t_c,
        t_c + 600.0,
    ] {
        world.rewind_to(back).expect("retour");
        world.advance_to(end).expect("rejeu");
        assert_eq!(hash_hex(&world), direct, "retour à {} s", back - T0_TDB_S);
        assert_eq!(events(&world, "impact").len(), 1);
    }
    world.cancel(spawn).expect("annulation");
    world.advance_to(end).expect("avance après l'annulation");
    let mut fresh = product_world(true, false, 2);
    fresh.advance_to(end).expect("avance");
    assert_eq!(hash_hex(&world), hash_hex(&fresh), "annulation");
    assert!(events(&world, "impact").is_empty());
}
