//! Lot 1f d'E1.2, CA-108 : pour chacune des 12 lunes, les 4 types d'événements utilisateur (D08 : EF-16, EF-20, EF-21 à EF-23)
//! s'appliquent par le chemin commun à tous les corps (ENF-09) : aucune branche propre aux lunes dans le registre d'événements.
//!
//! | Test | Contrôle |
//! |---|---|
//! | `ef16_modify_applies_on_each_of_the_twelve_moons` | EF-16 : GM et rayon d'une lune, par `modify-body` |
//! | `ef20_remove_applies_on_each_of_the_twelve_moons` | EF-20 : retrait par `remove-body` ; système vivant, ou dissolution `last-moon-removed` journalisée |
//! | `ef21_ef22_create_and_move_apply_near_each_of_the_twelve_moons` | EF-21 : masse-test et corps massif créés près de la lune (le massif dans le système est une intrusion) ; EF-22 : état de la lune déplacé |
//! | `ef23_aimed_shot_applies_on_each_of_the_twelve_moons` | EF-23 : tir visé `frame: aimed` sur chaque lune, appliqué, atteint la lune à `TOL-24` |
//! | `the_event_registry_has_no_moon_specific_branch` | revue du diff par grep : ni nom de lune, ni `Local::Member`, ni sous-système dans le registre d'événements |

mod e12_1d_common;

use std::path::Path;

use e12_1d_common::{T0_TDB_S, product_world};
use pandora_events::{EventKind, EventOrigin};
use pandora_model::{ObjectId, PropertyKey, RegionId};
use pandora_sim::constants::DAY_S;
use pandora_world::{EventStatus, World};
use serde_json::{Value, json};

/// `(lune, planète)`, par nom du jeu de données.
const MOONS: [(&str, &str); 12] = [
    ("Io", "Jupiter"),
    ("Europa", "Jupiter"),
    ("Ganymede", "Jupiter"),
    ("Callisto", "Jupiter"),
    ("Titan", "Saturn"),
    ("Miranda", "Uranus"),
    ("Ariel", "Uranus"),
    ("Umbriel", "Uranus"),
    ("Titania", "Uranus"),
    ("Oberon", "Uranus"),
    ("Triton", "Neptune"),
    ("Charon", "Pluto"),
];

/// Systèmes à une seule lune : le retrait de cette lune dissout le système.
const SINGLE_MOON_PLANETS: [&str; 3] = ["Saturn", "Neptune", "Pluto"];

/// Identifiant d'objet fourni à la saisie ; `assign_object_ids` le remplace.
const OBJECT_PLACEHOLDER: u64 = 1 << 32;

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

fn dissolutions(world: &World) -> Vec<(f64, Value)> {
    world
        .event_log()
        .iter()
        .filter(|e| e.kind.0 == "dissolve-subsystem" && e.origin == EventOrigin::Simulation)
        .map(|e| (e.epoch_tdb_s, e.payload.clone()))
        .collect()
}

fn submit(world: &mut World, kind: &str, days: f64, payload: Value) -> pandora_model::EventId {
    world
        .submit(EventKind(kind.to_owned()), t(days), payload)
        .expect("événement")
}

#[test]
fn ef16_modify_applies_on_each_of_the_twelve_moons() {
    for (moon, _) in MOONS {
        let mut world = product_world(true, false, 1);
        let id = id_of(&world, moon);
        let (gm, radius) = (quantity(&world, id, "gm"), quantity(&world, id, "radius"));
        let payload = json!({ "object": id.0, "properties": [
            { "key": "gm", "value_si": 1.5 * gm, "unit": "M3PerS2" },
            { "key": "radius", "value_si": 1.2 * radius, "unit": "M" },
        ] });
        let event = submit(&mut world, "modify-body", 5.0, payload);
        world.advance_to(t(8.0)).expect("avance");
        assert_eq!(
            world.event_status(event),
            Some(EventStatus::Applied),
            "{moon}"
        );
        assert_eq!(quantity(&world, id, "gm"), 1.5 * gm, "{moon} : GM");
        assert_eq!(
            quantity(&world, id, "radius"),
            1.2 * radius,
            "{moon} : rayon"
        );
        world
            .check_field_consistency()
            .unwrap_or_else(|e| panic!("{moon} : champ massif incohérent : {e}"));
        assert!(
            world
                .local_state_of(id, t(8.0))
                .expect("état")
                .position_m
                .iter()
                .all(|c| c.is_finite()),
            "{moon}"
        );
    }
}

#[test]
fn ef20_remove_applies_on_each_of_the_twelve_moons() {
    for (moon, planet) in MOONS {
        let mut world = product_world(true, false, 1);
        let (id, planet_id) = (id_of(&world, moon), id_of(&world, planet));
        let event = submit(&mut world, "remove-body", 5.0, json!({ "object": id.0 }));
        world.advance_to(t(8.0)).expect("avance");
        assert_eq!(
            world.event_status(event),
            Some(EventStatus::Applied),
            "{moon}"
        );
        assert!(world.objects().get(id).is_none(), "{moon} retirée");
        let found = dissolutions(&world);
        if SINGLE_MOON_PLANETS.contains(&planet) {
            assert_eq!(world.live_subsystems(RegionId(0)), Some(4), "{moon}");
            assert_eq!(found.len(), 1, "{moon} : {found:?}");
            assert_eq!(
                found[0].0.to_bits(),
                t(5.0).to_bits(),
                "{moon} : datée de t_e"
            );
            assert_eq!(found[0].1["motif"], json!("last-moon-removed"), "{moon}");
            assert_eq!(found[0].1["member"], json!(id.0), "{moon}");
            assert_eq!(found[0].1["system"], json!(planet_id.0), "{moon}");
        } else {
            assert_eq!(world.live_subsystems(RegionId(0)), Some(5), "{moon}");
            assert!(found.is_empty(), "{moon} : {found:?}");
        }
        world
            .check_field_consistency()
            .unwrap_or_else(|e| panic!("{moon} : champ massif incohérent : {e}"));
    }
}

#[test]
fn ef21_ef22_create_and_move_apply_near_each_of_the_twelve_moons() {
    for (moon, _) in MOONS {
        let mut world = product_world(true, false, 1);
        let id = id_of(&world, moon);
        let radius = quantity(&world, id, "radius");
        // EF-21 : une masse-test à 5 rayons de la lune, au repos relatif (rien ne se passe pour le système).
        let meteor = json!({
            "object": OBJECT_PLACEHOLDER, "kind": "meteor", "name": "Météore", "region": 0,
            "mass_kg": 1.0e6, "radius_m": 10.0,
            "trajectory": { "frame": "relative", "reference": id.0, "state": {
                "position_m": [5.0 * radius, 0.0, 0.0], "velocity_m_per_s": [0.0, 0.0, 0.0] } },
        });
        let spawn = submit(&mut world, "spawn-body", 5.0, meteor);
        // EF-22 : la lune reçoit 1 % de vitesse de plus (état lié, aucune rupture).
        world.advance_to(t(6.0)).expect("avance");
        let state = world.local_state_of(id, t(6.0)).expect("état");
        let faster: Vec<f64> = state.velocity_m_per_s.iter().map(|c| c * 1.01).collect();
        let moved = submit(
            &mut world,
            "modify-body",
            6.0,
            json!({ "object": id.0, "state": {
                "position_m": state.position_m, "velocity_m_per_s": faster } }),
        );
        world.advance_to(t(9.0)).expect("avance");
        assert_eq!(
            world.event_status(spawn),
            Some(EventStatus::Applied),
            "{moon} : création"
        );
        assert_eq!(
            world.event_status(moved),
            Some(EventStatus::Applied),
            "{moon} : déplacement"
        );
        assert!(
            dissolutions(&world).is_empty(),
            "{moon} : ni la masse-test ni l'état lié ne rompent le système : {:?}",
            dissolutions(&world)
        );
        world.check_field_consistency().expect("champ cohérent");
    }
}

#[test]
fn ef21_a_massive_body_created_inside_a_system_is_an_intrusion() {
    for (moon, planet) in MOONS {
        let mut world = product_world(true, false, 1);
        let (id, planet_id) = (id_of(&world, moon), id_of(&world, planet));
        let radius = quantity(&world, id, "radius");
        let asteroid = json!({
            "object": OBJECT_PLACEHOLDER, "kind": "asteroid", "name": "Astéroïde", "region": 0,
            "mass_kg": 2.0e16, "radius_m": 1.0e4,
            "trajectory": { "frame": "relative", "reference": id.0, "state": {
                "position_m": [20.0 * radius, 0.0, 0.0], "velocity_m_per_s": [0.0, 0.0, 0.0] } },
        });
        let spawn = submit(&mut world, "spawn-body", 5.0, asteroid);
        world.advance_to(t(8.0)).expect("avance");
        assert_eq!(
            world.event_status(spawn),
            Some(EventStatus::Applied),
            "{moon}"
        );
        let found = dissolutions(&world);
        assert_eq!(
            found.len(),
            1,
            "{moon} : une intrusion au journal : {found:?}"
        );
        assert_eq!(
            found[0].0.to_bits(),
            t(5.0).to_bits(),
            "{moon} : datée de t_e"
        );
        assert_eq!(found[0].1["motif"], json!("intrusion"), "{moon}");
        assert_eq!(found[0].1["system"], json!(planet_id.0), "{moon}");
    }
}

#[test]
fn ef23_aimed_shot_applies_on_each_of_the_twelve_moons() {
    for (moon, _) in MOONS {
        aimed_shot_on(moon, None);
    }
}

/// Tir visé sur `moon` à 2 jours (vitesse `speed_m_per_s`, 40 km/s ou 3 `v_lib` par défaut) : appliqué, un impact sur la lune, à
/// `TOL-24` de l'instant visé ; rend l'instant de l'impact.
fn aimed_shot_on(moon: &str, speed_m_per_s: Option<f64>) -> f64 {
    let mut world = product_world(true, false, 1);
    let id = id_of(&world, moon);
    let (gm, radius) = (quantity(&world, id, "gm"), quantity(&world, id, "radius"));
    let v_lib = (2.0 * gm / (radius + 10.0)).sqrt();
    let (t_e, t_i) = (t(5.0), t(5.0) + 2.0 * DAY_S);
    let payload = json!({
        "object": OBJECT_PLACEHOLDER, "kind": "meteor", "name": "Tir", "region": 0,
        "mass_kg": 1.0e6, "radius_m": 10.0,
        "trajectory": { "frame": "aimed", "target": id.0, "impact_epoch_tdb_s": t_i,
            "impact_speed_m_per_s": speed_m_per_s.unwrap_or_else(|| 40_000.0_f64.max(3.0 * v_lib)),
            "arrival_direction": [0.3, -0.5, 0.8], "impact_parameter": 0.3, "azimuth_rad": 1.0 },
    });
    let spawn = world
        .submit(EventKind("spawn-body".to_owned()), t_e, payload)
        .expect("saisie");
    world.advance_to(t_i + 3600.0).expect("avance");
    assert_eq!(
        world.event_status(spawn),
        Some(EventStatus::Applied),
        "{moon}"
    );
    let impacts: Vec<_> = world
        .event_log()
        .iter()
        .filter(|e| e.origin == EventOrigin::Simulation && e.kind.0 == "impact")
        .cloned()
        .collect();
    assert_eq!(impacts.len(), 1, "{moon} : un impact");
    assert_eq!(
        impacts[0].payload["target"],
        json!(id.0),
        "{moon} : la lune est touchée"
    );
    let dt = (impacts[0].epoch_tdb_s - t_i).abs();
    assert!(dt <= 10.0, "{moon} : TOL-24, {dt} s");
    impacts[0].epoch_tdb_s
}

/// Lot 4b : quand `t_c = fl(origine + t_rel)` est arrondi vers le bas, la coupe exacte s'arrête avant la surface (particule non gelée)
/// et le contact redétecté retombe sur les mêmes bits : seul l'essai à `t_c.next_up()` de `advance_regions` le résout (Ariel, à
/// `569b6f3` puis au lot 4b avant le correctif : « contact détecté puis infirmé deux fois de suite »). Cas isolé par balayage de la
/// vitesse sur les lunes d'Uranus (Ariel, 45 480 m/s ; Titania à 43 836 m/s avant le point `delta_B` au centroïde : le cas dépend des bits de la visée, à rebalayer si elle change) : le compteur d'essais du processus prouve que le chemin est pris, l'impact tombe à `TOL-24` de
/// l'instant visé et à moins de 1 s de l'instant sans arrondi (un ulp de `t` vaut 1,2e-7 s).
#[test]
fn ef23_a_rounded_down_contact_time_goes_through_the_next_up_retry() {
    let before = pandora_world::contact_nudges();
    let epoch = aimed_shot_on("Ariel", Some(45_480.0));
    assert!(
        pandora_world::contact_nudges() > before,
        "le tir doit passer par l'essai à l'ulp suivant"
    );
    assert!(epoch.is_finite() && (epoch - (t(5.0) + 2.0 * DAY_S)).abs() < 1.0);
}

#[test]
fn the_event_registry_has_no_moon_specific_branch() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut offenders = Vec::new();
    // Le registre d'événements : types de contenu et noyau d'événements. Les noms de lunes, les membres de sous-système et la
    // dissolution n'y figurent pas (le monde les traite derrière `RegionPropagator`, pour tous les corps).
    let forbidden = [
        "Local::Member",
        "subsystem",
        "sous-système",
        "dissolve",
        "SystemDef",
        "is_moon",
        "\"moon\"",
    ];
    for dir in ["crates/content/src/events", "crates/events/src"] {
        for entry in std::fs::read_dir(root.join(dir)).expect("dossier") {
            let path = entry.expect("entrée").path();
            if path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("source");
            let lower = text.to_lowercase();
            for word in forbidden {
                if lower.contains(&word.to_lowercase()) {
                    offenders.push(format!("{} : `{word}`", path.display()));
                }
            }
            for (moon, _) in MOONS {
                if text.contains(moon) {
                    offenders.push(format!("{} : nom de lune `{moon}`", path.display()));
                }
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "branche propre aux lunes dans le registre : {offenders:#?}"
    );
}
