//! Défauts trouvés par la revue du lot 1b-2 d'E2.1 : A (chaîne de provenance), B (TX-09), C (TX-10), D (centre de
//! l'inclinaison), E (refus à la saisie) et F (étoile créée reconnue par son identité).

mod e21_common;
mod p8b_common;

use e21_common::*;
use p8b_common::{Env, TempFile, kind, registries};
use pandora_content::creator::{
    Evaluation, OFF_MODEL_REASON_KEY, PLANET_EXTRAPOLATED_REASON_KEY, evaluate_modification,
};
use pandora_content::events::modify;
use pandora_model::{ObjectId, Original, PropertyKey, Provenance, keys};
use pandora_scenario::save::{read_save, write_save};
use pandora_scenario::{Settings, ViewState};
use pandora_sim::constants::DAY_S;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{AdvanceReport, GameMeta, World};
use serde_json::{Value, json};

const GIANT: &str = "event-warning-nonstellar-giant";

fn ready(env: &Env) -> World {
    let mut w = env.world(2);
    w.advance_to(te()).expect("avance");
    w
}

fn parked(w: &mut World, name: &str, x_au: f64, mass_kg: f64) -> ObjectId {
    let at = barycentric([x_au * AU, 0.0, 0.0], [0.0; 3]);
    create(w, planet(name, mass_kg, 0.0, 0.0, at))
}

fn gm_times(w: &World, id: ObjectId, factor: f64) -> Value {
    property("gm", value(w, id, keys::GM) * factor, "M3PerS2")
}

fn dissolutions(w: &World) -> usize {
    w.event_log()
        .iter()
        .filter(|e| e.kind.0 == "dissolve-subsystem")
        .count()
}

// ------------------------------------------------------------------------------------------------ A

const MODIFICATIONS: u32 = 200;
/// Au-delà de la quarantaine de niveaux que `serde_json` relisait.
const MERGES: u32 = 60;

/// Une modification de la masse et de l'état de chaque corps de `ids`, toutes à l'instant du monde.
fn nudge(w: &mut World, ids: &[ObjectId], k: u32) {
    for &id in ids {
        let mut s = state(w, id);
        s.velocity_m_per_s[0] += if k.is_multiple_of(2) { 1.0e-3 } else { -1.0e-3 };
        let factor = if k.is_multiple_of(2) {
            1.000_001
        } else {
            0.999_999
        };
        let properties = [gm_times(w, id, factor)];
        modify(
            w,
            id,
            json!({ "properties": properties,
                "state": { "position_m": s.position_m, "velocity_m_per_s": s.velocity_m_per_s } }),
        );
    }
}

/// Le projectile est posé à l'intérieur de la cible : la fusion a lieu à l'instant de sa création.
fn merge_one(w: &mut World, target: ObjectId, k: u32) {
    let name = format!("Grain{k}");
    let near = relative(
        target,
        [0.5 * value(w, target, keys::RADIUS), 0.0, 0.0],
        [0.0; 3],
    );
    let t = w.time_tdb_s();
    apply_at(
        w,
        t,
        "create-body",
        planet(&name, 1.0e-4 * MEARTH_KG, 0.0, 0.0, near),
    );
    w.advance_to(t + 1.0).expect("fusion");
    assert!(
        w.objects().iter().all(|o| o.name != name),
        "{name} non fusionné"
    );
}

fn saved(w: &World, name: &str) -> (TempFile, u64) {
    let meta = GameMeta {
        app_version: "0.0.0-test".to_owned(),
        build_id: String::new(),
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 86_400.0,
            paused: true,
        },
        view: None::<ViewState>,
    };
    let path = TempFile::new(name);
    write_save(&path.0, &w.to_game(&meta).expect("partie")).expect("écriture");
    let size = std::fs::metadata(&path.0).expect("taille").len();
    (path, size)
}

fn json_len(w: &World, id: ObjectId) -> usize {
    serde_json::to_string(object(w, id)).expect("json").len()
}

struct First {
    id: ObjectId,
    gm: Original,
    state_provenance: Provenance,
}

fn first_of(w: &World, id: ObjectId) -> First {
    First {
        id,
        gm: Original::Quantity(object(w, id).properties[&PropertyKey::new(keys::GM)].clone()),
        state_provenance: object(w, id).state_provenance.clone(),
    }
}

/// L'original rendu par `origin()` est la toute première valeur, avec sa source.
fn assert_origins(w: &World, first: &First) {
    let o = object(w, first.id);
    let gm = &o.properties[&PropertyKey::new(keys::GM)].provenance;
    assert_eq!(gm.origin(), Some(&first.gm), "{:?} GM", first.id);
    let Some(Original::State { provenance, .. }) = o.state_provenance.origin() else {
        panic!("{:?} : origine de l'état", first.id);
    };
    assert_eq!(**provenance, first.state_provenance, "{:?}", first.id);
}

#[test]
fn review_a_a_game_stays_readable_after_hundreds_of_modifications_and_merges() {
    let env = Env::load();
    let mut w = ready(&env);
    let mars = id_of(&w, "Mars");
    let created = parked(&mut w, "Creee", 2000.0, MEARTH_KG);
    let target = parked(&mut w, "Cible", 3000.0, 10.0 * MEARTH_KG);
    let firsts = [
        first_of(&w, mars),
        first_of(&w, created),
        first_of(&w, target),
    ];
    let (_start, size_start) = saved(&w, "e21-review-a-0");

    nudge(&mut w, &[mars, created, target], 0);
    nudge(&mut w, &[mars, created, target], 1);
    let short = [json_len(&w, mars), json_len(&w, created)];
    for k in 2..MODIFICATIONS {
        nudge(&mut w, &[mars, created], k);
    }
    let (_modified, size_modified) = saved(&w, "e21-review-a-1");
    for k in 0..MERGES {
        merge_one(&mut w, target, k);
    }
    let (path, size_merged) = saved(&w, "e21-review-a-2");
    let long = [json_len(&w, mars), json_len(&w, created)];
    println!(
        "A : partie {size_start} o au départ, {size_modified} o après {MODIFICATIONS} modifications, {size_merged} o après {MERGES} fusions ; objets {short:?} -> {long:?} o"
    );

    let read = read_save(&path.0).expect("lecture");
    let build = env.build(2, SnapshotPolicy::default());
    let known = [OFF_MODEL_REASON_KEY, PLANET_EXTRAPOLATED_REASON_KEY];
    let (game, warnings) =
        World::from_game(registries(), &build, &read, &known).expect("chargement");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(game.state_hash(), w.state_hash());
    for first in &firsts {
        assert_eq!(game.objects().get(first.id), w.objects().get(first.id));
        assert_origins(&game, first);
    }
    // La provenance ne s'allonge pas : la taille d'un objet ne dépend pas du nombre de modifications.
    for (a, b) in short.iter().zip(long) {
        assert!(b <= a + a / 10, "{a} -> {b} o");
    }
}

// ------------------------------------------------------------------------------------------------ B, C

fn distant_planet(w: &World) -> Evaluation {
    let sun = id_of(w, "Sun");
    let calm = orbital(sun, "ecliptic_j2000", elements(100.0 * AU, 0.0, 0.0, 0.0));
    evaluate(w, &planet("loin", MEARTH_KG, 0.0, 0.0, calm)).expect("évaluation")
}

#[test]
fn review_b_the_moons_of_a_live_system_do_not_count_in_the_throughput() {
    let env = Env::load();
    let mut w = ready(&env);
    let jupiter = id_of(&w, "Jupiter");
    let before = distant_planet(&w);
    let heavier = [gm_times(&w, jupiter, 1.001)];
    modify(&mut w, jupiter, json!({ "properties": heavier }));
    assert_eq!(dissolutions(&w), 0, "le système reste vivant");
    let after = distant_planet(&w);
    println!(
        "B : {} an/s avant, {} an/s après Jupiter x 1,001",
        before.years_per_s, after.years_per_s
    );
    assert!(!after.warns_slowdown);
    assert!(rel(after.years_per_s, before.years_per_s) < 0.01);
    // La saisie dissout le système : ses lunes entrent alors dans les pas.
    let near = relative(jupiter, [1.0e10, 0.0, 0.0], [0.0, 1.0e4, 0.0]);
    let near = evaluate(&w, &planet("pres", MEARTH_KG, 0.0, 0.0, near)).expect("évaluation");
    println!(
        "B : {} an/s pour un corps qui dissout le système",
        near.years_per_s
    );
    assert_eq!(near.intruded_systems, [jupiter]);
    assert!(near.warns_slowdown && near.years_per_s < 0.6);
}

/// Corps visé et champs de `modify-body`, tirés du monde.
type Modification = fn(&World) -> (ObjectId, Value);

/// TX-10 annoncé avant validation, puis ce que le monde fait de la même saisie.
fn announced_and_done(
    env: &Env,
    fields: impl Fn(&World) -> (ObjectId, Value),
) -> (Vec<ObjectId>, bool) {
    let mut w = ready(env);
    let (id, fields) = fields(&w);
    let payload: modify::Payload =
        serde_json::from_value(with(json!({ "object": id.0 }), fields.clone())).expect("charge");
    let announced = with_ctx(&w, |ctx| evaluate_modification(&payload, ctx))
        .expect("évaluation")
        .intruded_systems;
    modify(&mut w, id, fields);
    w.advance_to(te() + 1.0).expect("avance");
    (announced, dissolutions(&w) > 0)
}

#[test]
fn review_c_the_dissolution_announced_for_a_modification_is_the_one_that_happens() {
    let env = Env::load();
    for (name, factor) in [("Jupiter", 1.001), ("Io", 1.001), ("Europa", 0.999)] {
        let (announced, done) = announced_and_done(&env, |w| {
            let id = id_of(w, name);
            (id, json!({ "properties": [gm_times(w, id, factor)] }))
        });
        println!("C : {name} x {factor} : annoncé {announced:?}, dissous {done}");
        assert!(announced.is_empty() && !done, "{name}");
    }
    // Europe emportée hors de la sphère de Hill ; Jupiter réduit au point que ses lunes se délient.
    let cases: [Modification; 2] = [
        |w| {
            let europa = id_of(w, "Europa");
            let mut s = state(w, europa);
            s.position_m[0] += 2.0e11;
            let fields = json!({ "state": { "position_m": s.position_m,
                "velocity_m_per_s": s.velocity_m_per_s } });
            (europa, fields)
        },
        |w| {
            let jupiter = id_of(w, "Jupiter");
            (
                jupiter,
                json!({ "properties": [gm_times(w, jupiter, 1.0e-3)] }),
            )
        },
    ];
    for case in cases {
        let jupiter = id_of(&ready(&env), "Jupiter");
        let (announced, done) = announced_and_done(&env, case);
        println!("C : modification dissolvante : annoncé {announced:?}, dissous {done}");
        assert!(done, "le monde dissout");
        assert_eq!(announced, [jupiter]);
    }
}

// ------------------------------------------------------------------------------------------------ D

fn pole(w: &World, id: ObjectId) -> [u64; 3] {
    [
        keys::OBLIQUITY,
        keys::POLE_RIGHT_ASCENSION,
        keys::POLE_DECLINATION,
    ]
    .map(|k| value(w, id, k).to_bits())
}

/// Saisit ; rend `true` si l'événement est appliqué.
fn accepted(w: &mut World, payload: Value) -> bool {
    let t = w.time_tdb_s();
    let Ok(id) = w.submit(kind("modify-body"), t, payload) else {
        return false;
    };
    w.advance_to(t).expect("avance");
    w.event_status(id) == Some(pandora_world::EventStatus::Applied)
}

#[test]
fn review_d_an_invalid_tilt_centre_is_refused_and_only_a_vanished_one_falls_back() {
    let env = Env::load();
    let mut w = ready(&env);
    let sun = id_of(&w, "Sun");
    let host = parked(&mut w, "Hote", 2000.0, 100.0 * MEARTH_KG);
    let around = orbital(host, "ecliptic_j2000", elements(1.0e9, 0.0, 0.0, 0.0));
    let body = create(
        &mut w,
        planet("Corps", 1.0e-3 * MEARTH_KG, 0.0, 0.0, around),
    );
    let light = w
        .objects()
        .iter()
        .find(|o| o.category.0 == "test_mass")
        .expect("masse-test")
        .id;
    let tilt = |center: Value| {
        json!({ "object": body.0,
            "properties": [property("obliquity", 0.2, "Rad")],
            "tilt": { "center": center, "plane": "ecliptic_j2000" } })
    };
    for (what, center) in [
        ("lui-même", json!({ "body": body.0 })),
        ("non massif", json!({ "body": light.0 })),
        ("paire [a, a]", json!({ "pair": [sun.0, sun.0] })),
        ("paire avec lui-même", json!({ "pair": [body.0, sun.0] })),
        ("jamais existé", json!({ "body": 1_u64 << 50 })),
    ] {
        let (before, hash) = (pole(&w, body), w.state_hash());
        assert!(!accepted(&mut w, tilt(center)), "centre {what} accepté");
        assert_eq!(pole(&w, body), before, "{what}");
        assert_eq!(w.state_hash(), hash, "{what}");
    }
    let t = w.time_tdb_s();
    apply_at(&mut w, t, "remove-body", json!({ "object": host.0 }));
    assert!(
        accepted(&mut w, tilt(json!({ "body": host.0 }))),
        "centre disparu"
    );
    assert_eq!(value(&w, body, keys::OBLIQUITY), 0.2);
}

// ------------------------------------------------------------------------------------------------ E

#[test]
fn review_e_what_can_be_judged_without_the_world_is_refused_at_input() {
    let env = Env::load();
    let mut w = ready(&env);
    let sun = id_of(&w, "Sun");
    let body = parked(&mut w, "Corps", 2000.0, MEARTH_KG);
    let orbit = |e: f64, center: Value, plane: &str| json!({ "center": center, "plane": plane, "elements": elements(100.0 * AU, e, 0.0, 0.0) });
    let around_sun = json!({ "body": sun.0 });
    let fraction = |k: &str| property(k, 0.6, "Dimensionless");
    let radius = property("radius", 7.0e6, "M");
    let still =
        json!({ "position_m": [2000.0 * AU, 0.0, 0.0], "velocity_m_per_s": [0.0, 0.0, 0.0] });
    for (what, fields) in [
        (
            "e = 1,5",
            json!({ "orbit": orbit(1.5, around_sun.clone(), "ecliptic_j2000") }),
        ),
        ("lock inconnu", json!({ "lock": ["colour"] })),
        (
            "fractions 0,6 + 0,6",
            json!({ "properties": [fraction("ice_fraction"), fraction("gas_fraction")] }),
        ),
        (
            "state et orbit",
            json!({ "state": still, "orbit": orbit(0.0, around_sun.clone(), "ecliptic_j2000") }),
        ),
        (
            "lock et saisie",
            json!({ "lock": ["radius"], "properties": [radius] }),
        ),
        (
            "centre lui-même",
            json!({ "orbit": orbit(0.0, json!({ "body": body.0 }), "ecliptic_j2000") }),
        ),
        (
            "paire [a, a]",
            json!({ "orbit": orbit(0.0, json!({ "pair": [sun.0, sun.0] }), "ecliptic_j2000") }),
        ),
        (
            "équateur d'une paire",
            json!({ "orbit": orbit(0.0, json!({ "pair": [sun.0, 1] }), "center_equator") }),
        ),
        (
            "radius_law et lock",
            json!({ "lock": ["radius"], "radius_law": "constant-radius",
            "properties": [property("mass", 1.0e24, "Kg")] }),
        ),
    ] {
        let events = w.event_log().iter().count();
        let t = w.time_tdb_s();
        let out = w.submit(
            kind("modify-body"),
            t,
            with(json!({ "object": body.0 }), fields),
        );
        assert!(out.is_err(), "{what} : saisie acceptée ({out:?})");
        assert_eq!(w.event_log().iter().count(), events, "{what}");
    }
}

// ------------------------------------------------------------------------------------------------ F

fn warnings_of(report: &AdvanceReport) -> Vec<String> {
    report
        .reports
        .iter()
        .flat_map(|(_, r)| r.warnings.iter().map(|k| k.0.to_string()))
        .collect()
}

fn modify_warnings(w: &mut World, id: ObjectId, gm: f64) -> Vec<String> {
    let t = w.time_tdb_s() + DAY_S;
    w.submit(
        kind("modify-body"),
        t,
        json!({ "object": id.0, "properties": [property("gm", gm, "M3PerS2")] }),
    )
    .expect("saisie");
    warnings_of(&w.advance_to(t).expect("avance"))
}

#[test]
fn review_f_a_created_star_is_recognised_by_its_identity_not_by_its_gm() {
    let env = Env::load();
    let mut w = ready(&env);
    let at = barycentric([2000.0 * AU, 0.0, 0.0], [0.0; 3]);
    let star_id = create(&mut w, star("Etoile", 1.0, at));
    let body = parked(&mut w, "Geante", 4000.0, MEARTH_KG);
    let gm = value(&w, star_id, keys::GM);
    let planet_warnings = modify_warnings(&mut w, body, gm);
    println!("F : planète au GM de l'étoile : {planet_warnings:?}");
    assert!(planet_warnings.iter().any(|k| k == GIANT));
    let star_warnings = modify_warnings(&mut w, star_id, 1.1 * gm);
    println!("F : étoile créée modifiée : {star_warnings:?}");
    assert!(!star_warnings.iter().any(|k| k == GIANT));
}
