//! Lot 1a d'E2.1 (spec 005 ; ADR-0032 point 4, G-7, partie données de CA-186) : l'aspect ne dépend jamais du nom.
//!
//! La clé d'un corps réel dérive de son `horizons_id` et reste la clé de texture d'avant (le nom anglais en minuscules) ;
//! un corps sans `horizons_id` n'en a aucune.

mod p8b_common;

use p8b_common::{Env, kind, t0};
use pandora_model::RenderHint;
use pandora_sim::constants::DAY_S;
use pandora_world::{FrameState, World};
use serde_json::json;

fn frame_at(world: &World, t_tdb_s: f64) -> FrameState {
    let mut frame = FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    };
    world.publish(t_tdb_s, &mut frame).expect("publication");
    frame
}

fn assert_real_keys_are_the_lowercase_names(env: &Env, bodies: usize) {
    let world = env.world(2);
    let frame = frame_at(&world, t0());
    let real: Vec<_> = frame
        .objects
        .iter()
        .filter(|o| o.horizons_id.is_some())
        .collect();
    assert_eq!(real.len(), bodies);
    for sample in real {
        let name = &world.objects().get(sample.id).expect("objet").name;
        assert_eq!(
            sample.hint,
            RenderHint::Sphere {
                texture: Some(name.to_lowercase())
            },
            "{name} ({:?})",
            sample.horizons_id
        );
    }
}

#[test]
fn the_26_real_bodies_keep_their_texture_key() {
    assert_real_keys_are_the_lowercase_names(&Env::load(), 26);
}

#[test]
fn the_e11_bodies_with_barycentre_numbers_keep_their_texture_key() {
    assert_real_keys_are_the_lowercase_names(&Env::load_e11(), 14);
}

#[test]
fn a_created_body_named_like_a_real_one_has_no_real_aspect() {
    let env = Env::load();
    let mut world = env.world(2);
    let names = ["Earth", "Saturn", "Sun", "test:cube:x"];
    for (k, name) in names.iter().enumerate() {
        let payload = json!({
            "object": 1_u64 << 32, "kind": "planet", "name": name, "region": 0,
            "mass_kg": 5.972e24, "radius_m": 6.371e6,
            "trajectory": { "frame": "barycentric", "state": {
                "position_m": [-1.0e13, 2.0e12 + 1.0e11 * k as f64, 0.0],
                "velocity_m_per_s": [0.0, 0.0, 0.0] } },
        });
        world
            .submit(kind("spawn-body"), t0() + DAY_S, payload)
            .expect("saisie");
    }
    world.advance_to(t0() + 2.0 * DAY_S).expect("avance");
    let frame = frame_at(&world, t0() + 2.0 * DAY_S);
    let created: Vec<_> = frame
        .objects
        .iter()
        .filter(|o| o.horizons_id.is_none())
        .collect();
    assert_eq!(created.len(), names.len());
    for sample in created {
        assert_eq!(sample.hint, RenderHint::Sphere { texture: None });
    }
}
