//! Lot 1g d'E1.2, point 3 : le champ zonal (J2 / J4 courants des planètes) est stocké dans le format de partie, non recomposé
//! au chargement. Une édition de GM ou de rayon de Saturne, sauvegardée puis rechargée, donne la même suite (hachage D7) que le
//! monde non rechargé. Le codec lui-même (champ relu au bit près, `restore` sans recomposition) est testé dans
//! `region/nbody_codec_v2_tests.rs` et `forces_zonal/codec.rs`.
//!
//! | Test | Contrôle |
//! |---|---|
//! | `a_gm_edit_of_saturn_survives_save_and_reload_bit_for_bit` | GM de Saturne x 1,5 : sauvegarde, rechargement, suite : même hachage |
//! | `a_radius_edit_of_saturn_survives_save_and_reload_bit_for_bit` | rayon de Saturne x 1,1 : idem |
//! | `the_same_edits_survive_when_the_system_of_saturn_was_dissolved_first` | Saturne dissous (intrus dans le système), puis GM et rayon édités : le champ zonal du global porte Saturne, il est écrit et relu |

mod e12_1d_common;

use e12_1d_common::{T0_TDB_S, hash_hex, product_world, real};
use pandora_events::EventKind;
use pandora_model::galactic::solar_system_origin;
use pandora_model::{ObjectId, PropertyKey, RegionId};
use pandora_scenario::Settings;
use pandora_sim::constants::DAY_S;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{GameMeta, SolarBuild, World, WorldConfig};
use serde_json::json;
use std::sync::Arc;

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

fn id_of(world: &World, name: &str) -> ObjectId {
    world
        .objects()
        .iter()
        .find(|o| o.name == name)
        .unwrap_or_else(|| panic!("corps {name}"))
        .id
}

fn quantity(world: &World, id: ObjectId, key: &str) -> f64 {
    world.objects().get(id).expect("objet").properties[&PropertyKey::new(key)].value_si
}

/// Un astéroïde massif créé à `t(5)` dans le système de Saturne (à 20 rayons de Titan) le dissout (EF-21).
fn dissolve_saturn(world: &mut World) {
    let titan = id_of(world, "Titan");
    let radius = quantity(world, titan, "radius");
    world
        .submit(
            EventKind("spawn-body".to_owned()),
            t(5.0),
            json!({
                "object": pandora_data::FIRST_RUNTIME_OBJECT_ID, "kind": "asteroid", "name": "Intrus",
                "region": 0, "mass_kg": 2.0e16, "radius_m": 1.0e4,
                "trajectory": { "frame": "relative", "reference": titan.0, "state": {
                    "position_m": [20.0 * radius, 0.0, 0.0], "velocity_m_per_s": [0.0, 0.0, 0.0] } },
            }),
        )
        .expect("intrus");
}

/// Monde édité (propriété `key` de Saturne multipliée par `factor`) à `t(6)`, avancé jusqu'à `t(7)`. `dissolve` : le système
/// de Saturne est dissous à `t(5)` avant l'édition.
fn edited_world(key: &str, unit: &str, factor: f64, dissolve: bool) -> World {
    let mut world = product_world(true, false, 2);
    world.advance_to(t(5.0)).expect("avance");
    let live_before = world.live_subsystems(RegionId(0)).expect("sous-systèmes");
    if dissolve {
        dissolve_saturn(&mut world);
    }
    world.advance_to(t(6.0)).expect("avance");
    let live_after = world.live_subsystems(RegionId(0)).expect("sous-systèmes");
    assert_eq!(live_before - live_after, usize::from(dissolve));
    let saturn = id_of(&world, "Saturn");
    let value = factor * quantity(&world, saturn, key);
    world
        .submit(
            EventKind("modify-body".to_owned()),
            t(6.0),
            json!({ "object": saturn.0, "properties": [
                { "key": key, "value_si": value, "unit": unit } ] }),
        )
        .expect("édition");
    world.advance_to(t(7.0)).expect("avance");
    world
}

fn reload(world: &World) -> World {
    let (root, ds) = real();
    let build = SolarBuild {
        root: &root,
        ds: &ds,
        test_masses: None,
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads: 2,
        },
    };
    let meta = GameMeta {
        app_version: "0.0.0-test".to_owned(),
        build_id: "test-build".to_owned(),
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 86_400.0,
            paused: true,
        },
        view: None,
    };
    let file = world.to_game(&meta).expect("partie");
    let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
    World::from_game(registries, &build, &file, &[])
        .expect("rechargement")
        .0
}

fn check(key: &str, unit: &str, factor: f64, dissolve: bool) {
    let end_s = t(10.0);
    let mut reference = edited_world(key, unit, factor, dissolve);
    reference.advance_to(end_s).expect("suite de la référence");
    let mut loaded = reload(&edited_world(key, unit, factor, dissolve));
    loaded.advance_to(end_s).expect("suite du rechargé");
    assert_eq!(
        hash_hex(&loaded),
        hash_hex(&reference),
        "{key} x {factor}, dissous : {dissolve}"
    );
}

#[test]
fn a_gm_edit_of_saturn_survives_save_and_reload_bit_for_bit() {
    check("gm", "M3PerS2", 1.5, false);
}

#[test]
fn a_radius_edit_of_saturn_survives_save_and_reload_bit_for_bit() {
    check("radius", "M", 1.1, false);
}

#[test]
fn the_same_edits_survive_when_the_system_of_saturn_was_dissolved_first() {
    check("gm", "M3PerS2", 1.5, true);
    check("radius", "M", 1.1, true);
}
