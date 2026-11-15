//! Lot P6c2 : l'événement `impact` au niveau pur (`apply`, `validate`), plan-p6.md § P6c2 (tests d2, d3, d4, d6, d16
//! au niveau de l'événement ; la boucle du monde est dans `crates/world/tests/p6c_impacts.rs`).
//!
//! | Test | Exigence |
//! |---|---|
//! | `the_payload_is_checked` | forme : champs inconnus, cible = projectile |
//! | `a_perfect_merge_conserves_mass_momentum_and_barycentre` | EF-25, `TOL-21` normalisé par `M_total` et `Σ|m v|` |
//! | `an_unknown_mass_is_absorbed_without_transfer` | D62, A5 cas 1 : `RemoveObject` seul, `impact-mass-unknown` |
//! | `the_impact_mass_follows_the_a5_rule` | A5 : `gm`, sinon `G x mass`, sinon inconnue |
//! | `a_star_survivor_keeps_its_identity_and_gets_the_stellar_values` | EF-25, règle 3 du primaire (identité) |
//! | `a_heavier_test_mass_leaves_the_massive_body_as_survivor` | A3 cas 1 : `impact-survivor-lighter` |
//! | `a_merge_out_of_the_category_bounds_falls_back_on_absorption` | plan § 3.3 : bornes de la catégorie |
//! | `the_third_body_energy_matches_the_formula` | EF-26 : `δ_3` d'impacts.md § Bilan d'énergie |
//! | `an_unknown_radius_reaches_the_report_as_unknown` | revue P6a : jamais un rayon nul silencieux |
//! | `apply_is_pure_and_the_event_creates_nothing` | ADR-0005 ; `created_object_ids` vide |

use std::collections::BTreeMap;

use pandora_content::builtin;
use pandora_events::{
    Change, EventContext, EventError, EventKind, EventOutcome, Registries, StateLookup,
};
use pandora_model::{
    CategoryId, EventId, Object, ObjectId, ObjectStore, PropertyKey, Provenance, Quantity,
    RegionId, StateVector, Unit, keys,
};
use pandora_sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 as G;
use serde_json::{Value, json};

/// `TOL-21` : `|ΔM| / M_total` et `|ΔP| / Σ|m_i v_i|`.
const TOL_21: f64 = 1.0e-12;
/// `TOL-22` : énergie dissipée contre `½ μ_red V_i²`, ici pour le `δ_3` (même ordre de précision).
const TOL_FORMULA: f64 = 1.0e-9;

const SUN: ObjectId = ObjectId(0);
const MOON: ObjectId = ObjectId(1);
const EARTH: ObjectId = ObjectId(2);
const TM: ObjectId = ObjectId(100);
const EVENT: EventId = EventId(9);

const MOON_GM: f64 = 4.902_800e12;
const MOON_R: f64 = 1.7374e6;
const EARTH_GM: f64 = 3.986_004_418e14;
const EARTH_R: f64 = 6.371e6;

struct States(BTreeMap<u64, StateVector>);

impl StateLookup for States {
    fn state(&self, id: ObjectId) -> Option<StateVector> {
        self.0.get(&id.0).copied()
    }
}

fn st(p: [f64; 3], v: [f64; 3]) -> StateVector {
    StateVector {
        position_m: p,
        velocity_m_per_s: v,
    }
}

fn quantity(value_si: f64, unit: Unit) -> Quantity {
    Quantity {
        value_si,
        unit,
        provenance: Provenance::Created { event: EventId(0) },
    }
}

fn object(
    id: ObjectId,
    category: &str,
    horizons: Option<&str>,
    props: &[(&str, f64, Unit)],
) -> Object {
    Object {
        id,
        category: CategoryId::new(category),
        name: format!("o{}", id.0),
        horizons_id: horizons.map(str::to_owned),
        region: RegionId(0),
        provenance: Provenance::Created { event: EventId(0) },
        state_provenance: Provenance::Created { event: EventId(0) },
        properties: props
            .iter()
            .map(|(k, v, u)| (PropertyKey::new(k), quantity(*v, *u)))
            .collect(),
    }
}

fn store(r: &Registries, objects: Vec<Object>) -> ObjectStore {
    objects.into_iter().fold(ObjectStore::empty(), |s, o| {
        s.with_object(o, &r.categories).unwrap()
    })
}

fn kind() -> EventKind {
    EventKind("impact".to_owned())
}

fn apply(
    r: &Registries,
    s: &ObjectStore,
    states: &States,
    target: ObjectId,
    projectile: ObjectId,
) -> Result<EventOutcome, EventError> {
    let ctx = EventContext {
        t_tdb_s: 10.0,
        event: EVENT,
        objects: s,
        states,
        categories: &r.categories,
        first_runtime_object_id: 1 << 32,
        known_message_keys: &[],
    };
    r.events.get(&kind()).expect("impact enregistré").apply(
        &json!({ "target": target.0, "projectile": projectile.0 }),
        &ctx,
    )
}

fn set_property(out: &EventOutcome, id: ObjectId, key: &str) -> Option<f64> {
    out.changes.iter().find_map(|c| match c {
        Change::SetProperty {
            id: i,
            key: k,
            quantity,
        } if *i == id && k.0 == key => Some(quantity.value_si),
        _ => None,
    })
}

fn set_state(out: &EventOutcome, id: ObjectId) -> Option<StateVector> {
    out.changes.iter().find_map(|c| match c {
        Change::SetState { id: i, state } if *i == id => Some(*state),
        _ => None,
    })
}

fn removed(out: &EventOutcome) -> Vec<ObjectId> {
    out.changes
        .iter()
        .filter_map(|c| match c {
            Change::RemoveObject { id } => Some(*id),
            _ => None,
        })
        .collect()
}

fn warnings(out: &EventOutcome) -> Vec<&str> {
    out.report
        .as_ref()
        .map(|r| r.warnings.iter().map(|k| k.0.as_ref()).collect())
        .unwrap_or_default()
}

fn item(out: &EventOutcome, key: &str) -> Option<f64> {
    out.report
        .as_ref()?
        .items
        .iter()
        .find(|(k, _)| k.0 == key)
        .map(|(_, q)| q.value_si)
}

fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// Terre, Lune, masse-test de 10^12 kg (R = 100 m) : la scène des tests d'événement.
fn scene(r: &Registries) -> (ObjectStore, States) {
    let s = store(
        r,
        vec![
            object(
                MOON,
                "moon",
                Some("301"),
                &[("gm", MOON_GM, Unit::M3PerS2), ("radius", MOON_R, Unit::M)],
            ),
            object(
                TM,
                "test_mass",
                None,
                &[("mass", 1.0e12, Unit::Kg), ("radius", 100.0, Unit::M)],
            ),
        ],
    );
    let states = States(BTreeMap::from([
        (MOON.0, st([3.8e8, 1.0e5, 0.0], [10.0, 1022.0, 3.0])),
        (
            TM.0,
            st([3.8e8 + MOON_R, 1.0e5, 0.0], [-2.4e3, 1.0e3, -5.0e2]),
        ),
    ]));
    (s, states)
}

#[test]
fn the_payload_is_checked() {
    let r = builtin().unwrap();
    let (s, states) = scene(&r);
    let ctx = EventContext {
        t_tdb_s: 10.0,
        event: EVENT,
        objects: &s,
        states: &states,
        categories: &r.categories,
        first_runtime_object_id: 1 << 32,
        known_message_keys: &[],
    };
    let t = r.events.get(&kind()).expect("impact enregistré");
    assert_eq!(t.schema_version(), 1);
    assert!(
        t.validate(&json!({ "target": 1, "projectile": 100 }), &ctx)
            .is_ok()
    );
    for bad in [
        json!({ "target": 1, "projectile": 100, "extra": 0 }),
        json!({ "target": 1 }),
        json!({ "target": 1, "projectile": 1 }),
        json!({ "target": "a", "projectile": 1 }),
    ] {
        assert!(
            matches!(t.validate(&bad, &ctx), Err(EventError::InvalidPayload(_))),
            "{bad}"
        );
    }
    assert!(
        t.migrate(1, json!({ "target": 1, "projectile": 2 }))
            .is_ok()
    );
    assert!(matches!(
        t.migrate(2, json!({})),
        Err(EventError::UnsupportedVersion { .. })
    ));
}

#[test]
fn a_perfect_merge_conserves_mass_momentum_and_barycentre() {
    let r = builtin().unwrap();
    let (s, states) = scene(&r);
    let out = apply(&r, &s, &states, MOON, TM).unwrap();
    let mu_m = MOON_GM;
    let mu_p = G * 1.0e12;
    let mu = set_property(&out, MOON, "gm").expect("gm écrit");
    assert_eq!(mu, mu_m + mu_p, "μ = somme, au bit près");
    assert_eq!(removed(&out), vec![TM]);
    let after = set_state(&out, MOON).expect("état du survivant");
    let (a, b) = (states.0[&MOON.0], states.0[&TM.0]);
    // TOL-21 : masse (via μ), quantité de mouvement et barycentre, normalisés comme tolerances.md l'exige.
    let m_total = (mu_m + mu_p) / G;
    assert!((mu / G - m_total).abs() / m_total <= TOL_21);
    let sum_mv = (mu_m * norm(a.velocity_m_per_s) + mu_p * norm(b.velocity_m_per_s)) / G;
    for k in 0..3 {
        let p_before = (mu_m * a.velocity_m_per_s[k] + mu_p * b.velocity_m_per_s[k]) / G;
        let p_after = mu / G * after.velocity_m_per_s[k];
        assert!((p_after - p_before).abs() / sum_mv <= TOL_21, "P[{k}]");
        let x_before = (mu_m * a.position_m[k] + mu_p * b.position_m[k]) / mu;
        assert!(
            (after.position_m[k] - x_before).abs() <= 1.0e-9,
            "barycentre[{k}] : {}",
            after.position_m[k] - x_before
        );
    }
    // Le rayon suit la règle de la cible (volumes additifs), provenance dérivée.
    let radius = set_property(&out, MOON, "radius").expect("rayon écrit");
    let expected = pandora_sim::det_math::cbrt(MOON_R * MOON_R * MOON_R + 100.0 * 100.0 * 100.0);
    assert!((radius / expected - 1.0).abs() <= 1.0e-12);
    assert!(out.report.is_some());
    assert_eq!(out.report.as_ref().unwrap().title.0, "event-report-impact");
}

#[test]
fn an_unknown_mass_is_absorbed_without_transfer() {
    let r = builtin().unwrap();
    let s = store(
        &r,
        vec![
            object(
                MOON,
                "moon",
                Some("301"),
                &[("gm", MOON_GM, Unit::M3PerS2), ("radius", MOON_R, Unit::M)],
            ),
            object(TM, "test_mass", None, &[("radius", 100.0, Unit::M)]),
        ],
    );
    let states = scene(&r).1;
    let out = apply(&r, &s, &states, MOON, TM).unwrap();
    assert_eq!(out.changes, vec![Change::RemoveObject { id: TM }]);
    let w = warnings(&out);
    assert!(w.contains(&"impact-mass-unknown"), "{w:?}");
    assert!(
        item(&out, "impact-speed").is_some(),
        "vitesse et angle restent"
    );
    assert!(item(&out, "impact-angle").is_some());
    assert!(item(&out, "impact-energy").is_none(), "lois sans objet");
}

#[test]
fn the_impact_mass_follows_the_a5_rule() {
    let r = builtin().unwrap();
    let states = scene(&r).1;
    // Eros : gm de SBDB prime sur une masse ; gm = 0 et mass : G x mass ; ni l'un ni l'autre : inconnue.
    for (props, expected) in [
        (
            vec![("gm", 446_300.0, Unit::M3PerS2), ("mass", 1.0e20, Unit::Kg)],
            Some(446_300.0),
        ),
        (
            vec![("gm", 0.0, Unit::M3PerS2), ("mass", 1.0e12, Unit::Kg)],
            Some(G * 1.0e12),
        ),
        (vec![("radius", 100.0, Unit::M)], None),
    ] {
        let mut all = props.clone();
        all.push(("radius", 100.0, Unit::M));
        let s = store(
            &r,
            vec![
                object(
                    MOON,
                    "moon",
                    Some("301"),
                    &[("gm", MOON_GM, Unit::M3PerS2), ("radius", MOON_R, Unit::M)],
                ),
                object(TM, "test_mass", None, &all),
            ],
        );
        let out = apply(&r, &s, &states, MOON, TM).unwrap();
        match expected {
            Some(mu_p) => assert_eq!(set_property(&out, MOON, "gm"), Some(MOON_GM + mu_p)),
            None => assert_eq!(out.changes, vec![Change::RemoveObject { id: TM }]),
        }
    }
}

#[test]
fn a_star_survivor_keeps_its_identity_and_gets_the_stellar_values() {
    let r = builtin().unwrap();
    let sun_gm = pandora_sim::constants::GM_SUN_M3_PER_S2;
    let s = store(
        &r,
        vec![
            object(
                SUN,
                "star",
                Some("10"),
                &[("gm", sun_gm, Unit::M3PerS2), ("radius", 6.957e8, Unit::M)],
            ),
            object(
                TM,
                "test_mass",
                None,
                &[("mass", 1.0e12, Unit::Kg), ("radius", 1.0e3, Unit::M)],
            ),
        ],
    );
    // Une masse-test lourde (10^29 kg, 5 % du Soleil) : la relation stellaire donne un rayon, L et T.
    let heavy = store(
        &r,
        vec![
            object(
                SUN,
                "star",
                Some("10"),
                &[("gm", sun_gm, Unit::M3PerS2), ("radius", 6.957e8, Unit::M)],
            ),
            object(
                TM,
                "test_mass",
                None,
                &[("mass", 1.0e29, Unit::Kg), ("radius", 1.0e8, Unit::M)],
            ),
        ],
    );
    let states = States(BTreeMap::from([
        (SUN.0, st([0.0; 3], [0.0; 3])),
        (TM.0, st([7.0e8, 0.0, 0.0], [-6.0e5, 0.0, 0.0])),
    ]));
    // Comète de 10^12 kg : μ_p / μ_Soleil < ε, aucune grandeur ne change de bit : rien d'écrit hors du retrait.
    let tiny = apply(&r, &s, &states, SUN, TM).unwrap();
    assert!(
        set_property(&tiny, SUN, "gm").is_none(),
        "gm inchangé au bit près : non écrit"
    );
    assert_eq!(removed(&tiny), vec![TM]);
    let big = apply(&r, &heavy, &states, SUN, TM).unwrap();
    let new_gm = set_property(&big, SUN, "gm").unwrap();
    assert_eq!(new_gm, sun_gm + G * 1.0e29);
    for key in ["radius", "luminosity", "effective_temperature"] {
        assert!(set_property(&big, SUN, key).is_some(), "{key}");
    }
    assert!(set_state(&big, SUN).is_some());
    assert_eq!(removed(&big), vec![TM]);
    assert!(
        !removed(&big).contains(&SUN),
        "le primaire survit : identité conservée"
    );
}

#[test]
fn a_heavier_test_mass_leaves_the_massive_body_as_survivor() {
    let r = builtin().unwrap();
    let s = store(
        &r,
        vec![
            object(
                MOON,
                "moon",
                Some("301"),
                &[("gm", MOON_GM, Unit::M3PerS2), ("radius", MOON_R, Unit::M)],
            ),
            object(
                TM,
                "test_mass",
                None,
                &[("mass", 1.0e24, Unit::Kg), ("radius", 5.0e5, Unit::M)],
            ),
        ],
    );
    let states = scene(&r).1;
    let out = apply(&r, &s, &states, MOON, TM).unwrap();
    assert_eq!(set_property(&out, MOON, "gm"), Some(MOON_GM + G * 1.0e24));
    assert_eq!(removed(&out), vec![TM]);
    assert!(warnings(&out).contains(&"impact-survivor-lighter"));
}

#[test]
fn a_merge_out_of_the_category_bounds_falls_back_on_absorption() {
    let r = builtin().unwrap();
    // GM_MAX = 1e23 : le survivant en porte 9,9e22, la masse-test (1e33 kg) 6,67e22.
    let s = store(
        &r,
        vec![
            object(
                EARTH,
                "planet",
                Some("399"),
                &[("gm", 9.9e22, Unit::M3PerS2), ("radius", EARTH_R, Unit::M)],
            ),
            object(
                TM,
                "test_mass",
                None,
                &[("mass", 1.0e33, Unit::Kg), ("radius", 1.0e6, Unit::M)],
            ),
        ],
    );
    let states = States(BTreeMap::from([
        (EARTH.0, st([0.0; 3], [0.0; 3])),
        (TM.0, st([7.0e6, 0.0, 0.0], [1.0e4, 0.0, 0.0])),
    ]));
    let out = apply(&r, &s, &states, EARTH, TM).unwrap();
    assert_eq!(out.changes, vec![Change::RemoveObject { id: TM }]);
}

#[test]
fn the_third_body_energy_matches_the_formula() {
    let r = builtin().unwrap();
    let s = store(
        &r,
        vec![
            object(
                MOON,
                "moon",
                Some("301"),
                &[("gm", MOON_GM, Unit::M3PerS2), ("radius", MOON_R, Unit::M)],
            ),
            object(
                EARTH,
                "planet",
                Some("399"),
                &[
                    ("gm", EARTH_GM, Unit::M3PerS2),
                    ("radius", EARTH_R, Unit::M),
                ],
            ),
            object(
                TM,
                "test_mass",
                None,
                &[("mass", 1.0e22, Unit::Kg), ("radius", 1.0e5, Unit::M)],
            ),
        ],
    );
    let (xm, xp, xe) = ([3.8e8, 0.0, 0.0], [3.8e8 + MOON_R, 0.0, 0.0], [0.0; 3]);
    let states = States(BTreeMap::from([
        (MOON.0, st(xm, [0.0, 1022.0, 0.0])),
        (TM.0, st(xp, [-2.0e3, 1022.0, 0.0])),
        (EARTH.0, st(xe, [0.0; 3])),
    ]));
    let out = apply(&r, &s, &states, MOON, TM).unwrap();
    let (mu_t, mu_p) = (MOON_GM, G * 1.0e22);
    let mu = mu_t + mu_p;
    let cm = [(mu_t * xm[0] + mu_p * xp[0]) / mu, 0.0, 0.0];
    let d = |a: [f64; 3], b: [f64; 3]| norm([a[0] - b[0], a[1] - b[1], a[2] - b[2]]);
    let expected = EARTH_GM / G * (mu_t / d(xm, xe) + mu_p / d(xp, xe) - mu / d(cm, xe));
    let measured = item(&out, "impact-third-body-energy").expect("δ_3 rapporté");
    assert!(
        (measured / expected - 1.0).abs() <= TOL_FORMULA,
        "δ_3 {measured} contre {expected}"
    );
}

#[test]
fn an_unknown_radius_reaches_the_report_as_unknown() {
    let r = builtin().unwrap();
    // Masse connue, rayon absent : les lois de surface sont « sans objet », pas calculées avec R = 0.
    let s = store(
        &r,
        vec![
            object(
                MOON,
                "moon",
                Some("301"),
                &[("gm", MOON_GM, Unit::M3PerS2), ("radius", MOON_R, Unit::M)],
            ),
            object(TM, "test_mass", None, &[("mass", 1.0e12, Unit::Kg)]),
        ],
    );
    let out = apply(&r, &s, &scene(&r).1, MOON, TM).unwrap();
    let w = warnings(&out);
    assert!(
        w.contains(&"impact-regime-not-applicable-unknown-radius"),
        "{w:?}"
    );
    assert!(item(&out, "crater-transient-diameter").is_none());
    // Le rayon du survivant n'est pas modifié par un absorbé sans rayon.
    assert!(set_property(&out, MOON, "radius").is_none());
}

#[test]
fn apply_is_pure_and_the_event_creates_nothing() {
    let r = builtin().unwrap();
    let (s, states) = scene(&r);
    let a = apply(&r, &s, &states, MOON, TM).unwrap();
    let b = apply(&r, &s, &states, MOON, TM).unwrap();
    assert_eq!(a, b);
    let t = r.events.get(&kind()).unwrap();
    assert!(
        t.created_object_ids(&json!({ "target": 1, "projectile": 2 }))
            .is_empty()
    );
    let _: Value = json!(null);
    let _ = keys::GM;
}
