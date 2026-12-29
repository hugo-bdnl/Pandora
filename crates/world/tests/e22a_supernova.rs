//! Lot A4a d'E2.2a, scènes choisies : CA-237 (fusion), CA-239, CA-241, CA-242 (`docs/physics/evenements-astres.md` § 1 ;
//! `TOL-90`, `TOL-99` (c), `TOL-21`).

mod e22a_common;
mod p6c_common;
mod p8b_common;

use e22a_common::*;
use p6c_common::{norm, quantity_of, sub};
use p8b_common::{kind, registries};
use pandora_content::events::supernova::Supernova;
use pandora_events::{EventContext, EventType, StateLookup, Verdict};
use pandora_model::{EventId, ObjectId, StateVector};
use pandora_sim::constants::{AU_M, GM_SUN_NOMINAL_M3_PER_S2 as GM_SUN};
use pandora_world::EventStatus;
use serde_json::{Value, json};

#[test]
fn ca239_the_event_changes_only_the_star_and_the_orbit_is_the_closed_form() {
    let mu = 10.0 * GM_SUN;
    let circular = (mu / AU_M).sqrt();
    // (facteur sur la vitesse circulaire, impulsion vers la planète)
    for (factor, kick_m_per_s, bound) in [
        (1.0, 0.0, false),
        (1.3_f64.sqrt(), 0.0, false),
        (0.7_f64.sqrt(), 0.0, false),
        (0.05_f64.sqrt(), 0.0, true),
        (1.0, 20_000.0, false),
    ] {
        let mut w = scene(10.0, &[planet(AU_M, factor * circular)]);
        let (before, star) = (at(&w, BODY), at(&w, STAR));
        let id = submit(
            &mut w,
            "supernova",
            0.0,
            json!({ "object": STAR, "seed": 1, "chosen_speed_m_per_s": kick_m_per_s,
                    "chosen_direction": [1.0, 0.0, 0.0] }),
        );
        run(&mut w, 0.0, id);
        let (after, remnant) = (at(&w, BODY), at(&w, STAR));
        assert_eq!(after, before, "la planète ne change pas à t_e");
        assert_eq!(remnant.position_m, star.position_m);
        // TOL-99 (c) : la vitesse enregistrée est celle appliquée, bit à bit.
        let e = w.event_log().get(id).expect("événement");
        assert_eq!(
            e.payload["kick"]["speed_m_per_s"].as_f64(),
            Some(kick_m_per_s)
        );
        assert_eq!(remnant.velocity_m_per_s, [kick_m_per_s, 0.0, 0.0]);
        let new_mu = quantity_of(&w, STAR, "gm").expect("gm") + 1.0;
        let r = sub(after.position_m, remnant.position_m);
        let v = sub(after.velocity_m_per_s, remnant.velocity_m_per_s);
        let (a, ecc) = elements(r, v, new_mu);
        assert_eq!(a > 0.0, bound, "{factor} {kick_m_per_s}");
        assert_eq!(ecc < 1.0, bound);
    }
}

/// Les cinq cas d'EVA § 1.6, masses du reste imposées.
#[test]
fn ca239_tol90_the_five_orbits_after_the_mass_loss() {
    let mu = 10.0 * GM_SUN;
    let circular = (mu / AU_M).sqrt();
    let mut worst = 0.0_f64;
    // Orbites de départ de demi-grand axe 1 au : `(distance en au, vitesse sur la circulaire à 1 au)`.
    let peri = (0.7, (1.3_f64 / 0.7).sqrt());
    let apo = (1.3, (0.7_f64 / 1.3).sqrt());
    for (remnant, (r_au, factor), kick_m_per_s, a_au, e, v_inf_km_s) in [
        (7.0, (1.0, 1.0), 0.0, 1.75, 0.428_571_429, None),
        (
            1.4,
            (1.0, 1.0),
            0.0,
            -0.194_444_444,
            6.142_857_143,
            Some(79.920_715),
        ),
        (7.0, peri, 0.0, 4.9, 0.857_142_857, None),
        (5.0, apo, 0.0, 2.166_666_667, 0.4, None),
        (
            7.0,
            (1.0, 1.0),
            20_000.0,
            1.972_327_283,
            0.525_064_289,
            None,
        ),
    ] {
        let mut w = scene(10.0, &[planet(r_au * AU_M, factor * circular)]);
        let before = at(&w, BODY);
        let id = submit(
            &mut w,
            "modify-body",
            0.0,
            json!({ "object": STAR, "radius_law": "constant-radius",
                    "properties": [ { "key": "gm", "value_si": remnant * GM_SUN, "unit": "M3PerS2" } ],
                    "state": { "position_m": [0.0, 0.0, 0.0],
                               "velocity_m_per_s": [kick_m_per_s, 0.0, 0.0] } }),
        );
        run(&mut w, 0.0, id);
        let (after, star) = (at(&w, BODY), at(&w, STAR));
        assert_eq!(after, before);
        let new_mu = remnant * GM_SUN + 1.0;
        let v = sub(after.velocity_m_per_s, star.velocity_m_per_s);
        let (a, ecc) = elements(after.position_m, v, new_mu);
        let mut gap = (a / (a_au * AU_M) - 1.0).abs().max((ecc - e).abs());
        if let Some(want) = v_inf_km_s {
            let v_inf = (norm(v) * norm(v) - 2.0 * new_mu / (r_au * AU_M)).sqrt() / 1000.0;
            gap = gap.max((v_inf / want - 1.0).abs());
        }
        println!("TOL-90, reste {remnant} : {gap:.2e}");
        worst = worst.max(gap);
    }
    println!("TOL-90 : pire écart {worst:.2e} (tolérance 1e-8)");
    assert!(worst <= 1.0e-8);
}

#[test]
fn ca241_marks_and_the_mass_at_te_decide() {
    for (solar, mark, key, category_after) in [
        (
            1.0,
            "off-model",
            "event-warning-supernova-below-threshold",
            None,
        ),
        (
            15.0,
            "advanced-by-you",
            "event-warning-supernova-advanced",
            Some("neutron_star"),
        ),
        (
            40.0,
            "advanced-by-you",
            "event-warning-supernova-black-hole",
            Some("black_hole"),
        ),
        (
            28.0,
            "off-model",
            "event-warning-supernova-direct-collapse",
            Some("neutron_star"),
        ),
    ] {
        let mut w = scene(solar, &[planet(AU_M, 30_000.0)]);
        let id = submit(
            &mut w,
            "supernova",
            0.0,
            json!({ "object": STAR, "seed": 3 }),
        );
        let out = run(&mut w, 0.0, id);
        let record = record_of(&w, id);
        assert_eq!(
            serde_json::to_value(record.mark).expect("marque"),
            mark,
            "{solar}"
        );
        assert!(warns(&out, id, key), "{solar}");
        // TX-48 pour toute étoile au-dessus du seuil, TX-49 dès qu'il reste un reste.
        for k in ["forced-wind", "estimates"] {
            let k = format!("event-warning-supernova-{k}");
            assert_eq!(warns(&out, id, &k), category_after.is_some(), "{solar} {k}");
        }
        let log = w.event_log();
        assert_eq!(
            pandora_content::system_report::expected_cause(log.get(id).expect("événement"), log),
            Some(pandora_events::SystemCause::Supernova)
        );
        assert!(!warns(&out, id, "event-warning-star-mass-range"), "{solar}");
        assert!(
            !warns(&out, id, "event-warning-nonstellar-giant"),
            "{solar}"
        );
        assert_eq!(
            warns(&out, id, "event-warning-supernova-off-model"),
            mark == "off-model"
        );
        let table = out.reports[0].1.system.clone().expect("tableau");
        let row = table
            .bodies
            .iter()
            .find(|b| b.body.id.0 == STAR)
            .expect("étoile");
        match category_after {
            None => {
                assert_eq!(row.verdict, Verdict::Destroyed);
                assert!(w.objects().get(ObjectId(STAR)).is_none());
            }
            Some(c) => {
                assert_eq!(row.verdict, Verdict::Present, "{solar}");
                assert_eq!(category(&w, STAR), c);
                let flag = if mark == "off-model" {
                    "off_model"
                } else {
                    "advanced_by_user"
                };
                assert_eq!(quantity_of(&w, STAR, flag), Some(1.0));
            }
        }
    }

    // Explosion planifiée : l'étoile passe de 15 à 20 M☉ avant t_e ; reste calculé à t_e, impulsion montrée inchangée.
    let mut w = scene(15.0, &[planet(AU_M, 30_000.0)]);
    let shown = submit(
        &mut w,
        "supernova",
        7200.0,
        json!({ "object": STAR, "seed": 11 }),
    );
    let kick = w.event_log().get(shown).expect("événement").payload["kick"].clone();
    submit(
        &mut w,
        "modify-body",
        3600.0,
        json!({ "object": STAR,
                "properties": [ { "key": "gm", "value_si": 20.0 * GM_SUN, "unit": "M3PerS2" } ] }),
    );
    run(&mut w, 7200.0, shown);
    let record = record_of(&w, shown);
    assert!((record.remnant_mu_m3_per_s2 / GM_SUN - 1.701_225).abs() < 1.0e-6);
    assert_eq!(
        w.event_log().get(shown).expect("événement").payload["kick"],
        kick
    );
    let draw = pandora_content::end_of_life::kick::draw(11);
    let speed = pandora_content::end_of_life::kick::speed_m_per_s(draw.z, 1.0);
    let ratio = kick["speed_m_per_s"].as_f64().expect("vitesse") / speed;
    assert!((ratio - 0.949_484).abs() < 1.0e-6, "{ratio}");
}

/// H-13 : ni le temps, ni les contacts, ni les marées ne font exploser une étoile.
#[test]
fn ca241_no_supernova_without_a_command() {
    let mut w = scene(40.0, &[planet(AU_M, 1000.0)]);
    w.advance_to(100.0 * 86_400.0).expect("avance");
    assert!(w.event_log().iter().all(|e| e.kind.0 != "supernova"));
    assert_eq!(category(&w, STAR), "star");
}

#[test]
fn ca237_a_remnant_passing_2_5_solar_masses_becomes_a_black_hole() {
    // 23 M☉ : étoile à neutrons de 1,9 M☉, amenée à 2,4 M☉, puis 0,2 M☉ tombe dessus.
    let infall = (
        BODY,
        "star",
        0.2 * GM_SUN,
        1.5e8,
        state([2.0e9, 0.0, 0.0], [-300_000.0, 0.0, 0.0]),
    );
    let mut w = scene(23.0, &[infall]);
    let sn = submit(
        &mut w,
        "supernova",
        0.0,
        json!({ "object": STAR, "seed": 1, "chosen_speed_m_per_s": 0.0 }),
    );
    run(&mut w, 0.0, sn);
    let cold = quantity_of(&w, STAR, "effective_temperature").expect("T");
    let heavier = submit(
        &mut w,
        "modify-body",
        1.0,
        json!({ "object": STAR,
                "properties": [ { "key": "gm", "value_si": 2.4 * GM_SUN, "unit": "M3PerS2" } ] }),
    );
    run(&mut w, 1.0, heavier);
    assert_eq!(category(&w, STAR), "neutron_star");
    assert_eq!(quantity_of(&w, STAR, "radius"), Some(12_450.0));
    assert!(quantity_of(&w, STAR, "effective_temperature").expect("T") > cold);
    w.advance_to(20_000.0).expect("contact");
    assert!(w.objects().get(ObjectId(BODY)).is_none(), "absorbée");
    assert_eq!(category(&w, STAR), "black_hole");
    let gm = quantity_of(&w, STAR, "gm").expect("gm");
    assert!((gm / GM_SUN - 2.6).abs() < 1.0e-12);
    let c = pandora_sim::constants::SPEED_OF_LIGHT_M_PER_S;
    assert_eq!(quantity_of(&w, STAR, "radius"), Some(2.0 * gm / (c * c)));
    assert_eq!(quantity_of(&w, STAR, "effective_temperature"), Some(0.0));
    assert_eq!(quantity_of(&w, STAR, "luminosity"), Some(0.0));
    // Un trou noir allégé ne redevient pas une étoile à neutrons.
    let lighter = submit(
        &mut w,
        "modify-body",
        30_000.0,
        json!({ "object": STAR,
                "properties": [ { "key": "gm", "value_si": 1.0 * GM_SUN, "unit": "M3PerS2" } ] }),
    );
    run(&mut w, 30_000.0, lighter);
    assert_eq!(category(&w, STAR), "black_hole");
}

#[test]
fn ca242_two_ordinary_stars_merge_without_exploding_then_can_be_exploded() {
    let other = (
        BODY,
        "star",
        5.0 * GM_SUN,
        3.0e9,
        state([1.0e10, 0.0, 0.0], [-500_000.0, 0.0, 0.0]),
    );
    let mut w = scene(
        5.0,
        &[
            other,
            (
                2,
                "planet",
                1.0,
                1.0,
                state([AU_M, 0.0, 0.0], [0.0, 30_000.0, 0.0]),
            ),
        ],
    );
    let out = w.advance_to(20_000.0).expect("fusion");
    let impact = w
        .event_log()
        .iter()
        .find(|e| e.kind.0 == "impact")
        .expect("fusion")
        .clone();
    assert!(warns(&out, impact.id, "event-warning-star-merger"));
    assert!(w.event_log().iter().all(|e| e.kind.0 != "supernova"));
    let survivor = impact.payload["target"].as_u64().expect("survivant");
    assert_eq!(category(&w, survivor), "star");
    let id = submit(
        &mut w,
        "supernova",
        30_000.0,
        json!({ "object": survivor, "seed": 4 }),
    );
    run(&mut w, 30_000.0, id);
    assert_eq!(category(&w, survivor), "neutron_star");
    let record = record_of(&w, id);
    assert!((record.mu_before_m3_per_s2 / GM_SUN - 10.0).abs() < 1.0e-9);
}

struct NoStates;

impl StateLookup for NoStates {
    fn state(&self, _: ObjectId) -> Option<StateVector> {
        None
    }
}

#[test]
fn a_remnant_is_not_explodable_and_is_never_disrupted_nor_warned() {
    let mut w = scene(15.0, &[planet(AU_M, 30_000.0)]);
    let id = submit(
        &mut w,
        "supernova",
        0.0,
        json!({ "object": STAR, "seed": 1 }),
    );
    run(&mut w, 0.0, id);
    for k in ["supernova", "disruption"] {
        let payload = if k == "supernova" {
            json!({ "object": STAR, "seed": 1 })
        } else {
            json!({ "object": STAR, "cause": "destroy" })
        };
        let refused = w.submit(kind(k), 10.0, payload);
        let applied = match refused {
            Err(_) => false,
            Ok(id) => {
                w.advance_to(10.0).expect("avance");
                w.event_status(id) == Some(EventStatus::Applied)
            }
        };
        assert!(!applied, "{k}");
    }
    let registries = registries();
    let policy = registries.events.tidal_policy().expect("règle");
    let action = policy.on_entry(w.objects(), ObjectId(BODY), ObjectId(STAR));
    assert_eq!(action, pandora_events::TidalAction::Ignore);
    // Sans impulsion dans l'événement, rien ne s'applique ni ne se tire.
    let ctx = EventContext {
        t_tdb_s: 0.0,
        event: EventId(0),
        objects: w.objects(),
        states: &NoStates,
        categories: &registries.categories,
        first_runtime_object_id: pandora_data::FIRST_RUNTIME_OBJECT_ID,
        known_message_keys: &[],
    };
    assert!(
        Supernova
            .validate(&json!({ "object": 1, "seed": 1 }), &ctx)
            .is_err()
    );
}

/// CA-238 : la saisie n'est jamais réduite, la direction seule ne change pas la vitesse tirée.
#[test]
fn ca238_a_typed_speed_is_never_reduced_and_revert_gives_the_same_draw() {
    let drawn = |payload: Value| {
        let mut w = scene(40.0, &[planet(AU_M, 30_000.0)]);
        let id = submit(&mut w, "supernova", 0.0, payload);
        let out = run(&mut w, 0.0, id);
        let kick = w.event_log().get(id).expect("événement").payload["kick"].clone();
        let velocity = at(&w, STAR).velocity_m_per_s;
        (
            kick,
            velocity,
            warns(&out, id, "event-warning-supernova-kick-chosen"),
        )
    };
    let (kick, velocity, chosen) = drawn(json!({ "object": STAR, "seed": 9 }));
    assert!(!chosen);
    let draw = pandora_content::end_of_life::kick::draw(9);
    let speed = kick["speed_m_per_s"].as_f64().expect("vitesse");
    assert_eq!(kick["direction"], json!(draw.direction));
    assert_eq!(velocity, draw.direction.map(|n| speed * n));
    let reduced = speed / pandora_content::end_of_life::kick::speed_m_per_s(draw.z, 1.0);
    assert!((reduced - 0.367_426).abs() < 1.0e-6);
    assert_eq!(drawn(json!({ "object": STAR, "seed": 9 })).0, kick);

    let (typed, velocity, chosen) =
        drawn(json!({ "object": STAR, "seed": 9, "chosen_speed_m_per_s": 270_000.0 }));
    assert!(chosen);
    assert_eq!(typed["speed_m_per_s"].as_f64(), Some(270_000.0));
    assert_eq!(velocity, draw.direction.map(|n| 270_000.0 * n));
    let (turned, _, chosen) =
        drawn(json!({ "object": STAR, "seed": 9, "chosen_direction": [0.0, 0.0, 3.0] }));
    assert!(chosen);
    assert_eq!(turned["speed_m_per_s"], kick["speed_m_per_s"]);
    assert_eq!(turned["direction"], json!([0.0, 0.0, 1.0]));

    for bad in [
        json!({ "object": STAR, "seed": 9, "chosen_speed_m_per_s": 3.0e7 }),
        json!({ "object": STAR, "seed": 9, "chosen_speed_m_per_s": -1.0 }),
        json!({ "object": STAR, "seed": 9, "chosen_direction": [0.0, 0.0, 0.0] }),
    ] {
        let mut w = scene(40.0, &[planet(AU_M, 30_000.0)]);
        let before = w.state_hash();
        assert!(
            w.submit(kind("supernova"), 0.0, bad.clone()).is_err(),
            "{bad}"
        );
        assert_eq!(w.state_hash(), before);
        assert!(w.event_log().is_empty());
    }
}
