//! Lot U3d, tests de contrat entre `ui`, `app` et `content` (plan U3 § 4, d1 à d3) : chaque charge utile produite par un
//! formulaire est acceptée par le vrai type d'événement, les constantes de `ui` égalent celles de `content`, les limites
//! et les préréglages viennent de valeurs documentées.
//!
//! | Test | Critère du plan |
//! |---|---|
//! | `u3_every_form_payload_is_accepted_by_content` | d1 |
//! | `ui_kinds_equal_content_kinds`, `event_limits_equal_content_bounds`, `presets_come_from_documented_values` | d2 |
//! | `every_registered_kind_has_a_label_in_both_languages` | d3 |

mod support;

use std::path::Path;

use pandora_content::events::{modify, remove, set_fidelity, spawn};
use pandora_content::{bounds, stellar};
use pandora_data::FIRST_RUNTIME_OBJECT_ID;
use pandora_events::{EventContext, EventKind, StateLookup};
use pandora_i18n::{Catalog, Lang};
use pandora_model::{EventId, Fidelity, ObjectId, RegionId, StateVector};
use pandora_sim::aim::{AIM_IMPACT_PARAMETER_MAX, AIM_SPAN_MAX_S};
use pandora_sim::constants::{
    GM_SUN_NOMINAL_M3_PER_S2, GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 as G, SPEED_OF_LIGHT_M_PER_S,
};
use pandora_ui::panels::event_form::modify::{FrameChoice, LawChoice, ModifyState};
use pandora_ui::panels::event_form::spawn::{SpawnState, TrajectoryChoice};
use pandora_ui::panels::event_form::when::{Submission, WhenMode, WhenState};
use pandora_ui::panels::event_form::{fidelity, kinds, parse_number, remove as remove_form};
use pandora_ui::panels::event_form::{modify as modify_form, spawn as spawn_form};
use pandora_ui::{SpawnKindView, SpawnPreset};
use pandora_world::World;
use serde_json::Value;
use support::{EARTH, Fixture, MARS, MOON, SUN, Scene};

/// États locaux d'un monde, à un instant : ce que `EventContext::states` rend à `validate`.
struct WorldStates<'a>(&'a World, f64);

impl StateLookup for WorldStates<'_> {
    fn state(&self, id: ObjectId) -> Option<StateVector> {
        self.0.state_at(id, self.1).map(|s| s.local)
    }
}

fn dated() -> WhenState {
    WhenState {
        mode: WhenMode::Date,
        text: "2026-02-01 00:00:00".to_owned(),
    }
}

/// Rend la charge utile au vrai type d'événement : numéro d'objet attribué comme le monde le fait, puis `validate`
/// (qui appelle `parse` : forme, bornes, nom, masse minimale, paramètres de visée).
fn content_verdict(fx: &Fixture, world: &World, kind: &str, payload: &Value) -> Result<(), String> {
    let registries = &fx.registries;
    let kind = EventKind(kind.to_owned());
    let ty = registries
        .events
        .get(&kind)
        .ok_or_else(|| format!("type {kind:?} absent de builtin()"))?;
    let (payload, _) = ty
        .assign_object_ids(payload.clone(), FIRST_RUNTIME_OBJECT_ID)
        .map_err(|e| format!("attribution des identifiants : {e:?}"))?;
    let states = WorldStates(world, world.time_tdb_s());
    let ctx = EventContext {
        t_tdb_s: world.time_tdb_s(),
        event: EventId(1),
        objects: world.objects(),
        states: &states,
        categories: &registries.categories,
        first_runtime_object_id: FIRST_RUNTIME_OBJECT_ID,
        known_message_keys: &[],
    };
    ty.validate(&payload, &ctx)
        .map_err(|e| format!("refusé par content : {e:?}"))
}

fn assert_accepted(fx: &Fixture, world: &World, label: &str, submission: Submission) {
    if let Err(why) = content_verdict(fx, world, submission.kind, &submission.payload) {
        panic!(
            "{label} : {why}
{}",
            serde_json::to_string_pretty(&submission.payload).unwrap_or_default()
        );
    }
}

/// Témoin : le contrôle de d1 refuse bien une charge utile mal formée (il n'est pas vide de sens).
#[test]
fn u3_the_content_check_refuses_a_bad_payload() {
    let fx = Fixture::load();
    let world = fx.world(false);
    let good = serde_json::json!({
        "kind": "meteor", "name": "Rocher", "region": 0, "mass_kg": 1.0e7, "radius_m": 10.0,
        "trajectory": { "frame": "barycentric",
            "state": { "position_m": [0.0, 0.0, 0.0], "velocity_m_per_s": [0.0, 0.0, 0.0] } },
    });
    assert_eq!(content_verdict(&fx, &world, "spawn-body", &good), Ok(()));
    for (field, value) in [
        ("name", serde_json::json!("")),
        ("mass_kg", serde_json::json!(2.0e33)),
        ("radius_m", serde_json::json!(-1.0)),
        ("kind", serde_json::json!("comet")),
    ] {
        let mut bad = good.clone();
        bad[field] = value;
        assert!(
            content_verdict(&fx, &world, "spawn-body", &bad).is_err(),
            "{field} refusé"
        );
    }
    assert!(content_verdict(&fx, &world, "no-such-kind", &good).is_err());
}

fn shifted(text: &str, delta: f64) -> String {
    format!("{}", parse_number(text).expect("nombre prérempli") + delta)
}

#[test]
fn u3_every_form_payload_is_accepted_by_content() {
    let fx = Fixture::load();
    let world = fx.world(false);
    assert_eq!(world.objects().len(), 26, "scène des 26 corps (E1.2)");
    let catalog = Catalog::new(Lang::En).expect("catalogue");
    let mut count = 0;
    let mut check = |label: &str, submission: Result<Submission, _>| {
        let submission = submission.unwrap_or_else(|e| panic!("{label} : refus local {e:?}"));
        assert_accepted(&fx, &world, label, submission);
        count += 1;
    };

    // --- modify-body (c1 à c7)
    for &(object, law, label) in &[
        (EARTH, LawChoice::Default, "terre, loi par défaut"),
        (
            EARTH,
            LawChoice::ConstantDensity,
            "terre, densité constante",
        ),
        (EARTH, LawChoice::ConstantRadius, "terre, rayon constant"),
        (SUN, LawChoice::Stellar, "soleil, relation stellaire"),
    ] {
        let scene = Scene::of_world(&fx, &world, Some(object));
        let view = scene.view(Some(object));
        let mut state = ModifyState::new(&view, object).expect("formulaire");
        state.mass = shifted(&state.mass, 1.0e20);
        state.law = law;
        check(label, modify_form::submission(&state, &view));
        state.when = dated();
        check(
            &format!("{label}, datée"),
            modify_form::submission(&state, &view),
        );
    }
    let scene = Scene::of_world(&fx, &world, Some(EARTH));
    let view = scene.view(Some(EARTH));
    let fresh = || ModifyState::new(&view, EARTH).expect("formulaire");
    let mut radius_only = fresh();
    radius_only.radius = shifted(&radius_only.radius, 1.0);
    check("rayon seul", modify_form::submission(&radius_only, &view));
    for frame in [FrameChoice::Primary, FrameChoice::Barycentric] {
        let mut moved = fresh();
        moved.set_frame(&view, frame);
        moved.position[0] = shifted(&moved.position[0], 1.0e-5);
        moved.velocity[1] = shifted(&moved.velocity[1], 5.0e-4);
        check(
            &format!("position et vitesse, {frame:?}"),
            modify_form::submission(&moved, &view),
        );
    }
    let mut everything = fresh();
    everything.mass = shifted(&everything.mass, 1.0e20);
    everything.radius = shifted(&everything.radius, 0.01);
    everything.position[2] = shifted(&everything.position[2], 3.0e-6);
    check(
        "tout à la fois",
        modify_form::submission(&everything, &view),
    );

    // --- spawn-body (c8 à c10)
    let scene = Scene::of_world(&fx, &world, None);
    let view = scene.view(None);
    for kind in [
        SpawnKindView::Meteor,
        SpawnKindView::Asteroid,
        SpawnKindView::Planet,
        SpawnKindView::Star,
    ] {
        for trajectory in [
            TrajectoryChoice::Free,
            TrajectoryChoice::Relative,
            TrajectoryChoice::Aimed,
        ] {
            for when in [WhenState::default(), dated()] {
                let mut state = SpawnState::new(&view, None);
                state.set_kind(&view, &catalog, kind);
                state.name = "Rocher".to_owned();
                state.trajectory = trajectory;
                state.reference = Some(EARTH);
                state.target = Some(MOON);
                state.region = Some(RegionId(0));
                state.when = when.clone();
                check(
                    &format!("création {kind:?}, {trajectory:?}, {:?}", when.mode),
                    spawn_form::submission(&state, &view),
                );
            }
        }
    }

    // --- remove-body (c11)
    for when in [WhenState::default(), dated()] {
        let mut state = remove_form::RemoveState::new(MARS);
        state.when = when;
        check("suppression", remove_form::submission(&state, &view));
    }

    // --- set-fidelity (c13)
    for level in [Fidelity::Analytic, Fidelity::Frozen] {
        let mut state = fidelity::FidelityState::new(&view).expect("région");
        state.level = level;
        check(
            &format!("fidélité {level:?}"),
            fidelity::submission(&state, &view),
        );
    }
    assert!(count >= 40, "{count} charges utiles contrôlées");
}

#[test]
fn ui_kinds_equal_content_kinds() {
    assert_eq!(kinds::MODIFY_BODY, modify::KIND);
    assert_eq!(kinds::SPAWN_BODY, spawn::KIND);
    assert_eq!(kinds::REMOVE_BODY, remove::KIND);
    assert_eq!(kinds::SET_FIDELITY, set_fidelity::KIND);
}

#[test]
fn event_limits_equal_content_bounds() {
    let limits = pandora_app::product_events::event_limits();
    assert_eq!(limits.mass_max_kg, bounds::MASS_MAX_KG);
    assert_eq!(limits.massive_mass_min_kg, bounds::MASSIVE_MASS_MIN_KG);
    assert_eq!(limits.radius_max_m, bounds::RADIUS_MAX_M);
    assert_eq!(limits.position_max_m, bounds::POSITION_MAX_M);
    assert_eq!(
        limits.speed_max_m_per_s,
        bounds::VELOCITY_MAX_OVER_C * SPEED_OF_LIGHT_M_PER_S
    );
    assert_eq!(limits.massive_threshold_kg, spawn::MASSIVE_THRESHOLD_KG);
    assert_eq!(limits.impact_parameter_max, AIM_IMPACT_PARAMETER_MAX);
    assert_eq!(limits.aim_span_max_s, AIM_SPAN_MAX_S);
    assert_eq!(
        limits.star_domain_solar,
        (stellar::DOMAIN_MIN_SOLAR, stellar::DOMAIN_MAX_SOLAR)
    );
    assert_eq!(limits.solar_mass_kg, GM_SUN_NOMINAL_M3_PER_S2 / G);
    assert_eq!(limits.name_max_chars, spawn::NAME_MAX_CHARS);
    // Valeurs documentées (bounds.rs, modele-dynamique.md, EF-21, etoiles.md).
    assert_eq!(limits.mass_max_kg, 1.0e33);
    assert_eq!(limits.massive_mass_min_kg, 1.0);
    assert_eq!(limits.radius_max_m, 1.0e12);
    assert_eq!(limits.position_max_m, 1.0e15);
    assert_eq!(limits.massive_threshold_kg, 1.0e16);
    assert_eq!(limits.impact_parameter_max, 0.9);
    assert_eq!(limits.aim_span_max_s, 365.25 * 86_400.0);
    assert_eq!(limits.star_domain_solar, (0.179, 31.0));
    assert_eq!(limits.name_max_chars, 64);
    assert!((limits.solar_mass_kg / 1.98841e30 - 1.0).abs() < 1.0e-5);
}

fn preset(presets: &[SpawnPreset], kind: SpawnKindView) -> SpawnPreset {
    let found: Vec<_> = presets.iter().filter(|p| p.kind == kind).collect();
    assert_eq!(found.len(), 1, "un préréglage exactement pour {kind:?}");
    *found[0]
}

fn relative_eq(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance * b.abs()
}

#[test]
fn presets_come_from_documented_values() {
    let fx = Fixture::load();
    let presets = pandora_app::product_events::spawn_presets(&fx.data);
    assert_eq!(presets.len(), 4);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");

    // Planète : la Terre de `bodies.json` (lue ici directement, hors de `DataSet`), masse = GM / G.
    let bodies: Value = serde_json::from_str(
        &std::fs::read_to_string(repo.join("data/bodies/bodies.json")).expect("bodies.json"),
    )
    .expect("JSON");
    let earth = bodies["bodies"]
        .as_array()
        .expect("corps")
        .iter()
        .find(|b| b["name"] == "Earth")
        .expect("Terre");
    let planet = preset(&presets, SpawnKindView::Planet);
    assert_eq!(
        planet.mass_kg,
        earth["gm_m3_per_s2"]["value"].as_f64().expect("GM") / G
    );
    assert_eq!(
        planet.radius_m,
        earth["radius_m"]["value"].as_f64().expect("rayon")
    );
    assert!(relative_eq(planet.mass_kg, 5.972e24, 1.0e-3), "{planet:?}");

    // Étoile : valeurs nominales IAU 2015 B3 de `content::stellar` et de `sim::constants`.
    let star = preset(&presets, SpawnKindView::Star);
    assert_eq!(star.mass_kg, GM_SUN_NOMINAL_M3_PER_S2 / G);
    assert_eq!(star.radius_m, stellar::RADIUS_SUN_NOMINAL_M);
    assert_eq!(star.radius_m, 6.957e8);

    // Météore : R = 10 m, rho = 3 000 kg/m3, la masse du scénario de démonstration EF-30.
    let demo: Value = serde_json::from_str(
        &std::fs::read_to_string(repo.join("data/scenarios/demo-meteor-moon.pandora.json"))
            .expect("scénario"),
    )
    .expect("JSON");
    let demo_payload = &demo["events"][0]["payload"];
    let meteor = preset(&presets, SpawnKindView::Meteor);
    assert_eq!(meteor.radius_m, 10.0);
    assert_eq!(
        meteor.radius_m,
        demo_payload["radius_m"].as_f64().expect("R")
    );
    assert!(relative_eq(
        meteor.mass_kg,
        demo_payload["mass_kg"].as_f64().expect("m"),
        1.0e-12
    ));
    assert!(relative_eq(meteor.mass_kg, 1.2566e7, 1.0e-4));

    // Astéroïde : R = 1 km, rho = 3 000 kg/m3 (Carry 2012 ; impacts.md, « Préréglages de l'interface »).
    let asteroid = preset(&presets, SpawnKindView::Asteroid);
    assert_eq!(asteroid.radius_m, 1_000.0);
    assert!(relative_eq(asteroid.mass_kg, 1.2566e13, 1.0e-4));
    assert!(
        asteroid.mass_kg < spawn::MASSIVE_THRESHOLD_KG,
        "masse-test, sous 1e16 kg"
    );
    // Même densité pour le météore et l'astéroïde : masses dans le rapport (R ratio)^3.
    assert!(relative_eq(
        asteroid.mass_kg / meteor.mass_kg,
        1.0e6,
        1.0e-9
    ));
}

#[test]
fn every_registered_kind_has_a_label_in_both_languages() {
    let fx = Fixture::load();
    let kinds: Vec<String> = fx.registries.events.kinds().map(|k| k.0.clone()).collect();
    assert!(kinds.len() >= 6, "{kinds:?}");
    for lang in [Lang::En, Lang::Fr] {
        let catalog = Catalog::new(lang).expect("catalogue").with_lang(lang);
        for kind in &kinds {
            let key = format!("ui-event-kind-{kind}");
            let text = catalog.tr(&key, &[]);
            assert_ne!(text, format!("⟦{key}⟧"), "{lang:?} : {key} sans texte");
            assert!(!text.trim().is_empty(), "{lang:?} : {key} vide");
        }
    }
}
