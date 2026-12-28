//! Lot 1f d'E1.2, passe 3, point 1 : limite de Roche sur les MEMBRES d'un système (EF-29b, R-1 à R-4 d'impacts.md ; lunes § 10).
//!
//! Même chemin que pour les corps massifs du global : entrée `Occurrence::TidalEntry` en indices locaux, journalisée par le monde
//! en `tidal-warning` ; aucune branche propre aux lunes dans le registre d'événements.
//!
//! | Test | Contrôle |
//! |---|---|
//! | `a_test_mass_pushed_inside_the_roche_limit_of_io_is_warned` | (a) masse-test sous `a_fluide` d'Io : un avertissement, `|d - a_fluide| <= TOL_37` |
//! | `titan_entering_the_roche_limit_of_saturn_is_warned_before_any_contact` | (b) lune sous `a_fluide` de sa planète, sans contact prévu (R-3) : une rupture |
//! | `a_radial_fall_of_titan_has_no_warning` | R-3 : contact prévu, aucun avertissement |
//! | `member_roche_warnings_are_deterministic_and_replay` | 1, 2 et 6 fils, retours arrière, rechargement, annulation |

mod e12_1d_common;

use e12_1d_common::{IO, T0_TDB_S, product_world, real};
use pandora_events::{EventKind, EventOrigin};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{EventId, ObjectId, PropertyKey};
use pandora_scenario::Settings;
use pandora_sim::constants::{DAY_S, GRAVITATIONAL_CONSTANT_M3_PER_KG_S2};
use pandora_sim::tidal::{fluid_roche_limit_m, osculating_periapsis_m};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::solar_systems::systems_context;
use pandora_world::{EventStatus, GameMeta, SolarBuild, World, WorldConfig};
use serde_json::json;
use std::sync::Arc;

const SATURN: ObjectId = ObjectId(7);
const TITAN: ObjectId = ObjectId(18);
const METEOR: ObjectId = ObjectId(pandora_data::FIRST_RUNTIME_OBJECT_ID);
/// `TOL-37` (tolerances.md) : sortie dense d'une masse-test, 1 m.
const TOL_37_M: f64 = 1.0;
const TIDAL: &str = "tidal-warning";
/// Titan, une lune, est rompue à la limite (EF-65) ; les autres astres sont avertis.
const DISRUPTION: &str = "disruption";
/// Météore : masse, rayon (impacts.md, masse d'impact `G m`).
const METEOR_MASS_KG: f64 = 1.0e6;
const METEOR_RADIUS_M: f64 = 10.0;

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    let n = norm(a);
    a.map(|x| x / n)
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn gm(world: &World, id: ObjectId) -> f64 {
    world.objects().get(id).expect("objet").properties[&PropertyKey::new("gm")].value_si
}

fn events(world: &World, kind: &str) -> Vec<(f64, serde_json::Value)> {
    world
        .event_log()
        .iter()
        .filter(|e| e.origin == EventOrigin::Simulation && e.kind.0 == kind)
        .map(|e| (e.epoch_tdb_s, e.payload.clone()))
        .collect()
}

fn hash_hex(world: &World) -> String {
    world
        .state_hash()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Survol d'Io par un météore : départ à `d0` d'Io, vitesse relative `v` vers Io, périastre à deux corps `q` (`h = b v`,
/// `h^2 = 2 q mu + 2 E q^2`). Rend le monde avancé à `t_e` et l'événement `spawn-body`.
fn io_flyby(threads: usize, q_m: f64) -> (World, EventId) {
    const D0_M: f64 = 2.0e7;
    const SPEED_M_PER_S: f64 = 4.0e3;
    let t_e = t(5.0);
    let mut world = product_world(true, false, threads);
    world.advance_to(t_e).expect("avance");
    let (io, jupiter) = (
        world.local_state_of(IO, t_e).expect("Io"),
        world.local_state_of(ObjectId(6), t_e).expect("Jupiter"),
    );
    let mu = gm(&world, IO);
    let energy = 0.5 * SPEED_M_PER_S * SPEED_M_PER_S - mu / D0_M;
    let b = (2.0 * q_m * mu + 2.0 * energy * q_m * q_m).sqrt() / SPEED_M_PER_S;
    // Du côté extérieur à Jupiter, vers Io, décalé de `b` hors du plan radial.
    let outward = unit(sub(io.position_m, jupiter.position_m));
    let lateral = unit(cross(outward, [0.0, 0.0, 1.0]));
    let along = (D0_M * D0_M - b * b).sqrt();
    let position: Vec<f64> = (0..3)
        .map(|k| io.position_m[k] + along * outward[k] + b * lateral[k])
        .collect();
    let velocity: Vec<f64> = (0..3)
        .map(|k| io.velocity_m_per_s[k] - SPEED_M_PER_S * outward[k])
        .collect();
    let event = world
        .submit(
            EventKind("spawn-body".to_owned()),
            t_e,
            json!({
                "object": METEOR.0, "kind": "meteor", "name": "Tir", "region": 0,
                "mass_kg": METEOR_MASS_KG, "radius_m": METEOR_RADIUS_M,
                "trajectory": { "frame": "barycentric", "state": {
                    "position_m": position, "velocity_m_per_s": velocity } },
            }),
        )
        .expect("saisie");
    (world, event)
}

/// Titan reçoit à `t(5)` une vitesse relative de 3 km/s vers Saturne tournée de `alpha` rad vers l'orbite (`alpha` = 0 : chute
/// radiale, EF-22).
fn titan_with(threads: usize, alpha: f64) -> (World, EventId) {
    let t_e = t(5.0);
    let mut world = product_world(true, false, threads);
    world.advance_to(t_e).expect("avance");
    let (saturn, titan) = (
        world.local_state_of(SATURN, t_e).expect("Saturne"),
        world.local_state_of(TITAN, t_e).expect("Titan"),
    );
    let rel = sub(titan.position_m, saturn.position_m);
    let toward = unit(rel.map(|x| -x));
    let side = unit(cross([0.0, 0.0, 1.0], toward));
    let velocity: Vec<f64> = (0..3)
        .map(|k| {
            saturn.velocity_m_per_s[k]
                + 3.0e3
                    * (pandora_sim::det_math::cos(alpha) * toward[k]
                        + pandora_sim::det_math::sin(alpha) * side[k])
        })
        .collect();
    let event = world
        .submit(
            EventKind("modify-body".to_owned()),
            t_e,
            json!({ "object": TITAN.0, "state": {
                "position_m": titan.position_m, "velocity_m_per_s": velocity } }),
        )
        .expect("événement");
    (world, event)
}

/// Angle `alpha` pour lequel le périastre à deux corps de Titan autour de Saturne vaut `q_m` (bissection).
fn alpha_for_periapsis(q_m: f64) -> f64 {
    let t_e = t(5.0);
    let mut world = product_world(true, false, 1);
    world.advance_to(t_e).expect("avance");
    let (saturn, titan) = (
        world.local_state_of(SATURN, t_e).expect("Saturne"),
        world.local_state_of(TITAN, t_e).expect("Titan"),
    );
    let rel = sub(titan.position_m, saturn.position_m);
    let toward = unit(rel.map(|x| -x));
    let side = unit(cross([0.0, 0.0, 1.0], toward));
    let mu = gm(&world, SATURN) + gm(&world, TITAN);
    let periapsis = |alpha: f64| {
        let v: [f64; 3] = std::array::from_fn(|k| {
            3.0e3
                * (pandora_sim::det_math::cos(alpha) * toward[k]
                    + pandora_sim::det_math::sin(alpha) * side[k])
        });
        osculating_periapsis_m(mu, rel, v)
    };
    let (mut lo, mut hi) = (0.0, 1.5);
    assert!(periapsis(lo) < q_m && periapsis(hi) > q_m, "encadrement");
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if periapsis(mid) < q_m {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// Entrées de marée de la simulation : avertissements et ruptures.
fn warnings_of(world: &World) -> Vec<(f64, serde_json::Value)> {
    let mut all = events(world, TIDAL);
    all.extend(events(world, DISRUPTION));
    all
}

#[test]
fn a_test_mass_pushed_inside_the_roche_limit_of_io_is_warned() {
    let (mut world, spawn) = io_flyby(2, 6.0e6);
    let mu_meteor = GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * METEOR_MASS_KG;
    let a_fluid = fluid_roche_limit_m(METEOR_RADIUS_M, gm(&world, IO), mu_meteor);
    world.advance_to(t(5.0) + 6.0e4).expect("avance");
    assert_eq!(world.event_status(spawn), Some(EventStatus::Applied));
    assert!(events(&world, "impact").is_empty(), "aucun contact");
    let warnings = warnings_of(&world);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    let (t_w, payload) = &warnings[0];
    assert_eq!(payload["primary"], json!(IO.0));
    assert_eq!(payload["secondary"], json!(METEOR.0));
    // Au franchissement, la distance à Io vaut `a_fluide`.
    let d = norm(sub(
        world
            .local_state_of(METEOR, *t_w)
            .expect("météore")
            .position_m,
        world.local_state_of(IO, *t_w).expect("Io").position_m,
    ));
    println!(
        "Roche d'Io : t_w - t_e = {:.2} s, d - a_fluide = {:.4} m (a_fluide = {a_fluid:.1} m)",
        t_w - t(5.0),
        d - a_fluid
    );
    assert!(
        (d - a_fluid).abs() <= TOL_37_M,
        "TOL-37 : {} m",
        d - a_fluid
    );
}

#[test]
fn titan_entering_the_roche_limit_of_saturn_is_warned_before_any_contact() {
    let (_, ds) = real();
    let context = systems_context(&ds).expect("contexte").expect("systèmes");
    let def = context
        .defs
        .iter()
        .find(|d| d.planet == SATURN)
        .expect("système de Saturne");
    let titan_index = def.members.iter().position(|m| *m == TITAN).expect("Titan");
    let a_fluid = fluid_roche_limit_m(
        def.member_radius_m[titan_index],
        def.mu_planet_effective_m3_per_s2,
        def.member_gm_m3_per_s2[titan_index],
    );
    let (mut world, event) = titan_with(2, alpha_for_periapsis(8.5e7));
    world.advance_to(t(11.0)).expect("avance");
    assert_eq!(world.event_status(event), Some(EventStatus::Applied));
    assert!(events(&world, "impact").is_empty(), "Titan frôle Saturne");
    assert!(events(&world, TIDAL).is_empty());
    let broken = events(&world, DISRUPTION);
    assert_eq!(broken.len(), 1, "{broken:?}");
    let (t_w, payload) = &broken[0];
    assert_eq!(payload["primary"], json!(SATURN.0));
    assert_eq!(payload["object"], json!(TITAN.0));
    // Distance juste avant la rupture, lue dans les données enregistrées.
    let d = norm(
        serde_json::from_value::<[f64; 3]>(
            payload["record"]["primary"]["relative_position_m"].clone(),
        )
        .expect("position relative"),
    );
    println!(
        "Roche de Saturne : t_w - t_e = {:.1} s, d - a_fluide = {:.4} m (a_fluide = {a_fluid:.1} m)",
        t_w - t(5.0),
        d - a_fluid
    );
    assert!((d - a_fluid).abs() <= TOL_37_M, "écart : {} m", d - a_fluid);
}

#[test]
fn a_radial_fall_of_titan_has_no_warning() {
    let (mut world, _) = titan_with(2, 0.0);
    world.advance_to(t(11.0)).expect("avance");
    assert_eq!(events(&world, "impact").len(), 1, "Titan tombe sur Saturne");
    assert!(
        warnings_of(&world).is_empty(),
        "R-3 : contact prévu, aucun avertissement"
    );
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

/// Même contrôle pour une scène : 1, 2 et 6 fils, retours arrière (avant, juste avant, à et après l'avertissement), rechargement
/// et annulation de la cause.
fn check_determinism_and_replay(
    setup: &dyn Fn(usize) -> (World, EventId),
    end_s: f64,
    back_days: f64,
) {
    let mut runs = Vec::new();
    for threads in [1, 2, 6] {
        let (mut world, _) = setup(threads);
        world.advance_to(end_s).expect("avance");
        let warnings = warnings_of(&world);
        assert_eq!(warnings.len(), 1, "{threads} fils");
        runs.push((hash_hex(&world), warnings[0].0.to_bits()));
    }
    assert_eq!(runs[0], runs[1], "1 fil contre 2");
    assert_eq!(runs[0], runs[2], "1 fil contre 6");

    let (mut world, cause) = setup(2);
    world.advance_to(end_s).expect("avance");
    let direct = hash_hex(&world);
    let t_w = warnings_of(&world)[0].0;
    let loaded = reload(&world, 2);
    assert_eq!(hash_hex(&loaded), direct, "rechargement");
    assert_eq!(warnings_of(&loaded).len(), 1);
    for back in [
        t(back_days),
        t(5.0) + 1.0,
        t_w.next_down(),
        t_w,
        t_w + 600.0,
    ] {
        world.rewind_to(back).expect("retour");
        world.advance_to(end_s).expect("rejeu");
        assert_eq!(hash_hex(&world), direct, "retour à {} s", back - T0_TDB_S);
        let again = warnings_of(&world);
        assert_eq!(again.len(), 1, "retour à {} s", back - T0_TDB_S);
        assert_eq!(again[0].0.to_bits(), t_w.to_bits());
    }
    world.cancel(cause).expect("annulation");
    world.advance_to(end_s).expect("avance après l'annulation");
    let mut fresh = product_world(true, false, 2);
    fresh.advance_to(end_s).expect("avance");
    assert_eq!(hash_hex(&world), hash_hex(&fresh), "annulation");
    assert!(warnings_of(&world).is_empty());
}

#[test]
fn member_roche_warnings_are_deterministic_and_replay() {
    check_determinism_and_replay(&|threads| io_flyby(threads, 6.0e6), t(5.0) + 6.0e4, 4.0);
    let alpha = alpha_for_periapsis(8.5e7);
    check_determinism_and_replay(&|threads| titan_with(threads, alpha), t(11.0), 4.0);
}
