//! CA-252 (lot A6 d'E2.2a ; ENF-29 (2), ENF-08, EF-31b). Permanent.
//!
//! | Test | Critère |
//! |---|---|
//! | `ca252_a_game_with_every_e22a_event_reloads_and_continues_bit_for_bit` | avance de 10 000 ans, supernova, rupture, visiteurs : enregistrée puis relue, état, marques, provenances et données de PO-11 identiques, puis 1 an bit-identique à la simulation continue |
//! | `ca252_ten_years_with_supernova_disruption_and_visitors_are_bit_identical` | 10 ans, deux exécutions, 1 et 6 fils : mêmes hachages à chaque année |
//!
//! Scène : le monde du produit avec les trois visiteurs réels, l'échantillon de 18 astéroïdes, sans rendu.

mod e21_common;
mod e22a_visitors_common;
mod p8b_common;

use e21_common::{AU, elements, id_of, orbital, star};
use e22a_visitors_common::{LINE, Line, env, game_meta, spawn};
use p8b_common::{Env, kind, registries, t0};
use pandora_model::{EventId, Object, ObjectId, PropertyKey};
use pandora_sim::constants::{DAY_S, GM_SUN_NOMINAL_M3_PER_S2 as GM_SUN, JULIAN_YEAR_S};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{EventStatus, LONG_ADVANCE_KIND, World};
use serde_json::{Value, json};

const SUN: u64 = 0;
const VENUS: u64 = 2;
const MARS: u64 = 5;
const HEAVY_VISITOR_KG: f64 = 2.0e20;
const KNOWN_KEYS: [&str; 1] = ["provenance-reason-star-mass-out-of-range"];

/// Saisit à `t`, avance jusqu'à `t` et exige l'application.
fn apply(w: &mut World, k: &str, t: f64, payload: Value) -> EventId {
    let id = w
        .submit(kind(k), t, payload)
        .unwrap_or_else(|e| panic!("saisie {k} : {e:?}"));
    let out = w.advance_to(t.max(w.time_tdb_s())).expect("avance");
    assert_eq!(
        w.event_status(id),
        Some(EventStatus::Applied),
        "{k} : {:?}",
        out.skipped
    );
    id
}

fn reload(env: &Env, w: &World, threads: usize) -> World {
    let file = w.to_game(&game_meta()).expect("partie");
    let bytes = pandora_scenario::save::to_bytes(&file).expect("octets");
    let file = pandora_scenario::save::parse_save(&bytes).expect("relecture");
    let build = env.build(threads, SnapshotPolicy::default());
    let (loaded, warnings) =
        World::from_game(registries(), &build, &file, &KNOWN_KEYS).expect("chargement");
    assert!(warnings.is_empty(), "{warnings:?}");
    loaded
}

fn mark(w: &World, id: ObjectId, key: &str) -> Option<f64> {
    w.objects()
        .get(id)
        .expect("objet")
        .properties
        .get(&PropertyKey::new(key))
        .map(|q| q.value_si)
}

/// Objets entiers (catégorie, nom, marques, valeurs et provenances), puis bits d'état, journal avec ses charges
/// (données de PO-11 comprises) et statuts.
fn assert_identical(a: &World, b: &World, context: &str) {
    assert_eq!(
        a.time_tdb_s().to_bits(),
        b.time_tdb_s().to_bits(),
        "{context} : instant"
    );
    let objects = |w: &World| -> Vec<Object> { w.objects().iter().cloned().collect() };
    let (oa, ob) = (objects(a), objects(b));
    assert_eq!(oa.len(), ob.len(), "{context} : nombre d'objets");
    for (x, y) in oa.iter().zip(&ob) {
        assert_eq!(x, y, "{context} : objet {}", x.name);
    }
    let states = |w: &World| -> Vec<(u64, Option<[u64; 6]>)> {
        w.objects()
            .iter()
            .map(|o| {
                let s = w.local_state_of(o.id, w.time_tdb_s());
                (o.id.0, s.map(|s| e21_common::bits(&s)))
            })
            .collect()
    };
    assert_eq!(states(a), states(b), "{context} : états");
    let log = |w: &World| -> Vec<_> {
        w.event_log()
            .iter()
            .map(|e| (e.clone(), format!("{:?}", w.event_status(e.id))))
            .collect()
    };
    assert_eq!(log(a), log(b), "{context} : journal");
    assert_eq!(a.real_visitors(), b.real_visitors(), "{context}");
    for id in a.real_visitors() {
        assert_eq!(
            a.non_gravity_scale(id),
            b.non_gravity_scale(id),
            "{context}"
        );
    }
    assert_eq!(a.state_hash(), b.state_hash(), "{context} : hachage D7");
}

#[test]
fn ca252_a_game_with_every_e22a_event_reloads_and_continues_bit_for_bit() {
    let env = env();
    let mut w = env.world(6);
    let day = |d: f64| t0() + d * DAY_S;

    // Supernova : une compagne de 20 M☉ créée loin du Soleil, puis forcée (« avancée par vous »).
    let companion = star(
        "Gamma",
        20.0,
        orbital(
            ObjectId(SUN),
            "ecliptic_j2000",
            elements(2_000.0 * AU, 0.0, 0.0, 0.0),
        ),
    );
    apply(&mut w, "create-body", day(1.0), companion);
    let gamma = id_of(&w, "Gamma");
    let supernova = apply(
        &mut w,
        "supernova",
        day(2.0),
        json!({ "object": gamma.0, "seed": 3 }),
    );
    // Rupture forcée (« hors modèle »), puis deux visiteurs inventés, léger et massif.
    let disruption = apply(
        &mut w,
        "disruption",
        day(3.0),
        json!({ "object": MARS, "cause": "forced" }),
    );
    spawn(&mut w, LINE, 1.0e9);
    let heavy = Line {
        longitude_deg: 250.0,
        q_au: 8.0,
        ..LINE
    };
    let (_, heavy_id) = spawn(&mut w, heavy, HEAVY_VISITOR_KG);
    w.advance_to(day(100.0)).expect("avance");

    let start = w.time_tdb_s();
    let until = start + 10_000.0 * JULIAN_YEAR_S;
    w.submit(
        kind(LONG_ADVANCE_KIND),
        start,
        json!({ "until_tdb_s": until, "follow_moons": false }),
    )
    .expect("saisie de l'avance");
    w.advance_to(until).expect("avance de 10 000 ans");
    assert_eq!(w.time_tdb_s(), until);
    // Une rupture de plus à l'arrivée : des données de PO-11 des deux côtés de l'avance.
    let destroy = apply(
        &mut w,
        "disruption",
        until,
        json!({ "object": VENUS, "cause": "destroy" }),
    );

    // Ce que la partie doit porter avant d'être comparée : sinon l'égalité ne prouverait rien.
    assert_eq!(mark(&w, gamma, "remnant"), Some(1.0));
    assert_eq!(mark(&w, gamma, "advanced_by_user"), Some(1.0));
    for body in [MARS, VENUS] {
        assert_eq!(mark(&w, ObjectId(body), "debris"), Some(1.0));
        assert_eq!(mark(&w, ObjectId(body), "off_model"), Some(1.0));
    }
    for id in [supernova, disruption, destroy] {
        let payload = &w.event_log().get(id).expect("événement").payload;
        assert!(
            payload["record"].is_object(),
            "données de PO-11 : {payload}"
        );
    }
    assert_eq!(w.real_visitors().len(), 3);
    assert!(w.objects().get(heavy_id).is_some());

    let mut loaded = reload(&env, &w, 1);
    assert_identical(&w, &loaded, "à la relecture");
    let later = until + JULIAN_YEAR_S;
    w.advance_to(later).expect("suite continue");
    loaded.advance_to(later).expect("suite du relu");
    assert_identical(&w, &loaded, "un an après");
    println!(
        "CA-252 : {} objets, {} événements, hachage {:02x?} égal un an après 10 000 ans d'avance",
        w.objects().iter().count(),
        w.event_log().iter().count(),
        &w.state_hash()[..8]
    );
}

/// 10 ans : le Soleil porté à 15 M☉ puis explosé, Mars rompue, visiteurs réels et inventés. Hachage à chaque année.
fn ten_years(env: &Env, threads: usize) -> (Vec<[u8; 32]>, World) {
    let mut w = env.world(threads);
    let year = |y: f64| t0() + y * JULIAN_YEAR_S;
    spawn(&mut w, LINE, 1.0e9);
    let heavy = Line {
        longitude_deg: 250.0,
        q_au: 8.0,
        ..LINE
    };
    spawn(&mut w, heavy, HEAVY_VISITOR_KG);
    w.submit(
        kind("disruption"),
        year(1.5),
        json!({ "object": MARS, "cause": "forced" }),
    )
    .expect("rupture programmée");
    w.submit(
        kind("modify-body"),
        year(2.0),
        json!({ "object": SUN,
                "properties": [ { "key": "gm", "value_si": 15.0 * GM_SUN, "unit": "M3PerS2" } ] }),
    )
    .expect("masse programmée");
    w.submit(
        kind("supernova"),
        year(3.0),
        json!({ "object": SUN, "seed": 5 }),
    )
    .expect("supernova programmée");
    let mut hashes = Vec::new();
    for y in 1..=10 {
        let out = w.advance_to(year(f64::from(y))).expect("avance");
        assert!(out.skipped.is_empty(), "année {y} : {:?}", out.skipped);
        hashes.push(w.state_hash());
    }
    assert_eq!(mark(&w, ObjectId(SUN), "remnant"), Some(1.0));
    assert_eq!(mark(&w, ObjectId(MARS), "debris"), Some(1.0));
    assert_eq!(w.real_visitors().len(), 3);
    (hashes, w)
}

#[test]
fn ca252_ten_years_with_supernova_disruption_and_visitors_are_bit_identical() {
    let env = env();
    let (first, a) = ten_years(&env, 6);
    let (second, b) = ten_years(&env, 6);
    let (single, c) = ten_years(&env, 1);
    assert_eq!(first, second, "deux exécutions à 6 fils");
    assert_eq!(first, single, "1 et 6 fils");
    assert_identical(&a, &b, "deux exécutions");
    assert_identical(&a, &c, "1 et 6 fils");
    println!(
        "CA-252 : 10 hachages annuels égaux (6, 6, 1 fils), dernier {:02x?}",
        &first[9][..8]
    );
}
