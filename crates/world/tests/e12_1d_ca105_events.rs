//! Lot 1d d'E1.2, CA-105 : scène E1.2 (26 corps, sous-systèmes), dix ans avec au moins un événement de chaque type et une
//! dissolution : deux exécutions, même binaire, état bit-identique.
//!
//! Le script est celui de CA-23 (`crates/sim-cli/tests/fixtures/ca23-p6-script.json` : `modify-body`, `remove-body`,
//! `set-fidelity`, `spawn-body`, avec ses `impact` et `tidal-warning`), plus un corps massif (`spawn-body`, planète de 10^22 kg)
//! créé à 0,2 au de Jupiter au jour 100 : intrusion dans sa sphère de Hill, donc la dissolution de son système. Les masses-tests
//! sont celles de l'échantillon versionné (dix-huit) ; le jeu complet est exercé par `e12_1d_ca105.rs`.
//!
//! | Test | Contrôle |
//! |---|---|
//! | `ten_years_with_every_event_type_and_a_dissolution_is_bit_identical_twice` | deux exécutions de 10 ans : même hachage D7, même journal ; types et dissolution présents |

mod p5a_common;

use std::path::PathBuf;

use p5a_common::{Fixture, kind, t0};
use pandora_events::EventOrigin;
use pandora_model::RegionId;
use pandora_model::galactic::solar_system_origin;
use pandora_sim::constants::{AU_M, DAY_S, JULIAN_YEAR_S};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{EventStatus, SolarBuild, World, WorldConfig};
use serde_json::{Value, json};
use std::sync::Arc;

fn script_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../sim-cli/tests/fixtures/ca23-p6-script.json")
}

/// Jupiter : identifiant de l'objet du monde du produit (`data/bodies/`).
const JUPITER: u64 = 6;

/// `(jours après T0, type, charge utile)` : le script de CA-23 puis l'intrusion, triés par date.
fn entries() -> Vec<(f64, String, Value)> {
    let text = std::fs::read_to_string(script_path()).expect("script");
    let doc: Value = serde_json::from_str(&text).expect("JSON");
    let mut entries: Vec<(f64, String, Value)> = doc
        .as_array()
        .expect("tableau")
        .iter()
        .map(|e| {
            (
                e["offset_days"].as_f64().expect("offset_days"),
                e["kind"].as_str().expect("kind").to_owned(),
                e["payload"].clone(),
            )
        })
        .collect();
    let v = (1.266_865_3e17_f64 / (0.2 * AU_M)).sqrt();
    entries.push((
        100.0,
        "spawn-body".to_owned(),
        json!({
            "object": 4_294_967_296_u64 + 100, "kind": "planet", "name": "Intrus", "region": 0,
            "mass_kg": 1.0e22, "radius_m": 1.0e6,
            "trajectory": { "frame": "relative", "reference": JUPITER,
                "state": { "position_m": [0.2 * AU_M, 0.0, 0.0], "velocity_m_per_s": [0.0, v, 0.0] } },
        }),
    ));
    entries.sort_by(|a, b| a.0.total_cmp(&b.0));
    entries
}

/// Monde du produit : registres livrés (`spawn-body`, `impact`, ...), 26 corps, sous-systèmes, dix-huit masses-tests.
fn product_world(fx: &Fixture, threads: usize) -> World {
    let build = SolarBuild {
        root: &fx.root,
        ds: &fx.ds,
        test_masses: Some(Arc::clone(&fx.index)),
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads,
        },
    };
    let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
    World::new_solar(registries, &build, t0(), &mut |_| {}).expect("monde")
}

fn run(fx: &Fixture, threads: usize) -> (String, Vec<String>, usize, usize) {
    let mut world: World = product_world(fx, threads);
    let mut ids = Vec::new();
    for (days, k, payload) in entries() {
        let epoch = t0() + days * DAY_S;
        world.advance_to(epoch).expect("avance");
        ids.push(world.submit(kind(&k), epoch, payload).expect("saisie"));
    }
    world
        .advance_to(t0() + 10.0 * JULIAN_YEAR_S)
        .expect("avance");
    let skipped = ids
        .iter()
        .filter(|id| matches!(world.event_status(**id), Some(EventStatus::Skipped(_))))
        .count();
    let kinds: Vec<String> = world.event_log().iter().map(|e| e.kind.0.clone()).collect();
    let dissolutions = world
        .event_log()
        .iter()
        .filter(|e| e.kind.0 == "dissolve-subsystem" && e.origin == EventOrigin::Simulation)
        .count();
    let live = world.live_subsystems(RegionId(0)).expect("région");
    let hash: String = world
        .state_hash()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(skipped, 0, "aucun événement ignoré");
    let _ = live;
    (hash, kinds, dissolutions, live)
}

#[test]
fn ten_years_with_every_event_type_and_a_dissolution_is_bit_identical_twice() {
    let fx = Fixture::load();
    let (first, second) = (run(&fx, 6), run(&fx, 6));
    for required in [
        "modify-body",
        "remove-body",
        "set-fidelity",
        "spawn-body",
        "impact",
        "tidal-warning",
        "dissolve-subsystem",
    ] {
        assert!(
            first.1.iter().any(|k| k == required),
            "type absent : {required}"
        );
    }
    assert_eq!(first.2, 1, "une dissolution");
    assert_eq!(first.3, 4, "quatre systèmes vivants à la fin");
    println!(
        "CA-105, dix ans, événements de chaque type et une dissolution : {}",
        first.0
    );
    assert_eq!(first.0, second.0, "deux exécutions : même hachage D7");
    assert_eq!(first.1, second.1, "deux exécutions : même journal");
}
