//! Lot A3a d'E2.2a, part moteur de CA-231 à 235 : rupture par marée, rupture forcée et « Détruire »
//! (`docs/physics/evenements-astres.md` § 2 ; `TOL-92`, `TOL-93`, `TOL-21` ; `effets-visuels.md` § 7).

mod p6c_common;
mod p8b_common;

use std::sync::Arc;

use p6c_common::{
    GM_EARTH, R_EARTH_M, R_SUN_M, categories, config, massive, norm, object, quantity_of, sub,
};
use p8b_common::{Env, kind, registries, t0, through_file};
use pandora_content::events::disruption::{Cause, Forecast, forecast};
use pandora_data::InitialConditions;
use pandora_events::{EventContext, EventEnvelope, EventOrigin, StateLookup, SystemCause, Verdict};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{EventId, ObjectId, StateVector, Unit};
use pandora_scenario::Settings;
use pandora_scenario::save::SaveFile;
use pandora_sim::constants::{AU_M, DAY_S, GM_SUN_M3_PER_S2, JULIAN_YEAR_S};
use pandora_sim::tidal::fluid_roche_limit_m;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::world::{RegionBuild, solar_nbody_region};
use pandora_world::{AdvanceReport, EventStatus, GameMeta, World};
use serde_json::{Value, json};

const STAR: u64 = 0;
const BODY: u64 = 1;
/// `d / a_fluide` du périastre d'EVA § 2.3.
const DEEP: f64 = 0.7;
/// `TOL-92` (a) : instant analytique, s.
const ANALYTIC_S: f64 = 66_149_858.218_154;

fn limit_m() -> f64 {
    fluid_roche_limit_m(R_EARTH_M, GM_SUN_M3_PER_S2, GM_EARTH)
}

fn mu() -> f64 {
    GM_SUN_M3_PER_S2 + GM_EARTH
}

/// Orbite de demi-grand axe `a`, périastre `q`, à la distance `r0`, en approche (`r0 = None` : à l'apoastre).
fn inbound(a: f64, q: f64, r0: Option<f64>) -> StateVector {
    let apo = 2.0 * a - q;
    let r = r0.unwrap_or(apo);
    let speed2 = mu() * (2.0 / r - 1.0 / a);
    let h2 = mu() * q * (2.0 - q / a);
    let tangential = (h2.sqrt()) / r;
    let radial = (speed2 - tangential * tangential).max(0.0).sqrt();
    StateVector {
        position_m: [r, 0.0, 0.0],
        velocity_m_per_s: [-radial, tangential, 0.0],
    }
}

/// Soleil et un corps de masse et de rayon terrestres, de catégorie `category` (masse-test : 1 km).
fn two_bodies(category: &str, s: StateVector, solar_1pn: bool, threads: usize) -> World {
    two_bodies_of(category, R_EARTH_M, s, solar_1pn, threads)
}

fn two_bodies_of(
    category: &str,
    radius_m: f64,
    s: StateVector,
    solar_1pn: bool,
    threads: usize,
) -> World {
    let rest = StateVector {
        position_m: [0.0; 3],
        velocity_m_per_s: [0.0; 3],
    };
    let body = if category == "test_mass" {
        let props = [("mass", 1.0e13, Unit::Kg), ("radius", 1.0e3, Unit::M)];
        (object(BODY, category, None, &props), s)
    } else {
        massive(BODY, category, GM_EARTH, radius_m, s)
    };
    let init = InitialConditions {
        t0_tdb_s: 0.0,
        grid_epoch_tdb_s: 0.0,
        objects: vec![massive(STAR, "star", GM_SUN_M3_PER_S2, R_SUN_M, rest), body],
        systems: Vec::new(),
        oblate: Vec::new(),
        digests: Vec::new(),
    };
    World::new_with_factory(
        categories(),
        init,
        solar_system_origin(),
        config(threads),
        move |build: &RegionBuild| {
            let mut build = build.clone();
            build.solar_1pn = solar_1pn;
            solar_nbody_region(&build, threads)
        },
    )
    .expect("monde")
    .with_registries(Arc::new(pandora_content::builtin().expect("registres")))
}

fn events_of(w: &World, k: &str) -> Vec<EventEnvelope> {
    w.event_log()
        .iter()
        .filter(|e| e.kind.0 == k)
        .cloned()
        .collect()
}

fn category(w: &World, id: u64) -> String {
    w.objects()
        .get(ObjectId(id))
        .expect("objet")
        .category
        .0
        .clone()
}

fn state(w: &World, id: u64) -> StateVector {
    w.local_state_of(ObjectId(id), w.time_tdb_s())
        .expect("état")
}

fn record(e: &EventEnvelope) -> &Value {
    &e.payload["record"]
}

fn number(v: &Value) -> f64 {
    v.as_f64().expect("nombre")
}

fn vector(v: &Value) -> [f64; 3] {
    std::array::from_fn(|k| number(&v[k]))
}

fn report_of(out: &AdvanceReport, id: EventId) -> &pandora_events::Report {
    &out.reports
        .iter()
        .find(|(e, _)| *e == id)
        .expect("rapport")
        .1
}

fn warns(out: &AdvanceReport, id: EventId, key: &str) -> bool {
    report_of(out, id).warnings.iter().any(|w| w.0 == key)
}

fn cube(x: f64) -> f64 {
    x * x * x
}

#[test]
fn ca231_the_world_disrupts_at_the_analytic_instant() {
    let q = DEEP * limit_m();
    let mut w = two_bodies("planet", inbound(2.6 * AU_M, q, None), false, 1);
    w.advance_to(ANALYTIC_S + DAY_S).expect("avance");
    let events = events_of(&w, "disruption");
    assert_eq!(
        events.len(),
        1,
        "{:?}",
        w.event_log().iter().collect::<Vec<_>>()
    );
    assert_eq!(events[0].origin, EventOrigin::Simulation);
    let gap = events[0].epoch_tdb_s - ANALYTIC_S;
    println!(
        "TOL-92 (a), monde : écart {:.3} ms (tolérance 1 ms)",
        gap * 1.0e3
    );
    assert!(gap.abs() <= 1.0e-3);
    assert!(events_of(&w, "tidal-warning").is_empty());
}

#[test]
fn ca231_an_orbit_one_percent_above_the_limit_is_never_disrupted() {
    let d = 1.01 * limit_m();
    let s = StateVector {
        position_m: [d, 0.0, 0.0],
        velocity_m_per_s: [0.0, (mu() / d).sqrt(), 0.0],
    };
    let mut w = two_bodies("planet", s, true, 1);
    w.advance_to(10.0 * JULIAN_YEAR_S).expect("avance");
    assert!(w.event_log().iter().next().is_none(), "aucun événement");
    assert_eq!(category(&w, BODY), "planet");
}

#[test]
fn ca232_two_clusters_keep_mass_and_momentum_then_one_leaves() {
    let start = inbound(2.6 * AU_M, DEEP * limit_m(), Some(2.0e9));
    let mut probe = two_bodies("planet", start, true, 1);
    let out = probe.advance_to(10.0 * DAY_S).expect("avance");
    let events = events_of(&probe, "disruption");
    assert_eq!(events.len(), 1);
    let (event, t_e) = (events[0].clone(), events[0].epoch_tdb_s);
    let record = record(&event);
    assert_eq!(record["cause"], "tide");
    assert_eq!(record["off_model"], false);
    assert_eq!(record["category"], "planet");
    let ids: Vec<u64> = record["clusters"]
        .as_array()
        .expect("amas")
        .iter()
        .map(|v| v.as_u64().expect("id"))
        .collect();
    assert_eq!(ids, [BODY, (1 << 31) + BODY]);
    assert!(warns(
        &out,
        event.id,
        "event-warning-disruption-two-clusters"
    ));
    assert!(warns(&out, event.id, "event-warning-disruption-dispersal"));
    assert!(!warns(&out, event.id, "event-warning-disruption-off-model"));
    let table = report_of(&out, event.id).system.clone().expect("tableau");
    assert_eq!(table.cause, SystemCause::Disruption);
    for id in &ids {
        let row = table
            .bodies
            .iter()
            .find(|b| b.body.id.0 == *id)
            .expect("ligne");
        assert_eq!(row.verdict, Verdict::Disrupted);
    }

    let mut hashes = Vec::new();
    for threads in [1, 6] {
        let mut w = two_bodies("planet", start, true, threads);
        w.advance_to(t_e).expect("avance");
        let (sun, a, b) = (state(&w, STAR), state(&w, ids[0]), state(&w, ids[1]));
        let gm = |id| quantity_of(&w, id, "gm").expect("gm");
        let (ma, mb) = (gm(ids[0]), gm(ids[1]));
        assert!(ma >= mb, "le plus lourd garde l'identifiant");
        let mass = number(&record["mu_m3_per_s2"]);
        assert_eq!(mass.to_bits(), GM_EARTH.to_bits());
        let dm = (ma + mb - mass).abs() / mass;
        let rel_r = vector(&record["primary"]["relative_position_m"]);
        let rel_v = vector(&record["primary"]["relative_velocity_m_per_s"]);
        let momentum: [f64; 3] = std::array::from_fn(|k| {
            ma * a.velocity_m_per_s[k] + mb * b.velocity_m_per_s[k]
                - mass * (sun.velocity_m_per_s[k] + rel_v[k])
        });
        let centre: [f64; 3] = std::array::from_fn(|k| {
            ma * a.position_m[k] + mb * b.position_m[k] - mass * (sun.position_m[k] + rel_r[k])
        });
        let dp = norm(momentum) / (mass * norm(rel_v));
        let dx = norm(centre) / (mass * norm(rel_r));
        println!("TOL-21 : dM/M = {dm:.1e}, dP/P = {dp:.1e}, dX = {dx:.1e}");
        assert!(dm <= 1.0e-12 && dp <= 1.0e-12 && dx <= 1.0e-12);
        // Rayons à densité constante.
        let radius = |id| quantity_of(&w, id, "radius").expect("rayon");
        let volume = cube(radius(ids[0])) + cube(radius(ids[1]));
        assert!((volume / cube(R_EARTH_M) - 1.0).abs() < 1.0e-12);

        let span = 60.0 * (cube(norm(rel_r)) / mu()).sqrt();
        w.advance_to(t_e + span).expect("suite");
        let energy = |id: u64| {
            let (s, c) = (state(&w, STAR), state(&w, id));
            let v = norm(sub(c.velocity_m_per_s, s.velocity_m_per_s));
            0.5 * v * v - GM_SUN_M3_PER_S2 / norm(sub(c.position_m, s.position_m))
        };
        let energies = [energy(ids[0]), energy(ids[1])];
        assert!(
            energies.iter().filter(|e| **e < 0.0).count() == 1,
            "{energies:?}"
        );
        assert_eq!(events_of(&w, "disruption").len(), 1);
        assert!(events_of(&w, "tidal-warning").is_empty());
        hashes.push(w.state_hash());
    }
    assert_eq!(hashes[0], hashes[1], "1 et 6 fils");

    // Retour avant la rupture puis rejeu : mêmes bits, mêmes identifiants, mêmes données.
    let reference = (probe.state_hash(), probe.time_tdb_s());
    probe.rewind_to(0.5 * t_e).expect("retour");
    assert_eq!(category(&probe, BODY), "planet");
    assert!(events_of(&probe, "disruption").is_empty());
    probe.advance_to(reference.1).expect("rejeu");
    assert_eq!(probe.state_hash(), reference.0);
    assert_eq!(events_of(&probe, "disruption")[0].payload, event.payload);
}

#[test]
fn ca232_ca233_a_bound_orbit_gives_one_cluster_and_no_second_disruption() {
    let q = DEEP * limit_m();
    let a = 0.5 * AU_M;
    let mut w = two_bodies("planet", inbound(a, q, Some(1.5e9)), true, 1);
    w.advance_to(2.0 * JULIAN_YEAR_S).expect("avance");
    let simulation: Vec<String> = w.event_log().iter().map(|e| e.kind.0.clone()).collect();
    assert_eq!(
        simulation,
        ["disruption"],
        "plusieurs périastres, un seul événement"
    );
    let event = events_of(&w, "disruption").remove(0);
    assert_eq!(record(&event)["clusters"], json!([BODY]));
    assert_eq!(category(&w, BODY), "debris_cluster");
    assert_eq!(quantity_of(&w, BODY, "gm"), Some(GM_EARTH));
    assert_eq!(quantity_of(&w, BODY, "radius"), Some(R_EARTH_M));
    assert_eq!(quantity_of(&w, BODY, "debris"), Some(1.0));
    assert_eq!(quantity_of(&w, BODY, "off_model"), None);
}

#[test]
fn ca233_a_predicted_contact_gives_the_impact_alone_with_the_tidal_mention() {
    // Périastre sous le contact : 0,5 a_fluide < R_Soleil + R_Terre.
    let q = 0.5 * limit_m();
    assert!(q < R_SUN_M + R_EARTH_M);
    let mut w = two_bodies("planet", inbound(0.5 * AU_M, q, Some(1.5e9)), true, 1);
    let out = w.advance_to(30.0 * DAY_S).expect("avance");
    let kinds: Vec<String> = w.event_log().iter().map(|e| e.kind.0.clone()).collect();
    assert_eq!(kinds, ["impact"]);
    let id = events_of(&w, "impact")[0].id;
    assert!(warns(&out, id, "impact-tidal-disruption-not-simulated"));
}

#[test]
fn ca234_small_bodies_are_only_warned() {
    for category_name in ["asteroid", "test_mass"] {
        let (kinds, _, w) = dive_of(category_name, R_EARTH_M);
        // La masse-test n'a pas la limite d'une Terre : la sienne (1 km) est plus petite, elle peut ne pas y entrer.
        if category_name == "test_mass" {
            assert!(!kinds.contains(&"disruption".to_owned()), "{kinds:?}");
        } else {
            assert_eq!(kinds, ["tidal-warning"], "{category_name}");
        }
        assert_eq!(category(&w, BODY), category_name);
    }
}

/// Plongée sous la limite d'un corps de catégorie et de rayon donnés : types au journal, rapports, monde.
fn dive_of(category_name: &str, radius_m: f64) -> (Vec<String>, AdvanceReport, World) {
    let q = 0.7 * fluid_roche_limit_m(radius_m, GM_SUN_M3_PER_S2, GM_EARTH);
    let start = inbound(0.5 * AU_M, q.max(1.2 * R_SUN_M), Some(1.5e9));
    let mut w = two_bodies_of(category_name, radius_m, start, true, 1);
    let out = w.advance_to(30.0 * DAY_S).expect("avance");
    let kinds = w.event_log().iter().map(|e| e.kind.0.clone()).collect();
    (kinds, out, w)
}

/// EVA § 2.1 : une étoile est avertie avec son propre texte, jamais celui des petits corps.
#[test]
fn a_star_under_the_limit_is_warned_with_its_own_text() {
    let (kinds, out, w) = dive_of("star", R_EARTH_M);
    assert_eq!(kinds, ["tidal-warning"]);
    let id = events_of(&w, "tidal-warning")[0].id;
    assert!(warns(&out, id, "impact-tidal-star-mass-loss-not-computed"));
    assert!(!warns(&out, id, "impact-tidal-disruption-not-simulated"));
}

// ------------------------------------------------------------------------------------------ monde du produit

const SUN: u64 = 0;
const EARTH: u64 = 3;
const MOON: u64 = 4;
const JUPITER: u64 = 6;
const SATURN: u64 = 7;
const PLUTO: u64 = 10;
const PALLAS: u64 = 12;
const IO: u64 = 14;
const EUROPA: u64 = 15;
const GANYMEDE: u64 = 16;
const CALLISTO: u64 = 17;
const TITAN: u64 = 18;
const CERES: u64 = 11;
const MIRANDA: u64 = 19;
const TRITON: u64 = 24;

fn te() -> f64 {
    t0() + DAY_S
}

fn submit(w: &mut World, object: u64, cause: &str) -> EventId {
    w.submit(
        kind("disruption"),
        te(),
        json!({ "object": object, "cause": cause }),
    )
    .expect("saisie")
}

struct States<'a>(&'a World);

impl StateLookup for States<'_> {
    fn state(&self, id: ObjectId) -> Option<StateVector> {
        self.0.local_state_of(id, self.0.time_tdb_s())
    }
}

fn forecast_of(w: &World, object: u64, cause: Cause) -> Forecast {
    let registries = registries();
    let states = States(w);
    let ctx = EventContext {
        t_tdb_s: w.time_tdb_s(),
        event: EventId(0),
        objects: w.objects(),
        states: &states,
        categories: &registries.categories,
        first_runtime_object_id: pandora_data::FIRST_RUNTIME_OBJECT_ID,
        known_message_keys: &[],
    };
    forecast(&ctx, ObjectId(object), cause).expect("prévision")
}

fn game_meta() -> GameMeta {
    GameMeta {
        app_version: "0.0.0-test".to_owned(),
        build_id: "test-build".to_owned(),
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 86_400.0,
            paused: true,
        },
        view: None,
    }
}

fn reload(env: &Env, w: &World, threads: usize) -> World {
    let file: SaveFile = w.to_game(&game_meta()).expect("partie");
    let build = env.build(threads, SnapshotPolicy::default());
    World::from_game(registries(), &build, &file, &[])
        .expect("rechargement")
        .0
}

#[test]
fn ca233_ca235_forced_disruption_of_planets_and_moons_keeps_every_moon_simulated() {
    let env = Env::load();
    let mut witness = env.world(2);
    witness.advance_to(te()).expect("avance");
    // (astre, lunes suivies, système dissous)
    let cases: [(u64, &[u64], bool); 8] = [
        (EARTH, &[MOON], false),
        (JUPITER, &[IO, EUROPA, GANYMEDE, CALLISTO], true),
        (SATURN, &[TITAN], true),
        (IO, &[EUROPA], true),
        (TITAN, &[], true),
        (PLUTO, &[], true),
        (MIRANDA, &[], false),
        (TRITON, &[], true),
    ];
    for (target, moons, dissolves) in cases {
        let mut w = env.world(2);
        w.advance_to(te() - 3600.0).expect("avance");
        let predicted = forecast_of(&w, target, Cause::Forced);
        assert_eq!(
            (predicted.clusters, predicted.off_model),
            (1, true),
            "{target}"
        );
        let id = submit(&mut w, target, "forced");
        let out = w.advance_to(te()).expect("rupture");
        assert!(out.skipped.is_empty(), "{target} : {:?}", out.skipped);
        assert_eq!(category(&w, target), "debris_cluster");
        assert_eq!(quantity_of(&w, target, "off_model"), Some(1.0));
        let event = w.event_log().get(id).expect("événement").clone();
        assert_eq!(record(&event)["off_model"], true);
        assert_eq!(record(&event)["cause"], "forced");
        assert!(warns(&out, id, "event-warning-disruption-off-model"));
        assert_eq!(
            events_of(&w, "dissolve-subsystem")
                .iter()
                .any(|e| e.payload["motif"] == "disrupted"),
            dissolves,
            "{target}"
        );
        // Position et vitesse conservées, celles des lunes aussi (à la coupe près).
        for &body in moons.iter().chain([&target]) {
            let (got, want) = (state(&w, body), state(&witness, body));
            let dx = norm(sub(got.position_m, want.position_m));
            let dv = norm(sub(got.velocity_m_per_s, want.velocity_m_per_s));
            println!(
                "rupture de {target}, corps {body} à t_e : dx = {dx:.2e} m, dv = {dv:.2e} m/s"
            );
            assert!(dx < 1.0 && dv < 1.0e-3, "{target} {body}");
        }
        let after = t0() + 30.0 * DAY_S;
        let mut loaded = reload(&env, &w, 6);
        // Juste après une relecture, le hachage diffère de même après un `modify-body` de rayon (antérieur à ce lot) :
        // la comparaison porte sur la suite.
        assert_eq!(category(&loaded, target), "debris_cluster");
        w.advance_to(after).expect("suite");
        loaded.advance_to(after).expect("suite du relu");
        assert_eq!(
            loaded.state_hash(),
            w.state_hash(),
            "{target} : 30 j après, 6 fils"
        );
        assert_eq!(events_of(&w, "disruption").len(), 1, "{target}");
        assert!(events_of(&w, "tidal-warning").is_empty());
        assert!(events_of(&w, "impact").is_empty());

        // Retour avant puis rejeu : mêmes bits.
        let hash = w.state_hash();
        w.rewind_to(te() - 7200.0).expect("retour");
        assert_ne!(category(&w, target), "debris_cluster");
        w.advance_to(after).expect("rejeu");
        assert_eq!(w.state_hash(), hash, "{target} rejoué");

        // Annulation : bit-identique au monde sans l'événement.
        w.cancel(id).expect("annulation");
        let mut never = env.world(2);
        never.advance_to(after).expect("témoin");
        assert_eq!(w.state_hash(), never.state_hash(), "{target} annulé");
        assert_ne!(category(&w, target), "debris_cluster");
    }
}

#[test]
fn ca235_destroy_records_what_will_no_longer_exist_and_refusals_leave_the_world_intact() {
    let env = Env::load();
    let mut witness = env.world(2);
    witness.advance_to(te()).expect("avance");
    let mut w = env.world(2);
    let id = submit(&mut w, EARTH, "destroy");
    let out = w.advance_to(te()).expect("destruction");
    let event = w.event_log().get(id).expect("événement").clone();
    let record = record(&event);
    let (earth, sun) = (state(&witness, EARTH), state(&witness, SUN));
    assert_eq!(record["cause"], "destroy");
    assert_eq!(record["off_model"], true);
    assert_eq!(record["category"], "planet");
    assert_eq!(record["clusters"], json!([EARTH]));
    assert_eq!(record["primary"]["id"], SUN);
    for (key, want) in [
        ("mu_m3_per_s2", quantity_of(&witness, EARTH, "gm")),
        ("radius_m", quantity_of(&witness, EARTH, "radius")),
    ] {
        assert_eq!(Some(number(&record[key])), want, "{key}");
    }
    assert_eq!(
        Some(number(&record["primary"]["mu_m3_per_s2"])),
        quantity_of(&witness, SUN, "gm")
    );
    let r = sub(earth.position_m, sun.position_m);
    let v = sub(earth.velocity_m_per_s, sun.velocity_m_per_s);
    assert!(norm(sub(vector(&record["primary"]["relative_position_m"]), r)) < 1.0);
    assert!(
        norm(sub(
            vector(&record["primary"]["relative_velocity_m_per_s"]),
            v
        )) < 1.0e-3
    );
    assert_eq!(
        quantity_of(&w, EARTH, "gm"),
        quantity_of(&witness, EARTH, "gm")
    );
    assert!(report_of(&out, id).system.is_some());
    assert_eq!(forecast_of(&witness, EARTH, Cause::Destroy).clusters, 1);
    assert!(forecast_of(&witness, EARTH, Cause::Destroy).off_model);

    // Scénario : l'événement de l'utilisateur et ses données, rejoués au même état.
    let (scenario, _) = through_file(&w, w.time_tdb_s(), "disruption");
    let (mut imported, _) = p8b_common::import(&env, &scenario, 2);
    assert_eq!(
        imported.event_log().get(id).expect("importé").payload,
        event.payload
    );
    imported.advance_to(te()).expect("rejeu");
    assert_eq!(imported.state_hash(), w.state_hash());

    // Une marée saisie sur un astre loin de toute limite est ignorée : aucune rupture sans marque.
    let hash = w.state_hash();
    let tide = json!({ "object": MOON, "cause": "tide", "primary": EARTH });
    let id = w.submit(kind("disruption"), te(), tide).expect("saisie");
    w.advance_to(te()).expect("avance");
    assert!(matches!(w.event_status(id), Some(EventStatus::Skipped(_))));
    assert_eq!(w.state_hash(), hash);
    // Étoile, astéroïde, planète naine, amas : ignorés.
    for target in [SUN, PALLAS, CERES, EARTH] {
        let id = w
            .submit(
                kind("disruption"),
                te(),
                json!({ "object": target, "cause": "forced" }),
            )
            .expect("saisie");
        w.advance_to(te()).expect("avance");
        assert!(
            matches!(w.event_status(id), Some(EventStatus::Skipped(_))),
            "{target} : {:?}",
            w.event_status(id)
        );
    }
    assert_eq!(w.state_hash(), hash);
}

/// Une lune d'un système intégré qui franchit la limite de sa planète : détectée par le sous-système.
#[test]
fn ca231_ca233_a_moon_of_a_live_system_plunging_under_the_limit_is_disrupted() {
    let env = Env::load();
    let mut w = env.world(2);
    w.advance_to(te()).expect("avance");
    let (jupiter, europa) = (state(&w, JUPITER), state(&w, EUROPA));
    let gm = |id| quantity_of(&w, id, "gm").expect("gm");
    let limit = fluid_roche_limit_m(
        quantity_of(&w, EUROPA, "radius").expect("rayon"),
        gm(JUPITER),
        gm(EUROPA),
    );
    // Depuis l'apoastre d'Europe : périastre à 0,8 a_fluide.
    let r = sub(europa.position_m, jupiter.position_m);
    let v = sub(europa.velocity_m_per_s, jupiter.velocity_m_per_s);
    let (d, m) = (norm(r), gm(JUPITER) + gm(EUROPA));
    let q = 0.8 * limit;
    let speed = (2.0 * m * q / (d * (d + q))).sqrt();
    let radial = (v[0] * r[0] + v[1] * r[1] + v[2] * r[2]) / (d * d);
    let tangent: [f64; 3] = std::array::from_fn(|k| v[k] - radial * r[k]);
    let scale = speed / norm(tangent);
    let velocity: [f64; 3] =
        std::array::from_fn(|k| jupiter.velocity_m_per_s[k] + scale * tangent[k]);
    w.submit(
        kind("modify-body"),
        te(),
        json!({ "object": EUROPA, "state": {
            "position_m": europa.position_m, "velocity_m_per_s": velocity } }),
    )
    .expect("saisie");
    let out = w.advance_to(te() + 4.0 * DAY_S).expect("avance");
    assert!(out.skipped.is_empty(), "{:?}", out.skipped);
    let events = events_of(&w, "disruption");
    assert_eq!(
        events.len(),
        1,
        "{:?}",
        w.event_log().iter().collect::<Vec<_>>()
    );
    let record = record(&events[0]);
    assert_eq!(record["cause"], "tide");
    let rel = vector(&record["primary"]["relative_position_m"]);
    let gap = (norm(rel) / limit - 1.0).abs();
    println!(
        "lune d'un système : |d/a_fluide - 1| = {gap:.2e}, amas {}",
        record["clusters"]
    );
    assert!(gap < 1.0e-6);
    assert_eq!(category(&w, EUROPA), "debris_cluster");
    let mut loaded = reload(&env, &w, 6);
    let after = w.time_tdb_s() + 10.0 * DAY_S;
    w.advance_to(after).expect("suite");
    loaded.advance_to(after).expect("suite du relu");
    assert_eq!(loaded.state_hash(), w.state_hash());
}
