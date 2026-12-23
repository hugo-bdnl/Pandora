//! Lot 1b-2 d'E2.1 dans le monde du produit : CA-178 (étoile près de la Terre), CA-179 (partie et scénario), CA-180
//! (déterminisme), G-11 (fusion), orientation publiée, aperçu d'une modification, TX-09 et TX-10.

mod e21_common;
mod p8b_common;

use e21_common::*;
use p8b_common::{Env, TempFile, import, kind, registries, t0, through_file};
use pandora_content::creator::{
    Centre, Criterion, OFF_MODEL_REASON_KEY, PLANET_EXTRAPOLATED_REASON_KEY, ReferencePlane,
    evaluate_modification, is_user_set, orbit_from_state, reference_basis,
};
use pandora_content::events::modify;
use pandora_model::{ObjectId, keys};
use pandora_scenario::save::{read_save, write_save};
use pandora_scenario::{Settings, ViewState};
use pandora_sim::IauPole;
use pandora_sim::constants::{DAY_S, JULIAN_YEAR_S};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{FrameState, GameMeta, World};
use serde_json::{Value, json};

const TOL_21: f64 = 1.0e-12;
const TOL_84_DEG: f64 = 1.0e-6;

// ------------------------------------------------------------------------------------------------ CA-178

fn earth_semi_major_axis(w: &World, sun: ObjectId, earth: ObjectId) -> Option<f64> {
    w.objects().get(earth)?;
    let (s, e) = (state(w, sun), state(w, earth));
    let centre = Centre {
        position_m: s.position_m,
        velocity_m_per_s: s.velocity_m_per_s,
        gm_m3_per_s2: value(w, sun, keys::GM),
    };
    let basis = reference_basis(ReferencePlane::Icrf, None).1;
    orbit_from_state(
        &centre,
        value(w, earth, keys::GM),
        &basis,
        &e,
        w.time_tdb_s(),
    )
    .ok()
    .map(|el| el.semi_major_axis_m)
}

#[test]
fn ca_178_a_a_star_at_two_au_from_the_sun_throws_the_earth_off() {
    let env = Env::load();
    for phase_deg in [0.0, 180.0] {
        let mut w = env.world(2);
        let (sun, earth) = (id_of(&w, "Sun"), id_of(&w, "Earth"));
        w.advance_to(te()).expect("avance");
        let before = earth_semi_major_axis(&w, sun, earth).expect("a");
        let payload = star(
            "Voisine",
            1.0,
            orbital(
                sun,
                "ecliptic_j2000",
                elements(2.0 * AU, 0.0, 0.0, phase_deg),
            ),
        );
        let evaluation = evaluate(&w, &payload).expect("évaluation");
        let cited = evaluation
            .stability
            .warnings
            .iter()
            .any(|x| x.criterion == Criterion::S6 && x.bodies.contains(&earth));
        assert!(cited, "S-6 cite la Terre : {:?}", evaluation.stability);
        create(&mut w, payload);
        let mut change = None;
        for step in 1..=100 {
            let t = te() + f64::from(step) * 0.1 * JULIAN_YEAR_S;
            w.advance_to(t).expect("avance");
            let a = earth_semi_major_axis(&w, sun, earth);
            if a.is_none_or(|a| rel(a, before) > 0.10) {
                change = Some((f64::from(step) * 0.1, a.map(|a| a / before)));
                break;
            }
        }
        println!(
            "CA-178 (a) phase {phase_deg}° : S-6 cite la Terre ; (années, a/a0 ; None = non liée ou absorbée) = {change:?} (seuil 10 % en 10 ans)"
        );
        assert!(change.is_some(), "a de la Terre stable à 10 % sur 10 ans");
    }
}

#[test]
fn ca_178_b_a_star_at_a_hundredth_au_of_the_earth_absorbs_it_within_a_day() {
    let env = Env::load();
    let scene = |w: &mut World| {
        let earth = id_of(w, "Earth");
        let trajectory = relative(earth, [0.01 * AU, 0.0, 0.0], [0.0; 3]);
        create(w, star("Intruse", 1.0, trajectory))
    };
    let momentum = |w: &World| {
        let mut p = [0.0_f64; 3];
        for o in w.objects().iter().filter(|o| o.category.0 != "test_mass") {
            let gm = value(w, o.id, keys::GM);
            for (sum, v) in p.iter_mut().zip(state(w, o.id).velocity_m_per_s) {
                *sum += gm * v;
            }
        }
        p
    };
    let norm = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();

    let mut w = env.world(2);
    let earth = id_of(&w, "Earth");
    let intruder = scene(&mut w);
    w.advance_to(te() + DAY_S).expect("avance");
    let (event, t_c) = w
        .event_log()
        .iter()
        .find(|e| e.kind.0 == "impact" && e.payload["projectile"] == json!(earth.0))
        .map(|e| (e.clone(), e.epoch_tdb_s))
        .expect("la Terre est absorbée en moins d'un jour");
    assert_eq!(event.payload["target"], json!(intruder.0));
    assert!(w.objects().get(earth).is_none());
    println!("CA-178 (b) : contact à {:.0} s (< 86 400 s)", t_c - te());

    // TOL-21 : masse et quantité de mouvement, de part et d'autre de la fusion.
    let mut before = env.world(2);
    let intruder_b = scene(&mut before);
    before.advance_to(t_c - 1.0e-3).expect("avance");
    let mut after = env.world(2);
    scene(&mut after);
    after.advance_to(t_c).expect("avance");
    assert!(before.objects().get(earth).is_some() && after.objects().get(earth).is_none());
    let total = value(&before, intruder_b, keys::GM) + value(&before, earth, keys::GM);
    let mass_error = rel(value(&after, intruder, keys::GM), total);
    let (p0, p1) = (momentum(&before), momentum(&after));
    let scale = value(&before, intruder_b, keys::GM)
        * norm(state(&before, intruder_b).velocity_m_per_s)
        + value(&before, earth, keys::GM) * norm(state(&before, earth).velocity_m_per_s);
    let momentum_error = norm(std::array::from_fn(|k| p1[k] - p0[k])) / scale;
    println!(
        "CA-178 (b) : |ΔM|/M = {mass_error:e}, |ΔP|/Σ|mv| = {momentum_error:e} (TOL-21 {TOL_21:e})"
    );
    assert!(mass_error <= TOL_21 && momentum_error <= TOL_21);

    let mut w = env.world(2);
    let earth = id_of(&w, "Earth");
    let intruder = scene(&mut w);
    let report = w.advance_to(te() + DAY_S).expect("avance");
    let warnings: Vec<String> = report
        .reports
        .iter()
        .flat_map(|(_, r)| r.warnings.iter().map(|k| k.0.to_string()))
        .collect();
    println!("CA-178 (b) : mentions du rapport {warnings:?}");
    assert!(
        warnings
            .iter()
            .any(|k| k == "impact-tidal-disruption-not-simulated")
    );
    assert!(w.objects().get(earth).is_none());
    // G-11 : l'étoile survivante garde ses valeurs verrouillées à jour de sa nouvelle masse.
    let gm = value(&w, intruder, keys::GM);
    let twin = evaluate(
        &w,
        &star("t", gm / MSUN, barycentric([1.0e14, 0.0, 0.0], [0.0; 3])),
    )
    .expect("évaluation");
    for key in [keys::RADIUS, keys::EFFECTIVE_TEMPERATURE] {
        let want = twin.body.object.properties[&pandora_model::PropertyKey::new(key)].value_si;
        assert!(rel(value(&w, intruder, key), want) <= 1.0e-12, "{key}");
    }
}

// ------------------------------------------------------------------------------------------------ G-11

#[test]
fn g_11_the_surviving_created_planet_keeps_its_composition_and_unlocked_values() {
    let env = Env::load();
    let mut w = env.world(2);
    let x = 2000.0 * AU;
    let big = planet(
        "Grosse",
        10.0 * MEARTH_KG,
        0.3,
        0.0,
        barycentric([x, 0.0, 0.0], [0.0; 3]),
    );
    let big = create(&mut w, with(big, json!({ "bond_albedo": 0.11 })));
    let locked_radius = value(&w, big, keys::RADIUS);
    let small = planet(
        "Petite",
        MEARTH_KG,
        0.0,
        0.0,
        relative(big, [2.0e8, 0.0, 0.0], [0.0; 3]),
    );
    let small = create(&mut w, small);
    w.advance_to(te() + 2.0 * DAY_S).expect("avance");
    assert!(w.objects().get(small).is_none(), "fusion");
    assert_eq!(value(&w, big, keys::ICE_FRACTION), 0.3);
    assert_eq!(value(&w, big, keys::BOND_ALBEDO), 0.11);
    assert!(is_user_set(&rule(&w, big, keys::BOND_ALBEDO)));
    let gm = value(&w, big, keys::GM);
    let twin = evaluate(
        &w,
        &planet("t", gm / G, 0.3, 0.0, barycentric([x, x, 0.0], [0.0; 3])),
    )
    .expect("évaluation");
    let want = twin.body.object.properties[&pandora_model::PropertyKey::new(keys::RADIUS)].value_si;
    let got = value(&w, big, keys::RADIUS);
    println!(
        "G-11 : R verrouillé {locked_radius:e} -> {got:e} m, loi à la nouvelle masse {want:e} (1e-12) ; albédo saisi gardé"
    );
    assert!(got > locked_radius && rel(got, want) <= 1.0e-12);
    w.check_field_consistency().expect("cohérent");
}

// ------------------------------------------------------------------------------------ orientation et aperçu

fn orientation_of(w: &World, id: ObjectId) -> pandora_coords::glam::DQuat {
    let mut frame = FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    };
    w.publish(w.time_tdb_s(), &mut frame).expect("publication");
    frame
        .objects
        .iter()
        .find(|o| o.id == id)
        .expect("corps publié")
        .orientation
}

fn stored_pole(w: &World, id: ObjectId) -> IauPole {
    IauPole::uniform_rotation(
        value(w, id, keys::POLE_RIGHT_ASCENSION),
        value(w, id, keys::POLE_DECLINATION),
        value(w, id, keys::PRIME_MERIDIAN_J2000),
        value(w, id, keys::ROTATION_PERIOD),
    )
    .expect("pôle")
}

#[test]
fn a_created_body_is_published_with_its_orientation_and_a_new_period_does_not_jump() {
    let env = Env::load();
    let mut w = env.world(2);
    let id = create(
        &mut w,
        planet(
            "Tourne",
            MEARTH_KG,
            0.0,
            0.0,
            barycentric([2000.0 * AU, 0.0, 0.0], [0.0; 3]),
        ),
    );
    // CRA § 5 : méridien origine au nœud à `t_e`.
    let pole = stored_pole(&w, id);
    let w_deg = pole.prime_meridian_deg(te()).expect("W");
    let error = w_deg.min(360.0 - w_deg).abs();
    println!("TOL-84 : W(t_e) = {error:e}° (<= {TOL_84_DEG}°)");
    assert!(error <= TOL_84_DEG);
    w.advance_to(te() + 5000.0).expect("avance");
    let published = orientation_of(&w, id);
    let [x, y, z, s] = stored_pole(&w, id)
        .orientation_xyzw(w.time_tdb_s())
        .expect("q");
    assert_eq!(published.to_array(), [x, y, z, s]);
    modify(
        &mut w,
        id,
        json!({ "properties": [property("rotation_period", 3600.0, "S")] }),
    );
    let jump = published.angle_between(orientation_of(&w, id)).to_degrees();
    println!("TOL-84 (d) : saut d'image au changement de période {jump:e}° (<= {TOL_84_DEG}°)");
    assert!(jump <= TOL_84_DEG);
    // L'inclinaison déplace l'axe d'autant.
    let axis = |w: &World| orientation_of(w, id) * pandora_coords::glam::DVec3::Y;
    let before = axis(&w);
    modify(
        &mut w,
        id,
        json!({ "properties": [property("obliquity", 0.4, "Rad")], "tilt": { "plane": "ecliptic_j2000" } }),
    );
    let tilt = before.angle_between(axis(&w));
    println!("TOL-84 (e) : axe déplacé de {tilt} rad (attendu 0,4)");
    assert!((tilt - 0.4).abs().to_degrees() <= 1.0e-6);
}

#[test]
fn the_preview_of_a_modification_is_what_the_event_applies() {
    let env = Env::load();
    let mut w = env.world(2);
    let sun = id_of(&w, "Sun");
    let trajectory = orbital(sun, "ecliptic_j2000", elements(100.0 * AU, 0.0, 0.0, 0.0));
    let id = create(&mut w, planet("M", MEARTH_KG, 0.0, 0.0, trajectory));
    let fields = json!({ "object": id.0,
        "properties": [property("mass", 2.0 * MEARTH_KG, "Kg"), property("bond_albedo", 0.6, "Dimensionless")],
        "orbit": { "center": { "body": sun.0 }, "plane": "ecliptic_j2000",
            "elements": elements(120.0 * AU, 0.2, 10.0, 30.0) } });
    let payload: modify::Payload = serde_json::from_value(fields.clone()).expect("charge");
    let before = w.state_hash();
    let preview = with_ctx(&w, |ctx| evaluate_modification(&payload, ctx)).expect("aperçu");
    assert_eq!(w.state_hash(), before);
    let now = w.time_tdb_s();
    apply_at(&mut w, now, "modify-body", fields);
    assert_eq!(bits(&state(&w, id)), bits(&preview.body.state));
    for (key, q) in &preview.body.object.properties {
        assert_eq!(
            object(&w, id).properties[key].value_si.to_bits(),
            q.value_si.to_bits(),
            "{}",
            key.0
        );
    }
    println!("aperçu de modification : état et grandeurs bit-identiques à l'application");
}

#[test]
fn tx_09_tx_10_and_tx_18_are_reported_before_validation() {
    let env = Env::load();
    let mut w = env.world(2);
    w.advance_to(te()).expect("avance");
    let (sun, jupiter) = (id_of(&w, "Sun"), id_of(&w, "Jupiter"));
    let calm = orbital(sun, "ecliptic_j2000", elements(100.0 * AU, 0.0, 0.0, 0.0));
    let calm = evaluate(&w, &planet("c", MEARTH_KG, 0.0, 0.0, calm)).expect("évaluation");
    assert!(
        !calm.warns_slowdown && calm.intruded_systems.is_empty() && !calm.exceeds_cohesion_limit
    );
    let tight = orbital(sun, "ecliptic_j2000", elements(0.01 * AU, 0.0, 0.0, 0.0));
    let tight = evaluate(&w, &planet("t", MEARTH_KG, 0.0, 0.0, tight)).expect("évaluation");
    println!(
        "TX-09 : {} an/s à 0,01 au (avertit sous 1)",
        tight.years_per_s
    );
    assert!(tight.warns_slowdown);
    let near = relative(jupiter, [1.0e10, 0.0, 0.0], [0.0, 1.0e4, 0.0]);
    let near = planet("n", MEARTH_KG, 0.0, 0.0, near);
    let near = with(near, json!({ "rotation_period_s": 10.0 }));
    let evaluation = evaluate(&w, &near).expect("évaluation");
    assert_eq!(evaluation.intruded_systems, [jupiter]);
    assert!(evaluation.exceeds_cohesion_limit);
    create(&mut w, near);
    w.advance_to(te() + DAY_S).expect("avance");
    let dissolved = w
        .event_log()
        .iter()
        .any(|e| e.kind.0 == "dissolve-subsystem" && e.payload["motif"] == json!("intrusion"));
    println!(
        "TX-10 : système de Jupiter annoncé, dissolution constatée = {dissolved} ; TX-18 à 10 s"
    );
    assert!(dissolved);
}

// ------------------------------------------------------------------------------------------------ CA-179

/// Une étoile et deux planètes : une valeur déverrouillée, une extrapolée.
fn create_system(w: &mut World) -> Vec<ObjectId> {
    let sun = id_of(w, "Sun");
    let trajectory = orbital(sun, "ecliptic_j2000", elements(2000.0 * AU, 0.0, 0.0, 0.0));
    let host = create(w, star("Alpha", 0.8, trajectory));
    let around = |a: f64| orbital(host, "ecliptic_j2000", elements(a * AU, 0.05, 1.0, 40.0));
    let locked = planet("Beta", MEARTH_KG, 0.2, 0.0, around(0.7));
    let beta = create(w, with(locked, json!({ "radius_m": 8.0e6 })));
    let gamma = create(w, planet("Gamma", 200.0 * MEARTH_KG, 0.0, 0.0, around(3.0)));
    // Un `modify-body` aux champs d'E2.1 au journal enregistré.
    modify(
        w,
        gamma,
        json!({ "properties": [property("obliquity", 0.3, "Rad")], "lock": ["bond_albedo"],
            "tilt": { "center": { "body": host.0 }, "plane": "ecliptic_j2000" } }),
    );
    vec![host, beta, gamma]
}

fn assert_same_objects(a: &World, b: &World, ids: &[ObjectId]) {
    for &id in ids {
        assert_eq!(a.objects().get(id), b.objects().get(id), "{id:?}");
        assert_eq!(bits(&state(a, id)), bits(&state(b, id)), "{id:?}");
    }
}

#[test]
fn ca_179_a_created_system_survives_a_saved_game_and_a_scenario() {
    let env = Env::load();
    let build = env.build(2, SnapshotPolicy::default());
    let mut w = env.world(2);
    let ids = create_system(&mut w);
    let present = te() + 5.0 * DAY_S;
    w.advance_to(present).expect("avance");

    // EF-31b : partie instantanée.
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
    let file = w.to_game(&meta).expect("partie");
    let path = TempFile::new("e21-1b2");
    write_save(&path.0, &file).expect("écriture");
    let read = read_save(&path.0).expect("lecture");
    // Le produit passe `i18n::keys::ALL` : ces motifs doivent y être (voir le rapport du lot 1b-2).
    let known = [OFF_MODEL_REASON_KEY, PLANET_EXTRAPOLATED_REASON_KEY];
    let (mut game, warnings) =
        World::from_game(registries(), &build, &read, &known).expect("chargement");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(game.state_hash(), w.state_hash());
    assert_same_objects(&game, &w, &ids);

    // EF-31 : scénario rejouable.
    let (scenario, _) = through_file(&w, present, "e21-1b2-scenario");
    let (mut replayed, _) = import(&env, &scenario, 2);
    replayed.advance_to(present).expect("rejeu");
    assert_same_objects(&replayed, &w, &ids);
    assert_eq!(replayed.state_hash(), w.state_hash());

    let end = present + JULIAN_YEAR_S;
    for world in [&mut w, &mut game, &mut replayed] {
        world.advance_to(end).expect("avance");
    }
    println!(
        "CA-179 : hachages à + 1 an : ininterrompu, partie et scénario égaux = {}",
        game.state_hash() == w.state_hash() && replayed.state_hash() == w.state_hash()
    );
    assert_eq!(game.state_hash(), w.state_hash());
    assert_eq!(replayed.state_hash(), w.state_hash());
}

// ------------------------------------------------------------------------------------------------ CA-180

const YEARS: f64 = 10.0;

/// Création, modification et suppression d'une étoile et d'une planète sur 10 ans ; rend le premier événement.
fn ten_years(w: &mut World) -> pandora_model::EventId {
    let sun = id_of(w, "Sun");
    let trajectory = orbital(sun, "ecliptic_j2000", elements(300.0 * AU, 0.0, 0.0, 0.0));
    let first = w
        .submit(kind("create-body"), te(), star("Alpha", 0.5, trajectory))
        .expect("étoile");
    w.advance_to(te()).expect("avance");
    let host = id_of(w, "Alpha");
    let around = orbital(host, "ecliptic_j2000", elements(AU, 0.1, 2.0, 0.0));
    let world_planet = create(w, planet("Beta", MEARTH_KG, 0.0, 0.0, around));
    let at = |years: f64| te() + years * JULIAN_YEAR_S;
    let steps: [(f64, &str, Value); 4] = [
        (
            2.0,
            "modify-body",
            json!({ "object": host.0, "properties": [property("gm", 0.7 * MSUN, "M3PerS2")] }),
        ),
        (
            4.0,
            "modify-body",
            json!({ "object": world_planet.0,
                "properties": [property("mass", 3.0 * MEARTH_KG, "Kg"), property("obliquity", 0.5, "Rad")],
                "orbit": { "center": { "body": host.0 }, "plane": "ecliptic_j2000",
                    "elements": elements(1.5 * AU, 0.2, 5.0, 10.0) } }),
        ),
        (6.0, "remove-body", json!({ "object": world_planet.0 })),
        (8.0, "remove-body", json!({ "object": host.0 })),
    ];
    for (years, kind_name, payload) in steps {
        apply_at(w, at(years), kind_name, payload);
    }
    w.advance_to(at(YEARS)).expect("avance");
    first
}

#[test]
fn ca_180_ten_years_with_creations_are_bit_identical_across_runs_threads_and_rewind() {
    let env = Env::load();
    let mut one = env.world(1);
    ten_years(&mut one);
    let reference = one.state_hash();
    let mut six = env.world(6);
    let first = ten_years(&mut six);
    println!(
        "CA-180 : 1 fil = 6 fils : {}",
        six.state_hash() == reference
    );
    assert_eq!(six.state_hash(), reference);
    // Retour avant la création puis rejeu du journal.
    six.rewind_to(t0()).expect("retour arrière");
    six.advance_to(te() + YEARS * JULIAN_YEAR_S).expect("rejeu");
    println!(
        "CA-180 : retour avant la création (événement {}) puis rejeu : {}",
        first.0,
        six.state_hash() == reference
    );
    assert_eq!(six.state_hash(), reference);
}
