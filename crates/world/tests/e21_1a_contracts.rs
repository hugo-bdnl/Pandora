//! Lot 1a d'E2.1 (spec 005) : contrats publiés dans `ObjectSample` (émission, teinte unie) et grandeurs de la liste fermée
//! d'ADR-0032 au magasin, conservées par une partie enregistrée.

mod p8b_common;

use std::collections::BTreeMap;
use std::sync::Arc;

use p8b_common::{Env, TempFile, kind, t0};
use pandora_events::{
    Change, EventContext, EventError, EventKind, EventOutcome, EventType, Registries,
};
use pandora_model::{
    CategoryId, CompositionClass, Emission, Object, ObjectId, PropertyKey, Provenance, Quantity,
    RegionId, StateVector, Unit, keys,
};
use pandora_scenario::save::{read_save, write_save};
use pandora_scenario::{Settings, ViewState};
use pandora_sim::constants::DAY_S;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{FrameState, GameMeta, ObjectSample, World};
use serde_json::{Value, json};

fn frame_at(world: &World, t_tdb_s: f64) -> FrameState {
    let mut frame = FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    };
    world.publish(t_tdb_s, &mut frame).expect("publication");
    frame
}

fn named<'a>(world: &World, frame: &'a FrameState, name: &str) -> &'a ObjectSample {
    frame
        .objects
        .iter()
        .find(|o| world.objects().get(o.id).is_some_and(|x| x.name == name))
        .unwrap_or_else(|| panic!("corps {name}"))
}

fn spawn(world: &mut World, kind_of_body: &str, name: &str, mass_kg: f64, x_m: f64) {
    let payload = json!({
        "object": 1_u64 << 32, "kind": kind_of_body, "name": name, "region": 0,
        "mass_kg": mass_kg, "radius_m": 2.0e8,
        "trajectory": { "frame": "barycentric",
            "state": { "position_m": [x_m, 3.0e13, 0.0], "velocity_m_per_s": [0.0, 0.0, 0.0] } },
    });
    world
        .submit(kind("spawn-body"), t0() + DAY_S, payload)
        .expect("saisie");
}

/// CRA § 1, forme normalisée : `L = L☉ᴺ (R/R☉ᴺ)² (T/T☉ᴺ)⁴` (valeurs nominales IAU 2015 B3).
fn normalised_luminosity_w(radius_m: f64, temperature_k: f64) -> f64 {
    let (r, t) = (radius_m / 6.957e8, temperature_k / 5772.0);
    3.828e26 * (r * r) * ((t * t) * (t * t))
}

fn sun_emission(world: &World, t_tdb_s: f64) -> Emission {
    frame_at(world, t_tdb_s)
        .objects
        .iter()
        .find(|o| o.horizons_id.as_deref() == Some("10"))
        .expect("Soleil")
        .emission
        .expect("le Soleil émet")
}

#[test]
fn doubling_the_radius_of_the_sun_multiplies_its_luminosity_by_four() {
    let env = Env::load();
    let mut world = env.world(2);
    assert_eq!(sun_emission(&world, t0()).luminosity_w, 3.828e26);
    let sun = world
        .objects()
        .iter()
        .find(|o| o.horizons_id.as_deref() == Some("10"))
        .expect("Soleil")
        .id;
    let payload = json!({ "object": sun.0,
        "properties": [ { "key": "radius", "value_si": 2.0 * 6.957e8, "unit": "M" } ] });
    world
        .submit(kind("modify-body"), t0() + DAY_S, payload)
        .expect("saisie");
    world.advance_to(t0() + 2.0 * DAY_S).expect("avance");
    let after = sun_emission(&world, t0() + 2.0 * DAY_S);
    assert_eq!(after.radius_m, 2.0 * 6.957e8);
    assert_eq!(after.effective_temperature_k, 5772.0);
    assert_eq!(after.luminosity_w, 4.0 * 3.828e26);
}

#[test]
fn only_the_sun_and_a_created_star_emit() {
    let env = Env::load();
    let mut world = env.world(2);
    spawn(&mut world, "star", "Alpha", 6.0e29, -4.0e13);
    spawn(&mut world, "planet", "Sun", 5.972e24, 4.0e13);
    let before = frame_at(&world, t0())
        .objects
        .iter()
        .filter(|o| o.emission.is_some())
        .count();
    world.advance_to(t0() + 2.0 * DAY_S).expect("avance");
    let frame = frame_at(&world, t0() + 2.0 * DAY_S);
    let emitting: Vec<ObjectId> = frame
        .objects
        .iter()
        .filter(|o| o.emission.is_some())
        .map(|o| o.id)
        .collect();
    let sun = frame
        .objects
        .iter()
        .find(|o| o.horizons_id.as_deref() == Some("10"))
        .expect("Soleil");
    let star = named(&world, &frame, "Alpha");
    assert_eq!(emitting, [sun.id, star.id]);

    assert_eq!(
        sun.emission,
        Some(Emission {
            radius_m: 6.957e8,
            effective_temperature_k: 5772.0,
            luminosity_w: 3.828e26,
        })
    );
    let stored = |key: &str| {
        world.objects().get(star.id).expect("étoile").properties[&PropertyKey::new(key)].value_si
    };
    // Le rayon saisi prime : L suit R et T en vigueur (CRA § 1), pas la valeur du magasin, tirée de la masse seule.
    let temperature_k = stored(keys::EFFECTIVE_TEMPERATURE);
    let luminosity_w = normalised_luminosity_w(2.0e8, temperature_k);
    assert_ne!(luminosity_w, stored(keys::LUMINOSITY));
    assert_eq!(
        star.emission,
        Some(Emission {
            radius_m: 2.0e8,
            effective_temperature_k: temperature_k,
            luminosity_w,
        })
    );
    // Un corps créé sans composition (E1.2) n'a pas de teinte unie ; un corps réel n'en a jamais.
    assert!(frame.objects.iter().all(|o| o.tint.is_none()));
    // Avant sa création, l'étoile n'était pas publiée : le Soleil émettait seul.
    assert_eq!(before, 1);
}

// ------------------------------------------------------------- type d'événement de test : un corps avec les grandeurs d'E2.1

const E21_KIND: &str = "fake-e21-body";

/// Valeurs de la liste fermée d'ADR-0032 (arbitraires mais dans les bornes), écrites en plus du GM et du rayon.
const E21_VALUES: [(&str, f64, Unit); 8] = [
    (keys::BOND_ALBEDO, 0.503, Unit::Dimensionless),
    (keys::ICE_FRACTION, 0.04, Unit::Dimensionless),
    (keys::GAS_FRACTION, 0.92, Unit::Dimensionless),
    (keys::ROTATION_PERIOD, 35_729.712, Unit::S),
    (keys::OBLIQUITY, 1.7, Unit::Rad),
    (keys::POLE_RIGHT_ASCENSION, 3.7, Unit::Rad),
    (keys::POLE_DECLINATION, -0.4, Unit::Rad),
    (keys::PRIME_MERIDIAN_J2000, 6.1, Unit::Rad),
];

struct E21Body;

impl EventType for E21Body {
    fn kind(&self) -> EventKind {
        EventKind(E21_KIND.to_owned())
    }

    fn schema_version(&self) -> u32 {
        1
    }

    fn validate(&self, _: &Value, _: &EventContext<'_>) -> Result<(), EventError> {
        Ok(())
    }

    fn apply(&self, _: &Value, ctx: &EventContext<'_>) -> Result<EventOutcome, EventError> {
        let provenance = Provenance::Created { event: ctx.event };
        let gm = (keys::GM, 1.2e17, Unit::M3PerS2);
        let radius = (keys::RADIUS, 7.0e7, Unit::M);
        let properties: BTreeMap<_, _> = [gm, radius]
            .iter()
            .chain(&E21_VALUES)
            .map(|(key, value_si, unit)| {
                let quantity = Quantity {
                    value_si: *value_si,
                    unit: *unit,
                    provenance: provenance.clone(),
                };
                (PropertyKey::new(key), quantity)
            })
            .collect();
        let object = Object {
            id: ObjectId(1 << 32),
            category: CategoryId::new("planet"),
            name: "Earth".to_owned(),
            horizons_id: None,
            region: RegionId(0),
            provenance: provenance.clone(),
            state_provenance: provenance,
            properties,
        };
        Ok(EventOutcome {
            changes: vec![Change::AddObject {
                object,
                state: Some(StateVector {
                    position_m: [-4.0e13, 3.0e13, 0.0],
                    velocity_m_per_s: [0.0; 3],
                }),
            }],
            report: None,
        })
    }

    fn migrate(&self, _: u32, payload: Value) -> Result<Value, EventError> {
        Ok(payload)
    }

    fn created_object_ids(&self, _: &Value) -> Vec<u64> {
        vec![1 << 32]
    }
}

fn e21_registries() -> Arc<Registries> {
    let builtin = pandora_content::builtin().expect("registres livrés");
    Arc::new(Registries {
        categories: builtin.categories,
        events: builtin
            .events
            .register(Arc::new(E21Body))
            .expect("registre"),
    })
}

#[test]
fn the_e21_quantities_and_the_tint_survive_a_saved_game() {
    let env = Env::load();
    let build = env.build(2, SnapshotPolicy::default());
    let mut world = World::new_solar(e21_registries(), &build, t0(), &mut |_| {}).expect("monde");
    world
        .submit(kind(E21_KIND), t0() + DAY_S, json!({}))
        .expect("saisie");
    world.advance_to(t0() + 2.0 * DAY_S).expect("avance");

    let file = world
        .to_game(&GameMeta {
            app_version: "0.0.0-test".to_owned(),
            build_id: String::new(),
            settings: Settings {
                solar_1pn: true,
                warp_s_per_s: 86_400.0,
                paused: true,
            },
            view: None::<ViewState>,
        })
        .expect("partie");
    let path = TempFile::new("e21-1a");
    write_save(&path.0, &file).expect("écriture");
    let read = read_save(&path.0).expect("lecture");
    let (loaded, warnings) =
        World::from_game(e21_registries(), &build, &read, &[]).expect("chargement");
    assert!(warnings.is_empty(), "{warnings:?}");

    let id = ObjectId(1 << 32);
    assert_eq!(loaded.objects().get(id), world.objects().get(id));
    assert_eq!(loaded.state_hash(), world.state_hash());
    let frame = frame_at(&loaded, t0() + 2.0 * DAY_S);
    let sample = frame.objects.iter().find(|o| o.id == id).expect("corps");
    let tint = sample.tint.expect("teinte unie");
    assert_eq!(tint.bond_albedo, 0.503);
    assert_eq!(tint.composition.ice_fraction(), 0.04);
    assert_eq!(tint.composition.gas_fraction(), 0.92);
    assert_eq!(tint.composition.class(), CompositionClass::Gas);
    assert_eq!(sample.emission, None);
}

#[test]
fn a_saved_game_whose_fractions_exceed_one_is_refused() {
    let env = Env::load();
    let build = env.build(2, SnapshotPolicy::default());
    let mut world = World::new_solar(e21_registries(), &build, t0(), &mut |_| {}).expect("monde");
    world
        .submit(kind(E21_KIND), t0() + DAY_S, json!({}))
        .expect("saisie");
    world.advance_to(t0() + 2.0 * DAY_S).expect("avance");
    let mut file = world
        .to_game(&GameMeta {
            app_version: "0.0.0-test".to_owned(),
            build_id: String::new(),
            settings: Settings {
                solar_1pn: true,
                warp_s_per_s: 86_400.0,
                paused: true,
            },
            view: None::<ViewState>,
        })
        .expect("partie");
    let object = file
        .header
        .store
        .iter_mut()
        .find(|o| o.id == ObjectId(1 << 32))
        .expect("corps créé");
    object
        .properties
        .get_mut(&PropertyKey::new(keys::ICE_FRACTION))
        .expect("glace")
        .value_si = 0.5;
    let error = World::from_game(e21_registries(), &build, &file, &[])
        .map(|_| ())
        .expect_err("glace 0,5 et gaz 0,92");
    assert!(format!("{error:?}").contains("gas_fraction"), "{error:?}");
}
