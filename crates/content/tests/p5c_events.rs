//! Lot P5c : `modify-body` et ses grandeurs dérivées d'un changement de masse (loi de rayon EF-17, relations stellaires
//! EF-18, extrapolation EF-19), au niveau de l'événement pur (`apply`).
//!
//! | Test | Exigence |
//! |---|---|
//! | `a_planet_without_a_choice_keeps_its_density` | EF-17 : défaut densité constante, `R ∝ m^(1/3)` à `TOL-27` |
//! | `constant_density_is_explicit_or_default_and_matches_the_cube_root_law` | EF-17, `TOL-27`, références Python |
//! | `a_constant_radius_writes_no_radius` | EF-17 : rayon constant inchangé (aucune écriture, donc aucun bit changé) |
//! | `a_star_gets_radius_luminosity_and_temperature_from_the_relations` | EF-18, `TOL-28` ; mêmes changements atomiques |
//! | `the_sun_is_anchored_and_a_created_star_is_not` | EF-18 : ancrage du Soleil |
//! | `outside_the_domain_the_derived_values_are_speculative` | EF-19 : provenance « spéculatif » (ADR-0012), valeurs produites |
//! | `a_gm_change_is_a_mass_change` | EF-16/17 : `gm` déclenche les mêmes lois que `mass` |
//! | `an_explicit_radius_wins_over_the_law` | EF-17 : le choix explicite prime, provenance « modifié » |
//! | `the_radius_law_is_checked` | forme : loi inconnue, relation stellaire hors étoile, corps non massif |
//! | `a_derived_radius_out_of_bounds_is_refused` | ENF-19 : borne du rayon sur la valeur dérivée |
//! | `apply_stays_pure_with_derived_quantities` | ADR-0005 |

use std::collections::BTreeMap;

use pandora_content::builtin;
use pandora_content::stellar::{self, SUN_ANCHOR, star_values};
use pandora_events::{
    Change, EventContext, EventError, EventKind, EventOutcome, Registries, StateLookup,
};
use pandora_model::{
    CategoryId, DerivedInput, EventId, MessageKey, ModelId, Object, ObjectId, ObjectStore,
    PropertyKey, Provenance, Quantity, QuantityRef, RegionId, StateVector, Unit, keys,
};
use pandora_sim::constants::{
    GM_SUN_M3_PER_S2, GM_SUN_NOMINAL_M3_PER_S2, GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 as G,
};
use serde_json::{Value, json};

/// `TOL-27` : rayon à densité constante contre `R_old (m_new/m_old)^{1/3}`.
const TOL_27: f64 = 1.0e-12;
/// `TOL-28` contre la formule.
const TOL_28: f64 = 1.0e-12;

const SUN: ObjectId = ObjectId(0);
const PLANET: ObjectId = ObjectId(1);
const STAR: ObjectId = ObjectId(2);
const BIG: ObjectId = ObjectId(3);
const TEST_MASS: ObjectId = ObjectId(100);
const EVENT: EventId = EventId(9);

const PLANET_GM: f64 = 3.986_004_418e14;
const PLANET_RADIUS_M: f64 = 6.371e6;
const SUN_RADIUS_M: f64 = 695_700_000.0;
const STAR_RADIUS_M: f64 = 1.5e8;

struct NoStates;

impl StateLookup for NoStates {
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

fn object(
    id: ObjectId,
    category: &str,
    horizons_id: Option<&str>,
    props: &[(&str, f64, Unit)],
) -> Object {
    Object {
        id,
        category: CategoryId::new(category),
        name: format!("o{}", id.0),
        horizons_id: horizons_id.map(str::to_owned),
        region: RegionId(0),
        provenance: Provenance::Created { event: EventId(0) },
        state_provenance: Provenance::Created { event: EventId(0) },
        properties: props
            .iter()
            .map(|(k, v, u)| (PropertyKey::new(k), quantity(*v, *u)))
            .collect::<BTreeMap<_, _>>(),
    }
}

fn store(r: &Registries) -> ObjectStore {
    let star_gm = 0.3 * GM_SUN_NOMINAL_M3_PER_S2;
    [
        object(
            SUN,
            "star",
            Some("10"),
            &[
                ("gm", GM_SUN_M3_PER_S2, Unit::M3PerS2),
                ("radius", SUN_RADIUS_M, Unit::M),
            ],
        ),
        object(
            PLANET,
            "planet",
            Some("399"),
            &[
                ("gm", PLANET_GM, Unit::M3PerS2),
                ("radius", PLANET_RADIUS_M, Unit::M),
            ],
        ),
        object(
            STAR,
            "star",
            None,
            &[
                ("gm", star_gm, Unit::M3PerS2),
                ("radius", STAR_RADIUS_M, Unit::M),
            ],
        ),
        // Rayon déjà proche de la borne des saisies (10^12 m) : le rayon dérivé la dépasse vite.
        object(
            BIG,
            "asteroid",
            None,
            &[("gm", 1.0e10, Unit::M3PerS2), ("radius", 6.0e11, Unit::M)],
        ),
        object(TEST_MASS, "test_mass", None, &[("mass", 5.0e11, Unit::Kg)]),
    ]
    .into_iter()
    .fold(ObjectStore::empty(), |s, o| {
        s.with_object(o, &r.categories).unwrap()
    })
}

fn apply(r: &Registries, s: &ObjectStore, payload: &Value) -> Result<EventOutcome, EventError> {
    let ctx = EventContext {
        t_tdb_s: 10.0,
        event: EVENT,
        objects: s,
        states: &NoStates,
        categories: &r.categories,
        first_runtime_object_id: 1 << 32,
        known_message_keys: &[],
    };
    r.events
        .get(&EventKind("modify-body".to_owned()))
        .unwrap()
        .apply(payload, &ctx)
}

fn mass_payload(id: ObjectId, kg: f64, extra: Value) -> Value {
    let mut p = json!({
        "object": id.0,
        "properties": [{ "key": "mass", "value_si": kg, "unit": "Kg" }],
    });
    if let Value::Object(fields) = extra {
        for (k, v) in fields {
            p[k] = v;
        }
    }
    p
}

fn mass_kg_of_gm(gm: f64) -> f64 {
    gm / G
}

/// La grandeur `key` écrite par l'issue, si elle l'est.
fn written(outcome: &EventOutcome, id: ObjectId, key: &str) -> Option<Quantity> {
    outcome.changes.iter().find_map(|c| match c {
        Change::SetProperty {
            id: i,
            key: k,
            quantity,
        } if *i == id && k.0 == key => Some(quantity.clone()),
        _ => None,
    })
}

fn rel(measured: f64, reference: f64) -> f64 {
    (measured / reference - 1.0).abs()
}

fn derived_from_gm(id: ObjectId, model: &str) -> Provenance {
    Provenance::Derived {
        model: ModelId(model.to_owned()),
        inputs: vec![DerivedInput::Quantity(QuantityRef {
            object: id,
            key: PropertyKey::new(keys::GM),
        })],
    }
}

#[test]
fn a_planet_without_a_choice_keeps_its_density() {
    let r = builtin().unwrap();
    let s = store(&r);
    let factor = 8.0;
    let out = apply(
        &r,
        &s,
        &mass_payload(PLANET, factor * mass_kg_of_gm(PLANET_GM), json!({})),
    )
    .unwrap();
    // Atomique : le GM et le rayon dans le même événement, dans cet ordre.
    let keys: Vec<&str> = out
        .changes
        .iter()
        .map(|c| match c {
            Change::SetProperty { key, .. } => key.0.as_str(),
            other => panic!("SetProperty attendu : {other:?}"),
        })
        .collect();
    assert_eq!(keys, ["gm", "radius"]);
    let radius = written(&out, PLANET, "radius").unwrap();
    // Masse × 8 : rayon × 2.
    assert!(rel(radius.value_si, 2.0 * PLANET_RADIUS_M) <= TOL_27);
    assert_eq!(radius.unit, Unit::M);
    assert_eq!(
        radius.provenance,
        derived_from_gm(PLANET, "radius-constant-density")
    );
}

#[test]
fn constant_density_is_explicit_or_default_and_matches_the_cube_root_law() {
    let r = builtin().unwrap();
    let s = store(&r);
    // Références Python : 6,371e6 × k^(1/3), k = 1,7 ; 0,3 ; 1000.
    for (k, want) in [
        (1.7, 7_603_681.415_769_064),
        (0.3, 4_264_957.324_973_502),
        (1000.0, 6.371e7),
    ] {
        let kg = k * mass_kg_of_gm(PLANET_GM);
        let by_default = apply(&r, &s, &mass_payload(PLANET, kg, json!({}))).unwrap();
        let explicit = apply(
            &r,
            &s,
            &mass_payload(PLANET, kg, json!({ "radius_law": "constant-density" })),
        )
        .unwrap();
        assert_eq!(by_default, explicit, "k = {k} : défaut = choix explicite");
        let got = written(&by_default, PLANET, "radius").unwrap().value_si;
        assert!(rel(got, want) <= TOL_27, "k = {k} : {got} contre {want}");
    }
}

#[test]
fn a_constant_radius_writes_no_radius() {
    let r = builtin().unwrap();
    let s = store(&r);
    let kg = 8.0 * mass_kg_of_gm(PLANET_GM);
    let out = apply(
        &r,
        &s,
        &mass_payload(PLANET, kg, json!({ "radius_law": "constant-radius" })),
    )
    .unwrap();
    assert_eq!(out.changes.len(), 1, "le GM seul");
    assert!(written(&out, PLANET, "gm").is_some());
    assert!(written(&out, PLANET, "radius").is_none());
}

#[test]
fn a_star_gets_radius_luminosity_and_temperature_from_the_relations() {
    let r = builtin().unwrap();
    let s = store(&r);
    // Étoile créée (sans référence) de 0,3 M☉ portée à 5 M☉ : valeurs brutes, table d'etoiles.md.
    let gm = 5.0 * GM_SUN_NOMINAL_M3_PER_S2;
    let out = apply(&r, &s, &mass_payload(STAR, mass_kg_of_gm(gm), json!({}))).unwrap();
    let keys: Vec<&str> = out
        .changes
        .iter()
        .map(|c| match c {
            Change::SetProperty { key, .. } => key.0.as_str(),
            other => panic!("SetProperty attendu : {other:?}"),
        })
        .collect();
    assert_eq!(
        keys,
        ["gm", "radius", "luminosity", "effective_temperature"]
    );
    let new_gm = written(&out, STAR, "gm").unwrap().value_si;
    let want = star_values(new_gm, None);
    let (radius, lum, temp) = (
        written(&out, STAR, "radius").unwrap(),
        written(&out, STAR, "luminosity").unwrap(),
        written(&out, STAR, "effective_temperature").unwrap(),
    );
    assert_eq!(
        (radius.unit, lum.unit, temp.unit),
        (Unit::M, Unit::W, Unit::K)
    );
    assert_eq!(radius.value_si, want.radius_m);
    assert_eq!(lum.value_si, want.luminosity_w);
    assert_eq!(temp.value_si, want.effective_temperature_k);
    // Contre la référence indépendante (Python) de 5 M☉.
    assert!(rel(radius.value_si, 2_402_818_720.307_469) <= TOL_28);
    assert!(rel(lum.value_si, 2.810_515_186_361_654_8e29) <= TOL_28);
    assert!(rel(temp.value_si, 16_167.032_913_353_245) <= TOL_28);
    // Dans le domaine : dérivé du GM par le modèle, pas estimé.
    for q in [&radius, &lum, &temp] {
        assert_eq!(q.provenance, derived_from_gm(STAR, "stellar-eker-2018"));
    }
}

#[test]
fn the_sun_is_anchored_and_a_created_star_is_not() {
    let r = builtin().unwrap();
    let s = store(&r);
    // Soleil remis à son GM exact : valeurs nominales IAU.
    let out = apply(
        &r,
        &s,
        &json!({ "object": SUN.0,
                 "properties": [{ "key": "gm", "value_si": GM_SUN_M3_PER_S2, "unit": "M3PerS2" }] }),
    )
    .unwrap();
    assert!(rel(written(&out, SUN, "radius").unwrap().value_si, 6.957e8) <= TOL_28);
    assert!(rel(written(&out, SUN, "luminosity").unwrap().value_si, 3.828e26) <= TOL_28);
    assert!(
        rel(
            written(&out, SUN, "effective_temperature")
                .unwrap()
                .value_si,
            5772.0
        ) <= TOL_28
    );
    // Soleil ancré à 2 M☉ : table d'etoiles.md (références Python à 17 chiffres).
    let out = apply(
        &r,
        &s,
        &json!({ "object": SUN.0,
                 "properties": [{ "key": "gm", "value_si": 2.0 * GM_SUN_NOMINAL_M3_PER_S2, "unit": "M3PerS2" }] }),
    )
    .unwrap();
    assert!(
        rel(
            written(&out, SUN, "radius").unwrap().value_si,
            1_511_205_790.461_509_7
        ) <= TOL_28
    );
    assert!(
        rel(
            written(&out, SUN, "luminosity").unwrap().value_si,
            8.000_751_462_134_445e27
        ) <= TOL_28
    );
    // Même masse, étoile sans référence : valeurs brutes (L = 0,984 L☉ à 1 M☉).
    let raw = apply(
        &r,
        &s,
        &json!({ "object": STAR.0,
                 "properties": [{ "key": "gm", "value_si": GM_SUN_M3_PER_S2, "unit": "M3PerS2" }] }),
    )
    .unwrap();
    let l = written(&raw, STAR, "luminosity").unwrap().value_si;
    assert!(rel(l, stellar::LUMINOSITY_SUN_NOMINAL_W) > 1.0e-2);
    assert_eq!(
        l,
        star_values(GM_SUN_M3_PER_S2, None).luminosity_w,
        "brute, non ancrée"
    );
    assert_ne!(SUN_ANCHOR.mass_solar, 1.0);
}

#[test]
fn outside_the_domain_the_derived_values_are_speculative() {
    let r = builtin().unwrap();
    let s = store(&r);
    let speculative = Provenance::Speculative {
        model: ModelId("stellar-eker-2018".to_owned()),
        reason: MessageKey::from_static("provenance-reason-star-mass-out-of-range"),
    };
    for solar in [0.1, 40.0] {
        let gm = solar * GM_SUN_NOMINAL_M3_PER_S2;
        let out = apply(
            &r,
            &s,
            &json!({ "object": SUN.0,
                     "properties": [{ "key": "gm", "value_si": gm, "unit": "M3PerS2" }] }),
        )
        .unwrap();
        // Les valeurs sont produites (jamais bloquant) et marquées, au même titre que le GM saisi reste tel quel.
        for key in ["radius", "luminosity", "effective_temperature"] {
            let q = written(&out, SUN, key).unwrap();
            assert_eq!(q.provenance, speculative, "{key} à {solar} M☉");
            assert!(q.value_si.is_finite() && q.value_si > 0.0);
        }
        assert!(matches!(
            written(&out, SUN, "gm").unwrap().provenance,
            Provenance::Modified { .. }
        ));
    }
    // Aux bornes exactes : dans le domaine, donc dérivé et non spéculatif.
    for solar in [0.179, 31.0] {
        let gm = solar * GM_SUN_NOMINAL_M3_PER_S2;
        assert_eq!(stellar::to_solar_masses(gm), solar, "borne exacte");
        let out = apply(
            &r,
            &s,
            &json!({ "object": SUN.0,
                     "properties": [{ "key": "gm", "value_si": gm, "unit": "M3PerS2" }] }),
        )
        .unwrap();
        for key in ["radius", "luminosity", "effective_temperature"] {
            assert_eq!(
                written(&out, SUN, key).unwrap().provenance,
                derived_from_gm(SUN, "stellar-eker-2018"),
                "{key} à {solar} M☉"
            );
        }
    }
    // Un corps non stellaire n'est jamais « estimé » par les relations stellaires : densité constante.
    let giant = apply(&r, &s, &mass_payload(PLANET, 1.0e32, json!({}))).unwrap();
    assert!(written(&giant, PLANET, "luminosity").is_none());
    assert_eq!(
        written(&giant, PLANET, "radius").unwrap().provenance,
        derived_from_gm(PLANET, "radius-constant-density")
    );
}

#[test]
fn a_gm_change_is_a_mass_change() {
    let r = builtin().unwrap();
    let s = store(&r);
    let by_gm = apply(
        &r,
        &s,
        &json!({ "object": PLANET.0,
                 "properties": [{ "key": "gm", "value_si": 8.0 * PLANET_GM, "unit": "M3PerS2" }] }),
    )
    .unwrap();
    let radius = written(&by_gm, PLANET, "radius").unwrap().value_si;
    assert!(rel(radius, 2.0 * PLANET_RADIUS_M) <= TOL_27);
}

#[test]
fn an_explicit_radius_wins_over_the_law() {
    let r = builtin().unwrap();
    let s = store(&r);
    let out = apply(
        &r,
        &s,
        &json!({ "object": PLANET.0, "properties": [
            { "key": "mass", "value_si": 8.0 * mass_kg_of_gm(PLANET_GM), "unit": "Kg" },
            { "key": "radius", "value_si": 1.0e7, "unit": "M" } ] }),
    )
    .unwrap();
    let radius = written(&out, PLANET, "radius").unwrap();
    assert_eq!(radius.value_si, 1.0e7);
    assert!(matches!(radius.provenance, Provenance::Modified { .. }));
    assert_eq!(out.changes.len(), 2, "pas de second rayon dérivé");
    // Étoile : le rayon saisi prime, L et T restent ceux de la relation.
    let out = apply(
        &r,
        &s,
        &json!({ "object": STAR.0, "properties": [
            { "key": "gm", "value_si": 2.0 * GM_SUN_NOMINAL_M3_PER_S2, "unit": "M3PerS2" },
            { "key": "radius", "value_si": 2.0e9, "unit": "M" } ] }),
    )
    .unwrap();
    assert_eq!(written(&out, STAR, "radius").unwrap().value_si, 2.0e9);
    assert!(written(&out, STAR, "luminosity").is_some());
}

#[test]
fn the_radius_law_is_checked() {
    let r = builtin().unwrap();
    let s = store(&r);
    let kg = 2.0 * mass_kg_of_gm(PLANET_GM);
    let refused = [
        // Loi inconnue.
        mass_payload(PLANET, kg, json!({ "radius_law": "constant-volume" })),
        // Relation stellaire pour une planète.
        mass_payload(PLANET, kg, json!({ "radius_law": "stellar" })),
        // Loi pour une masse-test (aucun rayon dérivé : pas de gravité, pas de sphère de contact avant P6).
        mass_payload(
            TEST_MASS,
            1.0e12,
            json!({ "radius_law": "constant-density" }),
        ),
    ];
    for p in refused {
        assert!(
            matches!(apply(&r, &s, &p), Err(EventError::InvalidPayload(_))),
            "{p}"
        );
    }
    // Étoile : les trois lois sont admises ; densité constante garde L et T de la relation.
    for law in ["stellar", "constant-density", "constant-radius"] {
        let out = apply(
            &r,
            &s,
            &mass_payload(
                STAR,
                2.0 * mass_kg_of_gm(0.3 * GM_SUN_NOMINAL_M3_PER_S2),
                json!({ "radius_law": law }),
            ),
        )
        .unwrap();
        assert!(written(&out, STAR, "luminosity").is_some(), "{law}");
        assert!(
            written(&out, STAR, "effective_temperature").is_some(),
            "{law}"
        );
        assert_eq!(
            written(&out, STAR, "radius").is_some(),
            law != "constant-radius",
            "{law}"
        );
    }
    // Une masse-test sans loi garde le comportement de P5a (ni rayon ni état), plus le GM couplé à la masse
    // (A5, lot P6d1) : deux grandeurs, `mass` puis `gm`.
    let out = apply(&r, &s, &mass_payload(TEST_MASS, 1.0e12, json!({}))).unwrap();
    assert_eq!(out.changes.len(), 2);
}

#[test]
fn a_derived_radius_out_of_bounds_is_refused() {
    let r = builtin().unwrap();
    let s = store(&r);
    // Masse × 10 : le rayon à densité constante (× 2,15) dépasse 10^12 m, borne des saisies.
    let kg = 10.0 * mass_kg_of_gm(1.0e10);
    let err = apply(&r, &s, &mass_payload(BIG, kg, json!({}))).unwrap_err();
    assert!(matches!(err, EventError::OutOfBounds { .. }), "{err:?}");
    // Rayon constant : la même masse est admise.
    assert!(
        apply(
            &r,
            &s,
            &mass_payload(BIG, kg, json!({ "radius_law": "constant-radius" }))
        )
        .is_ok()
    );
}

#[test]
fn apply_stays_pure_with_derived_quantities() {
    let r = builtin().unwrap();
    let s = store(&r);
    for payload in [
        mass_payload(SUN, 1.0e30, json!({})),
        mass_payload(PLANET, 1.0e25, json!({})),
    ] {
        assert_eq!(
            apply(&r, &s, &payload).unwrap(),
            apply(&r, &s, &payload).unwrap()
        );
    }
}
