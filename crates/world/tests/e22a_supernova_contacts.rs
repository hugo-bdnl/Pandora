//! Lot A4a d'E2.2a, contacts avec un reste (EVA § 1.9, `TOL-89` (a)), étoiles lointaines et refus dès la saisie.

mod e22a_common;
mod p6c_common;
mod p8b_common;

use e22a_common::*;
use p6c_common::quantity_of;
use p8b_common::{kind, registries};
use pandora_content::events::supernova::forecast;
use pandora_events::{EventContext, Remnant, StateLookup, Verdict};
use pandora_model::{EventId, ObjectId, StateVector};
use pandora_sim::constants::{AU_M, GM_SUN_NOMINAL_M3_PER_S2 as GM_SUN, SPEED_OF_LIGHT_M_PER_S};
use pandora_world::{AdvanceReport, EventStatus, World};
use serde_json::{Value, json};

fn explode(w: &mut World, id: u64, t: f64) -> EventId {
    let sn = submit(
        w,
        "supernova",
        t,
        json!({ "object": id, "seed": 1, "chosen_speed_m_per_s": 0.0 }),
    );
    run(w, t, sn);
    sn
}

/// Un corps à 50 au, qui empêche la région d'être vide et ne touche personne.
fn far() -> (u64, &'static str, f64, f64, StateVector) {
    (
        9,
        "planet",
        1.0e13,
        1.0e6,
        state([0.0, 50.0 * AU_M, 0.0], [3.0e4, 0.0, 0.0]),
    )
}

fn falling(solar: f64, x: f64, vx: f64) -> (u64, &'static str, f64, f64, StateVector) {
    (
        BODY,
        "star",
        solar * GM_SUN,
        5.0e9,
        state([x, 0.0, 0.0], [vx, 0.0, 0.0]),
    )
}

/// Avance jusqu'au contact ; rend le rapport d'impact et l'avance.
fn merge(w: &mut World, until: f64) -> (EventId, AdvanceReport) {
    let out = w.advance_to(until).expect("contact");
    let id = w
        .event_log()
        .iter()
        .find(|e| e.kind.0 == "impact")
        .expect("impact")
        .id;
    (id, out)
}

/// Les trois cas d'EVA § 1.9 et le trou noir allégé avalé par une étoile à neutrons.
fn check_merged(
    w: &World,
    out: &AdvanceReport,
    impact: EventId,
    category_after: &str,
    mass_solar: f64,
    radius_m: f64,
    became: Option<Remnant>,
) {
    assert!(w.objects().get(ObjectId(BODY)).is_none(), "absorbé");
    assert_eq!(category(w, STAR), category_after);
    let mass = quantity_of(w, STAR, "gm").expect("gm") / GM_SUN;
    let radius = quantity_of(w, STAR, "radius").expect("rayon");
    println!(
        "§ 1.9 : {category_after} {mass:.6} M☉ (écart {:.1e}), rayon {radius:.1} m ({:.1e})",
        (mass - mass_solar).abs(),
        (radius / radius_m - 1.0).abs()
    );
    assert!((mass - mass_solar).abs() <= 1.0e-6);
    assert!((radius / radius_m - 1.0).abs() <= 1.0e-5);
    assert_eq!(quantity_of(w, STAR, "remnant"), Some(1.0));
    assert_eq!(quantity_of(w, STAR, "advanced_by_user"), Some(1.0));
    let t = quantity_of(w, STAR, "effective_temperature").expect("T");
    assert_eq!(t == 0.0, category_after == "black_hole");
    assert!(warns(out, impact, "event-warning-remnant-merger"));
    assert!(!warns(out, impact, "event-warning-star-merger"));
    assert!(!warns(out, impact, "event-warning-supernova-off-model"));
    assert!(!warns(out, impact, "event-warning-nonstellar-giant"));
    let report = &out
        .reports
        .iter()
        .find(|(e, _)| *e == impact)
        .expect("rapport")
        .1;
    let table = report.system.clone().expect("tableau");
    let row = table
        .bodies
        .iter()
        .find(|b| b.body.id.0 == STAR)
        .expect("survivant");
    assert_eq!(row.verdict, Verdict::Present);
    assert_eq!(row.remnant, became);
}

#[test]
fn s19_an_ordinary_primary_swallowing_a_black_hole_becomes_one() {
    let mut w = scene(15.0, &[falling(40.0, 3.0e10, -1.0e5), far()]);
    explode(&mut w, BODY, 0.0);
    let (impact, out) = merge(&mut w, 3.0e5);
    check_merged(
        &w,
        &out,
        impact,
        "black_hole",
        20.923_078,
        61_791.1,
        Some(Remnant::BlackHole),
    );
}

#[test]
fn s19_a_light_primary_swallowing_a_neutron_star_becomes_one() {
    let mut w = scene(1.0, &[falling(15.0, 3.0e10, -1.0e5), far()]);
    explode(&mut w, BODY, 0.0);
    // Le reste (1,314 M☉) est plus lourd : l'étoile de 1 M☉, primaire, survit.
    let (impact, out) = merge(&mut w, 3.0e5);
    check_merged(
        &w,
        &out,
        impact,
        "neutron_star",
        2.314_028,
        12_450.0,
        Some(Remnant::NeutronStar),
    );
}

#[test]
fn s19_a_1_4_star_swallowing_a_neutron_star_becomes_a_black_hole() {
    let mut w = scene(1.4, &[falling(15.0, 3.0e10, -1.0e5), far()]);
    explode(&mut w, BODY, 0.0);
    let (impact, out) = merge(&mut w, 3.0e5);
    check_merged(
        &w,
        &out,
        impact,
        "black_hole",
        2.714_028,
        8_015.2,
        Some(Remnant::BlackHole),
    );
}

#[test]
fn s19_a_light_black_hole_swallowed_by_a_neutron_star_stays_a_black_hole() {
    let mut w = scene(10.0, &[falling(40.0, 3.0e10, -1.0e5), far()]);
    explode(&mut w, BODY, 0.0);
    explode(&mut w, STAR, 0.0);
    let lighter = submit(
        &mut w,
        "modify-body",
        1.0,
        json!({ "object": BODY,
                "properties": [ { "key": "gm", "value_si": GM_SUN, "unit": "M3PerS2" } ],
                "state": { "position_m": [3.0e8, 0.0, 0.0],
                           "velocity_m_per_s": [-1.0e5, 0.0, 0.0] } }),
    );
    run(&mut w, 1.0, lighter);
    let rest = submit(
        &mut w,
        "modify-body",
        1.0,
        json!({ "object": STAR, "state": { "position_m": [0.0, 0.0, 0.0],
                                           "velocity_m_per_s": [0.0, 0.0, 0.0] } }),
    );
    run(&mut w, 1.0, rest);
    let (impact, out) = merge(&mut w, 1.0e4);
    let mass = 1.107_936 + 1.0;
    let radius = 2.0 * mass * GM_SUN / (SPEED_OF_LIGHT_M_PER_S * SPEED_OF_LIGHT_M_PER_S);
    check_merged(
        &w,
        &out,
        impact,
        "black_hole",
        mass,
        radius,
        Some(Remnant::BlackHole),
    );
    // Deux restes au contact : bien au-delà de 10⁻³ c², dit une seule fois.
    let report = &out
        .reports
        .iter()
        .find(|(e, _)| *e == impact)
        .expect("rapport")
        .1;
    let pn = report
        .warnings
        .iter()
        .filter(|m| m.0 == "event-warning-1pn-out-of-domain");
    assert_eq!(pn.count(), 1);
}

const C: f64 = SPEED_OF_LIGHT_M_PER_S;

#[test]
fn a_star_beyond_1e15_m_explodes_like_any_other() {
    for distance in [9.0e14, 1.1e15] {
        let mut w = scene(1.0, &[falling(15.0, distance, 3.0e4), far()]);
        w.advance_to(3600.0).expect("avance");
        let id = submit(
            &mut w,
            "supernova",
            3600.0,
            json!({ "object": BODY, "seed": 1 }),
        );
        run(&mut w, 3600.0, id);
        assert_eq!(category(&w, BODY), "neutron_star", "{distance:e}");
    }
}

#[test]
fn a_merger_beyond_1e15_m_keeps_the_absorbed_mass() {
    let x = 1.2e15;
    let star = (
        BODY,
        "star",
        15.0 * GM_SUN,
        5.0e9,
        state([x, 0.0, 0.0], [0.0; 3]),
    );
    let body = (
        2,
        "planet",
        1.0e17,
        7.0e7,
        state([x + 1.0e10, 0.0, 0.0], [-1.0e6, 0.0, 0.0]),
    );
    let mut w = scene(1.0, &[star, body, far()]);
    w.advance_to(2.0e4).expect("contact");
    assert!(w.objects().get(ObjectId(2)).is_none());
    assert_eq!(quantity_of(&w, BODY, "gm"), Some(15.0 * GM_SUN + 1.0e17));
}

struct Shown<'a>(&'a World);

impl StateLookup for Shown<'_> {
    fn state(&self, id: ObjectId) -> Option<StateVector> {
        self.0.local_state_of(id, self.0.time_tdb_s())
    }
}

fn forecast_of(w: &World, object: u64, speed: Option<f64>) -> Result<(), String> {
    let registries = registries();
    let shown = Shown(w);
    let ctx = EventContext {
        t_tdb_s: w.time_tdb_s(),
        event: EventId(0),
        objects: w.objects(),
        states: &shown,
        categories: &registries.categories,
        first_runtime_object_id: pandora_data::FIRST_RUNTIME_OBJECT_ID,
        known_message_keys: &[],
    };
    forecast(&ctx, ObjectId(object), 1, speed, Some([1.0, 0.0, 0.0]))
        .map(|_| ())
        .map_err(|e| e.message_key().to_owned())
}

fn refused(w: &mut World, payload: Value, key: &str) {
    let before = w.state_hash();
    let err = w
        .submit(kind("supernova"), w.time_tdb_s(), payload)
        .expect_err(key);
    assert!(format!("{err:?}").contains(key), "{err:?}");
    assert_eq!(w.state_hash(), before);
    assert!(w.event_log().is_empty());
}

/// La prévision et la saisie refusent ce que l'application refuserait à la même date.
#[test]
fn the_total_speed_is_refused_by_the_forecast_and_at_entry() {
    let moving = (
        BODY,
        "star",
        15.0 * GM_SUN,
        5.0e9,
        state([10.0 * AU_M, 0.0, 0.0], [2.0e6, 0.0, 0.0]),
    );
    let mut w = scene(1.0, &[moving, far()]);
    let speed = 2.9e7;
    assert!(speed < 0.1 * C && speed + 2.0e6 > 0.1 * C);
    assert_eq!(
        forecast_of(&w, BODY, Some(speed)),
        Err("event-out-of-bounds".to_owned())
    );
    let payload = json!({ "object": BODY, "seed": 1, "chosen_speed_m_per_s": speed,
                          "chosen_direction": [1.0, 0.0, 0.0] });
    refused(&mut w, payload, "OutOfBounds");
}

/// Dernier corps d'une région, sous le seuil : refusé comme sa suppression, et la prévision le dit.
#[test]
fn the_forecast_says_that_the_last_body_cannot_be_destroyed() {
    let mut w = scene(1.0, &[]);
    assert_eq!(
        forecast_of(&w, STAR, None),
        Err("world-event-removes-last-massive".to_owned())
    );
    refused(
        &mut w,
        json!({ "object": STAR, "seed": 1 }),
        "RemovesLastMassive",
    );
    let mut massive_enough = scene(15.0, &[]);
    assert_eq!(forecast_of(&massive_enough, STAR, None), Ok(()));
    explode(&mut massive_enough, STAR, 0.0);
    let planned = submit(
        &mut w,
        "supernova",
        3600.0,
        json!({ "object": STAR, "seed": 1 }),
    );
    w.advance_to(3600.0).expect("avance");
    assert!(matches!(
        w.event_status(planned),
        Some(EventStatus::Skipped(_))
    ));
}

#[test]
fn the_record_names_the_region_of_the_star() {
    let mut w = scene(15.0, &[far()]);
    let id = explode(&mut w, STAR, 0.0);
    assert_eq!(record_of(&w, id).region, 0);
    let e = w.event_log().get(id).expect("événement");
    assert_eq!(e.payload["record"]["region"], 0);
}

/// Sur un reste, seuls « étoile hors domaine » et « corps géant » sont tus.
#[test]
fn a_remnant_radius_below_schwarzschild_is_still_warned() {
    let mut w = scene(40.0, &[far()]);
    let sn = submit(
        &mut w,
        "supernova",
        0.0,
        json!({ "object": STAR, "seed": 1 }),
    );
    let out = run(&mut w, 0.0, sn);
    assert!(
        !warns(&out, sn, "event-warning-radius-below-schwarzschild"),
        "égalité acceptée"
    );
    let small = submit(
        &mut w,
        "modify-body",
        1.0,
        json!({ "object": STAR,
                "properties": [ { "key": "radius", "value_si": 100.0, "unit": "M" } ] }),
    );
    let out = run(&mut w, 1.0, small);
    assert!(warns(
        &out,
        small,
        "event-warning-radius-below-schwarzschild"
    ));
    assert!(!warns(&out, small, "event-warning-nonstellar-giant"));
    assert!(!warns(&out, small, "event-warning-star-mass-range"));
}

#[test]
fn a_typed_kick_replaces_the_estimate_mention() {
    for (payload, chosen) in [
        (json!({ "object": STAR, "seed": 1 }), false),
        (
            json!({ "object": STAR, "seed": 1, "chosen_speed_m_per_s": 0.0 }),
            true,
        ),
        (
            json!({ "object": STAR, "seed": 1, "chosen_direction": [0.0, 0.0, 1.0] }),
            true,
        ),
    ] {
        let mut w = scene(15.0, &[far()]);
        let id = submit(&mut w, "supernova", 0.0, payload);
        let out = run(&mut w, 0.0, id);
        assert_eq!(
            warns(&out, id, "event-warning-supernova-kick-chosen"),
            chosen
        );
        assert_eq!(
            warns(&out, id, "event-warning-supernova-estimates"),
            !chosen
        );
    }
}

/// Hors N-corps, la masse d'une étoile à neutrons ne peut pas passer 2,5 M☉ : dit dès la saisie.
#[test]
fn a_neutron_star_cannot_become_a_black_hole_outside_n_body() {
    for level in ["Analytic", "Frozen"] {
        let mut w = scene(15.0, &[]);
        explode(&mut w, STAR, 0.0);
        let change = submit(
            &mut w,
            "set-fidelity",
            2.0,
            json!({ "region": 0, "level": level }),
        );
        run(&mut w, 2.0, change);
        let heavier = |solar: f64| {
            json!({ "object": STAR,
                    "properties": [ { "key": "gm", "value_si": solar * GM_SUN, "unit": "M3PerS2" } ] })
        };
        let stays = submit(&mut w, "modify-body", 3.0, heavier(2.0));
        run(&mut w, 3.0, stays);
        let before = w.state_hash();
        let err = w
            .submit(kind("modify-body"), 3.0, heavier(3.0))
            .expect_err(level);
        assert!(format!("{err:?}").contains("RequiresNBody"), "{err:?}");
        assert_eq!(w.state_hash(), before);
    }
}

/// § 1.9 : la mention parle de la matière d'une étoile ; une planète qui tombe sur un reste ne la porte pas.
#[test]
fn a_planet_falling_on_a_remnant_does_not_speak_of_a_star() {
    let mut w = scene(10.0, &[planet(2.0e9, 0.0)]);
    let still = json!({ "object": STAR, "seed": 1, "chosen_speed_m_per_s": 0.0 });
    let id = submit(&mut w, "supernova", 0.0, still);
    run(&mut w, 0.0, id);
    let (impact, out) = merge(&mut w, 2.0e4);
    assert_eq!(category(&w, STAR), "neutron_star");
    assert!(!warns(&out, impact, "event-warning-remnant-merger"));
    assert!(warns(&out, impact, "event-warning-1pn-out-of-domain"));
}
