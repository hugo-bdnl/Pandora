//! Lot P6d1 : événement `spawn-body` (EF-21 à EF-23, EF-19) et couplage masse / GM de `modify-body` (A5), au niveau de
//! l'événement pur.
//!
//! | Test | Exigence |
//! |---|---|
//! | `e1_*` | EF-21 : quatre types, seuil 10^16 kg, `spawned` retirée (C2) |
//! | `e2_*` | refus des charges hors bornes ou mal formées (ENF-19) |
//! | `e3_*` | EF-22 : état barycentrique exact ; état relatif à `TOL-29` |
//! | `e6_*` | CA-40 : quatre types d'événements livrés, `spawned` absente |
//! | `e7_*` | masse < 1 kg d'un corps massif refusée dès `validate` (SUIVIS) |
//! | `e10_*` | A4 : projectile massif visé, avertissement `spawn-aim-massive-projectile-approximate` |
//! | `e11_*` | A5 : `mass` et `gm` couplés sur une masse-test |
//! | `aimed_*` | EF-23 : requête transmise au monde, échec visé à `apply`, durée de visée |
//! | `ef19_*` | EF-19 (C8) : avertissements d'un corps créé |
//! | `apply_is_pure_*` | ADR-0005 |

use std::cell::RefCell;
use std::collections::BTreeMap;

use pandora_content::builtin;
use pandora_events::{
    AimQuery, Change, EventContext, EventError, EventKind, EventOutcome, Registries, StateLookup,
};
use pandora_model::{
    CategoryId, EventId, Object, ObjectId, ObjectStore, PropertyKey, Provenance, Quantity,
    RegionId, StateVector, Unit, keys,
};
use pandora_sim::constants::{
    GM_SUN_NOMINAL_M3_PER_S2, GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 as G, JULIAN_YEAR_S,
};
use serde_json::{Value, json};

const MOON: ObjectId = ObjectId(1);
const MOON_GM: f64 = 4.902_800_118e12;
const MOON_RADIUS_M: f64 = 1.7374e6;
const PLANET: ObjectId = ObjectId(2);
const OTHER_REGION_BODY: ObjectId = ObjectId(3);
const EROS: ObjectId = ObjectId(100);
const EROS_GM: f64 = 446_300.0;
const NEW: u64 = 1 << 32;
const EVENT: EventId = EventId(9);
const T_EVENT_S: f64 = 1.0e9;
/// `TOL-29` (tolerances.md) : translation relative, partie relative et partie absolue.
const TOL_29_REL: f64 = 1.0e-9;
const TOL_29_ABS: f64 = 1.0e-15;
const THRESHOLD_KG: f64 = 1.0e16;

struct Lookup {
    states: Vec<(ObjectId, StateVector)>,
    aim: Option<Result<StateVector, EventError>>,
    queries: RefCell<Vec<AimQuery>>,
}

impl Lookup {
    fn none() -> Self {
        Self {
            states: Vec::new(),
            aim: None,
            queries: RefCell::new(Vec::new()),
        }
    }
}

impl StateLookup for Lookup {
    fn state(&self, id: ObjectId) -> Option<StateVector> {
        self.states.iter().find(|(i, _)| *i == id).map(|(_, s)| *s)
    }

    fn aimed_state(&self, query: &AimQuery) -> Result<StateVector, EventError> {
        match &self.aim {
            Some(answer) => {
                self.queries.borrow_mut().push(query.clone());
                answer.clone()
            }
            None => Err(EventError::AimUnavailable),
        }
    }
}

/// Un lookup sans `aimed_state` propre : le comportement par défaut du trait.
struct DefaultAim;

impl StateLookup for DefaultAim {
    fn state(&self, _: ObjectId) -> Option<StateVector> {
        None
    }
}

fn quantity(value_si: f64, unit: Unit) -> Quantity {
    Quantity {
        value_si,
        unit,
        provenance: Provenance::Created { event: EventId(0) },
    }
}

fn object(id: ObjectId, category: &str, region: u32, props: &[(&str, f64, Unit)]) -> Object {
    Object {
        id,
        category: CategoryId::new(category),
        name: format!("o{}", id.0),
        horizons_id: None,
        region: RegionId(region),
        provenance: Provenance::Created { event: EventId(0) },
        state_provenance: Provenance::Created { event: EventId(0) },
        properties: props
            .iter()
            .map(|(k, v, u)| (PropertyKey::new(k), quantity(*v, *u)))
            .collect::<BTreeMap<_, _>>(),
    }
}

fn store(r: &Registries) -> ObjectStore {
    let objects = [
        object(
            MOON,
            "moon",
            0,
            &[
                ("gm", MOON_GM, Unit::M3PerS2),
                ("radius", MOON_RADIUS_M, Unit::M),
            ],
        ),
        object(PLANET, "planet", 0, &[("gm", 3.986e14, Unit::M3PerS2)]),
        object(
            OTHER_REGION_BODY,
            "planet",
            7,
            &[("gm", 1.0e13, Unit::M3PerS2)],
        ),
        object(EROS, "test_mass", 0, &[("gm", EROS_GM, Unit::M3PerS2)]),
    ];
    objects.into_iter().fold(ObjectStore::empty(), |s, o| {
        s.with_object(o, &r.categories).expect("objet valide")
    })
}

fn ctx<'a>(
    r: &'a Registries,
    objects: &'a ObjectStore,
    states: &'a dyn StateLookup,
) -> EventContext<'a> {
    EventContext {
        t_tdb_s: T_EVENT_S,
        event: EVENT,
        objects,
        states,
        categories: &r.categories,
        first_runtime_object_id: NEW,
        known_message_keys: &[],
    }
}

fn kind(k: &str) -> EventKind {
    EventKind(k.to_owned())
}

fn state_json() -> Value {
    json!({ "position_m": [1.0e11, 2.0e10, 3.0e9], "velocity_m_per_s": [4.0, 5.0e3, 6.0] })
}

fn payload(kind: &str, mass_kg: f64, trajectory: Value) -> Value {
    json!({
        "object": NEW, "kind": kind, "name": "Projectile", "region": 0,
        "mass_kg": mass_kg, "radius_m": 10.0, "trajectory": trajectory,
    })
}

fn barycentric() -> Value {
    json!({ "frame": "barycentric", "state": state_json() })
}

fn aimed(speed: f64, epoch_offset_s: f64) -> Value {
    json!({
        "frame": "aimed", "target": MOON.0, "impact_epoch_tdb_s": T_EVENT_S + epoch_offset_s,
        "impact_speed_m_per_s": speed, "arrival_direction": [0.0, 0.0, 1.0],
        "impact_parameter": 0.5, "azimuth_rad": 0.25,
    })
}

fn apply_with(payload: &Value, lookup: &dyn StateLookup) -> Result<EventOutcome, EventError> {
    let r = builtin().unwrap();
    let s = store(&r);
    r.events
        .get(&kind("spawn-body"))
        .expect("spawn-body")
        .apply(payload, &ctx(&r, &s, lookup))
}

fn apply(payload: &Value) -> Result<EventOutcome, EventError> {
    apply_with(payload, &Lookup::none())
}

fn added(outcome: &EventOutcome) -> (&Object, Option<StateVector>) {
    match outcome.changes.as_slice() {
        [Change::AddObject { object, state }] => (object, *state),
        other => panic!("un seul AddObject attendu : {other:?}"),
    }
}

fn prop(o: &Object, key: &str) -> Option<f64> {
    o.properties.get(&PropertyKey::new(key)).map(|q| q.value_si)
}

#[test]
fn e1_each_type_takes_the_category_of_its_dynamics_role_with_a_threshold_at_1e16_kg() {
    let below = f64::from_bits(THRESHOLD_KG.to_bits() - 1);
    let cases = [
        ("meteor", 1.0e3, "test_mass"),
        ("meteor", below, "test_mass"),
        ("meteor", THRESHOLD_KG, "asteroid"),
        ("asteroid", 1.0e12, "test_mass"),
        ("asteroid", below, "test_mass"),
        ("asteroid", THRESHOLD_KG, "asteroid"),
        ("asteroid", 1.0e20, "asteroid"),
        ("planet", 1.0e3, "planet"),
        ("planet", 5.972e24, "planet"),
        ("star", 2.0e30, "star"),
        ("star", 1.0e20, "star"),
    ];
    let r = builtin().unwrap();
    for (name, mass_kg, category) in cases {
        let out = apply(&payload(name, mass_kg, barycentric())).unwrap();
        let (o, state) = added(&out);
        assert_eq!(o.category, CategoryId::new(category), "{name} {mass_kg}");
        assert_eq!(o.id, ObjectId(NEW));
        assert_eq!(o.name, "Projectile");
        assert_eq!(o.region, RegionId(0));
        assert!(state.is_some());
        // L'objet passe le contrôle de sa catégorie (ADR-0011).
        ObjectStore::empty()
            .with_object(o.clone(), &r.categories)
            .unwrap_or_else(|e| panic!("{name} {mass_kg} : {e:?}"));
        let gm = prop(o, keys::GM).expect("gm");
        assert_eq!(gm, G * mass_kg, "gm = G m");
        assert_eq!(prop(o, keys::RADIUS), Some(10.0));
        for key in [keys::GM, keys::RADIUS] {
            assert_eq!(
                o.properties[&PropertyKey::new(key)].provenance,
                Provenance::Created { event: EVENT }
            );
        }
        // Une masse-test garde sa masse (bilan d'un impact) ; un corps massif n'a que son GM (pas de masse périmable).
        assert_eq!(
            prop(o, keys::MASS),
            (category == "test_mass").then_some(mass_kg)
        );
    }
}

#[test]
fn e1_a_created_star_gets_luminosity_and_temperature_from_the_stellar_relation() {
    let out = apply(&payload("star", 2.0e30, barycentric())).unwrap();
    let (o, _) = added(&out);
    let expected = pandora_content::stellar::star_values(G * 2.0e30, None);
    assert_eq!(prop(o, keys::LUMINOSITY), Some(expected.luminosity_w));
    assert_eq!(
        prop(o, keys::EFFECTIVE_TEMPERATURE),
        Some(expected.effective_temperature_k)
    );
    // Le rayon saisi prime.
    assert_eq!(prop(o, keys::RADIUS), Some(10.0));
}

#[test]
fn e2_malformed_or_out_of_bounds_payloads_are_refused() {
    let r = builtin().unwrap();
    let s = store(&r);
    let t = r.events.get(&kind("spawn-body")).unwrap();
    let good = payload("meteor", 1.0e6, aimed(5.0e3, 86_400.0));
    let with = |f: &dyn Fn(&mut Value)| {
        let mut p = good.clone();
        f(&mut p);
        p
    };
    let bad = [
        with(&|p| p["surprise"] = json!(1)),
        with(&|p| p["trajectory"]["surprise"] = json!(1)),
        with(&|p| p["mass_kg"] = json!(0.0)),
        with(&|p| p["mass_kg"] = json!(-1.0)),
        with(&|p| p["mass_kg"] = json!(1.1e33)),
        with(&|p| p["radius_m"] = json!(0.0)),
        with(&|p| p["radius_m"] = json!(2.0e12)),
        with(&|p| p["name"] = json!("")),
        with(&|p| p["name"] = json!("x".repeat(65))),
        with(&|p| p["object"] = json!(NEW - 1)),
        with(&|p| p["kind"] = json!("comet")),
        with(&|p| p["trajectory"]["impact_parameter"] = json!(0.91)),
        with(&|p| p["trajectory"]["impact_parameter"] = json!(-0.01)),
        with(&|p| p["trajectory"]["arrival_direction"] = json!([0.0, 0.0, 0.0])),
        with(&|p| p["trajectory"]["impact_speed_m_per_s"] = json!(0.0)),
        with(&|p| p["trajectory"]["impact_speed_m_per_s"] = json!(3.0e8)),
        with(&|p| p["trajectory"] = barycentric_with(1.0e300, 0.0)),
        with(&|p| p["trajectory"] = barycentric_with(0.0, 3.0e8)),
        // Corps massif sous le plancher de 1 kg (decision O-1).
        payload("planet", 0.5, barycentric()),
    ];
    for p in &bad {
        for result in [
            t.validate(p, &ctx(&r, &s, &Lookup::none())),
            t.apply(p, &ctx(&r, &s, &Lookup::none())).map(|_| ()),
        ] {
            assert!(
                matches!(
                    result,
                    Err(EventError::InvalidPayload(_) | EventError::OutOfBounds { .. })
                ),
                "{p} -> {result:?}"
            );
        }
    }
    t.validate(&good, &ctx(&r, &s, &Lookup::none())).unwrap();
}

fn barycentric_with(position: f64, velocity: f64) -> Value {
    json!({ "frame": "barycentric",
        "state": { "position_m": [position, 0.0, 0.0], "velocity_m_per_s": [velocity, 0.0, 0.0] } })
}

#[test]
fn e3_a_barycentric_state_is_added_as_entered_and_a_relative_one_is_translated() {
    let out = apply(&payload("meteor", 1.0e6, barycentric())).unwrap();
    let (_, state) = added(&out);
    let entered: StateVector = serde_json::from_value(state_json()).unwrap();
    let state = state.expect("état");
    assert_eq!(
        state.position_m.map(f64::to_bits),
        entered.position_m.map(f64::to_bits)
    );
    assert_eq!(
        state.velocity_m_per_s.map(f64::to_bits),
        entered.velocity_m_per_s.map(f64::to_bits)
    );

    let reference = StateVector {
        position_m: [-2.6e10, 1.3e11, 5.7e10],
        velocity_m_per_s: [-3.0e4, -4.9e3, -2.1e3],
    };
    let lookup = Lookup {
        states: vec![(MOON, reference)],
        ..Lookup::none()
    };
    let relative = json!({ "frame": "relative", "reference": MOON.0, "state": state_json() });
    let out = apply_with(&payload("meteor", 1.0e6, relative), &lookup).unwrap();
    let (_, state) = added(&out);
    let state = state.expect("état");
    for k in 0..3 {
        let rel = entered.position_m[k];
        let want = reference.position_m[k] + rel;
        assert!(
            (state.position_m[k] - want).abs()
                <= TOL_29_REL * rel.abs() + TOL_29_ABS * reference.position_m[k].abs(),
            "position {k}"
        );
        let relv = entered.velocity_m_per_s[k];
        let wantv = reference.velocity_m_per_s[k] + relv;
        assert!(
            (state.velocity_m_per_s[k] - wantv).abs()
                <= TOL_29_REL * relv.abs() + TOL_29_ABS * reference.velocity_m_per_s[k].abs(),
            "vitesse {k}"
        );
    }
}

#[test]
fn e3_a_relative_reference_must_exist_have_a_state_and_share_the_region() {
    let reference = StateVector {
        position_m: [1.0, 2.0, 3.0],
        velocity_m_per_s: [0.0; 3],
    };
    let lookup = Lookup {
        states: vec![(MOON, reference), (OTHER_REGION_BODY, reference)],
        ..Lookup::none()
    };
    let relative = |id: u64| json!({ "frame": "relative", "reference": id, "state": state_json() });
    let p = |id: u64| payload("meteor", 1.0e6, relative(id));
    assert!(apply_with(&p(MOON.0), &lookup).is_ok());
    assert!(matches!(
        apply_with(&p(OTHER_REGION_BODY.0), &lookup),
        Err(EventError::InvalidPayload(_))
    ));
    assert!(matches!(
        apply_with(&p(999), &lookup),
        Err(EventError::Model(_))
    ));
    // Référence connue du magasin mais sans état à `t_e` : refusée aussi.
    assert!(apply_with(&p(PLANET.0), &lookup).is_err());
}

#[test]
fn e6_the_builtin_registries_hold_six_event_types_and_no_spawned_category() {
    let r = builtin().unwrap();
    for k in [
        "modify-body",
        "remove-body",
        "set-fidelity",
        "spawn-body",
        "impact",
        "tidal-warning",
    ] {
        assert!(r.events.get(&kind(k)).is_some(), "{k}");
    }
    assert_eq!(r.events.kinds().count(), 11);
    assert!(r.categories.get(&CategoryId::new("spawned")).is_none());
    assert_eq!(r.categories.iter().count(), 9);
}

#[test]
fn e7_a_mass_below_one_kilogram_on_a_massive_body_is_refused_at_validate() {
    let r = builtin().unwrap();
    let s = store(&r);
    let t = r.events.get(&kind("modify-body")).unwrap();
    let modify = |id: ObjectId, mass: f64| json!({ "object": id.0, "properties": [{ "key": "mass", "value_si": mass, "unit": "Kg" }] });
    let none = Lookup::none();
    let c = ctx(&r, &s, &none);
    assert!(matches!(
        t.validate(&modify(MOON, 0.5), &c),
        Err(EventError::OutOfBounds { .. })
    ));
    assert!(t.validate(&modify(MOON, 1.0), &c).is_ok());
    // Une masse-test garde ses bornes générales (D55) ; une cible inconnue du magasin n'est contrôlée qu'à `apply`.
    assert!(t.validate(&modify(EROS, 0.5), &c).is_ok());
    assert!(t.validate(&modify(ObjectId(999), 0.5), &c).is_ok());
}

fn aimed_payload(kind: &str, mass_kg: f64) -> Value {
    payload(kind, mass_kg, aimed(5.0e3, 86_400.0))
}

fn answer() -> Lookup {
    Lookup {
        aim: Some(Ok(StateVector {
            position_m: [7.0, 8.0, 9.0],
            velocity_m_per_s: [1.0, 2.0, 3.0],
        })),
        ..Lookup::none()
    }
}

#[test]
fn aimed_the_query_goes_to_the_world_and_its_state_is_added() {
    let lookup = answer();
    let out = apply_with(&aimed_payload("meteor", 1.0e6), &lookup).unwrap();
    let (_, state) = added(&out);
    assert_eq!(state.unwrap().position_m, [7.0, 8.0, 9.0]);
    let queries = lookup.queries.borrow();
    assert_eq!(queries.len(), 1);
    let q = &queries[0];
    assert_eq!(q.target, MOON);
    assert_eq!(q.impact_epoch_tdb_s, T_EVENT_S + 86_400.0);
    assert_eq!(q.impact_speed_m_per_s, 5.0e3);
    assert_eq!(q.arrival_direction, [0.0, 0.0, 1.0]);
    assert_eq!((q.impact_parameter, q.azimuth_rad), (0.5, 0.25));
    assert_eq!(q.projectile_radius_m, 10.0);
    // Masse-test : sans gravité dans la libération mutuelle.
    assert_eq!(q.projectile_gm_m3_per_s2, 0.0);
}

#[test]
fn aimed_a_massive_projectile_passes_its_gm_and_is_warned_above_the_ratio() {
    let massive_asteroid = answer();
    let out = apply_with(&aimed_payload("asteroid", 1.0e17), &massive_asteroid).unwrap();
    assert_eq!(
        massive_asteroid.queries.borrow()[0].projectile_gm_m3_per_s2,
        G * 1.0e17
    );
    // mu_p / mu_T = 1,4e-6 <= 1e-4 : pas d'avertissement (TOL-24 garanti).
    let report = out.report.expect("rapport");
    assert!(
        !report
            .warnings
            .iter()
            .any(|w| w.0 == "spawn-aim-massive-projectile-approximate")
    );

    // mu_p = G 1e20 kg = 6,7e9 = 1,4e-3 mu_Lune > 1e-4 mu_T : tir accepté, avertissement (A4).
    let planet = answer();
    let out = apply_with(&aimed_payload("planet", 1.0e20), &planet).unwrap();
    let report = out.report.expect("rapport");
    assert_eq!(report.title.0, "event-report-spawn");
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.0 == "spawn-aim-massive-projectile-approximate")
    );
    // Le seuil est `mu_p > 1e-4 mu_T` : à 0,999 fois, pas d'avertissement ; à 1,001 fois, un avertissement.
    let at_ratio = |factor: f64| factor * 1.0e-4 * MOON_GM / G;
    let warned = |mass_kg: f64| {
        apply_with(&aimed_payload("planet", mass_kg), &answer())
            .unwrap()
            .report
            .expect("rapport")
            .warnings
            .iter()
            .any(|w| w.0 == "spawn-aim-massive-projectile-approximate")
    };
    assert!(!warned(at_ratio(0.999)));
    assert!(warned(at_ratio(1.001)));
}

#[test]
fn aimed_a_failure_is_known_at_apply_and_a_missing_sandbox_is_unavailable() {
    let failing = Lookup {
        aim: Some(Err(EventError::AimFailed(
            "autre corps touché d'abord".into(),
        ))),
        ..Lookup::none()
    };
    assert_eq!(
        apply_with(&aimed_payload("meteor", 1.0e6), &failing).unwrap_err(),
        EventError::AimFailed("autre corps touché d'abord".into())
    );
    assert_eq!(
        apply_with(&aimed_payload("meteor", 1.0e6), &DefaultAim).unwrap_err(),
        EventError::AimUnavailable
    );
    // À la saisie, rien ne lit le monde : l'échec d'une visée n'est pas un refus de `submit` (C19).
    let r = builtin().unwrap();
    let s = store(&r);
    let t = r.events.get(&kind("spawn-body")).unwrap();
    t.validate(&aimed_payload("meteor", 1.0e6), &ctx(&r, &s, &failing))
        .unwrap();
}

#[test]
fn aimed_the_flight_time_is_at_most_one_julian_year_and_positive() {
    let ok =
        |offset_s: f64| apply_with(&payload("meteor", 1.0e6, aimed(5.0e3, offset_s)), &answer());
    assert!(ok(1.0).is_ok());
    assert!(ok(JULIAN_YEAR_S).is_ok());
    for offset_s in [0.0, -1.0, JULIAN_YEAR_S + 1.0] {
        assert!(
            matches!(ok(offset_s), Err(EventError::InvalidPayload(_))),
            "{offset_s}"
        );
    }
}

#[test]
fn aimed_the_target_must_be_in_the_store() {
    let mut p = aimed_payload("meteor", 1.0e6);
    p["trajectory"]["target"] = json!(999);
    assert!(matches!(
        apply_with(&p, &answer()),
        Err(EventError::Model(_))
    ));
}

#[test]
fn ef19_a_created_body_carries_the_warnings_the_world_does_not_emit_for_added_bodies() {
    let warnings = |name: &str, mass_kg: f64, radius_m: f64| -> Vec<String> {
        let mut p = payload(name, mass_kg, barycentric());
        p["radius_m"] = json!(radius_m);
        apply(&p)
            .unwrap()
            .report
            .expect("rapport")
            .warnings
            .into_iter()
            .map(|w| w.0.to_string())
            .collect()
    };
    let solar = |m: f64| m * GM_SUN_NOMINAL_M3_PER_S2 / G;
    let range = "event-warning-star-mass-range";
    let giant = "event-warning-nonstellar-giant";
    // Étoile : dans 0,179 à 31 M☉ (bornes comprises) rien ; hors, avertissement.
    assert!(warnings("star", solar(1.0), 7.0e8).is_empty());
    assert!(warnings("star", solar(0.179), 7.0e8).is_empty());
    assert!(warnings("star", solar(31.0), 7.0e8).is_empty());
    assert_eq!(warnings("star", solar(0.1), 7.0e8), [range]);
    assert_eq!(warnings("star", solar(40.0), 7.0e8), [range]);
    // Corps non stellaire de plus de 0,179 M☉ (condition 5).
    assert_eq!(warnings("planet", solar(0.2), 7.0e8), [giant]);
    assert!(warnings("planet", 5.972e24, 6.371e6).is_empty());
    // Rayon sous 2 mu / c^2 (condition 4) : 1 M☉ de rayon 1 km.
    assert_eq!(
        warnings("planet", 1.0e24, 1.0e-3),
        ["event-warning-radius-below-schwarzschild"]
    );
    // Une masse-test n'a aucun avertissement de corps massif.
    assert!(warnings("meteor", 1.0e6, 10.0).is_empty());
}

#[test]
fn e11_modify_body_keeps_mass_and_gm_coupled_on_a_test_mass() {
    let r = builtin().unwrap();
    let s = store(&r);
    let t = r.events.get(&kind("modify-body")).unwrap();
    let none = Lookup::none();
    let c = ctx(&r, &s, &none);
    let modify = |key: &str, value: f64, unit: &str| json!({ "object": EROS.0, "properties": [{ "key": key, "value_si": value, "unit": unit }] });
    let props = |outcome: &EventOutcome| -> BTreeMap<String, Quantity> {
        outcome
            .changes
            .iter()
            .filter_map(|c| match c {
                Change::SetProperty { key, quantity, .. } => {
                    Some((key.0.to_string(), quantity.clone()))
                }
                _ => None,
            })
            .collect()
    };
    // `mass` écrit aussi `gm = G m`.
    let p = modify("mass", 1.0e20, "Kg");
    t.validate(&p, &c).unwrap();
    let written = props(&t.apply(&p, &c).unwrap());
    assert_eq!(written.len(), 2);
    let gm = written["gm"].value_si;
    assert!((gm - G * 1.0e20).abs() <= 4.0 * f64::EPSILON * gm);
    assert_eq!(written["gm"].unit, Unit::M3PerS2);
    // Le GM existant d'Eros est restituable (annulation) ; la masse, nouvelle, est créée.
    assert!(matches!(
        written["gm"].provenance,
        Provenance::Modified { .. }
    ));
    assert_eq!(
        written["mass"].provenance,
        Provenance::Created { event: EVENT }
    );
    // `gm` seul écrit aussi `mass = gm / G`.
    let written = props(&t.apply(&modify("gm", EROS_GM, "M3PerS2"), &c).unwrap());
    assert_eq!(written.len(), 2);
    let (mass, gm) = (written["mass"].value_si, written["gm"].value_si);
    assert!((gm - G * mass).abs() <= 4.0 * f64::EPSILON * gm);
    assert_eq!(mass, EROS_GM / G);
    // `mass` et `gm` ensemble : refusés.
    let both = json!({ "object": EROS.0, "properties": [
        { "key": "mass", "value_si": 1.0e20, "unit": "Kg" },
        { "key": "gm", "value_si": 1.0, "unit": "M3PerS2" } ] });
    assert!(matches!(
        t.apply(&both, &c),
        Err(EventError::InvalidPayload(_))
    ));
    // Classe inchangée : aucun `SetState`, aucun changement de rayon.
    let out = t.apply(&modify("mass", 1.0e20, "Kg"), &c).unwrap();
    assert!(
        out.changes
            .iter()
            .all(|c| matches!(c, Change::SetProperty { .. }))
    );
}

#[test]
fn e11_a_radius_alone_and_a_zero_gm_write_no_coupled_quantity() {
    let r = builtin().unwrap();
    let s = store(&r);
    let t = r.events.get(&kind("modify-body")).unwrap();
    let none = Lookup::none();
    let c = ctx(&r, &s, &none);
    let radius = json!({ "object": EROS.0, "properties": [{ "key": "radius", "value_si": 8.0e3, "unit": "M" }] });
    assert_eq!(t.apply(&radius, &c).unwrap().changes.len(), 1);
    let zero_gm = json!({ "object": EROS.0, "properties": [{ "key": "gm", "value_si": 0.0, "unit": "M3PerS2" }] });
    // gm = 0 : pas de GM connu (la masse d'impact retombe sur G m) ; aucune masse nulle n'est écrite.
    let out = t.apply(&zero_gm, &c).unwrap();
    assert_eq!(out.changes.len(), 1);
}

#[test]
fn apply_is_pure_for_spawn_body() {
    let lookup = answer();
    let p = aimed_payload("asteroid", 1.0e17);
    let (a, b) = (
        apply_with(&p, &lookup).unwrap(),
        apply_with(&p, &lookup).unwrap(),
    );
    assert_eq!(a, b);
}

#[test]
fn assign_object_ids_carries_the_next_free_id_and_created_ids_reads_it_back() {
    let r = builtin().unwrap();
    let t = r.events.get(&kind("spawn-body")).unwrap();
    let mut raw = payload("meteor", 1.0e6, barycentric());
    raw.as_object_mut().unwrap().remove("object");
    let (assigned, next) = t.assign_object_ids(raw, NEW + 5).unwrap();
    assert_eq!(next, NEW + 6);
    assert_eq!(assigned["object"], json!(NEW + 5));
    assert_eq!(t.created_object_ids(&assigned), vec![NEW + 5]);
    assert_eq!(t.kind(), kind("spawn-body"));
    assert_eq!(t.schema_version(), 1);
    assert_eq!(t.migrate(1, assigned.clone()).unwrap(), assigned);
    assert!(matches!(
        t.migrate(2, assigned),
        Err(EventError::UnsupportedVersion { .. })
    ));
}
