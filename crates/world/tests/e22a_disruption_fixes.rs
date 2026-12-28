//! Corrections de revue du lot A3a d'E2.2a (`docs/physics/evenements-astres.md` § 2.1 et § 2.4) : changement de niveau
//! après une rupture, sauvegarde, planète à système vivant sous la limite, plafond de corps massifs, niveau autre que
//! N-corps.

mod p6c_common;
mod p8b_common;

use p6c_common::{norm, quantity_of, sub};
use p8b_common::{Env, kind, registries, t0};
use pandora_content::events::disruption::{Cause, forecast};
use pandora_events::{EventContext, StateLookup};
use pandora_model::{EventId, ObjectId, Region, RegionId, StateVector};
use pandora_scenario::Settings;
use pandora_sim::constants::DAY_S;
use pandora_sim::tidal::fluid_roche_limit_m;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{EventStatus, GameMeta, World};
use serde_json::{Value, json};

const SUN: u64 = 0;
const EARTH: u64 = 3;
const JUPITER: u64 = 6;
const SATURN: u64 = 7;
const IO: u64 = 14;
const TITAN: u64 = 18;

struct WithRegions<'a>(&'a World);

impl StateLookup for WithRegions<'_> {
    fn state(&self, id: ObjectId) -> Option<StateVector> {
        self.0.local_state_of(id, self.0.time_tdb_s())
    }

    fn regions(&self) -> Vec<Region> {
        self.0.regions().to_vec()
    }
}

fn te() -> f64 {
    t0() + DAY_S
}

fn state(w: &World, id: u64) -> StateVector {
    w.local_state_of(ObjectId(id), w.time_tdb_s())
        .expect("état")
}

fn category(w: &World, id: u64) -> String {
    w.objects()
        .get(ObjectId(id))
        .expect("objet")
        .category
        .0
        .clone()
}

fn submit(w: &mut World, t: f64, object: u64, cause: &str) -> EventId {
    w.submit(
        kind("disruption"),
        t,
        json!({ "object": object, "cause": cause }),
    )
    .expect("saisie")
}

fn set_level(w: &mut World, t: f64, level: &str) {
    w.submit(
        kind("set-fidelity"),
        t,
        json!({ "region": 0, "level": level }),
    )
    .expect("niveau");
}

fn reload(env: &Env, w: &World) -> World {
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
    let file = w.to_game(&meta).expect("partie");
    let build = env.build(2, SnapshotPolicy::default());
    let keys: Vec<&str> = w
        .event_statuses()
        .values()
        .filter_map(|s| match s {
            EventStatus::Skipped(r) => Some(r.key),
            _ => None,
        })
        .collect();
    World::from_game(registries(), &build, &file, &keys)
        .expect("rechargement")
        .0
}

fn events_of(w: &World, k: &str) -> Vec<Value> {
    w.event_log()
        .iter()
        .filter(|e| e.kind.0 == k)
        .map(|e| e.payload.clone())
        .collect()
}

fn live(w: &World) -> usize {
    w.live_subsystems(RegionId(0)).expect("région")
}

/// B1 et B2 : après une rupture, un aller-retour par les niveaux Analytic ou Frozen ne rend ni aplatissement ni système à
/// l'amas, et la partie se recharge à chaque palier.
#[test]
fn a_cluster_stays_a_point_mass_through_fidelity_changes() {
    let env = Env::load();
    let mut witness = env.world(2);
    witness.advance_to(te()).expect("avance");
    let all = live(&witness);
    // (astre détruit, son système ne se reforme pas)
    for target in [EARTH, JUPITER, SATURN, IO, TITAN] {
        for mid in ["Analytic", "Frozen"] {
            let mut w = env.world(2);
            submit(&mut w, te(), target, "destroy");
            set_level(&mut w, te() + 3600.0, mid);
            w.advance_to(te() + 7200.0).expect("palier");
            assert_eq!(category(&w, target), "debris_cluster");
            println!("{target} {mid} : palier");
            let mut loaded = reload(&env, &w);
            set_level(&mut w, te() + 10_800.0, "NBody");
            set_level(&mut loaded, te() + 10_800.0, "NBody");
            w.advance_to(te() + 14_400.0).expect("retour N-corps");
            loaded.advance_to(te() + 14_400.0).expect("relu");
            assert_eq!(loaded.state_hash(), w.state_hash(), "{target} {mid}");
            assert!(
                w.zonal_constants(ObjectId(target)).is_none(),
                "{target} {mid}"
            );
            // La Terre n'a pas de sous-système : la Lune est une lune libre.
            let expected = if target == EARTH { all } else { all - 1 };
            assert_eq!(live(&w), expected, "{target} {mid} : système non reformé");
            println!("{target} {mid} : retour");
            let mut back = reload(&env, &w);
            let after = te() + 5.0 * DAY_S;
            w.advance_to(after).expect("suite");
            back.advance_to(after).expect("suite du relu");
            assert_eq!(back.state_hash(), w.state_hash(), "{target} {mid}");
        }
    }
}

/// État de `body` posé à `x a_fluide` de `centre`, sur une orbite circulaire (ou 1,3 fois plus rapide).
fn posed_below(w: &World, centre: u64, body: u64, x: f64, speed: f64) -> Value {
    let q = |id, k| quantity_of(w, id, k).expect("grandeur");
    let limit = fluid_roche_limit_m(q(body, "radius"), q(centre, "gm"), q(body, "gm"));
    let (a, b) = (state(w, centre), state(w, body));
    let r = sub(b.position_m, a.position_m);
    let u = r.map(|x| x / norm(r));
    let h = (u[0] * u[0] + u[1] * u[1]).sqrt();
    let t = [-u[1] / h, u[0] / h, 0.0];
    let d = x * limit;
    let v = speed * ((q(centre, "gm") + q(body, "gm")) / d).sqrt();
    let position: [f64; 3] = std::array::from_fn(|k| a.position_m[k] + d * u[k]);
    let velocity: [f64; 3] = std::array::from_fn(|k| a.velocity_m_per_s[k] + v * t[k]);
    json!({ "object": body, "state": { "position_m": position, "velocity_m_per_s": velocity } })
}

/// M1 : une planète à système vivant posée sous la limite du Soleil est rompue à `t_e`.
#[test]
fn a_planet_with_a_live_system_posed_under_the_limit_is_disrupted_at_t_e() {
    let env = Env::load();
    for body in [EARTH, JUPITER, SATURN] {
        for x in [0.999, 0.9] {
            let mut w = env.world(2);
            w.advance_to(te()).expect("avance");
            let payload = posed_below(&w, SUN, body, x, 1.0);
            w.submit(kind("modify-body"), te(), payload)
                .expect("saisie");
            let out = w.advance_to(te() + 3600.0).expect("avance");
            assert!(out.skipped.is_empty(), "{body} {x} : {:?}", out.skipped);
            let events: Vec<_> = w
                .event_log()
                .iter()
                .filter(|e| e.kind.0 == "disruption")
                .collect();
            assert_eq!(events.len(), 1, "{body} à {x} a_fluide");
            assert_eq!(events[0].epoch_tdb_s.to_bits(), te().to_bits());
            assert_eq!(category(&w, body), "debris_cluster");
        }
    }
}

/// Direction (dans le plan `xy`) de la planète vue du barycentre de son système : une plongée dans cette direction met la
/// planète au plus loin de la limite à l'instant où le barycentre la franchit.
fn away_from_barycentre(env: &Env, planet: u64, moons: &[u64]) -> [f64; 3] {
    let mut w = env.world(2);
    w.advance_to(te()).expect("avance");
    let gm = |id| quantity_of(&w, id, "gm").expect("gm");
    let total: f64 = gm(planet) + moons.iter().map(|m| gm(*m)).sum::<f64>();
    let p = state(&w, planet).position_m;
    let offset: [f64; 3] = std::array::from_fn(|k| {
        -moons
            .iter()
            .map(|m| gm(*m) * (state(&w, *m).position_m[k] - p[k]))
            .sum::<f64>()
            / total
    });
    let flat = [offset[0], offset[1], 0.0];
    flat.map(|x| x / norm(flat))
}

/// M1, franchissement naturel : la détection porte sur le barycentre du système, la rupture n'est pas ignorée pour autant.
#[test]
fn a_planet_with_a_live_system_plunging_under_the_limit_is_disrupted() {
    let env = Env::load();
    for body in [EARTH, JUPITER, SATURN] {
        let moons: &[u64] = match body {
            EARTH => &[4],
            JUPITER => &[14, 15, 16, 17],
            _ => &[TITAN],
        };
        for dir in [
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [-1.0, 0.0, 0.0],
            [0.0, -1.0, 0.0],
            away_from_barycentre(&env, body, moons),
        ] {
            let mut w = env.world(2);
            w.advance_to(te()).expect("avance");
            let q = |id, k| quantity_of(&w, id, k).expect("grandeur");
            let limit = fluid_roche_limit_m(q(body, "radius"), q(SUN, "gm"), q(body, "gm"));
            let mu = q(SUN, "gm") + q(body, "gm");
            let (periapsis, a, d): (f64, f64, f64) = (0.8 * limit, 60.0 * limit, 1.02 * limit);
            let vt = (mu * periapsis * (2.0 - periapsis / a)).sqrt() / d;
            let vr = -(mu * (2.0 / d - 1.0 / a) - vt * vt).sqrt();
            let t = [-dir[1], dir[0], 0.0];
            let sun = state(&w, SUN);
            let position: [f64; 3] = std::array::from_fn(|k| sun.position_m[k] + d * dir[k]);
            let velocity: [f64; 3] =
                std::array::from_fn(|k| sun.velocity_m_per_s[k] + vr * dir[k] + vt * t[k]);
            w.submit(
                kind("modify-body"),
                te(),
                json!({ "object": body, "state": {
                    "position_m": position, "velocity_m_per_s": velocity } }),
            )
            .expect("saisie");
            let out = w.advance_to(te() + 0.3 * DAY_S).expect("avance");
            assert!(out.skipped.is_empty(), "{body} {dir:?} : {:?}", out.skipped);
            assert_eq!(events_of(&w, "disruption").len(), 1, "{body} {dir:?}");
            assert_eq!(category(&w, body), "debris_cluster");
        }
    }
}

/// EVA § 2.1 : planète naine rompue à partir de 500 km de rayon (Pluton), avertie en dessous (Cérès).
#[test]
fn pluto_is_disrupted_and_ceres_is_only_warned() {
    let env = Env::load();
    for (body, broken) in [(10, true), (11, false)] {
        let mut w = env.world(2);
        w.advance_to(te()).expect("avance");
        let payload = posed_below(&w, SUN, body, 0.9, 1.0);
        w.submit(kind("modify-body"), te(), payload)
            .expect("saisie");
        let out = w.advance_to(te() + 3600.0).expect("avance");
        assert!(out.skipped.is_empty(), "{body} : {:?}", out.skipped);
        assert_eq!(
            events_of(&w, "disruption").len(),
            usize::from(broken),
            "{body}"
        );
        assert_eq!(events_of(&w, "tidal-warning").is_empty(), broken, "{body}");
    }
}

fn spawn(w: &mut World, name: &str, mass_kg: f64, radius_m: f64, state: StateVector) -> EventId {
    w.submit(
        kind("spawn-body"),
        te(),
        json!({ "object": 0, "kind": "planet", "name": name, "region": 0, "mass_kg": mass_kg,
            "radius_m": radius_m,
            "trajectory": { "frame": "relative", "reference": SUN, "state": {
                "position_m": state.position_m, "velocity_m_per_s": state.velocity_m_per_s } } }),
    )
    .expect("saisie")
}

/// M2 : au plafond de corps massifs, la rupture donne un seul amas au lieu d'être ignorée.
#[test]
fn at_the_massive_body_cap_a_disruption_gives_one_cluster() {
    let env = Env::load();
    let mut w = env.world(2);
    w.advance_to(te()).expect("avance");
    let (mass, radius) = (5.97e24_f64, 6.371e6_f64);
    let (gm, gs) = (6.6743e-11 * mass, quantity_of(&w, SUN, "gm").expect("gm"));
    let limit = fluid_roche_limit_m(radius, gs, gm);
    let (mu, q, a, d) = (
        gm + gs,
        0.8 * limit,
        2.6 * pandora_sim::constants::AU_M,
        1.8 * limit,
    );
    let vt = (mu * q * (2.0 - q / a)).sqrt() / d;
    let vr = -(mu * (2.0 / d - 1.0 / a) - vt * vt).sqrt();
    let dive = StateVector {
        position_m: [d, 0.0, 0.0],
        velocity_m_per_s: [vr, vt, 0.0],
    };
    spawn(&mut w, "Icare", mass, radius, dive);
    w.advance_to(te()).expect("avance");
    for k in 0..60u32 {
        let far = StateVector {
            position_m: [1.0e13 + 1.0e11 * f64::from(k), 1.0e12, 0.0],
            velocity_m_per_s: [0.0, 10.0, 0.0],
        };
        let id = spawn(&mut w, &format!("C{k}"), 1.0e10, 1.0, far);
        w.advance_to(te()).expect("avance");
        if w.event_status(id) != Some(EventStatus::Applied) {
            break;
        }
    }
    let out = w.advance_to(te() + 0.5 * DAY_S).expect("avance");
    assert!(out.skipped.is_empty(), "{:?}", out.skipped);
    let events = events_of(&w, "disruption");
    assert_eq!(events.len(), 1);
    assert_eq!(
        events[0]["record"]["clusters"].as_array().map(Vec::len),
        Some(1),
        "{}",
        events[0]
    );
    // Le rejeu rend les mêmes bits et la même charge utile.
    let hash = w.state_hash();
    let t = w.time_tdb_s();
    w.rewind_to(te() - 10.0).expect("retour");
    w.advance_to(t).expect("rejeu");
    assert_eq!(w.state_hash(), hash);
    assert_eq!(events_of(&w, "disruption"), events);
}

/// m1 et m2 : hors du niveau N-corps, refus à la saisie avec sa clé ; un événement ignoré ne garde pas de `record`.
#[test]
fn outside_n_body_a_disruption_is_refused_and_a_skipped_one_keeps_no_record() {
    let env = Env::load();
    let mut w = env.world(2);
    w.advance_to(te()).expect("avance");
    set_level(&mut w, te(), "Analytic");
    w.advance_to(te()).expect("niveau");
    let refused = w
        .submit(
            kind("disruption"),
            te(),
            json!({ "object": EARTH, "cause": "destroy" }),
        )
        .expect_err("refus à la saisie");
    assert_eq!(refused.message_key(), "event-requires-n-body");
    // La prévision rend la même erreur, lue avec les régions du monde.
    let registries = registries();
    let states = WithRegions(&w);
    let ctx = EventContext {
        t_tdb_s: w.time_tdb_s(),
        event: EventId(0),
        objects: w.objects(),
        states: &states,
        categories: &registries.categories,
        first_runtime_object_id: pandora_data::FIRST_RUNTIME_OBJECT_ID,
        known_message_keys: &[],
    };
    let error = forecast(&ctx, ObjectId(EARTH), Cause::Forced).expect_err("prévision refusée");
    assert_eq!(error.message_key(), "event-requires-n-body");

    let mut w = env.world(2);
    let id = submit(&mut w, te(), EARTH, "destroy");
    w.advance_to(te()).expect("destruction");
    assert!(w.event_log().get(id).expect("événement").payload["record"].is_object());
    set_level(&mut w, te() - 3600.0, "Analytic");
    w.advance_to(te()).expect("rejeu");
    match w.event_status(id) {
        Some(EventStatus::Skipped(r)) => assert_eq!(r.key, "event-requires-n-body"),
        other => panic!("{other:?}"),
    }
    assert!(
        w.event_log().get(id).expect("événement").payload["record"].is_null(),
        "record périmé"
    );
}

/// Le même journal donne la même suite, quelle que soit l'histoire de la session : Saturne détruite, aller-retour de niveau,
/// retour avant la destruction, puis Titan détruit.
#[test]
fn a_past_disruption_undone_by_a_rewind_leaves_no_trace_in_the_dissolution_rule() {
    let env = Env::load();
    let mut w = env.world(2);
    w.advance_to(t0() + 0.5 * DAY_S).expect("avance");
    let all = live(&w);
    let id = submit(&mut w, te(), SATURN, "destroy");
    let levels = [("Frozen", 1.0), ("NBody", 2.0)].map(|(level, days)| {
        let payload = json!({ "region": 0, "level": level });
        w.submit(kind("set-fidelity"), te() + days * DAY_S, payload)
            .expect("niveau")
    });
    w.advance_to(te() + 3.0 * DAY_S).expect("avance");
    assert_eq!(live(&w), all - 1);
    w.rewind_to(t0() + 0.5 * DAY_S).expect("retour");
    for e in levels.into_iter().chain([id]) {
        w.cancel(e).expect("annulation");
    }
    let mut fresh = env.world(2);
    fresh.advance_to(t0() + 0.5 * DAY_S).expect("avance");
    let after = te() + 5.0 * DAY_S;
    for world in [&mut w, &mut fresh] {
        submit(world, te(), TITAN, "destroy");
        world.advance_to(after).expect("suite");
        assert_eq!(live(world), all - 1, "le système de Saturne est dissous");
    }
    assert_eq!(w.state_hash(), fresh.state_hash());
}
