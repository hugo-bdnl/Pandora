//! Lot 1f d'E1.2, passe 2 : contact entre deux LUNES d'un même système (Io et Europe, Jupiter) : sphères, fusion par les édits de
//! membre (la plus massive survit, l'autre est retirée), le système reste vivant (trois lunes restent).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `io_and_europa_touch_as_spheres_and_merge` | contact à `R_Io + R_Europe`, fusion (GM, quantité de mouvement), aucune dissolution |
//! | `the_merge_of_two_moons_is_deterministic_and_replays` | 1, 2 et 6 fils ; retours avant, à et après `t_c`, annulation |

mod e12_1d_common;

use e12_1d_common::{IO, T0_TDB_S, product_world};
use pandora_events::{EventKind, EventOrigin};
use pandora_model::{ObjectId, PropertyKey, RegionId};
use pandora_sim::constants::DAY_S;
use pandora_world::{EventStatus, World};
use serde_json::json;

const EUROPA: ObjectId = ObjectId(15);
const JUPITER: ObjectId = ObjectId(6);
/// Rayons d'Io et d'Europe (JPL SSD), m.
const RADIUS_SUM_M: f64 = 1_821_490.0 + 1_560_800.0;

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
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

/// Io est posée à 10 000 km d'Europe, vers l'extérieur, avec la vitesse d'Europe plus 2 km/s vers elle (à `t(5)`).
fn setup(threads: usize) -> (World, pandora_model::EventId) {
    let t_e = t(5.0);
    let mut world = product_world(true, false, threads);
    world.advance_to(t_e).expect("avance");
    let (europa, jupiter) = (
        world.local_state_of(EUROPA, t_e).expect("Europe"),
        world.local_state_of(JUPITER, t_e).expect("Jupiter"),
    );
    let radial = sub(europa.position_m, jupiter.position_m);
    let outward = radial.map(|x| x / norm(radial));
    let position: Vec<f64> = (0..3)
        .map(|k| europa.position_m[k] + 1.0e7 * outward[k])
        .collect();
    let velocity: Vec<f64> = (0..3)
        .map(|k| europa.velocity_m_per_s[k] - 2.0e3 * outward[k])
        .collect();
    let event = world
        .submit(
            EventKind("modify-body".to_owned()),
            t_e,
            json!({ "object": IO.0, "state": {
                "position_m": position, "velocity_m_per_s": velocity } }),
        )
        .expect("événement");
    (world, event)
}

#[test]
fn io_and_europa_touch_as_spheres_and_merge() {
    let (mut world, event) = setup(2);
    let (gm_io, gm_europa) = (gm(&world, IO), gm(&world, EUROPA));
    world.advance_to(t(7.0)).expect("avance");
    assert_eq!(world.event_status(event), Some(EventStatus::Applied));
    let impacts = events(&world, "impact");
    assert_eq!(impacts.len(), 1, "{impacts:?}");
    let (t_c, payload) = &impacts[0];
    assert_eq!(
        payload["target"],
        json!(IO.0),
        "Io, la plus massive, survit"
    );
    assert_eq!(
        payload["projectile"],
        json!(EUROPA.0),
        "Europe est absorbée"
    );
    assert!(
        *t_c > t(5.0) && *t_c < t(5.0) + 0.2 * DAY_S,
        "t_c - t_e = {} s",
        t_c - t(5.0)
    );
    assert!(
        events(&world, "dissolve-subsystem").is_empty(),
        "le système reste vivant"
    );
    assert_eq!(world.live_subsystems(RegionId(0)), Some(5));
    assert!(world.objects().get(EUROPA).is_none(), "Europe est retirée");
    let merged = gm(&world, IO);
    assert!(
        (merged - (gm_io + gm_europa)).abs() <= 1.0e-9 * merged,
        "GM : {merged} contre {}",
        gm_io + gm_europa
    );
    world.check_field_consistency().expect("champ cohérent");

    // Lecture un ulp avant `t_c`, dans un monde rejoué : distance des centres et quantité de mouvement.
    let t_c = *t_c;
    world.rewind_to(t(5.0) + 1.0).expect("retour");
    let before = t_c.next_down();
    world
        .advance_to(before)
        .expect("avance jusqu'avant le contact");
    let (io, europa) = (
        world.local_state_of(IO, before).expect("Io"),
        world.local_state_of(EUROPA, before).expect("Europe"),
    );
    let gap = norm(sub(io.position_m, europa.position_m)) - RADIUS_SUM_M;
    let momentum: Vec<f64> = (0..3)
        .map(|k| (gm_io * io.velocity_m_per_s[k] + gm_europa * europa.velocity_m_per_s[k]) / merged)
        .collect();
    world.advance_to(t(7.0)).expect("avance");
    let after = world.local_state_of(IO, t_c).expect("Io fusionnée");
    let dv = norm(sub(
        after.velocity_m_per_s,
        [momentum[0], momentum[1], momentum[2]],
    ));
    // m-D : la position du corps fusionné est celle du centre de masse du couple (somme pondérée par les GM).
    let position: Vec<f64> = (0..3)
        .map(|k| (gm_io * io.position_m[k] + gm_europa * europa.position_m[k]) / merged)
        .collect();
    let dr = norm(sub(
        after.position_m,
        [position[0], position[1], position[2]],
    ));
    assert!(dr <= 1.0, "position du corps fusionné : {dr} m");
    println!(
        "Io-Europe : t_c - t_e = {:.3} s, écart à R_Io + R_Europe = {gap:e} m, écart de quantité de mouvement = {dv:e} m/s",
        t_c - t(5.0)
    );
    assert!(gap.abs() <= 0.05, "contact des sphères : {gap} m");
    assert!(dv <= 1.0e-5, "quantité de mouvement : {dv} m/s");
}

#[test]
fn the_merge_of_two_moons_is_deterministic_and_replays() {
    let mut runs = Vec::new();
    for threads in [1, 2, 6] {
        let (mut world, _) = setup(threads);
        world.advance_to(t(7.0)).expect("avance");
        runs.push((hash_hex(&world), events(&world, "impact")[0].0.to_bits()));
    }
    assert_eq!(runs[0], runs[1], "1 fil contre 2");
    assert_eq!(runs[0], runs[2], "1 fil contre 6");

    let (mut world, event) = setup(2);
    world.advance_to(t(7.0)).expect("avance");
    let direct = hash_hex(&world);
    let t_c = events(&world, "impact")[0].0;
    for back in [t(4.0), t(5.0) + 1.0, t_c.next_down(), t_c, t_c + 600.0] {
        world.rewind_to(back).expect("retour");
        world.advance_to(t(7.0)).expect("rejeu");
        assert_eq!(hash_hex(&world), direct, "retour à {} s", back - T0_TDB_S);
        assert_eq!(events(&world, "impact").len(), 1);
    }
    world.cancel(event).expect("annulation");
    world.advance_to(t(7.0)).expect("avance après l'annulation");
    let mut fresh = product_world(true, false, 2);
    fresh.advance_to(t(7.0)).expect("avance");
    assert_eq!(hash_hex(&world), hash_hex(&fresh), "annulation");
    assert!(events(&world, "impact").is_empty());
}
