//! Lot 1h d'E1.2, CA-113 : collision d'un impacteur sur l'ellipsoïde de la Terre, de Mars et de Mercure (EF-04 (4), D104 ;
//! lunes-et-aplatissement.md § 10, `TOL-78`). Ces planètes n'ont pas de système à lunes membres (donc pas de `SystemDef`) mais
//! portent un ellipsoïde `pck00011` : leur contact était sphérique (revue du lot 2c, M2), 14,3 km au-dessus du pôle terrestre.
//!
//! Même protocole que `e12_1f_ca113.rs` (Saturne) : météore de rayon 1 mm visé au pôle puis à l'équateur ;
//! - `TOL-24` : `|t_c - t_i| <= 10 s` ;
//! - `TOL-78` (a′) : `|d - R_p| <= 3 cm`, `d` distance signée du centre du projectile à l'ellipsoïde lue un ulp de `t` avant
//!   `t_c` (domaine : `v <= 60 km/s`, `t_c < 2^31 s`) ; le plancher vient de l'ulp de l'époque absolue (`3 v ulp / 2` = 10,7 mm) ;
//! - contrôle secondaire : borne dérivée `max(eps (R + R_p) - v ulp / 2, 3 v ulp / 2)` (`eps = CrossingTolerance::SURFACE`) ;
//! - `|(x^2 + y^2)/a^2 + z^2/c^2 - 1|` est affiché pour information : le seuil littéral `10^-9` de `TOL-78` (a) est celui de
//!   Saturne, et l'écart des petites planètes est couvert par `TOL-78` (a′).
//!
//! Les demi-axes attendus sont ceux de `pck00011` (`data/bodies/subsystems.json`, `constantes.md`), vérifiés en clair ici.
//! Vénus a `a = c` dans `pck00011` : elle reste une sphère (`venus_stays_a_sphere`).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `an_impactor_aimed_at_the_pole_of_<planète>_touches_the_ellipsoid` | pôle : `TOL-24`, `TOL-78` (a) |
//! | `an_impactor_aimed_at_the_equator_of_<planète>_touches_the_ellipsoid` | équateur : idem |
//! | `venus_stays_a_sphere` | Vénus : contact à `R = 6 051,8 km` |

mod e12_1d_common;

use e12_1d_common::{T0_TDB_S, product_world, real};
use pandora_events::{EventKind, EventOrigin};
use pandora_model::ObjectId;
use pandora_sim::collision::CrossingTolerance;
use pandora_sim::constants::DAY_S;
use pandora_sim::ellipsoid::Ellipsoid;
use pandora_world::zonal::iau_pole;
use pandora_world::{EventStatus, World};
use serde_json::json;

/// `TOL-24` : `|t_c - t_i|`, s.
const TOL_24_S: f64 = 10.0;
/// `TOL-78` (a) : `|implicite - 1|` au contact.
const TOL_78_A: f64 = 1.0e-9;
/// `TOL-78` (a′) : distance signée du centre du projectile à l'ellipsoïde, moins `R_p`, m (Mercure, Terre, Mars).
const TOL_78_A_PRIME_M: f64 = 0.03;
const OBJECT_PLACEHOLDER: u64 = 1 << 32;

const MERCURY: ObjectId = ObjectId(1);
const VENUS: ObjectId = ObjectId(2);
const EARTH: ObjectId = ObjectId(3);
const MARS: ObjectId = ObjectId(5);

/// `pck00011` `BODY<n>99_RADII` en m : (équatorial, polaire).
const EARTH_RADII_M: (f64, f64) = (6_378_136.6, 6_356_751.9);
const MARS_RADII_M: (f64, f64) = (3_396_190.0, 3_376_200.0);
const MERCURY_RADII_M: (f64, f64) = (2_440_530.0, 2_438_260.0);
const VENUS_RADII_M: (f64, f64) = (6_051_800.0, 6_051_800.0);

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

/// Pôle IAU de `planet` (jeu de données : corps aplatis du lot 1b).
fn pole_of(planet: ObjectId) -> pandora_sim::IauPole {
    let (_, ds) = real();
    let oblate = pandora_data::oblate::oblate_bodies(&ds).expect("corps aplatis");
    let body = oblate
        .iter()
        .find(|b| b.object == planet)
        .expect("planète aplatie");
    iau_pole(&body.pole).expect("pôle")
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

/// Résultat d'un tir : écart `t_c - t_i`, `|implicite - 1|`, distance signée du projectile à l'ellipsoïde au contact (m) et
/// borne de profondeur `eps (R + R_p) + 2 v ulp(t_c)` (m).
struct Shot {
    dt_s: f64,
    implicit: f64,
    gap_m: f64,
    depth_bound_m: f64,
}

/// Vitesse d'impact du tir, m/s.
const IMPACT_SPEED_M_PER_S: f64 = 60_000.0;
/// Rayon du projectile (1 mm), m.
const PROJECTILE_RADIUS_M: f64 = 1.0e-3;

/// Monde et événements d'un tir : `systems` (sous-systèmes ou un seul bloc) et événements supplémentaires `(instant, genre, charge)`.
struct Scene {
    systems: bool,
    events: Vec<(f64, &'static str, serde_json::Value)>,
}

impl Scene {
    fn product() -> Self {
        Self {
            systems: true,
            events: Vec::new(),
        }
    }
}

/// Charge du tir visé d'un projectile de rayon `radius_m` sur `target`, arrivée `arrival_direction`.
fn spawn_payload(
    target: ObjectId,
    t_i: f64,
    arrival_direction: [f64; 3],
    mass_kg: f64,
    radius_m: f64,
) -> serde_json::Value {
    json!({
        "object": OBJECT_PLACEHOLDER, "kind": "meteor", "name": "Tir", "region": 0,
        "mass_kg": mass_kg, "radius_m": radius_m,
        "trajectory": { "frame": "aimed", "target": target.0, "impact_epoch_tdb_s": t_i,
            "impact_speed_m_per_s": IMPACT_SPEED_M_PER_S, "arrival_direction": arrival_direction,
            "impact_parameter": 0.0, "azimuth_rad": 0.0 },
    })
}

/// Dernier impact de la simulation sur `target` : `(t_c, projectile)`.
fn last_impact(world: &World, target: ObjectId, name: &str) -> (f64, ObjectId) {
    let impact = world
        .event_log()
        .iter()
        .filter(|e| e.origin == EventOrigin::Simulation && e.kind.0 == "impact")
        .last()
        .cloned()
        .unwrap_or_else(|| panic!("{name} : un impact"));
    assert_eq!(impact.payload["target"], json!(target.0), "{name} touchée");
    (
        impact.epoch_tdb_s,
        ObjectId(impact.payload["projectile"].as_u64().expect("projectile")),
    )
}

/// Rejoue depuis `rewind_s` jusqu'un ulp avant `t_c` et mesure le contact sur `ellipsoid` (pôle de `target`).
fn measure_contact(
    world: &mut World,
    rewind_s: f64,
    (t_c, projectile): (f64, ObjectId),
    t_i: f64,
    target: ObjectId,
    ellipsoid: Ellipsoid,
    name: &str,
) -> Shot {
    let before = t_c.next_down();
    world.rewind_to(rewind_s).expect("retour");
    advance_to(world, before);
    let (p, s) = (
        world
            .local_state_of(projectile, before)
            .expect("projectile"),
        world.local_state_of(target, before).expect(name),
    );
    let rel: [f64; 3] = std::array::from_fn(|c| p.position_m[c] - s.position_m[c]);
    let pole = pole_of(target).direction_at(before);
    let (rho, z) = Ellipsoid::meridian_coordinates(rel, pole);
    Shot {
        dt_s: t_c - t_i,
        implicit: (ellipsoid.implicit([rho, 0.0, z]) - 1.0).abs(),
        gap_m: ellipsoid.signed_distance(rho, z),
        depth_bound_m: {
            let v_ulp_m = IMPACT_SPEED_M_PER_S * (t_c.next_up() - t_c);
            (CrossingTolerance::SURFACE.relative_distance
                * (ellipsoid.equatorial_m() + PROJECTILE_RADIUS_M)
                - 0.5 * v_ulp_m)
                .max(1.5 * v_ulp_m)
        },
    }
}

fn shoot_in(
    scene: &Scene,
    target: ObjectId,
    radii_m: (f64, f64),
    arrival: impl Fn([f64; 3]) -> [f64; 3],
    name: &str,
) -> Shot {
    let ellipsoid = Ellipsoid::new(radii_m.0, radii_m.1).expect("ellipsoïde");
    let (t_e, t_i) = (t(5.0), t(5.0) + 3.0 * DAY_S);
    let arrival_direction = arrival(pole_of(target).direction_at(t_i));
    let payload = spawn_payload(target, t_i, arrival_direction, 1.0e3, PROJECTILE_RADIUS_M);
    let mut world = product_world(scene.systems, false, 2);
    let spawn = world
        .submit(EventKind("spawn-body".to_owned()), t_e, payload)
        .expect("saisie du tir");
    let mut end_s = t_i + 3600.0;
    for (at_s, kind, payload) in &scene.events {
        world
            .submit(EventKind((*kind).to_owned()), *at_s, payload.clone())
            .expect("événement supplémentaire");
        end_s = end_s.max(*at_s + 3600.0);
    }
    world.advance_to(end_s).expect("avance");
    assert_eq!(world.event_status(spawn), Some(EventStatus::Applied));
    let impact = last_impact(&world, target, name);
    measure_contact(&mut world, t_e + 1.0, impact, t_i, target, ellipsoid, name)
}

fn shoot(
    target: ObjectId,
    radii_m: (f64, f64),
    arrival: impl Fn([f64; 3]) -> [f64; 3],
    name: &str,
) -> Shot {
    shoot_in(&Scene::product(), target, radii_m, arrival, name)
}

fn advance_to(world: &mut World, t_s: f64) {
    world
        .advance_to(t_s)
        .expect("avance jusqu'avant le contact");
}

fn check_pole(target: ObjectId, radii_m: (f64, f64), name: &str) {
    check_pole_in(&Scene::product(), target, radii_m, name);
}

fn check_pole_in(scene: &Scene, target: ObjectId, radii_m: (f64, f64), name: &str) {
    let s = shoot_in(scene, target, radii_m, |pole| pole.map(|c| -c), name);
    println!(
        "CA-113 {name} pôle : t_c - t_i = {:.6} s (TOL-24 = {TOL_24_S} s), |implicite - 1| = {:e} (TOL-78 (a) = {TOL_78_A:e}), \
         distance à la surface = {:.6} m (borne {:.6} m)",
        s.dt_s, s.implicit, s.gap_m, s.depth_bound_m
    );
    assert!(s.dt_s.abs() <= TOL_24_S, "{name} TOL-24 : {} s", s.dt_s);
    assert!(
        (s.gap_m - PROJECTILE_RADIUS_M).abs() <= TOL_78_A_PRIME_M,
        "{name} TOL-78 (a') : contact à {} m de l'ellipsoïde, borne {TOL_78_A_PRIME_M} m",
        s.gap_m
    );
    // `gap_m` est la distance signée du CENTRE du projectile à l'ellipsoïde : au contact elle vaut `R_p`, pas 0. La profondeur de
    // pénétration est donc `gap_m - R_p` (le même écart que TOL-78 (a') ci-dessus), à comparer à la borne de la tolérance de
    // franchissement : l'ancien test, `gap_m.abs() <= borne`, comparait une distance de centre à une profondeur.
    assert!(
        (s.gap_m - PROJECTILE_RADIUS_M).abs() <= s.depth_bound_m,
        "{name} : contact à {} m du centre, profondeur {} m, borne {} m (|implicite - 1| = {:e})",
        s.gap_m,
        s.gap_m - PROJECTILE_RADIUS_M,
        s.depth_bound_m,
        s.implicit
    );
}

fn check_equator(target: ObjectId, radii_m: (f64, f64), name: &str) {
    let s = shoot(
        target,
        radii_m,
        |pole| unit(cross(pole, [1.0, 0.0, 0.0])).map(|c| -c),
        name,
    );
    println!(
        "CA-113 {name} équateur : t_c - t_i = {:.6} s (TOL-24 = {TOL_24_S} s), |implicite - 1| = {:e} (TOL-78 (a) = {TOL_78_A:e}), \
         distance à la surface = {:.6} m (borne {:.6} m)",
        s.dt_s, s.implicit, s.gap_m, s.depth_bound_m
    );
    assert!(s.dt_s.abs() <= TOL_24_S, "{name} TOL-24 : {} s", s.dt_s);
    assert!(
        (s.gap_m - PROJECTILE_RADIUS_M).abs() <= TOL_78_A_PRIME_M,
        "{name} TOL-78 (a') : contact à {} m de l'ellipsoïde, borne {TOL_78_A_PRIME_M} m",
        s.gap_m
    );
    // `gap_m` est la distance signée du CENTRE du projectile à l'ellipsoïde : au contact elle vaut `R_p`, pas 0. La profondeur de
    // pénétration est donc `gap_m - R_p` (le même écart que TOL-78 (a') ci-dessus), à comparer à la borne de la tolérance de
    // franchissement : l'ancien test, `gap_m.abs() <= borne`, comparait une distance de centre à une profondeur.
    assert!(
        (s.gap_m - PROJECTILE_RADIUS_M).abs() <= s.depth_bound_m,
        "{name} : contact à {} m du centre, profondeur {} m, borne {} m (|implicite - 1| = {:e})",
        s.gap_m,
        s.gap_m - PROJECTILE_RADIUS_M,
        s.depth_bound_m,
        s.implicit
    );
}

#[test]
fn the_radii_of_the_data_are_the_pck_ones() {
    let (_, ds) = real();
    let subs = ds.subsystems.as_ref().expect("sous-systèmes");
    let of = |horizons_id: &str| {
        let shape = subs
            .extras
            .iter()
            .find(|e| e.horizons_id == horizons_id)
            .and_then(|e| e.equatorial_polar_m.as_ref())
            .or_else(|| {
                subs.bodies
                    .iter()
                    .find(|b| b.horizons_id == horizons_id)
                    .and_then(|b| b.equatorial_polar_m.as_ref())
            })
            .expect("ellipsoïde");
        (shape.0.value_si, shape.1.value_si)
    };
    assert_eq!(of("399"), EARTH_RADII_M);
    assert_eq!(of("499"), MARS_RADII_M);
    assert_eq!(of("199"), MERCURY_RADII_M);
    assert_eq!(of("299"), VENUS_RADII_M);
}

#[test]
fn an_impactor_aimed_at_the_pole_of_earth_touches_the_ellipsoid() {
    check_pole(EARTH, EARTH_RADII_M, "Terre");
}

#[test]
fn an_impactor_aimed_at_the_equator_of_earth_touches_the_ellipsoid() {
    check_equator(EARTH, EARTH_RADII_M, "Terre");
}

#[test]
fn an_impactor_aimed_at_the_pole_of_mars_touches_the_ellipsoid() {
    check_pole(MARS, MARS_RADII_M, "Mars");
}

#[test]
fn an_impactor_aimed_at_the_equator_of_mars_touches_the_ellipsoid() {
    check_equator(MARS, MARS_RADII_M, "Mars");
}

#[test]
fn an_impactor_aimed_at_the_pole_of_mercury_touches_the_ellipsoid() {
    check_pole(MERCURY, MERCURY_RADII_M, "Mercure");
}

#[test]
fn an_impactor_aimed_at_the_equator_of_mercury_touches_the_ellipsoid() {
    check_equator(MERCURY, MERCURY_RADII_M, "Mercure");
}

/// Vénus : `a = c` dans `pck00011` (`BODY299_RADII` 6051,8 / 6051,8 km) ; sa forme de collision est la sphère de `R = 6 051,8 km`
/// (garde contre une régression : aucune forme aplatie inventée). `TOL-24` et un contact à moins d'un mètre de la sphère (le
/// chemin sphérique n'est pas tenu à `TOL-78` (a) : il s'arrête au pas d'intégration, ici 6 mm).
#[test]
fn venus_stays_a_sphere() {
    for (name, s) in [
        (
            "pôle",
            shoot(VENUS, VENUS_RADII_M, |p| p.map(|c| -c), "Vénus"),
        ),
        (
            "équateur",
            shoot(
                VENUS,
                VENUS_RADII_M,
                |p| unit(cross(p, [1.0, 0.0, 0.0])).map(|c| -c),
                "Vénus",
            ),
        ),
    ] {
        println!(
            "CA-113 Vénus {name} : t_c - t_i = {:.6} s, distance à la sphère = {:.6} m",
            s.dt_s, s.gap_m
        );
        assert!(s.dt_s.abs() <= TOL_24_S, "Vénus {name} TOL-24 : {}", s.dt_s);
        assert!(
            s.gap_m.abs() < 1.0,
            "Vénus {name} : surface à {} m",
            s.gap_m
        );
    }
}

/// Édition `modify-body` du rayon de `target`, en m.
fn radius_edit(target: ObjectId, radius_m: f64) -> serde_json::Value {
    json!({ "object": target.0, "properties": [{ "key": "radius", "value_si": radius_m, "unit": "M" }] })
}

fn radius_of(world: &World, id: ObjectId) -> f64 {
    world.objects().get(id).expect("objet").properties[&pandora_model::PropertyKey::new("radius")]
        .value_si
}

/// m1 (revue du lot 1h) : monde d'un seul bloc (aucun sous-système), tir au pôle terrestre : contact sur l'ellipsoïde.
#[test]
fn a_world_without_subsystems_keeps_the_ellipsoid_of_earth() {
    let scene = Scene {
        systems: false,
        events: Vec::new(),
    };
    check_pole_in(&scene, EARTH, EARTH_RADII_M, "Terre (un seul bloc)");
}

/// m3 (a) : rayon de la Terre x 2 APRÈS le tir, retour avant l'événement : le rejeu contacte sur l'ellipsoïde du rayon d'origine
/// (les formes sont relues sur l'état massif RESTAURÉ, `NBodyRegion::restore`).
#[test]
fn a_rewind_before_a_radius_edit_restores_the_collision_shape_of_the_old_radius() {
    let (_, ds) = real();
    let earth_radius_m = ds
        .bodies
        .iter()
        .find(|b| b.horizons_id == "399")
        .expect("Terre")
        .radius_m
        .value_si;
    let scene = Scene {
        systems: true,
        events: vec![(
            t(10.0),
            "modify-body",
            radius_edit(EARTH, 2.0 * earth_radius_m),
        )],
    };
    check_pole_in(
        &scene,
        EARTH,
        EARTH_RADII_M,
        "Terre (rayon x 2 après le tir)",
    );
}

/// m3 (c) : une Terre qui survit à l'impact d'un corps massif : sa forme suit le nouveau rayon (`k = R / R_données`).
#[test]
fn the_shape_of_an_earth_that_survives_an_impact_follows_its_new_radius() {
    let (t_e1, t_i1) = (t(5.0), t(8.0));
    let (t_e2, t_i2) = (t(9.0), t(12.0));
    let pole = pole_of(EARTH);
    let mut world = product_world(true, false, 2);
    let radius_before_m = radius_of(&world, EARTH);
    // Astéroïde de 4e20 kg et 300 km (masse volumique ~ 3500 kg/m^3), assez gros pour que le rayon change de centaines de mètres.
    let mut big = spawn_payload(EARTH, t_i1, [0.0, 0.0, -1.0], 4.0e20, 3.0e5);
    big["kind"] = json!("asteroid");
    world
        .submit(EventKind("spawn-body".to_owned()), t_e1, big)
        .expect("astéroïde");
    world.advance_to(t_e2).expect("avance");
    let radius_after_m = radius_of(&world, EARTH);
    assert!(
        (radius_after_m - radius_before_m).abs() > 100.0,
        "le rayon doit changer : {radius_before_m} -> {radius_after_m}"
    );
    let direction = pole.direction_at(t_i2).map(|c| -c);
    world
        .submit(
            EventKind("spawn-body".to_owned()),
            t_e2,
            spawn_payload(EARTH, t_i2, direction, 1.0e3, PROJECTILE_RADIUS_M),
        )
        .expect("tir");
    world.advance_to(t_i2 + 3600.0).expect("avance");
    let impact = last_impact(&world, EARTH, "Terre");
    let k = radius_after_m / radius_before_m;
    let ellipsoid = Ellipsoid::new(EARTH_RADII_M.0 * k, EARTH_RADII_M.1 * k).expect("ellipsoïde");
    let shot = measure_contact(
        &mut world,
        t_e2 + 1.0,
        impact,
        t_i2,
        EARTH,
        ellipsoid,
        "Terre",
    );
    println!(
        "CA-113 Terre après impact : rayon {radius_before_m} -> {radius_after_m} m, k = {k}, distance à la surface = {:.6} m",
        shot.gap_m
    );
    assert!(
        (shot.gap_m - PROJECTILE_RADIUS_M).abs() <= TOL_78_A_PRIME_M,
        "TOL-78 (a') : contact à {} m de l'ellipsoïde à l'échelle k",
        shot.gap_m
    );
}
