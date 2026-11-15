//! Lot P6e2 : l'événement `tidal-warning` au niveau pur (`validate`, `apply`), plan-p6.md § P6e2 ; la boucle du monde
//! est dans `crates/world/tests/p6e_roche.rs`.
//!
//! | Test | Exigence |
//! |---|---|
//! | `the_payload_is_checked` | forme : champs inconnus, primaire = secondaire |
//! | `the_report_of_a_test_mass_carries_the_distance_the_limit_and_the_mention` | EF-29b ; `a_fluide` = 19 166,19 km (impacts.md § Règle sans état) |
//! | `the_report_of_a_massive_pair_uses_the_gm_form` | Lune/Terre : 18 485,28 km (impacts.md) |
//! | `the_event_changes_nothing_and_creates_nothing` | classe `Aucune` (plan § P6e2), ADR-0005 |
//! | `a_pair_without_limit_or_an_unknown_body_is_refused` | R-1 : sans rayon ou sans masse, aucune limite |
//!
//! Valeurs : GM de la Terre 3,986 004 355 07e14 et de la Lune 4,902 800 118e12 m^3/s^2, rayon de la Lune 1737,4 km,
//! rayon de la Terre 6371,0084 km (constantes.md) ; `G` CODATA 2022 ; masse-test R = 1 km, 3000 kg m^-3.

use std::collections::BTreeMap;

use pandora_content::builtin;
use pandora_events::{EventContext, EventError, EventKind, EventOutcome, Registries, StateLookup};
use pandora_model::{
    CategoryId, EventId, Object, ObjectId, ObjectStore, PropertyKey, Provenance, Quantity,
    RegionId, StateVector, Unit,
};
use serde_json::{Value, json};

const EARTH: ObjectId = ObjectId(1);
const MOON: ObjectId = ObjectId(2);
const TM: ObjectId = ObjectId(100);

const EARTH_GM: f64 = 3.986_004_355_07e14;
const EARTH_R: f64 = 6.371_008_4e6;
const MOON_GM: f64 = 4.902_800_118e12;
const MOON_R: f64 = 1.7374e6;
const ROCK_R: f64 = 1.0e3;
const ROCK_DENSITY: f64 = 3000.0;
/// impacts.md § Règle sans état, « Valeurs de test » : masse-test de 1 km et 3000 kg m^-3 autour de la Terre, m.
const A_FLUID_ROCK_EARTH_M: f64 = 19_166.19e3;
/// impacts.md, même paragraphe : Lune autour de la Terre, m.
const A_FLUID_MOON_EARTH_M: f64 = 18_485.28e3;
/// Les deux valeurs du document ont 7 chiffres significatifs.
const DOC_RELATIVE_PRECISION: f64 = 1.0e-6;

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

fn object(id: ObjectId, category: &str, props: &[(&str, f64, Unit)]) -> Object {
    let provenance = Provenance::Created { event: EventId(0) };
    Object {
        id,
        category: CategoryId::new(category),
        name: format!("o{}", id.0),
        horizons_id: None,
        region: RegionId(0),
        provenance: provenance.clone(),
        state_provenance: provenance.clone(),
        properties: props
            .iter()
            .map(|(k, v, u)| {
                (
                    PropertyKey::new(k),
                    Quantity {
                        value_si: *v,
                        unit: *u,
                        provenance: provenance.clone(),
                    },
                )
            })
            .collect(),
    }
}

fn rock_mass_kg() -> f64 {
    4.0 / 3.0 * std::f64::consts::PI * ROCK_R * ROCK_R * ROCK_R * ROCK_DENSITY
}

fn scene(r: &Registries, rock_props: &[(&str, f64, Unit)]) -> ObjectStore {
    let gm_radius = |gm, radius| [("gm", gm, Unit::M3PerS2), ("radius", radius, Unit::M)];
    [
        object(EARTH, "planet", &gm_radius(EARTH_GM, EARTH_R)),
        object(MOON, "moon", &gm_radius(MOON_GM, MOON_R)),
        object(TM, "test_mass", rock_props),
    ]
    .into_iter()
    .fold(ObjectStore::empty(), |s, o| {
        s.with_object(o, &r.categories).unwrap()
    })
}

fn kind() -> EventKind {
    EventKind("tidal-warning".to_owned())
}

fn apply(
    r: &Registries,
    s: &ObjectStore,
    states: &States,
    payload: &Value,
) -> Result<EventOutcome, EventError> {
    let ctx = EventContext {
        t_tdb_s: 10.0,
        event: EventId(9),
        objects: s,
        states,
        categories: &r.categories,
        first_runtime_object_id: 1 << 32,
        known_message_keys: &[],
    };
    r.events
        .get(&kind())
        .expect("tidal-warning enregistré")
        .apply(payload, &ctx)
}

fn item(out: &EventOutcome, key: &str) -> Option<f64> {
    let report = out.report.as_ref()?;
    report
        .items
        .iter()
        .find(|(k, _)| k.0 == key)
        .map(|(_, q)| q.value_si)
}

fn states_at(rock_x_m: f64) -> States {
    States(BTreeMap::from([
        (EARTH.0, st([1.0e9, 2.0e9, 0.0], [0.0; 3])),
        (MOON.0, st([1.0e9 + 3.844e8, 2.0e9, 0.0], [0.0; 3])),
        (TM.0, st([1.0e9 + rock_x_m, 2.0e9, 0.0], [0.0; 3])),
    ]))
}

fn full_rock() -> Vec<(&'static str, f64, Unit)> {
    vec![
        ("mass", rock_mass_kg(), Unit::Kg),
        ("radius", ROCK_R, Unit::M),
    ]
}

#[test]
fn the_payload_is_checked() {
    let r = builtin().unwrap();
    let s = scene(&r, &full_rock());
    let states = states_at(1.7e7);
    let ctx = EventContext {
        t_tdb_s: 10.0,
        event: EventId(9),
        objects: &s,
        states: &states,
        categories: &r.categories,
        first_runtime_object_id: 1 << 32,
        known_message_keys: &[],
    };
    let t = r.events.get(&kind()).expect("tidal-warning enregistré");
    assert_eq!(t.schema_version(), 1);
    assert!(
        t.validate(&json!({ "primary": 1, "secondary": 100 }), &ctx)
            .is_ok()
    );
    for bad in [
        json!({ "primary": 1, "secondary": 1 }),
        json!({ "primary": 1 }),
        json!({ "primary": 1, "secondary": 100, "extra": 0 }),
        json!({ "primary": -1, "secondary": 100 }),
    ] {
        assert!(
            matches!(t.validate(&bad, &ctx), Err(EventError::InvalidPayload(_))),
            "{bad}"
        );
    }
}

#[test]
fn the_report_of_a_test_mass_carries_the_distance_the_limit_and_the_mention() {
    let r = builtin().unwrap();
    let s = scene(&r, &full_rock());
    let distance_m = 0.9 * A_FLUID_ROCK_EARTH_M;
    let out = apply(
        &r,
        &s,
        &states_at(distance_m),
        &json!({ "primary": 1, "secondary": 100 }),
    )
    .unwrap();
    let report = out.report.as_ref().expect("rapport");
    assert_eq!(report.title.0.as_ref(), "event-report-tidal");
    let warnings: Vec<&str> = report.warnings.iter().map(|w| w.0.as_ref()).collect();
    assert_eq!(warnings, ["impact-tidal-disruption-not-simulated"]);
    let limit = item(&out, "roche-fluid-limit").expect("a_fluide");
    let d = item(&out, "tidal-distance").expect("distance");
    println!(
        "a_fluide = {:.3} km (impacts.md : 19 166,19), distance = {:.3} km",
        limit / 1e3,
        d / 1e3
    );
    assert!((limit / A_FLUID_ROCK_EARTH_M - 1.0).abs() < DOC_RELATIVE_PRECISION);
    // Différence de deux positions de l'ordre de 1e9 m : exacte à quelques ulp de la position.
    assert!((d - distance_m).abs() < 1.0e-6, "{d}");
    for (_, q) in &report.items {
        assert_eq!(q.unit, Unit::M);
    }
}

#[test]
fn the_report_of_a_massive_pair_uses_the_gm_form() {
    let r = builtin().unwrap();
    let s = scene(&r, &full_rock());
    let out = apply(
        &r,
        &s,
        &states_at(1.7e7),
        &json!({ "primary": 1, "secondary": 2 }),
    )
    .unwrap();
    let limit = item(&out, "roche-fluid-limit").expect("a_fluide");
    println!(
        "Lune/Terre : a_fluide = {:.3} km (impacts.md : 18 485,28)",
        limit / 1e3
    );
    assert!((limit / A_FLUID_MOON_EARTH_M - 1.0).abs() < DOC_RELATIVE_PRECISION);
    assert_eq!(item(&out, "tidal-distance"), Some(3.844e8));
}

#[test]
fn the_event_changes_nothing_and_creates_nothing() {
    let r = builtin().unwrap();
    let s = scene(&r, &full_rock());
    let payload = json!({ "primary": 1, "secondary": 100 });
    let states = states_at(1.7e7);
    let first = apply(&r, &s, &states, &payload).unwrap();
    assert!(first.changes.is_empty(), "classe Aucune : aucun Change");
    assert_eq!(first, apply(&r, &s, &states, &payload).unwrap(), "pur");
    let t = r.events.get(&kind()).unwrap();
    assert!(t.created_object_ids(&payload).is_empty());
    assert_eq!(t.migrate(1, payload.clone()).unwrap(), payload);
    assert!(matches!(
        t.migrate(0, payload),
        Err(EventError::UnsupportedVersion { .. })
    ));
}

#[test]
fn a_pair_without_limit_or_an_unknown_body_is_refused() {
    let r = builtin().unwrap();
    let states = states_at(1.7e7);
    // Sans rayon (R-1 : aucune limite).
    let no_radius = scene(&r, &[("mass", rock_mass_kg(), Unit::Kg)]);
    let payload = json!({ "primary": 1, "secondary": 100 });
    assert!(apply(&r, &no_radius, &states, &payload).is_err());
    // Sans masse connue.
    let no_mass = scene(&r, &[("radius", ROCK_R, Unit::M)]);
    assert!(apply(&r, &no_mass, &states, &payload).is_err());
    // Corps inconnu du magasin.
    let s = scene(&r, &full_rock());
    assert!(apply(&r, &s, &states, &json!({ "primary": 1, "secondary": 7 })).is_err());
    // Secondaire plus lourd que 0,1 mu_P (R-1) : la Terre autour de la Lune n'a pas de limite.
    assert!(apply(&r, &s, &states, &json!({ "primary": 2, "secondary": 1 })).is_err());
}
