//! Lot 1d d'E1.2, CA-109 (ADR-0029, amendement 2) : le choix entre le barycentre et les membres (raccord C² de la règle P-B)
//! ne dépend que de la position de la masse-test, donc pas du nombre de fils.
//!
//! | Test | Contrôle |
//! |---|---|
//! | `masses_in_and_around_the_pb_zone_hash_the_same_for_1_2_3_and_6_threads` | sept masses-tests créées de 0,3 à 2 au de Jupiter (sous `R_PB`, dans la couronne de raccord, au-delà), 40 jours : hachage D7 identique |

mod e12_1d_common;

use e12_1d_common::{JUPITER, T0_TDB_S, distance, hash_hex, position, product_world};
use pandora_events::EventKind;
use pandora_sim::constants::{AU_M, DAY_S};
use pandora_sim::det_math::{cos, sin};
use serde_json::json;

/// Distances à Jupiter, au : sous `R_PB` (1,31 au), dans la couronne `[R_PB, 1,25 R_PB]`, au-delà.
const DISTANCES_AU: [f64; 7] = [0.3, 0.8, 1.2, 1.31, 1.45, 1.6, 2.0];

fn run(threads: usize) -> (String, Vec<f64>) {
    let mut world = product_world(true, false, threads);
    let t_e = T0_TDB_S + 5.0 * DAY_S;
    world.advance_to(t_e).expect("avance");
    let jupiter = world.local_state_of(JUPITER, t_e).expect("Jupiter");
    let gm_jupiter = 1.266_865_3e17;
    for (k, d_au) in DISTANCES_AU.iter().enumerate() {
        // Directions distinctes dans le plan de l'orbite de Jupiter et hors plan ; orbite circulaire autour de Jupiter.
        let angle = 0.9 * k as f64;
        let u = [cos(angle) * 0.97, sin(angle) * 0.97, 0.24];
        let norm = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
        let u: [f64; 3] = u.map(|c| c / norm);
        let w = [-u[1], u[0], 0.0];
        let wn = (w[0] * w[0] + w[1] * w[1]).sqrt();
        let d = d_au * AU_M;
        let v = (gm_jupiter / d).sqrt();
        let position: [f64; 3] = std::array::from_fn(|c| jupiter.position_m[c] + d * u[c]);
        let velocity: [f64; 3] =
            std::array::from_fn(|c| jupiter.velocity_m_per_s[c] + v * w[c] / wn);
        world
            .submit(
                EventKind("spawn-body".to_owned()),
                t_e,
                json!({
                    "object": 1_u64 << 32, "kind": "meteor", "name": format!("Sonde {k}"), "region": 0,
                    "mass_kg": 1.0e3, "radius_m": 1.0,
                    "trajectory": { "frame": "barycentric", "state": { "position_m": position, "velocity_m_per_s": velocity } },
                }),
            )
            .expect("saisie");
    }
    let end = t_e + 40.0 * DAY_S;
    world.advance_to(end).expect("avance");
    let ids: Vec<_> = world
        .objects()
        .iter()
        .filter(|o| o.name.starts_with("Sonde"))
        .map(|o| o.id)
        .collect();
    assert_eq!(ids.len(), DISTANCES_AU.len(), "sept masses-tests créées");
    let jupiter_end = position(&world, JUPITER, end);
    let ends = ids
        .iter()
        .map(|id| distance(position(&world, *id, end), jupiter_end) / AU_M)
        .collect();
    (hash_hex(&world), ends)
}

#[test]
fn masses_in_and_around_the_pb_zone_hash_the_same_for_1_2_3_and_6_threads() {
    let runs: Vec<(usize, (String, Vec<f64>))> = [1_usize, 2, 3, 6]
        .into_iter()
        .map(|n| (n, run(n)))
        .collect();
    for (threads, (hash, ends)) in &runs {
        println!("fils {threads} : {hash}, distances à Jupiter après 40 j (au) : {ends:.3?}");
        assert_eq!(hash, &runs[0].1.0, "{threads} fils : hachage D7 différent");
    }
    // Les sondes sont restées dans la zone du modèle (liées à Jupiter sur 40 jours) : le test n'est pas vacant.
    assert!(
        runs[0].1.1.iter().take(4).all(|d| *d < 1.75),
        "les masses-tests proches de Jupiter doivent y rester : {:?}",
        runs[0].1.1
    );
}
