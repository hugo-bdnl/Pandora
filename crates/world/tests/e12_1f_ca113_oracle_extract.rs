//! Lot 1f d'E1.2, CA-113 : extraction des états du monde pour l'ORACLE indépendant de l'instant d'impact de Titan sur Saturne
//! (`tools/physics-lab/e12_1f_ca113_oracle.py`). Ne contrôle rien : imprime, en hexadécimal (`f64::to_bits`), l'état exact
//! à `t_e` de Saturne, de Titan et de tous les autres corps du monde, les constantes du système de Saturne et quelques états
//! relatifs du monde pendant la chute (diagnostic seulement, jamais une référence).
//!
//! Lancement : `cargo nextest run -p pandora-world --test e12_1f_ca113_oracle_extract --run-ignored only --no-capture --locked`
//! puis copier les lignes `ORACLE ` dans `tools/physics-lab/e12_1f_ca113_state.txt`.

mod e12_1d_common;

use e12_1d_common::{T0_TDB_S, product_world, real};
use pandora_events::{EventKind, EventOrigin};
use pandora_model::{ObjectId, PropertyKey};
use pandora_sim::constants::DAY_S;
use pandora_world::World;
use pandora_world::solar_systems::systems_context;
use serde_json::json;

const SATURN: ObjectId = ObjectId(7);
const TITAN: ObjectId = ObjectId(18);

fn hex3(v: [f64; 3]) -> String {
    v.iter()
        .map(|x| format!("{:016x}", x.to_bits()))
        .collect::<Vec<_>>()
        .join(" ")
}

fn h(x: f64) -> String {
    format!("{:016x}", x.to_bits())
}

fn line(tag: &str, rest: &str) {
    println!("ORACLE {tag} {rest}");
}

fn state_line(world: &World, tag: &str, id: ObjectId, t: f64) {
    let s = world.local_state_of(id, t).expect("état");
    line(
        tag,
        &format!(
            "{} {} {} {}",
            id.0,
            h(t),
            hex3(s.position_m),
            hex3(s.velocity_m_per_s)
        ),
    );
}

#[test]
#[ignore = "extraction pour l'oracle CA-113, lancée à la main"]
fn extract_the_state_of_the_fall_of_titan() {
    let (_, ds) = real();
    let context = systems_context(&ds).expect("contexte").expect("systèmes");
    let def = context
        .defs
        .iter()
        .find(|d| d.planet == SATURN)
        .expect("Saturne");
    let (a, c) = def.equatorial_polar_m.expect("ellipsoïde");
    line(
        "DEF",
        &format!(
            "mu_alone={} mu_eff={} member_gm={} r_ref={} j2={} j4={} dj2={} dj4={} figure_k={} a={} c={} members={:?} titan_radius={}",
            h(def.mu_planet_alone_m3_per_s2),
            h(def.mu_planet_effective_m3_per_s2),
            h(def.member_gm_m3_per_s2[0]),
            h(def.r_ref_m),
            h(def.j2),
            h(def.j4),
            h(def.delta_j2),
            h(def.delta_j4),
            h(def.figure_k_m2[0]),
            h(a),
            h(c),
            def.members.iter().map(|m| m.0).collect::<Vec<_>>(),
            h(def.member_radius_m[0]),
        ),
    );
    let t_e = T0_TDB_S + 5.0 * DAY_S;
    for k in 0..=4 {
        let t = t_e + f64::from(k) * 50_000.0;
        line(
            "POLE",
            &format!("{} {}", h(t), hex3(def.pole.direction_at(t))),
        );
    }

    let mut world = product_world(true, false, 2);
    world.advance_to(t_e).expect("avance");
    // Tous les corps du monde à t_e (avant l'événement) : GM et état local.
    for object in world.objects().iter() {
        let gm = object
            .properties
            .get(&PropertyKey::new("gm"))
            .map_or(0.0, |q| q.value_si);
        if let Some(s) = world.local_state_of(object.id, t_e) {
            line(
                "BODY",
                &format!(
                    "{} {} {} {} {}",
                    object.id.0,
                    object.name.replace(' ', "_"),
                    h(gm),
                    hex3(s.position_m),
                    hex3(s.velocity_m_per_s)
                ),
            );
        }
    }
    // L'événement, identique à `titan_setup` de `e12_1f_ca113_members.rs`.
    let (saturn, titan) = (
        world.local_state_of(SATURN, t_e).expect("Saturne"),
        world.local_state_of(TITAN, t_e).expect("Titan"),
    );
    let rel: [f64; 3] = std::array::from_fn(|k| titan.position_m[k] - saturn.position_m[k]);
    let n = (rel[0] * rel[0] + rel[1] * rel[1] + rel[2] * rel[2]).sqrt();
    let toward = rel.map(|x| -x / n);
    let velocity: Vec<f64> = (0..3)
        .map(|k| saturn.velocity_m_per_s[k] + 3.0e3 * toward[k])
        .collect();
    line(
        "INTENDED_TITAN_VELOCITY",
        &hex3([velocity[0], velocity[1], velocity[2]]),
    );
    world
        .submit(
            EventKind("modify-body".to_owned()),
            t_e,
            json!({ "object": TITAN.0, "state": {
                "position_m": titan.position_m, "velocity_m_per_s": velocity } }),
        )
        .expect("événement");
    world.advance_to(t_e + 1.0).expect("avance");
    // États après l'événement, lus à t_e et t_e + 1 s.
    for t in [t_e, t_e + 1.0] {
        state_line(&world, "AFTER_SATURN", SATURN, t);
        state_line(&world, "AFTER_TITAN", TITAN, t);
    }
    world.advance_to(T0_TDB_S + 11.0 * DAY_S).expect("avance");
    let t_c = world
        .event_log()
        .iter()
        .find(|e| e.origin == EventOrigin::Simulation && e.kind.0 == "impact")
        .expect("impact")
        .epoch_tdb_s;
    line("TC", &format!("{} {}", h(t_c), t_c - t_e));
    // Diagnostic : états du monde pendant la chute (rejoué depuis t_e + 1 s).
    world.rewind_to(t_e + 1.0).expect("retour");
    let mut t = t_e + 20_000.0;
    while t < t_c {
        world.advance_to(t).expect("avance");
        state_line(&world, "TRACK_SATURN", SATURN, t);
        state_line(&world, "TRACK_TITAN", TITAN, t);
        t += 20_000.0;
    }
    let before = t_c.next_down();
    world.advance_to(before).expect("avance");
    state_line(&world, "TRACK_SATURN", SATURN, before);
    state_line(&world, "TRACK_TITAN", TITAN, before);
}
