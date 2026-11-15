//! Revue des sous-lots P6e2 et P6d2 (plan-p6.md § P6e2 et § P6d2 ; ADR-0023 points 1, 4, 5 et 6 ; impacts.md § Règle
//! sans état R-1 à R-4).
//!
//! | Test | Défaut de la revue | Critère |
//! |---|---|---|
//! | `b1_*_journaled_entry_*` | B1 : entrée de Roche déjà journalisée à l'instant de la région, le balayage s'arrêtait après un bloc et le monde engageait la fenêtre entière | d'un trait, tranches de 1 j et de 32 j, 1, 2, 3 et 6 fils : mêmes événements, mêmes instants au bit près, même hachage |
//! | `b1_*_massive_entries_*` | B1 : entrée massive produite au-delà du temps validé | idem, corps massif qui entre sous `a_fluide` à chaque révolution |
//! | `m1_*_particle_*` | M1 : examen armé d'une masse-test, indice périmé après le retrait d'une masse-test d'indice inférieur | un avertissement dans les quatre combinaisons |
//! | `m1_*_body_*` | M1 : examen armé face à un corps massif, indice périmé après le retrait d'un corps massif d'indice inférieur | un avertissement à `t_e` avec et sans le retrait |
//! | `m2_*` | M2 : corps déjà sous la limite à T0 | un avertissement à T0 pour une masse-test comme pour un corps massif, aucun si un contact est prévu, ni dupliqué ni perdu après un retour arrière |
//! | `aim_*` | P6d2 : `AimUnavailable` sans test | tir visé sur une cible en région analytique : `Skipped`, motif `event-aim-unavailable`, monde intact au bit près |
//!
//! Masse-test de référence : R = 1 km, 3000 kg m^-3, `a_fluide` = 19 166,19 km autour de la Terre (impacts.md § Règle sans
//! état, « Valeurs de test »). Distances, vitesses et époques sont des paramètres de scène.

mod p6c_common;

use std::sync::Arc;

use p6c_common::*;
use pandora_events::EventEnvelope;
use pandora_model::galactic::solar_system_origin;
use pandora_model::{
    Fidelity, Object, ObjectId, ObjectStore, PropertyKey, Region, RegionId, StateVector, Unit,
};
use pandora_sim::constants::{AU_M, DAY_S, GM_SUN_M3_PER_S2, GRAVITATIONAL_CONSTANT_M3_PER_KG_S2};
use pandora_sim::tidal::fluid_roche_limit_m;
use pandora_sim::{BodyState, test_mass_dt_max_s};
use pandora_world::world::RegionSlot;
use pandora_world::{AnalyticRegion, EventStatus, World};
use serde_json::{Value, json};

const ROCK: u64 = 100;
const OTHER: u64 = 101;
const ROCK_RADIUS_M: f64 = 1.0e3;
const ROCK_DENSITY_KG_PER_M3: f64 = 3000.0;
const TIDAL: &str = "tidal-warning";
const IMPACT: &str = "impact";

type Signature = (u64, String, String, u32);
/// Avertissement : époque en bits, (primaire, secondaire).
type Warning = (u64, (u64, u64));

fn rock_mass_kg() -> f64 {
    4.0 / 3.0
        * std::f64::consts::PI
        * ROCK_RADIUS_M
        * ROCK_RADIUS_M
        * ROCK_RADIUS_M
        * ROCK_DENSITY_KG_PER_M3
}

fn rock_gm() -> f64 {
    GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * rock_mass_kg()
}

/// `a_fluide` de la roche de référence autour d'un corps de paramètre `gm_primary`, m.
fn a_fluid_m(gm_primary: f64) -> f64 {
    fluid_roche_limit_m(ROCK_RADIUS_M, gm_primary, rock_gm())
}

/// Grandeurs de la roche selon sa classe : masse d'impact d'une masse-test, GM d'un corps massif.
fn rock_props(category: &str) -> Vec<(&'static str, f64, Unit)> {
    let radius = ("radius", ROCK_RADIUS_M, Unit::M);
    if category == "test_mass" {
        vec![("mass", rock_mass_kg(), Unit::Kg), radius]
    } else {
        vec![("gm", rock_gm(), Unit::M3PerS2), radius]
    }
}

fn relative_to(center: &StateVector, x: Vec3, v: Vec3) -> StateVector {
    st(add(center.position_m, x), add(center.velocity_m_per_s, v))
}

/// Orbite circulaire de rayon `radius_m` autour du corps `center` de la scène de base.
fn circular_around(center: u64, gm: f64, radius_m: f64) -> StateVector {
    let speed = (gm / radius_m).sqrt();
    relative_to(
        &state_in(&solar_scene(), center),
        [radius_m, 0.0, 0.0],
        [0.0, speed, 0.0],
    )
}

fn signatures(w: &World) -> Vec<Signature> {
    simulation_events(w).iter().map(signature).collect()
}

fn of_kind(w: &World, k: &str) -> Vec<EventEnvelope> {
    simulation_events(w)
        .into_iter()
        .filter(|e| e.kind.0 == k)
        .collect()
}

fn advance_by_slices(w: &mut World, end_s: f64, slice_s: Option<f64>) {
    let slice_s = slice_s.unwrap_or(f64::INFINITY);
    while w.time_tdb_s() < end_s {
        w.advance_to(end_s.min(w.time_tdb_s() + slice_s)).unwrap();
    }
}

fn set_rock_props() -> Value {
    json!({ "object": ROCK, "properties": [
        { "key": "radius", "value_si": ROCK_RADIUS_M, "unit": "M" },
        { "key": "mass", "value_si": rock_mass_kg(), "unit": "Kg" } ] })
}

fn pair_of(e: &EventEnvelope) -> (u64, u64) {
    (
        e.payload["primary"].as_u64().expect("primaire"),
        e.payload["secondary"].as_u64().expect("secondaire"),
    )
}

// ------------------------------------------------------------------------------------------------------- B1

/// B1, paramètres de scène : époque du `modify-body`, fin de l'avance, distance de départ de la masse-test qui tombe sur
/// le Soleil (périhélie 0,5 rayon solaire ; chute d'une demi-période, environ 100 j depuis 1,34 au).
const B1_EVENT_S: f64 = 20.0 * DAY_S;
const B1_END_S: f64 = 130.0 * DAY_S;
const B1_FALL_FROM_M: f64 = 1.34 * AU_M;

/// Masse-test qui tombe sur le Soleil : départ à l'aphélie, vitesse tangentielle `v^2 = 2 mu q / (r0 (r0 + q))`.
fn infall_test_mass() -> (Object, StateVector) {
    let (r0, q) = (B1_FALL_FROM_M, 0.5 * R_SUN_M);
    let v_t = (2.0 * GM_SUN_M3_PER_S2 * q / (r0 * (r0 + q))).sqrt();
    let props = [("mass", 1.0e6, Unit::Kg), ("radius", 10.0, Unit::M)];
    (
        object(OTHER, "test_mass", None, &props),
        st([-r0, 0.0, 0.0], [0.0, -v_t, 0.0]),
    )
}

/// Une masse-test sans propriétés sur une orbite circulaire à 0,9 `a_fluide` de la Terre (ses propriétés sont posées à
/// `B1_EVENT_S` : entrée « à l'instant », R-2 b) et une masse-test qui tombe sur le Soleil.
fn b1_run(threads: usize, slice_s: Option<f64>) -> (Vec<Signature>, [u8; 32]) {
    let mut objs = solar_scene();
    let orbit = circular_around(EARTH, GM_EARTH, 0.9 * a_fluid_m(GM_EARTH));
    objs.push((object(ROCK, "test_mass", None, &[]), orbit));
    objs.push(infall_test_mass());
    let mut w = world_of(objs, threads);
    advance_by_slices(&mut w, B1_EVENT_S, slice_s);
    w.submit(kind("modify-body"), B1_EVENT_S, set_rock_props())
        .unwrap();
    advance_by_slices(&mut w, B1_END_S, slice_s);
    (signatures(&w), w.state_hash())
}

/// `dt_max` des masses-tests de la scène de base (longueur d'un bloc), s.
fn block_s() -> f64 {
    let bodies: Vec<BodyState> = solar_scene()
        .iter()
        .map(|(o, s)| BodyState {
            position_m: s.position_m,
            velocity_m_per_s: s.velocity_m_per_s,
            gm_m3_per_s2: o.properties[&PropertyKey::new("gm")].value_si,
            radius_m: o.properties[&PropertyKey::new("radius")].value_si,
        })
        .collect();
    test_mass_dt_max_s(&bodies, Some(0))
}

#[test]
fn b1_an_impact_after_a_journaled_entry_is_found_whatever_the_cadence_and_the_threads() {
    // Référence : tranches de 1 j (chaque demande tient dans les blocs déjà validés ou le suivant).
    let base = b1_run(1, Some(DAY_S));
    let kinds: Vec<&str> = base.0.iter().map(|s| s.1.as_str()).collect();
    assert_eq!(kinds, [TIDAL, IMPACT], "{:?}", base.0);
    assert_eq!(base.0[0].0, B1_EVENT_S.to_bits(), "avertissement à t_e");
    // Précondition de la scène : l'impact est dans la fenêtre de balayage ouverte à `t_e` (trois blocs), au-delà des
    // deux blocs que valident le balayage qui trouve l'entrée puis celui qui la retrouve déjà journalisée.
    let (t_impact, dt_max) = (f64::from_bits(base.0[1].0), block_s());
    let validated_at_event = ((B1_EVENT_S / dt_max).floor() + 1.0) * dt_max;
    println!(
        "B1 : bloc de {:.3} j, avertissement à {:.3} j, impact à {:.6} j",
        dt_max / DAY_S,
        B1_EVENT_S / DAY_S,
        t_impact / DAY_S
    );
    assert!(
        t_impact > validated_at_event + 2.0 * dt_max && t_impact < B1_EVENT_S + 3.0 * dt_max,
        "scène : impact à {t_impact} s, bloc de {dt_max} s"
    );
    for threads in [1, 2, 3, 6] {
        for slice_s in [None, Some(DAY_S), Some(32.0 * DAY_S)] {
            let other = b1_run(threads, slice_s);
            assert_eq!(other, base, "{threads} fils, tranche {slice_s:?}");
        }
    }
}

/// Corps massif (roche de référence) sur une orbite de périastre 0,9 `a_fluide` et d'apoastre 3 `a_fluide` autour de la
/// Terre : une entrée massive par révolution, dont certaines dans le dépassement du dernier pas massif d'un bloc.
fn b1_massive_run(threads: usize, slice_s: Option<f64>, end_s: f64) -> (Vec<Signature>, [u8; 32]) {
    let a = a_fluid_m(GM_EARTH);
    let (q, apo) = (0.9 * a, 3.0 * a);
    let v_apo = (GM_EARTH * (2.0 / apo - 2.0 / (q + apo))).sqrt();
    let s = relative_to(
        &state_in(&solar_scene(), EARTH),
        [apo, 0.0, 0.0],
        [0.0, v_apo, 0.0],
    );
    let mut objs = solar_scene();
    objs.push((object(ROCK, "asteroid", None, &rock_props("asteroid")), s));
    objs.push(infall_test_mass());
    let mut w = world_of(objs, threads);
    advance_by_slices(&mut w, end_s, slice_s);
    (signatures(&w), w.state_hash())
}

#[test]
fn b1_massive_entries_are_the_same_whatever_the_cadence_and_the_threads() {
    let end_s = 200.0 * DAY_S;
    let base = b1_massive_run(1, Some(DAY_S), end_s);
    let warnings = base.0.iter().filter(|s| s.1 == TIDAL).count();
    assert!(warnings > 100, "{warnings} avertissements");
    assert_eq!(base.0.len(), warnings + 1, "avertissements et un impact");
    println!("B1 massif : {warnings} avertissements et un impact sur 200 j");
    for (threads, slice_s) in [(1, None), (1, Some(32.0 * DAY_S)), (2, None), (6, None)] {
        let other = b1_massive_run(threads, slice_s, end_s);
        assert_eq!(other.0.len(), base.0.len(), "{threads} fils, {slice_s:?}");
        assert_eq!(other, base, "{threads} fils, tranche {slice_s:?}");
    }
}

// ------------------------------------------------------------------------------------------------------- M1

const M1_EVENT_S: f64 = 1000.0;

/// À `M1_EVENT_S` : (option) `modify-body` massif sans rapport, création d'une roche sous `a_fluide` de la Terre en
/// s'éloignant, (option) retrait de la masse-test d'indice inférieur. Rend les avertissements `(époque, paire)` et
/// l'identifiant de la roche créée.
fn m1_particle_run(massive_first: bool, remove: bool) -> (Vec<Warning>, u64) {
    let mut objs = solar_scene();
    let earth = state_in(&objs, EARTH);
    let far = relative_to(&earth, [3.0e9, 0.0, 0.0], [0.0; 3]);
    objs.push((object(ROCK, "test_mass", None, &[]), far));
    let mut w = world_of(objs, 1);
    w.advance_to(M1_EVENT_S).unwrap();
    if massive_first {
        let payload = json!({ "object": MOON, "properties": [
            { "key": "radius", "value_si": 1.0e6, "unit": "M" } ] });
        w.submit(kind("modify-body"), M1_EVENT_S, payload).unwrap();
    }
    let spawn = json!({
        "kind": "meteor", "name": "Rock", "region": 0,
        "mass_kg": rock_mass_kg(), "radius_m": ROCK_RADIUS_M,
        "trajectory": { "frame": "relative", "reference": EARTH, "state": {
            "position_m": [0.9 * a_fluid_m(GM_EARTH), 0.0, 0.0],
            "velocity_m_per_s": [4.0e3, 100.0, 0.0] } }
    });
    let spawned = w.submit(kind("spawn-body"), M1_EVENT_S, spawn).unwrap();
    let removal = remove.then(|| {
        w.submit(kind("remove-body"), M1_EVENT_S, json!({ "object": ROCK }))
            .unwrap()
    });
    w.advance_to(M1_EVENT_S + 600.0).unwrap();
    if let Some(id) = removal {
        assert_eq!(w.event_status(id), Some(EventStatus::Applied));
    }
    let created = w.event_log().get(spawned).unwrap().payload["object"]
        .as_u64()
        .expect("objet créé");
    let warnings = of_kind(&w, TIDAL)
        .iter()
        .map(|e| (e.epoch_tdb_s.to_bits(), pair_of(e)))
        .collect();
    (warnings, created)
}

#[test]
fn m1_an_armed_particle_check_survives_the_removal_of_a_lower_test_mass() {
    for (massive_first, remove) in [(false, false), (true, false), (false, true), (true, true)] {
        let (warnings, created) = m1_particle_run(massive_first, remove);
        assert_eq!(
            warnings,
            [(M1_EVENT_S.to_bits(), (EARTH, created))],
            "événement massif d'abord : {massive_first}, retrait : {remove}"
        );
    }
}

/// Planète de faible masse (identifiant 50, placée AVANT la Terre dans l'état massif), loin de tout : son retrait à
/// `M1_EVENT_S` décale d'un rang les indices massifs de la Terre et de la Lune.
const FILLER: u64 = 50;

/// Roche (masse-test) en orbite circulaire à 0,9 `a_fluide` de la Lune. À `M1_EVENT_S` : `modify-body` du rayon de la
/// Lune (R-2 b : la paire, sous `a_fluide`, est une entrée à `t_e` ; l'examen est armé, l'anneau étant vide après
/// l'événement massif), puis (option) retrait du corps massif d'indice inférieur. Rend les avertissements d'époque
/// `M1_EVENT_S`.
fn m1_body_run(remove: bool) -> Vec<(u64, u64)> {
    let scene = solar_scene();
    let sun = state_in(&scene, SUN);
    let filler = circular(&sun, GM_SUN_M3_PER_S2, 3.0 * AU_M, 2.0);
    let mut objs = vec![scene[0].clone()];
    objs.push(massive(FILLER, "planet", 1.0e10, 1.0e3, filler));
    objs.extend(scene[1..].iter().cloned());
    let orbit = circular_around(MOON, GM_MOON, 0.9 * a_fluid_m(GM_MOON));
    objs.push((
        object(ROCK, "test_mass", None, &rock_props("test_mass")),
        orbit,
    ));
    let mut w = world_of(objs, 1);
    w.advance_to(M1_EVENT_S).unwrap();
    let payload = json!({ "object": MOON, "properties": [
        { "key": "radius", "value_si": 1.0e6, "unit": "M" } ] });
    let modify = w.submit(kind("modify-body"), M1_EVENT_S, payload).unwrap();
    let removal = remove.then(|| {
        w.submit(kind("remove-body"), M1_EVENT_S, json!({ "object": FILLER }))
            .unwrap()
    });
    w.advance_to(M1_EVENT_S + 600.0).unwrap();
    assert_eq!(w.event_status(modify), Some(EventStatus::Applied));
    if let Some(id) = removal {
        assert_eq!(w.event_status(id), Some(EventStatus::Applied));
        assert!(w.objects().get(ObjectId(FILLER)).is_none());
    }
    of_kind(&w, TIDAL)
        .iter()
        .filter(|e| e.epoch_tdb_s.to_bits() == M1_EVENT_S.to_bits())
        .map(pair_of)
        .collect()
}

#[test]
fn m1_an_armed_body_check_survives_the_removal_of_a_lower_massive_body() {
    let a = a_fluid_m(GM_MOON);
    // impacts.md § Domaine de la prédiction : 4 424 km pour une masse-test de 3000 kg m^-3 autour de la Lune.
    assert!((a / 4.424e6 - 1.0).abs() < 1.0e-3, "{a}");
    assert!(0.9 * a > R_MOON_M + ROCK_RADIUS_M, "orbite hors de la Lune");
    assert_eq!(m1_body_run(false), [(MOON, ROCK)], "sans retrait");
    assert_eq!(m1_body_run(true), [(MOON, ROCK)], "avec retrait");
}

// ------------------------------------------------------------------------------------------------------- M2

/// Monde dont la roche de classe `category` part de l'état `(x, v)` relatif à la Terre.
fn m2_world(category: &str, x: Vec3, v: Vec3) -> World {
    let mut objs = solar_scene();
    let s = relative_to(&state_in(&objs, EARTH), x, v);
    objs.push((object(ROCK, category, None, &rock_props(category)), s));
    world_of(objs, 1)
}

#[test]
fn m2_a_body_below_the_limit_at_t0_gets_one_warning_at_t0_whatever_its_class() {
    let r = 0.9 * a_fluid_m(GM_EARTH);
    let speed = (GM_EARTH / r).sqrt();
    for category in ["test_mass", "asteroid"] {
        let fresh = || m2_world(category, [r, 0.0, 0.0], [0.0, speed, 0.0]);
        let mut w = fresh();
        w.advance_to(DAY_S).unwrap();
        let events = simulation_events(&w);
        assert_eq!(events.len(), 1, "{category} : {events:?}");
        assert_eq!(events[0].kind.0, TIDAL, "{category}");
        assert_eq!(events[0].epoch_tdb_s.to_bits(), 0.0_f64.to_bits());
        assert_eq!(pair_of(&events[0]), (EARTH, ROCK), "{category}");
        assert_eq!(w.event_status(events[0].id), Some(EventStatus::Applied));
        let (sig, hash) = (signatures(&w), w.state_hash());
        // Retour arrière (à T0 compris) puis nouvelle avance : ni dupliqué ni perdu.
        for back in [0.0, 1.0, 0.5 * DAY_S] {
            w.rewind_to(back).unwrap();
            assert_eq!(
                signatures(&w).len(),
                usize::from(back > 0.0),
                "{category} : retour à {back}, l'avertissement de T0 est une conséquence du curseur"
            );
            w.advance_to(DAY_S).unwrap();
            assert_eq!(signatures(&w), sig, "{category} : retour à {back}");
            assert_eq!(w.state_hash(), hash, "{category} : retour à {back}");
        }
        // Cadence : première avance très courte, puis par tranches.
        let mut sliced = fresh();
        sliced.advance_to(1.0).unwrap();
        advance_by_slices(&mut sliced, DAY_S, Some(3600.0));
        assert_eq!(signatures(&sliced), sig, "{category} : tranches");
        assert_eq!(sliced.state_hash(), hash, "{category} : tranches");
    }
}

#[test]
fn m2_a_body_below_the_limit_at_t0_with_a_predicted_contact_gets_no_warning() {
    // A2 cas 2 à T0 : en approche (r.v < 0), périastre osculateur sous la surface (R-3).
    let x = [0.9 * a_fluid_m(GM_EARTH), 0.0, 0.0];
    for category in ["test_mass", "asteroid"] {
        let mut w = m2_world(category, x, [-4.0e3, 100.0, 0.0]);
        w.advance_to(3.0 * 3600.0).unwrap();
        assert!(of_kind(&w, TIDAL).is_empty(), "{category} : contact prévu");
        assert_eq!(of_kind(&w, IMPACT).len(), 1, "{category} : impact");
    }
}

// ------------------------------------------------------------------------------------------------------- P6d2

/// Monde à une région ANALYTIQUE (Soleil, Terre, Lune ; orbites liées, GM du magasin).
fn analytic_world() -> World {
    let objs: Vec<(Object, StateVector)> = solar_scene();
    let cats = categories();
    let store = objs.iter().fold(ObjectStore::empty(), |store, (o, _)| {
        store.with_object(o.clone(), &cats).expect("objet")
    });
    let gm = [GM_SUN_M3_PER_S2, GM_EARTH, GM_MOON].to_vec();
    let states = objs.iter().map(|(_, s)| *s).collect();
    let slot = RegionSlot {
        region: Region {
            id: RegionId(0),
            name: "region-0".to_owned(),
            origin: solar_system_origin(),
            fidelity: Fidelity::Analytic,
            primary: Some(ObjectId(SUN)),
        },
        propagator: Box::new(AnalyticRegion::with_masses(0.0, 0, gm, states).expect("analytique")),
        locals: objs.iter().map(|(o, _)| o.id).collect(),
    };
    World::from_parts(cats, store, vec![slot], 0.0, config(1))
        .expect("monde analytique")
        .with_registries(Arc::new(pandora_content::builtin().expect("registres")))
}

#[test]
fn aim_at_a_target_in_an_analytic_region_is_skipped_as_unavailable_and_the_world_is_intact() {
    let (t_e, lead_s) = (DAY_S, 10.0 * DAY_S);
    let end_s = t_e + lead_s + 3600.0;
    let mut w = analytic_world();
    let objects_before = w.objects().iter().count();
    let payload = json!({
        "kind": "meteor", "name": "Tir", "region": 0,
        "mass_kg": 1.0e7, "radius_m": 10.0,
        "trajectory": { "frame": "aimed", "target": EARTH,
            "impact_epoch_tdb_s": t_e + lead_s, "impact_speed_m_per_s": 2.0e4,
            "arrival_direction": [0.3, -0.5, 0.8], "impact_parameter": 0.5, "azimuth_rad": 1.0 },
    });
    let spawn = w
        .submit(kind("spawn-body"), t_e, payload)
        .expect("la visée n'est pas jugée à la saisie");
    let report = w.advance_to(end_s).expect("la simulation ne s'arrête pas");
    let Some(EventStatus::Skipped(reason)) = w.event_status(spawn) else {
        panic!("événement non ignoré : {:?}", w.event_status(spawn));
    };
    println!("visée hors N-corps : {} {:?}", reason.key, reason.args);
    assert_eq!(reason.key, "event-aim-unavailable");
    assert!(reason.args.is_empty(), "{:?}", reason.args);
    assert!(report.skipped.iter().any(|(id, _)| *id == spawn));
    assert!(w.event_log().get(spawn).is_some(), "reste au journal");
    assert_eq!(w.objects().iter().count(), objects_before, "aucun corps");
    assert!(simulation_events(&w).is_empty());
    // Référence : le même monde sans le tir, avancé aux mêmes instants.
    let mut reference = analytic_world();
    reference.advance_to(t_e).expect("référence");
    reference.advance_to(end_s).expect("référence");
    assert_eq!(w.state_hash(), reference.state_hash(), "intact au bit près");
    for id in [SUN, EARTH, MOON] {
        let read = |world: &World| world.local_state_of(ObjectId(id), end_s).expect("état");
        assert_eq!(read(&w), read(&reference), "objet {id}");
    }
}
