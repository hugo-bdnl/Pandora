//! Lot 1b-2 d'E2.1 : `create-body` et `modify-body` dans le monde du produit. CA-170 (défauts, TOL-28, TOL-81), CA-171
//! (valeurs liées, D162), CA-174 (refus, TX-19), CA-175 (astre comme les autres).

mod e21_common;
mod p8b_common;

use e21_common::*;
use p8b_common::{Env, kind, t0};
use pandora_content::creator::{OFF_MODEL_REASON_KEY, PLANET_EXTRAPOLATED_REASON_KEY, is_user_set};
use pandora_content::stellar::EXTRAPOLATED_REASON_KEY;
use pandora_model::{ObjectId, Provenance, keys};
use pandora_sim::constants::{DAY_S, EARTH_RADIUS_M, JULIAN_YEAR_S};
use pandora_sim::det_math::cbrt;
use pandora_world::{EventStatus, World};
use serde_json::{Value, json};

const TOL_28_TABLE: f64 = 1.0e-6;
const TOL_81_TABLE: f64 = 1.0e-6;

/// Un emplacement au repos, loin du Soleil et des autres astres créés.
fn parked(k: usize) -> Value {
    barycentric([(1000.0 + 150.0 * k as f64) * AU, 0.0, 0.0], [0.0; 3])
}

fn speculative_reason(p: &Provenance) -> Option<&str> {
    match p {
        Provenance::Speculative { reason, .. } => Some(reason.0.as_ref()),
        _ => None,
    }
}

#[test]
fn ca_170_the_defaults_of_created_stars_and_planets() {
    let env = Env::load();
    let mut w = env.world(2);
    // etoiles.md « Tests EF-18 » : M, L (W), R (m), T (K), étoile créée.
    let stars = [
        (0.3, 3.520_253e24, 1.795_741e8, 3_518.163_1),
        (1.0, 3.766_795e26, 6.901_344e8, 5_771.922_4),
        (5.0, 2.810_515e29, 2.402_819e9, 16_167.032_9),
    ];
    let mut worst = 0.0_f64;
    for (k, (m, l, r, t)) in stars.into_iter().enumerate() {
        let id = create(&mut w, star(&format!("S{k}"), m, parked(k)));
        assert_eq!(value(&w, id, keys::GM), m * MSUN);
        for (key, want) in [
            (keys::LUMINOSITY, l),
            (keys::RADIUS, r),
            (keys::EFFECTIVE_TEMPERATURE, t),
        ] {
            let error = rel(value(&w, id, key), want);
            worst = worst.max(error);
            assert!(error <= TOL_28_TABLE, "M = {m} {key} : {error:e}");
            assert!(matches!(rule(&w, id, key), Provenance::Derived { .. }));
        }
    }
    println!("CA-170 étoiles : pire écart {worst:e} (TOL-28 {TOL_28_TABLE:e})");
    // CRA § 2.1 : (m en M⊕, x_i, x_g, r en R⊕), les 13 cas du tableau.
    let planets = [
        (1.0, 0.0, 0.0, 1.000000),
        (1.0, 0.5, 0.0, 1.207228),
        (1.0, 1.0, 0.0, 1.414455),
        (0.1, 0.0, 0.0, 0.487367),
        (0.001, 0.0, 0.0, 0.115_420_84),
        (5.0, 0.25, 0.0, 1.685407),
        (5.0, 0.0, 0.05, 2.971508),
        (10.0, 0.3, 0.1, 3.911773),
        (18.5, 0.3, 0.1, 3.722883),
        (30.0, 0.2, 0.3, 5.854752),
        (95.16, 0.13, 0.737, 9.725029),
        (317.83, 0.04, 0.92, 11.502882),
        (0.1, 0.0, 0.05, 1.435233),
    ];
    let mut worst = 0.0_f64;
    for (k, (m, ice, gas, r)) in planets.into_iter().enumerate() {
        let name = format!("P{k}");
        let id = create(
            &mut w,
            planet(&name, m * MEARTH_KG, ice, gas, parked(10 + k)),
        );
        let error = rel(value(&w, id, keys::RADIUS) / EARTH_RADIUS_M, r);
        worst = worst.max(error);
        assert!(error <= TOL_81_TABLE, "{m} M⊕ ({ice}, {gas}) : {error:e}");
        assert_eq!(value(&w, id, keys::ICE_FRACTION), ice);
        assert_eq!(value(&w, id, keys::GAS_FRACTION), gas);
        let extrapolated = m < 0.01 || (gas > 0.0 && m < 1.0);
        assert_eq!(
            speculative_reason(&rule(&w, id, keys::RADIUS)),
            extrapolated.then_some(PLANET_EXTRAPOLATED_REASON_KEY),
            "{m} M⊕"
        );
    }
    println!("CA-170 planètes : pire écart {worst:e} (TOL-81 {TOL_81_TABLE:e})");
    for (k, m) in [0.1, 40.0].into_iter().enumerate() {
        let id = create(&mut w, star(&format!("X{k}"), m, parked(30 + k)));
        for key in [keys::RADIUS, keys::EFFECTIVE_TEMPERATURE] {
            assert_eq!(
                speculative_reason(&rule(&w, id, key)),
                Some(EXTRAPOLATED_REASON_KEY),
                "{m} M☉ {key}"
            );
            assert!(!is_user_set(&rule(&w, id, key)));
        }
        println!(
            "CA-170 hors domaine {m} M☉ : créée, R = {:e} m, T = {} K, extrapolés",
            value(&w, id, keys::RADIUS),
            value(&w, id, keys::EFFECTIVE_TEMPERATURE)
        );
    }
    w.advance_to(te() + DAY_S).expect("avance");
    w.check_field_consistency().expect("champ massif cohérent");
}

/// Une valeur liée : clé, champ de `create-body`, valeur saisie, unité, « hors modèle » (sinon `Created`).
type Linked = (&'static str, &'static str, f64, &'static str, bool);

const PLANET_LINKED: [Linked; 4] = [
    (keys::RADIUS, "radius_m", 7.0e6, "M", true),
    (
        keys::BOND_ALBEDO,
        "bond_albedo",
        0.4,
        "Dimensionless",
        false,
    ),
    (
        keys::ROTATION_PERIOD,
        "rotation_period_s",
        50_000.0,
        "S",
        false,
    ),
    (keys::OBLIQUITY, "obliquity_rad", 0.3, "Rad", false),
];
const STAR_LINKED: [Linked; 3] = [
    (keys::RADIUS, "radius_m", 9.0e8, "M", true),
    (
        keys::EFFECTIVE_TEMPERATURE,
        "effective_temperature_k",
        4_000.0,
        "K",
        true,
    ),
    (
        keys::ROTATION_PERIOD,
        "rotation_period_s",
        1.0e6,
        "S",
        false,
    ),
];

fn check_linked_values(is_star: bool, table: &[Linked]) {
    let env = Env::load();
    let base = |name: &str, k: usize| {
        if is_star {
            star(name, 1.0, parked(k))
        } else {
            planet(name, MEARTH_KG, 0.0, 0.0, parked(k))
        }
    };
    let new_mass = if is_star {
        property("gm", 1.3 * MSUN, "M3PerS2")
    } else {
        property("mass", 5.0 * MEARTH_KG, "Kg")
    };
    let mut w = env.world(2);
    let twin = create(&mut w, base("jumeau", 0));
    let ids: Vec<ObjectId> = table
        .iter()
        .enumerate()
        .map(|(k, (_, field, v, _, _))| {
            let extra = json!({ *field: v });
            create(&mut w, with(base(field, 1 + k), extra))
        })
        .collect();
    for ((key, _, v, _, off_model), id) in table.iter().zip(&ids) {
        assert_eq!(value(&w, *id, key).to_bits(), v.to_bits());
        let p = rule(&w, *id, key);
        if *off_model {
            assert_eq!(speculative_reason(&p), Some(OFF_MODEL_REASON_KEY), "{key}");
        } else {
            assert!(matches!(p, Provenance::Created { .. }), "{key} : {p:?}");
        }
        assert!(is_user_set(&p));
        assert!(!is_user_set(&rule(&w, twin, key)), "{key} du jumeau");
    }
    modify(&mut w, twin, json!({ "properties": [new_mass] }));
    for id in &ids {
        modify(&mut w, *id, json!({ "properties": [new_mass] }));
    }
    for ((key, _, v, _, _), id) in table.iter().zip(&ids) {
        assert_eq!(value(&w, *id, key).to_bits(), v.to_bits(), "{key} gardée");
        assert!(is_user_set(&rule(&w, *id, key)));
        // Les autres valeurs liées, verrouillées, suivent le jumeau jamais déverrouillé, au bit près.
        for (other, ..) in table.iter().filter(|(k, ..)| k != key) {
            assert_eq!(
                value(&w, *id, other).to_bits(),
                value(&w, twin, other).to_bits(),
                "{other} recalculée"
            );
        }
    }
    println!(
        "CA-171 après changement de masse : R du jumeau = {:e} m",
        value(&w, twin, keys::RADIUS)
    );
    for ((key, ..), id) in table.iter().zip(&ids) {
        let tilt = json!({ "plane": "ecliptic_j2000" });
        modify(&mut w, *id, json!({ "lock": [key], "tilt": tilt }));
        let (got, want) = (value(&w, *id, key), value(&w, twin, key));
        println!("CA-171 {key} reverrouillée : {got:e}, jamais déverrouillée : {want:e} (bits)");
        assert_eq!(got.to_bits(), want.to_bits(), "{key}");
        assert!(!is_user_set(&rule(&w, *id, key)), "{key}");
    }
    if is_star {
        // La luminosité suit le rayon et la température en vigueur (CRA § 1).
        let r = value(&w, ids[0], keys::RADIUS);
        modify(
            &mut w,
            ids[0],
            json!({ "properties": [property("radius", 2.0 * r, "M")] }),
        );
        let ratio = value(&w, ids[0], keys::LUMINOSITY) / value(&w, twin, keys::LUMINOSITY);
        println!("CA-171 rayon × 2 : L × {ratio} (attendu 4, 1e-12)");
        assert!(rel(ratio, 4.0) <= 1.0e-12);
    }
    w.check_field_consistency().expect("champ massif cohérent");
}

#[test]
fn ca_171_linked_values_of_a_planet() {
    check_linked_values(false, &PLANET_LINKED);
}

#[test]
fn ca_171_linked_values_of_a_star() {
    check_linked_values(true, &STAR_LINKED);
}

#[test]
fn a_composition_change_moves_the_locked_values_and_is_checked_on_the_final_object() {
    let env = Env::load();
    let mut w = env.world(2);
    let id = create(&mut w, planet("Glace", MEARTH_KG, 0.9, 0.0, parked(0)));
    assert_eq!(value(&w, id, keys::BOND_ALBEDO), 0.72);
    let d = "Dimensionless";
    modify(
        &mut w,
        id,
        json!({ "properties": [property("gas_fraction", 0.95, d), property("ice_fraction", 0.0, d)] }),
    );
    assert_eq!(value(&w, id, keys::BOND_ALBEDO), 0.503);
    assert_eq!(value(&w, id, keys::ROTATION_PERIOD), 9.924_920 * 3600.0);
    w.check_field_consistency().expect("cohérent");
}

/// Refus à la saisie (`Err`) ou à l'application (ignoré avec motif) : dans les deux cas l'état est intact.
fn refused(w: &mut World, label: &str, kind_name: &str, payload: Value) {
    let t = w.time_tdb_s();
    let before = w.state_hash();
    let cause = match w.submit(kind(kind_name), t, payload) {
        Err(e) => format!("{e:?}"),
        Ok(id) => {
            w.advance_to(t).expect("avance");
            let status = w.event_status(id);
            assert!(
                matches!(status, Some(EventStatus::Skipped(_))),
                "{label} accepté : {status:?}"
            );
            let cause = format!("{status:?}");
            w.cancel(id).expect("retrait du journal");
            cause
        }
    };
    assert_eq!(w.state_hash(), before, "{label} : état modifié");
    println!("CA-174 {label} : {cause} ; hachage inchangé");
}

#[test]
fn ca_174_every_refusal_names_its_cause_and_leaves_the_state_intact() {
    let env = Env::load();
    let mut w = env.world(2);
    let sun = id_of(&w, "Sun");
    let far = create(
        &mut w,
        star("Loin", 1.0, barycentric([9.9e14, 0.0, 0.0], [0.0; 3])),
    );
    let id = create(&mut w, planet("Cible", MEARTH_KG, 0.0, 0.0, parked(0)));
    let p = || planet("R", MEARTH_KG, 0.0, 0.0, parked(1));
    let s = || star("R", 1.0, parked(1));
    let orbit = |e: Value| {
        with(
            p(),
            json!({ "trajectory": orbital(sun, "ecliptic_j2000", e) }),
        )
    };
    let mut no_value = p();
    no_value["mass_kg"] = Value::Null;
    for (label, payload) in [
        (
            "non numérique (texte)",
            with(p(), json!({ "mass_kg": "lourd" })),
        ),
        ("non numérique (NaN devenu null)", no_value),
        ("masse nulle", with(p(), json!({ "mass_kg": 0.0 }))),
        ("masse négative", with(s(), json!({ "mass_solar": -1.0 }))),
        ("rayon nul", with(p(), json!({ "radius_m": 0.0 }))),
        (
            "température nulle",
            with(s(), json!({ "effective_temperature_k": 0.0 })),
        ),
        ("albédo 1,1", with(p(), json!({ "bond_albedo": 1.1 }))),
        (
            "fraction négative",
            with(p(), json!({ "ice_fraction": -0.1 })),
        ),
        (
            "fractions de somme 1,2",
            with(p(), json!({ "ice_fraction": 0.6, "gas_fraction": 0.6 })),
        ),
        ("e = 1", orbit(elements(AU, 1.0, 0.0, 0.0))),
        ("e < 0", orbit(elements(AU, -0.1, 0.0, 0.0))),
        (
            "période 0,5 s",
            with(p(), json!({ "rotation_period_s": 0.5 })),
        ),
        (
            "inclinaison de l'axe 181°",
            with(p(), json!({ "obliquity_rad": 181.0 * DEG })),
        ),
        (
            "inclinaison d'orbite 181°",
            orbit(elements(AU, 0.0, 181.0, 0.0)),
        ),
        ("clé hors liste", with(p(), json!({ "atmosphere": 1.0 }))),
        ("albédo d'étoile", with(s(), json!({ "bond_albedo": 0.3 }))),
        (
            "température de planète",
            with(p(), json!({ "effective_temperature_k": 300.0 })),
        ),
        (
            "position au-delà de 1e15 m",
            with(
                p(),
                json!({ "trajectory": barycentric([1.1e15, 0.0, 0.0], [0.0; 3]) }),
            ),
        ),
        (
            "apoastre seul au-delà",
            orbit(elements(9.0e14, 0.5, 0.0, 0.0)),
        ),
        (
            "apoastre compté depuis l'origine au-delà",
            with(
                p(),
                json!({ "trajectory": orbital(far, "ecliptic_j2000", elements(2.0e13, 0.0, 0.0, 0.0)) }),
            ),
        ),
    ] {
        refused(&mut w, label, "create-body", payload);
    }
    let change = |fields: Value| with(json!({ "object": id.0 }), fields);
    let one = |key: &str, v: f64, unit: &str| json!({ "properties": [property(key, v, unit)] });
    for (label, fields) in [
        ("modif : masse nulle", one("mass", 0.0, "Kg")),
        (
            "modif : albédo -0,1",
            one("bond_albedo", -0.1, "Dimensionless"),
        ),
        (
            "modif : somme 1,1",
            one("ice_fraction", 1.1, "Dimensionless"),
        ),
        ("modif : période 0 s", one("rotation_period", 0.0, "S")),
        ("modif : clé hors liste", one("luminosity", 1.0, "W")),
        (
            "modif : radius_law",
            json!({ "properties": [property("mass", 1.0e25, "Kg")], "radius_law": "constant-density" }),
        ),
        (
            "modif : inclinaison sans repère",
            one("obliquity", 0.2, "Rad"),
        ),
        (
            "modif : saisie et reverrouillée",
            json!({ "properties": [property("radius", 1.0e6, "M")], "lock": ["radius"] }),
        ),
    ] {
        refused(&mut w, label, "modify-body", change(fields));
    }
    let real = with(
        json!({ "object": id_of(&w, "Mars").0 }),
        one("bond_albedo", 0.3, "Dimensionless"),
    );
    refused(
        &mut w,
        "corps réel : albédo (hors EF-16)",
        "modify-body",
        real,
    );
}

fn massive_states(w: &World) -> Vec<(ObjectId, [u64; 6])> {
    w.objects()
        .iter()
        .filter(|o| o.category.0 != "test_mass")
        .map(|o| (o.id, bits(&state(w, o.id))))
        .collect()
}

#[test]
fn ca_175_a_created_body_moves_exactly_like_a_spawned_one() {
    let env = Env::load();
    let (position, velocity) = ([0.0, 2.5 * AU, 0.0], [-18_800.0, 0.0, 0.0]);
    let (mass, radius) = (3.0 * MEARTH_KG, 9.0e6);
    let mut created = env.world(2);
    let payload = planet("C", mass, 0.0, 0.0, barycentric(position, velocity));
    create(&mut created, with(payload, json!({ "radius_m": radius })));
    let mut spawned = env.world(2);
    let payload = json!({ "object": PLACEHOLDER, "kind": "planet", "name": "C", "region": 0,
        "mass_kg": mass, "radius_m": radius, "trajectory": barycentric(position, velocity) });
    apply_at(&mut spawned, te(), "spawn-body", payload);
    let end = t0() + JULIAN_YEAR_S;
    created.advance_to(end).expect("avance");
    spawned.advance_to(end).expect("avance");
    let (a, b) = (massive_states(&created), massive_states(&spawned));
    println!(
        "CA-175 : {} corps massifs comparés sur 1 an, bit à bit",
        a.len()
    );
    assert_eq!(a, b);
}

#[test]
fn ca_175_the_e1_events_apply_to_a_created_body_and_cancelling_restores_the_state() {
    let env = Env::load();
    let mut reference = env.world(2);
    reference.advance_to(t0() + 5.0 * DAY_S).expect("avance");
    let mut w = env.world(2);
    let trajectory = barycentric([0.0, 0.0, 3.0 * AU], [17_000.0, 0.0, 0.0]);
    let creation = w
        .submit(
            kind("create-body"),
            te(),
            planet("Cible", MEARTH_KG, 0.0, 0.0, trajectory),
        )
        .expect("saisie");
    w.advance_to(t0() + 5.0 * DAY_S).expect("avance");
    w.cancel(creation).expect("annulation");
    assert_eq!(w.state_hash(), reference.state_hash());
    println!("CA-175 création annulée : hachage égal à celui du monde sans elle");

    let mut w = env.world(2);
    let trajectory = barycentric([0.0, 0.0, 3.0 * AU], [17_000.0, 0.0, 0.0]);
    let id = create(&mut w, planet("Cible", MEARTH_KG, 0.0, 0.0, trajectory));
    // `modify-body` à la forme d'E1.2 : le rayon suit la loi de composition, pas la densité constante (G-1).
    modify(
        &mut w,
        id,
        json!({ "properties": [property("mass", 5.0 * MEARTH_KG, "Kg")] }),
    );
    let radius = value(&w, id, keys::RADIUS) / EARTH_RADIUS_M;
    println!(
        "CA-175 / G-1 : 5 M⊕ de roche, R = {radius} R⊕ (densité constante : {})",
        cbrt(5.0)
    );
    assert!((radius - cbrt(5.0)).abs() > 0.05);
    let t = w.time_tdb_s();
    let shot = json!({ "object": PLACEHOLDER, "kind": "meteor", "name": "Tir", "region": 0,
        "mass_kg": 1.0e7, "radius_m": 10.0,
        "trajectory": { "frame": "aimed", "target": id.0, "impact_epoch_tdb_s": t + 2.0 * DAY_S,
            "impact_speed_m_per_s": 40_000.0, "arrival_direction": [1.0, 0.0, 0.0],
            "impact_parameter": 0.0, "azimuth_rad": 0.0 } });
    apply_at(&mut w, t, "spawn-body", shot);
    w.advance_to(t + 3.0 * DAY_S).expect("avance");
    assert!(w.event_log().iter().any(|e| e.kind.0 == "impact"), "impact");
    let now = w.time_tdb_s();
    apply_at(&mut w, now, "remove-body", json!({ "object": id.0 }));
    assert!(w.objects().get(id).is_none());
    apply_at(
        &mut w,
        now,
        "set-fidelity",
        json!({ "region": 0, "level": "Frozen" }),
    );
    println!(
        "CA-175 : spawn-body visé, impact, modify-body, remove-body et set-fidelity appliqués"
    );
}
