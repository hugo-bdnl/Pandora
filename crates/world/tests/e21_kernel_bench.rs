//! Lot 0 d'E2.1 (D150) : débit du monde avant / après l'optimisation du noyau massif. Mesure INDICATIVE (la mesure officielle
//! est la campagne CA-169). Test `#[ignore]`, profil release, joué seul :
//!
//! ```text
//! cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only --test-threads 1 --no-capture \
//!     -E 'binary(e21_kernel_bench)'
//! ```
//!
//! Scènes : `26` produit (sous-systèmes, 10^4 masses-tests) ; `36` le même plus les 10 astres de la scène de référence E2.1
//! (spec 005 § 5, posés par `spawn-body`). Chaque ligne `E21 scene=.. threads=.. s_per_year=.. years_per_s=.. hash=..` ; le
//! hachage D7 de fin permet de vérifier que deux binaires donnent le même état au bit près. La scène de charge (300 corps)
//! se mesure dans le produit (`--load-scene`) ; le coût d'un pas à 300 corps, par `pandora-sim`, test `e21_parallel_threshold`.

mod e12_1d_common;

use std::time::Instant;

use e12_1d_common::{hash_hex, product_world};
use pandora_events::EventKind;
use pandora_sim::constants::{AU_M, DAY_S, GM_SUN_M3_PER_S2, JULIAN_YEAR_S};
use pandora_sim::det_math::{cos, sin};
use pandora_world::World;
use serde_json::json;

const SUN_MASS_KG: f64 = 1.988_4e30;
const EARTH_MASS_KG: f64 = 5.972_2e24;

fn advance(world: &mut World, span_s: f64) -> f64 {
    let end = world.time_tdb_s() + span_s;
    let start = Instant::now();
    while world.time_tdb_s() < end {
        let next = end.min(world.time_tdb_s() + 32.0 * DAY_S);
        world.advance_to(next).expect("avance");
    }
    start.elapsed().as_secs_f64()
}

/// Ajoute les 10 astres de la scène de référence E2.1 (orbites circulaires ; plan xy, sans incidence sur le coût).
fn add_creator_bodies(world: &mut World) {
    // (nom, masse kg, rayon m, parent : 0 Soleil, 1 étoile A, demi-grand axe au, anomalie en huitièmes de tour)
    let planet =
        |name, earths: f64, radius_m, a_au, k| (name, earths * EARTH_MASS_KG, radius_m, 1, a_au, k);
    let bodies = [
        ("A", SUN_MASS_KG, 6.957e8, 0, 1000.0, 0),
        ("B", 0.3 * SUN_MASS_KG, 2.1e8, 1, 40.0, 0),
        planet("p1", 1.0, 6.371e6, 0.4, 0),
        planet("p2", 1.0, 6.371e6, 0.7, 1),
        planet("p3", 1.0, 6.371e6, 1.0, 2),
        planet("p4", 1.0, 7.0e6, 1.5, 3),
        planet("p5", 1.0, 7.0e6, 2.2, 4),
        planet("p6", 17.0, 2.5e7, 3.2, 5),
        planet("p7", 17.0, 2.5e7, 4.1, 6),
        planet("p8", 17.0, 2.5e7, 5.2, 7),
    ];
    let t_e = world.time_tdb_s() + 10.0;
    let g = pandora_sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2;
    // Étoile A autour du Soleil : position et vitesse relatives à l'objet 0.
    let va = ((GM_SUN_M3_PER_S2 + g * SUN_MASS_KG) / (1000.0 * AU_M)).sqrt();
    let star = ([1000.0 * AU_M, 0.0, 0.0], [0.0, va, 0.0]);
    for (i, (name, mass_kg, radius_m, parent, a_au, k)) in bodies.into_iter().enumerate() {
        let (pos, vel) = if parent == 0 {
            star
        } else {
            let phase = f64::from(k) * std::f64::consts::FRAC_PI_4;
            let (s, c) = (sin(phase), cos(phase));
            let d = a_au * AU_M;
            let v = (g * (SUN_MASS_KG + mass_kg) / d).sqrt();
            (
                [star.0[0] + d * c, star.0[1] + d * s, 0.0],
                [-v * s, star.1[1] + v * c, 0.0],
            )
        };
        world
            .submit(
                EventKind("spawn-body".to_owned()),
                t_e + i as f64,
                json!({
                    "object": (1_u64 << 32) + i as u64, "kind": "planet", "name": name, "region": 0,
                    "mass_kg": mass_kg, "radius_m": radius_m,
                    "trajectory": { "frame": "relative", "reference": 0,
                        "state": { "position_m": pos, "velocity_m_per_s": vel } },
                }),
            )
            .expect("saisie");
    }
}

#[test]
#[ignore = "banc de débit du lot 0 d'E2.1 : profil release, joué seul, voir le doc du fichier"]
fn e21_world_rate() {
    for scene in [26, 36] {
        for threads in [1, 6] {
            let years = 3.0;
            let mut world = product_world(true, true, threads);
            if scene == 36 {
                add_creator_bodies(&mut world);
            }
            advance(&mut world, 0.05 * JULIAN_YEAR_S);
            let wall_s = advance(&mut world, years * JULIAN_YEAR_S);
            println!(
                "E21 scene={scene} threads={threads} s_per_year={:.4} years_per_s={:.4} hash={}",
                wall_s / years,
                years / wall_s,
                &hash_hex(&world)[..16]
            );
        }
    }
}
