//! Lot P6e2 : entrées sous la limite de Roche de bout en bout (EF-29b ; plan-p6.md § P6e2, tests h1 à h6 ; impacts.md
//! § Limite de Roche et § Règle sans état R-1 à R-4 ; validation.md § Collisions et § Lot P6, cas A2 ; ADR-0023 points 1,
//! 4 et 6 ; ADR-0021 règle 8).
//!
//! | Test | Critère |
//! |---|---|
//! | h1 | survol à 0,9 `a_fluide` : un `tidal-warning` (origine Simulation, rapport) ; à 1,1 : aucun ; trajectoires bit à bit égales à celles d'un monde témoin sans propriétés de Roche |
//! | h1 (massif) | même survol par un corps massif (franchissement sur les pas massifs) |
//! | h2 | franchissement puis impact, et création en approche (A2 cas 2) : aucun avertissement, mention au rapport d'impact |
//! | h3 | créée en s'éloignant sous `a_fluide` (A2 cas 1) ; propriétés posées par `modify-body` (A2 cas 3) : un avertissement à `t_e` |
//! | h3 (même époque) | deux événements à la même époque : l'entrée du premier survit à la coupe du second et au retour arrière |
//! | h4 | GM de la Terre x 9 000 : la Lune passe sous `a_fluide`, un avertissement à `t_e` (R-2 b) |
//! | h5 | sortie puis retour : deux avertissements ; retour arrière : retiré puis redétecté à l'identique ; `Cancel` refusé (D54), cause annulée |
//! | h6 | 1, 2, 3, 6 fils ; tranches de 1 j, 32 j et 1 an : mêmes avertissements, même hachage |
//!
//! Masse-test de référence : R = 1 km, 3000 kg m^-3, `a_fluide` = 19 166,19 km autour de la Terre (impacts.md § Règle sans
//! état, « Valeurs de test »). Les distances de départ et les vitesses sont des paramètres de scène.

mod p6c_common;

use p6c_common::*;
use pandora_events::{EventEnvelope, EventKey, EventOrigin, Report};
use pandora_model::{EventId, Object, ObjectId, StateVector, Unit};
use pandora_sim::constants::{DAY_S, GRAVITATIONAL_CONSTANT_M3_PER_KG_S2, JULIAN_YEAR_S};
use pandora_sim::tidal::fluid_roche_limit_m;
use pandora_world::{AdvanceReport, EventStatus, SIMULATION_SEQ_BASE, World, WorldError};
use serde_json::{Value, json};

const ROCK: u64 = 100;
const ROCK_RADIUS_M: f64 = 1.0e3;
const ROCK_DENSITY_KG_PER_M3: f64 = 3000.0;
/// impacts.md § Règle sans état : `a_fluide` de la masse-test de référence autour de la Terre, m (7 chiffres).
const A_FLUID_DOC_M: f64 = 19_166.19e3;
const DOC_RELATIVE_PRECISION: f64 = 1.0e-6;
/// `TOL-37` (tolerances.md) : sortie dense d'une masse-test, 1 m. L'époque de l'avertissement est celle du
/// franchissement sur la sortie dense : la distance lue à cette époque égale `a_fluide` à cette tolérance.
const TOL_37_M: f64 = 1.0;
/// Distance de départ des survols, m, et vitesse relative à la Terre, m/s (paramètres de scène, ceux du test g1).
const START_DISTANCE_M: f64 = 1.0e8;
const FLYBY_SPEED_M_PER_S: f64 = 1.0e4;
const TIDAL: &str = "tidal-warning";
const MENTION: &str = "impact-tidal-disruption-not-simulated";

fn rock_mass_kg() -> f64 {
    4.0 / 3.0
        * std::f64::consts::PI
        * ROCK_RADIUS_M
        * ROCK_RADIUS_M
        * ROCK_RADIUS_M
        * ROCK_DENSITY_KG_PER_M3
}

fn a_fluid_m() -> f64 {
    let mu = GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * rock_mass_kg();
    let a = fluid_roche_limit_m(ROCK_RADIUS_M, GM_EARTH, mu);
    assert!(
        (a / A_FLUID_DOC_M - 1.0).abs() < DOC_RELATIVE_PRECISION,
        "{a}"
    );
    a
}

fn rock_props() -> Vec<(&'static str, f64, Unit)> {
    vec![
        ("mass", rock_mass_kg(), Unit::Kg),
        ("radius", ROCK_RADIUS_M, Unit::M),
    ]
}

fn relative_to(center: &StateVector, x: Vec3, v: Vec3) -> StateVector {
    st(add(center.position_m, x), add(center.velocity_m_per_s, v))
}

/// Survol de la Terre hors du plan des orbites : départ à `START_DISTANCE_M`, vitesse `+z`, décalage `b` tel que le
/// périastre de la conique à deux corps soit `q_m` (`h = b v`, `h^2 = 2 q mu + 2 E q^2`).
fn flyby(scene: &[(Object, StateVector)], q_m: f64) -> StateVector {
    let v = FLYBY_SPEED_M_PER_S;
    let energy = 0.5 * v * v - GM_EARTH / START_DISTANCE_M;
    let b = (2.0 * q_m * GM_EARTH + 2.0 * energy * q_m * q_m).sqrt() / v;
    let z = -(START_DISTANCE_M * START_DISTANCE_M - b * b).sqrt();
    relative_to(&state_in(scene, EARTH), [b, 0.0, z], [0.0, 0.0, v])
}

/// Orbite autour de la Terre de périastre `q_m` et d'apoastre `apo_m`, départ à l'apoastre ; rend l'état et la période.
fn ellipse(scene: &[(Object, StateVector)], q_m: f64, apo_m: f64) -> (StateVector, f64) {
    let sma = 0.5 * (q_m + apo_m);
    let v_apo = (GM_EARTH * (2.0 / apo_m - 1.0 / sma)).sqrt();
    let period_s = 2.0 * std::f64::consts::PI * (sma * sma * sma / GM_EARTH).sqrt();
    (
        relative_to(
            &state_in(scene, EARTH),
            [apo_m, 0.0, 0.0],
            [0.0, v_apo, 0.0],
        ),
        period_s,
    )
}

/// Soleil, Terre, Lune et un corps `ROCK` de catégorie `category` dans l'état `s`.
fn world_with(
    category: &str,
    props: &[(&str, f64, Unit)],
    s: StateVector,
    threads: usize,
) -> World {
    let mut objs = solar_scene();
    objs.push((object(ROCK, category, None, props), s));
    world_of(objs, threads)
}

fn of_kind(w: &World, k: &str) -> Vec<EventEnvelope> {
    simulation_events(w)
        .into_iter()
        .filter(|e| e.kind.0 == k)
        .collect()
}

fn signatures(w: &World) -> Vec<(u64, String, String, u32)> {
    simulation_events(w).iter().map(signature).collect()
}

fn report_of(reports: &AdvanceReport, id: EventId) -> &Report {
    reports
        .reports
        .iter()
        .find(|(e, _)| *e == id)
        .map(|(_, r)| r)
        .expect("rapport de l'événement")
}

fn item(report: &Report, key: &str) -> f64 {
    report
        .items
        .iter()
        .find(|(k, _)| k.0 == key)
        .map(|(_, q)| q.value_si)
        .unwrap_or_else(|| panic!("grandeur {key} absente du rapport"))
}

fn has_mention(report: &Report) -> bool {
    report.warnings.iter().any(|w| w.0 == MENTION)
}

fn bits(s: &StateVector) -> [u64; 6] {
    let (p, v) = (s.position_m, s.velocity_m_per_s);
    [p[0], p[1], p[2], v[0], v[1], v[2]].map(f64::to_bits)
}

fn states_bits(w: &World, ids: &[u64]) -> Vec<[u64; 6]> {
    ids.iter()
        .map(|id| {
            bits(
                &w.local_state_of(ObjectId(*id), w.time_tdb_s())
                    .expect("état"),
            )
        })
        .collect()
}

fn spawn_rock(reference: u64, x: Vec3, v: Vec3) -> Value {
    json!({
        "kind": "meteor", "name": "Rock", "region": 0,
        "mass_kg": rock_mass_kg(), "radius_m": ROCK_RADIUS_M,
        "trajectory": { "frame": "relative", "reference": reference,
                        "state": { "position_m": x, "velocity_m_per_s": v } }
    })
}

/// Contrôles communs d'un avertissement : origine, bande de `seq`, statut, charge.
fn check_warning(w: &World, e: &EventEnvelope, primary: u64, secondary: u64) {
    assert_eq!(e.origin, EventOrigin::Simulation);
    assert!(
        e.seq >= SIMULATION_SEQ_BASE,
        "bande haute (ADR-0023 point 4)"
    );
    assert_eq!(
        e.payload,
        json!({ "primary": primary, "secondary": secondary })
    );
    assert_eq!(w.event_status(e.id), Some(EventStatus::Applied));
}

// ------------------------------------------------------------------------------------------------------- h1

#[test]
fn h1_a_flyby_at_0_9_a_fluid_gives_one_warning_and_at_1_1_none() {
    let a = a_fluid_m();
    let end_s = 6.0 * 3600.0;
    let scene = solar_scene();
    let mut w = world_with("test_mass", &rock_props(), flyby(&scene, 0.9 * a), 1);
    let reports = w.advance_to(end_s).unwrap();
    let warnings = of_kind(&w, TIDAL);
    assert_eq!(warnings.len(), 1, "{:?}", simulation_events(&w));
    assert_eq!(simulation_events(&w).len(), 1, "aucun impact");
    check_warning(&w, &warnings[0], EARTH, ROCK);
    let report = report_of(&reports, warnings[0].id);
    assert_eq!(report.title.0, "event-report-tidal");
    assert_eq!(
        report
            .warnings
            .iter()
            .map(|k| k.0.as_ref())
            .collect::<Vec<_>>(),
        [MENTION]
    );
    let (limit, distance) = (
        item(report, "roche-fluid-limit"),
        item(report, "tidal-distance"),
    );
    println!(
        "h1 0,9 a : t = {:.6} s, a_fluide = {:.3} km, |d - a_fluide| = {:.3e} m (TOL-37 : 1 m)",
        warnings[0].epoch_tdb_s,
        limit / 1e3,
        (distance - limit).abs()
    );
    assert_eq!(limit.to_bits(), a.to_bits());
    assert!(
        (distance - limit).abs() <= TOL_37_M,
        "{distance} contre {limit}"
    );
    assert!(warnings[0].epoch_tdb_s > 0.0 && warnings[0].epoch_tdb_s < end_s);

    // Témoin sans propriétés de Roche : aucune survenue, mêmes trajectoires au bit près.
    let mut witness = world_with("test_mass", &[], flyby(&scene, 0.9 * a), 1);
    witness.advance_to(end_s).unwrap();
    assert!(simulation_events(&witness).is_empty());
    let ids = [SUN, EARTH, MOON, ROCK];
    assert_eq!(states_bits(&w, &ids), states_bits(&witness, &ids));

    let mut far = world_with("test_mass", &rock_props(), flyby(&scene, 1.1 * a), 1);
    far.advance_to(end_s).unwrap();
    assert!(
        simulation_events(&far).is_empty(),
        "1,1 a_fluide : aucun avertissement"
    );
}

#[test]
fn h1_a_massive_body_crossing_the_limit_gives_one_warning() {
    let a = a_fluid_m();
    let end_s = 6.0 * 3600.0;
    let scene = solar_scene();
    let mu = GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * rock_mass_kg();
    let props = [
        ("gm", mu, Unit::M3PerS2),
        ("radius", ROCK_RADIUS_M, Unit::M),
    ];
    let mut w = world_with("asteroid", &props, flyby(&scene, 0.9 * a), 1);
    let reports = w.advance_to(end_s).unwrap();
    let warnings = of_kind(&w, TIDAL);
    assert_eq!(warnings.len(), 1, "{:?}", simulation_events(&w));
    check_warning(&w, &warnings[0], EARTH, ROCK);
    let report = report_of(&reports, warnings[0].id);
    let (limit, distance) = (
        item(report, "roche-fluid-limit"),
        item(report, "tidal-distance"),
    );
    println!(
        "h1 massif : t = {:.6} s, |d - a_fluide| = {:.3e} m",
        warnings[0].epoch_tdb_s,
        (distance - limit).abs()
    );
    assert!((distance - limit).abs() <= TOL_37_M);
    let mut far = world_with("asteroid", &props, flyby(&scene, 1.1 * a), 1);
    far.advance_to(end_s).unwrap();
    assert!(simulation_events(&far).is_empty());
}

// ------------------------------------------------------------------------------------------------------- h2

#[test]
fn h2_a_crossing_followed_by_an_impact_gives_no_warning_and_the_mention_in_the_impact_report() {
    let scene = solar_scene();
    // Périastre à deux corps sous la surface : contact prévu (R-3).
    let mut w = world_with(
        "test_mass",
        &rock_props(),
        flyby(&scene, 0.5 * R_EARTH_M),
        1,
    );
    let reports = w.advance_to(6.0 * 3600.0).unwrap();
    assert!(
        of_kind(&w, TIDAL).is_empty(),
        "contact prévu : pas d'avertissement"
    );
    let impacts = of_kind(&w, "impact");
    assert_eq!(impacts.len(), 1);
    assert!(has_mention(report_of(&reports, impacts[0].id)));
    assert!(w.objects().get(ObjectId(ROCK)).is_none(), "absorbée");

    // A2 cas 2 : créée à 0,9 a_fluide en approche, périastre sous la surface.
    let mut w = world_of(solar_scene(), 1);
    let t_e = 1000.0;
    w.advance_to(t_e).unwrap();
    let payload = spawn_rock(EARTH, [0.9 * a_fluid_m(), 0.0, 0.0], [-4.0e3, 100.0, 0.0]);
    w.submit(kind("spawn-body"), t_e, payload).unwrap();
    let reports = w.advance_to(t_e + 3.0 * 3600.0).unwrap();
    assert!(of_kind(&w, TIDAL).is_empty());
    let impacts = of_kind(&w, "impact");
    assert_eq!(impacts.len(), 1);
    assert!(has_mention(report_of(&reports, impacts[0].id)));
    println!(
        "h2 : 0 avertissement, impact à {:.3} s avec la mention",
        impacts[0].epoch_tdb_s
    );
}

// ------------------------------------------------------------------------------------------------------- h3

/// Monde à `t_e` avec la masse-test créée à 0,9 `a_fluide` en s'éloignant (A2 cas 1) ; rend l'id de l'événement.
fn receding_spawn(t_e: f64) -> (World, EventId) {
    let mut w = world_of(solar_scene(), 1);
    w.advance_to(t_e).unwrap();
    let payload = spawn_rock(EARTH, [0.9 * a_fluid_m(), 0.0, 0.0], [4.0e3, 100.0, 0.0]);
    let id = w.submit(kind("spawn-body"), t_e, payload).unwrap();
    (w, id)
}

fn created_id(w: &World, spawn: EventId) -> u64 {
    w.event_log().get(spawn).unwrap().payload["object"]
        .as_u64()
        .unwrap()
}

#[test]
fn h3_a_body_created_receding_below_the_limit_gets_one_warning_at_t_e() {
    let t_e = 1000.0;
    let (mut w, spawn) = receding_spawn(t_e);
    w.advance_to(t_e + 600.0).unwrap();
    let warnings = of_kind(&w, TIDAL);
    assert_eq!(warnings.len(), 1, "{:?}", simulation_events(&w));
    assert_eq!(warnings[0].epoch_tdb_s.to_bits(), t_e.to_bits());
    check_warning(&w, &warnings[0], EARTH, created_id(&w, spawn));
    let user = EventKey::from(w.event_log().get(spawn).unwrap());
    assert!(user < EventKey::from(&warnings[0]), "l'événement d'abord");
    // Suite : elle sort de la zone, retombe (contact prévu au retour : pas de second avertissement) et percute.
    let reports = w.advance_to(t_e + 12.0 * 3600.0).unwrap();
    assert_eq!(of_kind(&w, TIDAL).len(), 1);
    let impacts = of_kind(&w, "impact");
    assert_eq!(impacts.len(), 1, "retombée sur la Terre");
    assert!(has_mention(report_of(&reports, impacts[0].id)));
    println!(
        "h3 : avertissement à t_e = {t_e} s, impact à {:.1} s",
        impacts[0].epoch_tdb_s
    );
}

#[test]
fn h3_properties_set_by_modify_body_below_the_limit_give_one_warning_at_t_e() {
    let r = 0.9 * a_fluid_m();
    let circular = (GM_EARTH / r).sqrt();
    let s = relative_to(
        &state_in(&solar_scene(), EARTH),
        [r, 0.0, 0.0],
        [0.0, circular, 0.0],
    );
    let mut w = world_with("test_mass", &[], s, 1);
    let t_e = 2.0 * DAY_S;
    w.advance_to(t_e).unwrap();
    assert!(
        simulation_events(&w).is_empty(),
        "sans rayon : aucune limite"
    );
    let payload = json!({ "object": ROCK, "properties": [
        { "key": "radius", "value_si": ROCK_RADIUS_M, "unit": "M" },
        { "key": "mass", "value_si": rock_mass_kg(), "unit": "Kg" } ] });
    let modify = w.submit(kind("modify-body"), t_e, payload).unwrap();
    w.advance_to(t_e + DAY_S).unwrap();
    assert_eq!(w.event_status(modify), Some(EventStatus::Applied));
    let warnings = of_kind(&w, TIDAL);
    assert_eq!(warnings.len(), 1, "{:?}", simulation_events(&w));
    assert_eq!(warnings[0].epoch_tdb_s.to_bits(), t_e.to_bits());
    check_warning(&w, &warnings[0], EARTH, ROCK);
    assert_eq!(simulation_events(&w).len(), 1, "orbite sans contact");
}

#[test]
fn h3_an_entry_survives_a_second_event_at_the_same_epoch_and_a_rewind_to_it() {
    let t_e = 1000.0;
    let run = |with_second: bool| {
        let (mut w, spawn) = receding_spawn(t_e);
        if with_second {
            // Événement massif sans rapport, à la même époque : coupe de la région à t_e après la création.
            let payload = json!({ "object": MOON, "properties": [
                { "key": "radius", "value_si": 1.0e6, "unit": "M" } ] });
            w.submit(kind("modify-body"), t_e, payload).unwrap();
        }
        w.advance_to(t_e + 600.0).unwrap();
        (w, spawn)
    };
    let (mut w, spawn) = run(true);
    let warnings = of_kind(&w, TIDAL);
    assert_eq!(warnings.len(), 1, "{:?}", simulation_events(&w));
    assert_eq!(warnings[0].epoch_tdb_s.to_bits(), t_e.to_bits());
    check_warning(&w, &warnings[0], EARTH, created_id(&w, spawn));
    // Même trajectoire de la masse-test qu'avec la création seule (le rayon de la Lune ne change aucune force).
    let (alone, spawn_alone) = run(false);
    let rock = [created_id(&w, spawn)];
    assert_eq!(rock, [created_id(&alone, spawn_alone)]);
    assert_eq!(signatures(&w), signatures(&alone));
    let (sig, hash) = (signatures(&w), w.state_hash());
    for back in [t_e, t_e + 1.0, 0.5 * t_e] {
        w.rewind_to(back).unwrap();
        w.advance_to(t_e + 600.0).unwrap();
        assert_eq!(signatures(&w), sig, "retour à {back}");
        assert_eq!(w.state_hash(), hash, "retour à {back}");
    }
}

// ------------------------------------------------------------------------------------------------------- h4

#[test]
fn h4_the_earth_gm_times_9000_puts_the_moon_below_the_limit_at_t_e() {
    let mut w = world_of(solar_scene(), 1);
    // impacts.md § Règle sans état : a_fluide de la Lune dépasse 384 400 km pour mu_Terre x 9 000.
    let gm = 9000.0 * GM_EARTH;
    let limit = fluid_roche_limit_m(R_MOON_M, gm, GM_MOON);
    assert!(limit > MOON_DISTANCE_M, "{limit}");
    // Époque choisie pour que la Lune s'éloigne de la Terre (r.v > 0) : sinon le contact est prévu (R-3, périastre
    // osculateur sous la surface) et la mention va au rapport d'impact.
    let t_e = H4_EPOCH_S;
    w.advance_to(t_e).unwrap();
    let (earth, moon) = (
        w.local_state_of(ObjectId(EARTH), t_e).unwrap(),
        w.local_state_of(ObjectId(MOON), t_e).unwrap(),
    );
    let (r, v) = (
        sub(moon.position_m, earth.position_m),
        sub(moon.velocity_m_per_s, earth.velocity_m_per_s),
    );
    let r_dot_v = r[0] * v[0] + r[1] * v[1] + r[2] * v[2];
    println!(
        "h4 : d = {:.3} km, a_fluide = {:.3} km, r.v = {r_dot_v:.3e} m^2/s",
        norm(r) / 1e3,
        limit / 1e3
    );
    assert!(r_dot_v > 0.0 && norm(r) < limit, "précondition de la scène");
    assert!(simulation_events(&w).is_empty());
    let payload = json!({ "object": EARTH, "radius_law": "constant-radius", "properties": [
        { "key": "gm", "value_si": gm, "unit": "M3PerS2" } ] });
    let modify = w.submit(kind("modify-body"), t_e, payload).unwrap();
    let reports = w.advance_to(t_e + 600.0).unwrap();
    assert_eq!(w.event_status(modify), Some(EventStatus::Applied));
    // EF-65 : une lune n'est plus seulement avertie, elle est rompue (EVA § 2.1).
    assert!(of_kind(&w, TIDAL).is_empty());
    let broken = of_kind(&w, "disruption");
    assert_eq!(broken.len(), 1, "{:?}", simulation_events(&w));
    assert_eq!(broken[0].epoch_tdb_s.to_bits(), t_e.to_bits());
    assert_eq!(broken[0].payload["object"], json!(MOON));
    assert_eq!(broken[0].payload["primary"], json!(EARTH));
    let report = report_of(&reports, broken[0].id);
    assert_eq!(item(report, "roche-fluid-limit").to_bits(), limit.to_bits());
    // `r` a été lu sur la sortie dense avant l'événement ; le rapport lit l'état exact d'après la coupe à `t_e`.
    // `TOL-54` (tolerances.md) borne cet écart coupe / sortie dense à 1 m.
    let gap_m = (item(report, "tidal-distance") - norm(r)).abs();
    println!("h4 : |d_coupe - d_dense| = {gap_m:.3e} m (TOL-54 : 1 m)");
    assert!(gap_m <= 1.0, "{gap_m}");
    let user = EventKey::from(w.event_log().get(modify).unwrap());
    assert!(user < EventKey::from(&broken[0]));
}

/// Époque de h4, s : la Lune de la scène s'éloigne alors de la Terre (vérifié par le test lui-même).
const H4_EPOCH_S: f64 = 14.0 * DAY_S;

// ------------------------------------------------------------------------------------------------------- h5

/// Masse-test sur une orbite de périastre 0,9 `a_fluide` et d'apoastre 3 `a_fluide` : elle entre dans la zone à
/// chaque révolution. Rend le monde et la période à deux corps.
fn looping_world(threads: usize, props: &[(&str, f64, Unit)]) -> (World, f64) {
    let a = a_fluid_m();
    let (s, period_s) = ellipse(&solar_scene(), 0.9 * a, 3.0 * a);
    (world_with("test_mass", props, s, threads), period_s)
}

#[test]
fn h5_leaving_and_returning_gives_two_warnings_and_a_rewind_removes_then_redetects_them() {
    let (mut w, period_s) = looping_world(1, &rock_props());
    let end_s = 1.75 * period_s;
    w.advance_to(end_s).unwrap();
    let warnings = of_kind(&w, TIDAL);
    assert_eq!(warnings.len(), 2, "{:?}", simulation_events(&w));
    assert_eq!(simulation_events(&w).len(), 2);
    let (t1, t2) = (warnings[0].epoch_tdb_s, warnings[1].epoch_tdb_s);
    for e in &warnings {
        check_warning(&w, e, EARTH, ROCK);
    }
    println!(
        "h5 : entrées à {t1:.3} s et {t2:.3} s, écart / période à deux corps = {:.6}",
        (t2 - t1) / period_s
    );
    assert!(t1 < 0.5 * period_s && t2 > period_s && t2 < 1.5 * period_s);
    // D54 : un avertissement ne s'annule pas (on annule sa cause).
    let id = warnings[0].id;
    assert!(matches!(w.cancel(id), Err(WorldError::EventNotCancellable(e)) if e == id));
    let (sig, hash) = (signatures(&w), w.state_hash());
    for back in [0.0, 0.5 * t1, t1, t1 + 100.0, 0.5 * (t1 + t2), t2 - 1.0] {
        w.rewind_to(back).unwrap();
        let kept: Vec<f64> = simulation_events(&w)
            .iter()
            .map(|e| e.epoch_tdb_s)
            .collect();
        let expected: Vec<f64> = [t1, t2].into_iter().filter(|t| *t <= back).collect();
        assert_eq!(
            kept, expected,
            "retour à {back} : avertissements d'après retirés"
        );
        w.advance_to(end_s).unwrap();
        assert_eq!(
            signatures(&w),
            sig,
            "retour à {back} : redétectés à l'identique"
        );
        assert_eq!(w.state_hash(), hash, "retour à {back}");
    }
}

#[test]
fn h5_cancelling_the_cause_removes_the_warning() {
    let t_e = 1000.0;
    let (mut w, spawn) = receding_spawn(t_e);
    w.advance_to(t_e + 600.0).unwrap();
    assert_eq!(of_kind(&w, TIDAL).len(), 1);
    w.cancel(spawn).unwrap();
    assert!(
        simulation_events(&w).is_empty(),
        "cause annulée : plus d'avertissement"
    );
    let mut reference = world_of(solar_scene(), 1);
    reference.advance_to(t_e).unwrap();
    reference.advance_to(t_e + 600.0).unwrap();
    let ids = [SUN, EARTH, MOON];
    assert_eq!(states_bits(&w, &ids), states_bits(&reference, &ids));
}

// ------------------------------------------------------------------------------------------------------- h6

#[test]
fn h6_threads_and_cadence_change_neither_the_warnings_nor_the_hash() {
    let end_s = JULIAN_YEAR_S;
    let run = |threads: usize, slice_s: f64, props: &[(&str, f64, Unit)]| {
        let (mut w, _) = looping_world(threads, props);
        while w.time_tdb_s() < end_s {
            w.advance_to(end_s.min(w.time_tdb_s() + slice_s)).unwrap();
        }
        (
            signatures(&w),
            w.state_hash(),
            states_bits(&w, &[SUN, EARTH, MOON, ROCK]),
        )
    };
    let base = run(1, JULIAN_YEAR_S, &rock_props());
    assert!(base.0.len() > 100, "{} avertissements", base.0.len());
    assert!(base.0.iter().all(|s| s.1 == TIDAL));
    for threads in [1, 2, 3, 6] {
        for slice_s in [DAY_S, 32.0 * DAY_S, JULIAN_YEAR_S] {
            let other = run(threads, slice_s, &rock_props());
            assert_eq!(
                other.0.len(),
                base.0.len(),
                "{threads} fils, tranche {slice_s} s"
            );
            assert_eq!(other, base, "{threads} fils, tranche {slice_s} s");
        }
    }
    // L'avertissement ne change aucune trajectoire : témoin sans propriétés de Roche, sur un an.
    let witness = run(1, JULIAN_YEAR_S, &[]);
    assert!(witness.0.is_empty());
    assert_eq!(witness.2, base.2, "états bit à bit égaux à ceux du témoin");
    println!(
        "h6 : {} avertissements sur 1 an, identiques pour 12 configurations (1/2/3/6 fils x 1 j / 32 j / 1 an)",
        base.0.len()
    );
}
