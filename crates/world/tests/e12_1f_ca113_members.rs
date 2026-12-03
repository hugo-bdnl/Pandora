//! Lot 1f d'E1.2, passe 2, CA-113 : une LUNE percute sa planète aplatie (contacts internes d'un système).
//!
//! Titan, la vitesse relative portée à 3 km/s (liée : la vitesse de libération est 7,8 km/s) vers Saturne (EF-22, `modify-body` d'état à `t_e`), tombe sur Saturne : le contact
//! a lieu sur l'ellipsoïde `pck00011` (60 268 / 54 364 km) quand la distance du centre de Titan à la SURFACE vaut son rayon. Titan
//! est la seule lune de Saturne : la fusion la retire (`last-moon-removed`).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `the_fall_of_titan_has_the_same_hash_at_one_two_and_six_threads` | D4 : 1, 2 et 6 fils, même hachage et même instant d'impact |
//! | `the_fall_of_titan_replays_after_a_rewind_a_reload_and_a_cancel` | retours avant, à et après `t_c`, rechargement, annulation |
//! | `titan_falls_on_the_ellipsoid_of_saturn` | contact daté, `TOL-24` (franchissement de la distance signée sur la sortie dense), `TOL-78` (a), fusion et dissolution journalisées |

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

const SATURN: ObjectId = ObjectId(7);
const TITAN: ObjectId = ObjectId(18);
/// Rayon de Titan (JPL SSD), m.
const TITAN_RADIUS_M: f64 = 2_574_760.0;
/// `TOL-24`, s.
const TOL_24_S: f64 = 10.0;
/// `TOL-78` (a) : écart de la distance signée au rayon de Titan, relatif à ce rayon.
const TOL_78_A_RELATIVE: f64 = 1.0e-9;
/// Oracle indépendant de `t_c - t_e`, s : RK4 Python (pas 8, 4, 2, 1 s, dispersion 9e-9 s) sur le même
/// modèle de forces, racine par la distance point-ellipsoïde `brute()` (sans Eberly). Provenance :
/// `tools/physics-lab/e12_1f_ca113_oracle.py`, état `tools/physics-lab/e12_1f_ca113_state.txt`,
/// extrait par `e12_1f_ca113_oracle_extract.rs` ; `docs/physics/validation.md` (lot 1f).
const T_REF_MINUS_T_E_S: f64 = 162_963.168_230_19;

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// Distance signée du centre de Titan à la surface de Saturne à `t_s`, moins le rayon de Titan (nulle au contact).
fn gap_m(world: &World, ellipsoid: &Ellipsoid, pole: &pandora_sim::IauPole, t_s: f64) -> f64 {
    let titan = world.local_state_of(TITAN, t_s).expect("Titan");
    let saturn = world.local_state_of(SATURN, t_s).expect("Saturne");
    let rel = sub(titan.position_m, saturn.position_m);
    ellipsoid.signed_distance_icrf(rel, pole.direction_at(t_s)) - TITAN_RADIUS_M
}

/// Monde à `threads` fils où Titan reçoit à `t_e = t(5)` une vitesse relative de 3 km/s vers Saturne (EF-22) ; rend le monde
/// avancé à `t_e` et l'événement saisi.
fn titan_setup(threads: usize) -> (World, pandora_model::EventId) {
    let t_e = t(5.0);
    let mut world = product_world(true, false, threads);
    world.advance_to(t_e).expect("avance");
    let (saturn, titan) = (
        world.local_state_of(SATURN, t_e).expect("Saturne"),
        world.local_state_of(TITAN, t_e).expect("Titan"),
    );
    let rel = sub(titan.position_m, saturn.position_m);
    let toward = rel.map(|x| -x / norm(rel));
    let velocity: Vec<f64> = (0..3)
        .map(|k| saturn.velocity_m_per_s[k] + 3.0e3 * toward[k])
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

#[test]
fn titan_falls_on_the_ellipsoid_of_saturn() {
    let (_, ds) = real();
    let context = systems_context(&ds).expect("contexte").expect("systèmes");
    let def = context
        .defs
        .iter()
        .find(|d| d.planet == SATURN)
        .expect("système de Saturne");
    let (a, c) = def.equatorial_polar_m.expect("ellipsoïde de Saturne");
    let ellipsoid = Ellipsoid::new(a, c).expect("ellipsoïde");
    let pole = def.pole.clone();

    let t_e = t(5.0);
    let (mut world, event) = titan_setup(2);
    world.advance_to(t(11.0)).expect("avance");
    assert_eq!(world.event_status(event), Some(EventStatus::Applied));

    let impact = world
        .event_log()
        .iter()
        .find(|e| e.origin == EventOrigin::Simulation && e.kind.0 == "impact")
        .cloned()
        .expect("un impact de Titan sur Saturne");
    assert_eq!(impact.payload["target"], json!(SATURN.0), "Saturne survit");
    assert_eq!(
        impact.payload["projectile"],
        json!(TITAN.0),
        "Titan absorbée"
    );
    let t_c = impact.epoch_tdb_s;
    assert!(
        t_c > t_e && t_c < t_e + 5.0 * DAY_S,
        "t_c - t_e = {} s",
        t_c - t_e
    );
    let dissolutions: Vec<_> = world
        .event_log()
        .iter()
        .filter(|e| e.origin == EventOrigin::Simulation && e.kind.0 == "dissolve-subsystem")
        .collect();
    assert_eq!(dissolutions.len(), 1, "la fusion laisse Saturne sans lune");
    assert_eq!(dissolutions[0].payload["motif"], json!("last-moon-removed"));
    assert_eq!(dissolutions[0].epoch_tdb_s.to_bits(), t_c.to_bits());
    assert!(world.objects().get(TITAN).is_none(), "Titan est retirée");

    // Lecture de la sortie dense d'un monde rejoué jusqu'à un ulp avant `t_c` (Titan est retirée en `t_c`).
    world.rewind_to(t_e + 1.0).expect("retour");
    let before = t_c.next_down();
    world
        .advance_to(before)
        .expect("avance jusqu'avant le contact");
    // TOL-78 (a) : au contact, la distance à la surface vaut le rayon de Titan.
    let gap = gap_m(&world, &ellipsoid, &pole, before);
    // TOL-24 : racine de la distance signée sur la sortie dense, par bissection sur les 100 s qui précèdent.
    let (mut lo, mut hi) = (before - 100.0, before);
    assert!(
        gap_m(&world, &ellipsoid, &pole, lo) > 0.0,
        "Titan est dehors 100 s avant"
    );
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if gap_m(&world, &ellipsoid, &pole, mid) > 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let t_star = 0.5 * (lo + hi);
    // Distance centre à centre : l'ellipsoïde aplati touche avant la sphère de rayon moyen (2 036 km d'écart à l'équateur).
    let (titan_c, saturn_c) = (
        world.local_state_of(TITAN, before).expect("Titan"),
        world.local_state_of(SATURN, before).expect("Saturne"),
    );
    let centre_distance = norm(sub(titan_c.position_m, saturn_c.position_m));
    // m-D : conservation à la fusion. GM de Saturne = GM_S + GM_Titan ; l'état du corps global est celui de l'ancien barycentre du
    // couple (somme pondérée par les GM, un ulp avant `t_c`).
    let gm_of = |w: &World, id: ObjectId| {
        w.objects().get(id).expect("objet").properties[&pandora_model::PropertyKey::new("gm")]
            .value_si
    };
    let (gm_s, gm_t) = (gm_of(&world, SATURN), gm_of(&world, TITAN));
    let (s_before, t_before) = (saturn_c, titan_c);
    let expected = |a: [f64; 3], b: [f64; 3]| -> [f64; 3] {
        std::array::from_fn(|k| (gm_s * a[k] + gm_t * b[k]) / (gm_s + gm_t))
    };
    let (pos_ref, vel_ref) = (
        expected(s_before.position_m, t_before.position_m),
        expected(s_before.velocity_m_per_s, t_before.velocity_m_per_s),
    );
    world.advance_to(t(11.0)).expect("avance");
    let merged = world
        .local_state_of(SATURN, t_c)
        .expect("Saturne fusionnée");
    let dgm = (gm_of(&world, SATURN) - (gm_s + gm_t)).abs();
    let (dp, dv) = (
        norm(sub(merged.position_m, pos_ref)),
        norm(sub(merged.velocity_m_per_s, vel_ref)),
    );
    println!("CA-113 fusion : |dGM| = {dgm:e}, |dr| = {dp:e} m, |dv| = {dv:e} m/s");
    assert!(dgm <= 1.0e-9 * (gm_s + gm_t), "GM : {dgm}");
    assert!(dp <= 1.0, "position du corps fusionné : {dp} m");
    assert!(dv <= 1.0e-4, "vitesse du corps fusionné : {dv} m/s");
    println!(
        "CA-113 Titan : t_c - t_e = {:.3} s, |t_c - t*| = {:.6} s (TOL-24 = {TOL_24_S} s), écart de surface = {gap:e} m \
         (TOL-78 (a) = {:e} m), distance des centres = {centre_distance:.1} m",
        t_c - t_e,
        (t_c - t_star).abs(),
        TOL_78_A_RELATIVE * TITAN_RADIUS_M
    );
    assert!(
        (t_c - t_star).abs() <= TOL_24_S,
        "TOL-24 : {} s",
        t_c - t_star
    );
    let oracle_gap_s = (t_c - t_e - T_REF_MINUS_T_E_S).abs();
    println!("CA-113 Titan : |t_c - t_ref| = {oracle_gap_s:e} s (oracle indépendant)");
    assert!(
        oracle_gap_s <= TOL_24_S,
        "TOL-24 contre l'oracle indépendant : {oracle_gap_s} s"
    );
    assert!(
        gap.abs() <= TOL_78_A_RELATIVE * TITAN_RADIUS_M,
        "TOL-78 (a) : {gap:e} m"
    );
    assert!(
        centre_distance > 58_232.0e3 + TITAN_RADIUS_M + 1.0e5,
        "la sphère de rayon moyen n'est pas atteinte : {centre_distance} m"
    );
}

fn hash_hex(world: &World) -> String {
    world
        .state_hash()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn simulation_events(world: &World, kind: &str) -> Vec<(f64, serde_json::Value)> {
    world
        .event_log()
        .iter()
        .filter(|e| e.origin == EventOrigin::Simulation && e.kind.0 == kind)
        .map(|e| (e.epoch_tdb_s, e.payload.clone()))
        .collect()
}

#[test]
fn the_fall_of_titan_has_the_same_hash_at_one_two_and_six_threads() {
    let mut runs = Vec::new();
    for threads in [1, 2, 6] {
        let (mut world, _) = titan_setup(threads);
        world.advance_to(t(11.0)).expect("avance");
        let impacts = simulation_events(&world, "impact");
        assert_eq!(impacts.len(), 1, "{threads} fils");
        runs.push((hash_hex(&world), impacts[0].0.to_bits()));
    }
    assert_eq!(runs[0], runs[1], "1 fil contre 2");
    assert_eq!(runs[0], runs[2], "1 fil contre 6");
}

#[test]
fn the_fall_of_titan_replays_after_a_rewind_a_reload_and_a_cancel() {
    let (mut world, event) = titan_setup(2);
    world.advance_to(t(11.0)).expect("avance");
    let direct = hash_hex(&world);
    let t_c = simulation_events(&world, "impact")[0].0;
    let check = |world: &World, what: &str| {
        assert_eq!(
            simulation_events(world, "impact").len(),
            1,
            "{what} : impact"
        );
        assert_eq!(
            simulation_events(world, "impact")[0].0.to_bits(),
            t_c.to_bits(),
            "{what} : instant"
        );
        assert_eq!(
            simulation_events(world, "dissolve-subsystem").len(),
            1,
            "{what} : dissolution"
        );
    };
    // Rechargement de la partie.
    let loaded = reload(&world, 2);
    assert_eq!(hash_hex(&loaded), direct, "rechargement");
    check(&loaded, "rechargé");
    // Retours avant, juste avant, à et après le contact, puis rejeu.
    for back in [t(4.0), t(5.0) + 1.0, t_c.next_down(), t_c, t_c + 3600.0] {
        world.rewind_to(back).expect("retour");
        world.advance_to(t(11.0)).expect("rejeu");
        assert_eq!(hash_hex(&world), direct, "retour à {} s", back - T0_TDB_S);
        check(&world, "rejeu");
    }
    // Annulation : un monde qui n'a jamais eu l'événement, sans impact ni dissolution.
    world.cancel(event).expect("annulation");
    world
        .advance_to(t(11.0))
        .expect("avance après l'annulation");
    let mut fresh = product_world(true, false, 2);
    fresh.advance_to(t(11.0)).expect("avance");
    assert_eq!(hash_hex(&world), hash_hex(&fresh), "annulation");
    assert!(simulation_events(&world, "impact").is_empty());
    assert!(world.objects().get(TITAN).is_some());
}

/// Rechargement d'une partie (comme `e12_1f_remove.rs`).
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
