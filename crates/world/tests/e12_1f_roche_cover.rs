//! Lot 1f d'E1.2, passe 5, M1 : l'entrée de Roche d'une lune franchie pendant la couverture par pas naturels (m-A) n'est pas perdue.
//!
//! Scénario : Titan, lancée vers Saturne avec un périastre de 8,5e7 m (sous `a_fluide`, au-dessus du rayon : pas de contact),
//! franchit la limite de Roche de Saturne à `t_w` (référence : le monde sans astéroïde). Un astéroïde massif visé sur la Terre y
//! touche à `t_w + offset` : le contact massif est en attente quand la production du global s'arrête, le sous-système de Saturne
//! en retard d'un pas sur lui, et `cover_subsystems_naturally` le fait avancer sur le franchissement. Avant le correctif, les
//! entrées de ces pas étaient vidées par la reprise de la résolution avant d'avoir été relevées.
//!
//! | Test | Contrôle |
//! |---|---|
//! | `the_roche_entry_of_a_moon_crossed_in_the_covered_window_is_warned` | un avertissement `(Saturne, Titan)` à `t_w`, sans doublon |
//! | `the_covered_roche_entry_is_deterministic_and_replays` | 1, 2 et 6 fils, retours avant, à et après l'avertissement |

mod e12_1d_common;

use e12_1d_common::{T0_TDB_S, product_world};
use pandora_events::{EventKind, EventOrigin};
use pandora_model::ObjectId;
use pandora_sim::constants::DAY_S;
use pandora_sim::tidal::osculating_periapsis_m;
use pandora_world::World;
use serde_json::json;

const SATURN: ObjectId = ObjectId(7);
const TITAN: ObjectId = ObjectId(18);
const EARTH: ObjectId = ObjectId(3);
/// Retards de l'impact de l'astéroïde sur le franchissement de Titan, s (le sous-système de Saturne finit un pas naturel après).
const OFFSETS_S: [f64; 4] = [400.0, 800.0, 1600.0, 3200.0];
/// Retards plus courts : le pas naturel du sous-système de Saturne qui contient le franchissement dépasse le contact (hors anneau),
/// il est coupé au contact sans être balayé : le franchissement est perdu (constat M1b, corrigé : le pas coupé est balayé pour Roche).
const SHORT_OFFSETS_S: [f64; 6] = [2.0, 5.0, 100.0, 200.0, 300.0, 340.0];
/// Écart toléré du franchissement à la référence, s : `TOL-37` (1 m sur `d - a_fluide`) converti en temps à la vitesse
/// radiale de Titan au franchissement (~10,4 km/s), soit ~9,6e-5 s, arrondi à 1e-4 s (`docs/physics/validation.md`, lot 1f).
const TOL_S: f64 = 1.0e-4;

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
    world.objects().get(id).expect("objet").properties[&pandora_model::PropertyKey::new("gm")]
        .value_si
}

fn hash_hex(world: &World) -> String {
    world
        .state_hash()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Avertissements `(instant, primaire, secondaire)` du journal, dans l'ordre du journal.
fn warnings(world: &World) -> Vec<(f64, u64, u64)> {
    world
        .event_log()
        .iter()
        .filter(|e| e.origin == EventOrigin::Simulation)
        .filter_map(|e| {
            // Une lune est rompue (`disruption`, EF-65) ; les autres astres sont avertis.
            let secondary = match e.kind.0.as_str() {
                "tidal-warning" => "secondary",
                "disruption" => "object",
                _ => return None,
            };
            Some((
                e.epoch_tdb_s,
                e.payload["primary"].as_u64().expect("primaire"),
                e.payload[secondary].as_u64().expect("secondaire"),
            ))
        })
        .collect()
}

/// Ceux de Titan autour de Saturne.
fn titan_warnings(world: &World) -> Vec<f64> {
    warnings(world)
        .into_iter()
        .filter(|w| (w.1, w.2) == (SATURN.0, TITAN.0))
        .map(|w| w.0)
        .collect()
}

/// Angle de la vitesse de 3 km/s de Titan (0 : chute radiale) donnant un périastre à deux corps de `q_m` (bissection).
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

/// Monde à `threads` fils : à `t(5)`, Titan reçoit 3 km/s tournée de `alpha` ; si `impact_s` est donné, un astéroïde de 2e16 kg
/// est visé sur la Terre pour cet instant (contact massif en attente quand la production du global s'arrête).
fn setup(threads: usize, alpha: f64, impact_s: Option<f64>) -> World {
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
    world
        .submit(
            EventKind("modify-body".to_owned()),
            t_e,
            json!({ "object": TITAN.0, "state": {
                "position_m": titan.position_m, "velocity_m_per_s": velocity } }),
        )
        .expect("événement de Titan");
    if let Some(impact_s) = impact_s {
        let payload = json!({
            "object": 1_u64 << 32, "kind": "asteroid", "name": "Astéroïde", "region": 0,
            "mass_kg": 2.0e16, "radius_m": 1.0e4,
            "trajectory": { "frame": "aimed", "target": EARTH.0,
                "impact_epoch_tdb_s": impact_s,
                "impact_speed_m_per_s": 20_000.0, "arrival_direction": [0.0, 0.0, -1.0],
                "impact_parameter": 0.0, "azimuth_rad": 0.0 },
        });
        world
            .submit(EventKind("spawn-body".to_owned()), t_e, payload)
            .expect("tir de l'astéroïde");
    }
    world
}

fn end_s() -> f64 {
    t(11.0)
}

/// Instant du franchissement de Titan dans le monde de référence (sans astéroïde).
fn reference_crossing(alpha: f64) -> f64 {
    let mut world = setup(2, alpha, None);
    world.advance_to(end_s()).expect("avance");
    let found = titan_warnings(&world);
    assert_eq!(found.len(), 1, "référence : {found:?}");
    found[0]
}

#[test]
fn the_roche_entry_of_a_moon_crossed_in_the_covered_window_is_warned() {
    let alpha = alpha_for_periapsis(8.5e7);
    let t_w = reference_crossing(alpha);
    for offset_s in OFFSETS_S {
        let mut world = setup(2, alpha, Some(t_w + offset_s));
        world.advance_to(end_s()).expect("avance");
        let found = titan_warnings(&world);
        println!(
            "M1, décalage {offset_s} s : avertissements de Titan {:?} (référence {t_w})",
            found.iter().map(|x| x - t_w).collect::<Vec<_>>()
        );
        assert_eq!(found.len(), 1, "décalage {offset_s} s : {found:?}");
        assert!(
            (found[0] - t_w).abs() <= TOL_S,
            "décalage {offset_s} s : {} s d'écart",
            found[0] - t_w
        );
    }
}

#[test]
fn the_covered_roche_entry_is_deterministic_and_replays() {
    let alpha = alpha_for_periapsis(8.5e7);
    let t_w = reference_crossing(alpha);
    let impact = t_w + OFFSETS_S[0];
    let mut runs = Vec::new();
    for threads in [1, 2, 6] {
        let mut world = setup(threads, alpha, Some(impact));
        world.advance_to(end_s()).expect("avance");
        runs.push((
            hash_hex(&world),
            titan_warnings(&world)
                .iter()
                .map(|x| x.to_bits())
                .collect::<Vec<_>>(),
        ));
    }
    assert_eq!(runs[0].1.len(), 1, "un avertissement");
    assert_eq!(runs[0], runs[1], "1 fil contre 2");
    assert_eq!(runs[0], runs[2], "1 fil contre 6");

    let mut world = setup(2, alpha, Some(impact));
    world.advance_to(end_s()).expect("avance");
    let direct = hash_hex(&world);
    let t_found = titan_warnings(&world)[0];
    for back in [t(4.0), t(5.0) + 1.0, t_found.next_down(), t_found, impact] {
        world.rewind_to(back).expect("retour");
        world.advance_to(end_s()).expect("rejeu");
        assert_eq!(hash_hex(&world), direct, "retour à {} s", back - T0_TDB_S);
        let again = titan_warnings(&world);
        assert_eq!(again.len(), 1, "retour à {} s", back - T0_TDB_S);
        assert_eq!(again[0].to_bits(), t_found.to_bits());
    }
}

/// M1b : le franchissement tombe dans le pas naturel du sous-système qui dépasse le contact en attente. Ce pas ne tient pas dans
/// l'anneau, il est coupé à `t_c` (pas de balayage de contact, D7) ; ses entrées de Roche sont relevées sur le pas coupé.
#[test]
fn the_roche_entry_inside_the_step_cut_at_the_pending_contact_is_warned() {
    let alpha = alpha_for_periapsis(8.5e7);
    let t_w = reference_crossing(alpha);
    for offset_s in SHORT_OFFSETS_S {
        let mut world = setup(2, alpha, Some(t_w + offset_s));
        world.advance_to(end_s()).expect("avance");
        let found = titan_warnings(&world);
        println!(
            "M1b, décalage {offset_s} s : {:?} (écart à la référence, s)",
            found.iter().map(|x| x - t_w).collect::<Vec<_>>()
        );
        assert_eq!(found.len(), 1, "décalage {offset_s} s : {found:?}");
        assert!(
            (found[0] - t_w).abs() <= TOL_S,
            "décalage {offset_s} s : {} s d'écart",
            found[0] - t_w
        );
    }
}

/// M1b : déterminisme (1, 2 et 6 fils), rejeu et retours arrière de la scène du pas coupé.
#[test]
fn the_cut_step_roche_entry_is_deterministic_and_replays() {
    let alpha = alpha_for_periapsis(8.5e7);
    let t_w = reference_crossing(alpha);
    let impact = t_w + SHORT_OFFSETS_S[2];
    let mut runs = Vec::new();
    for threads in [1, 2, 6] {
        let mut world = setup(threads, alpha, Some(impact));
        world.advance_to(end_s()).expect("avance");
        runs.push((
            hash_hex(&world),
            titan_warnings(&world)
                .iter()
                .map(|x| x.to_bits())
                .collect::<Vec<_>>(),
            world
                .event_log()
                .iter()
                .map(|e| e.epoch_tdb_s.to_bits())
                .collect::<Vec<_>>(),
        ));
    }
    assert_eq!(runs[0].1.len(), 1, "un avertissement");
    assert_eq!(runs[0], runs[1], "1 fil contre 2");
    assert_eq!(runs[0], runs[2], "1 fil contre 6");

    let mut world = setup(2, alpha, Some(impact));
    world.advance_to(end_s()).expect("avance");
    let direct = hash_hex(&world);
    let t_found = titan_warnings(&world)[0];
    let log_of = |w: &World| -> Vec<(u64, String)> {
        w.event_log()
            .iter()
            .map(|e| (e.epoch_tdb_s.to_bits(), e.kind.0.clone()))
            .collect()
    };
    let log = log_of(&world);
    for back in [t(4.0), t(5.0) + 1.0, t_found.next_down(), t_found, impact] {
        world.rewind_to(back).expect("retour");
        world.advance_to(end_s()).expect("rejeu");
        assert_eq!(hash_hex(&world), direct, "retour à {} s", back - T0_TDB_S);
        assert_eq!(
            log_of(&world),
            log,
            "journal après retour à {} s",
            back - T0_TDB_S
        );
    }
}
