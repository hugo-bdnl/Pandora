//! Lot 1f d'E1.2, CA-113 : collision d'un impacteur sur la planète APLATIE (EF-04 (4), D104 ; lunes-et-aplatissement.md § 10).
//!
//! Un météore visé (`frame: aimed`) sur Saturne, au pôle puis à l'équateur : le contact a lieu sur l'ELLIPSOÏDE (`pck00011`,
//! 60 268 / 54 364 km), pas sur la sphère de rayon moyen. Contrôles :
//! - `TOL-24` : `|t_c - t_i| <= 10 s` ;
//! - `TOL-78` (a) : `|(x^2 + y^2)/a^2 + z^2/c^2 - 1| <= 1e-9` au contact, pour un projectile de rayon négligeable (1 mm) ; la
//!   position au contact est lue un ulp de `t` avant l'instant de l'impact (le projectile est absorbé à `t_c`) ;
//! - `TOL-78` (b) : la distance point-ellipsoïde est contrôlée contre une précision étendue dans `pandora-sim`
//!   (`e12_1f_ellipsoid.rs`) ;
//! - un projectile MASSIF visant une planète aplatie est accepté (passe 3 : son contact massif-massif est sur l'ellipsoïde, voir
//!   `e12_1f_massive_ellipsoid.rs` ; il était refusé tant que ce contact restait sphérique).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `an_impactor_aimed_at_the_pole_of_saturn_touches_the_ellipsoid` | pôle : `TOL-24`, `TOL-78` (a) |
//! | `an_impactor_aimed_at_the_equator_of_saturn_touches_the_ellipsoid` | équateur : `TOL-24`, `TOL-78` (a) |
//! | `a_massive_projectile_aimed_at_an_oblate_planet_is_accepted` | tir massif accepté : impact sur Saturne au pôle |

mod e12_1d_common;

use e12_1d_common::{T0_TDB_S, product_world, real};
use pandora_events::{EventKind, EventOrigin};
use pandora_model::ObjectId;
use pandora_sim::constants::DAY_S;
use pandora_sim::ellipsoid::Ellipsoid;
use pandora_world::solar_systems::systems_context;
use pandora_world::{EventStatus, World};
use serde_json::json;

/// `TOL-24` : `|t_c - t_i|`, s.
const TOL_24_S: f64 = 10.0;
/// `TOL-78` (a) : `|implicite - 1|` au contact.
const TOL_78_A: f64 = 1.0e-9;
const OBJECT_PLACEHOLDER: u64 = 1 << 32;
const SATURN: ObjectId = ObjectId(7);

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

fn advance_to(world: &mut World, t_s: f64) {
    world
        .advance_to(t_s)
        .expect("avance jusqu'avant le contact");
}

/// Tire un météore de rayon 1 mm sur Saturne avec la direction d'arrivée `arrival(pôle)` à `t_i = t_e + 3 j` ; rend l'écart
/// `t_c - t_i` et `|implicite - 1|` au contact.
fn shoot(arrival: impl Fn([f64; 3]) -> [f64; 3]) -> (f64, f64) {
    let (ellipsoid, pole_model) = saturn_shape();
    let (t_e, t_i) = (t(5.0), t(5.0) + 3.0 * DAY_S);
    let arrival_direction = arrival(pole_model.direction_at(t_i));
    let payload = json!({
        "object": OBJECT_PLACEHOLDER, "kind": "meteor", "name": "Tir", "region": 0,
        "mass_kg": 1.0e3, "radius_m": 1.0e-3,
        "trajectory": { "frame": "aimed", "target": SATURN.0, "impact_epoch_tdb_s": t_i,
            "impact_speed_m_per_s": 60_000.0, "arrival_direction": arrival_direction,
            "impact_parameter": 0.0, "azimuth_rad": 0.0 },
    });
    let mut world = product_world(true, false, 2);
    let spawn = world
        .submit(EventKind("spawn-body".to_owned()), t_e, payload)
        .expect("saisie du tir");
    world.advance_to(t_i + 3600.0).expect("avance");
    assert_eq!(world.event_status(spawn), Some(EventStatus::Applied));
    let impact = world
        .event_log()
        .iter()
        .find(|e| e.origin == EventOrigin::Simulation && e.kind.0 == "impact")
        .cloned()
        .expect("un impact");
    assert_eq!(impact.payload["target"], json!(SATURN.0), "Saturne touchée");
    let (t_c, projectile) = (
        impact.epoch_tdb_s,
        ObjectId(impact.payload["projectile"].as_u64().expect("projectile")),
    );
    // Position au contact : un ulp de `t` avant `t_c` (le projectile est absorbé en `t_c`), dans un monde rejoué jusque-là.
    let before = t_c.next_down();
    world.rewind_to(t_e + 1.0).expect("retour");
    advance_to(&mut world, before);
    let (p, s) = (
        world
            .local_state_of(projectile, before)
            .expect("projectile"),
        world.local_state_of(SATURN, before).expect("Saturne"),
    );
    let rel: [f64; 3] = std::array::from_fn(|c| p.position_m[c] - s.position_m[c]);
    let pole = pole_model.direction_at(before);
    let (rho, z) = Ellipsoid::meridian_coordinates(rel, pole);
    let implicit = ellipsoid.implicit([rho, 0.0, z]);
    (t_c - t_i, (implicit - 1.0).abs())
}

#[test]
fn an_impactor_aimed_at_the_pole_of_saturn_touches_the_ellipsoid() {
    // Arrivée le long de -pôle : le projectile descend sur le pôle nord.
    let (dt, implicit) = shoot(|pole| pole.map(|c| -c));
    println!(
        "CA-113 pôle : t_c - t_i = {dt:.6} s (TOL-24 = {TOL_24_S} s), |implicite - 1| = {implicit:e} (TOL-78 (a) = {TOL_78_A:e})"
    );
    assert!(dt.abs() <= TOL_24_S, "TOL-24 : {dt} s");
    assert!(implicit <= TOL_78_A, "TOL-78 (a) : {implicit:e}");
}

#[test]
fn an_impactor_aimed_at_the_equator_of_saturn_touches_the_ellipsoid() {
    // Arrivée radiale dans le plan équatorial : le projectile arrive sur l'équateur.
    let (dt, implicit) = shoot(|pole| {
        let e = unit(cross(pole, [1.0, 0.0, 0.0]));
        e.map(|c| -c)
    });
    println!(
        "CA-113 équateur : t_c - t_i = {dt:.6} s (TOL-24 = {TOL_24_S} s), |implicite - 1| = {implicit:e} (TOL-78 (a) = {TOL_78_A:e})"
    );
    assert!(dt.abs() <= TOL_24_S, "TOL-24 : {dt} s");
    assert!(implicit <= TOL_78_A, "TOL-78 (a) : {implicit:e}");
}

#[test]
fn a_massive_projectile_aimed_at_an_oblate_planet_is_accepted() {
    let t_i = t(5.0) + 3.0 * DAY_S;
    // 2e16 kg : corps massif (seuil 1e16 kg).
    let payload = json!({
        "object": OBJECT_PLACEHOLDER, "kind": "asteroid", "name": "Astéroïde", "region": 0,
        "mass_kg": 2.0e16, "radius_m": 1.0e4,
        "trajectory": { "frame": "aimed", "target": SATURN.0, "impact_epoch_tdb_s": t_i,
            "impact_speed_m_per_s": 60_000.0, "arrival_direction": [0.0, 0.0, -1.0],
            "impact_parameter": 0.0, "azimuth_rad": 0.0 },
    });
    let mut world = product_world(true, false, 1);
    let spawn = world
        .submit(EventKind("spawn-body".to_owned()), t(5.0), payload)
        .expect("saisie");
    world.advance_to(t_i + 3600.0).expect("avance");
    assert_eq!(world.event_status(spawn), Some(EventStatus::Applied));
    let impact = world
        .event_log()
        .iter()
        .find(|e| e.origin == EventOrigin::Simulation && e.kind.0 == "impact")
        .cloned()
        .expect("un impact");
    assert_eq!(impact.payload["target"], json!(SATURN.0), "Saturne touchée");
    assert!(
        (impact.epoch_tdb_s - t_i).abs() <= TOL_24_S,
        "TOL-24 : {} s",
        impact.epoch_tdb_s - t_i
    );
}
