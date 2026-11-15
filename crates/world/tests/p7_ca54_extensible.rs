//! Lot P7, CA-54 (volet noyau) : critère d'ENF-25. Deux catégories factices (`galaxy-test`, `terrain-test`) sont
//! définies **dans ce fichier de test**, hors de `model` et de `world` : le noyau les accueille sans qu'une seule de
//! ses lignes change. Elles sont enregistrées, ajoutées au magasin, validées par leurs propres `PropertySpec`,
//! sauvegardées / rechargées (sérialisation), sélectionnables (`Selection::Object`, `state_of`) et publiées vers le
//! rendu par leur propre `RenderHint`. Le chemin par événement (ENF-09) est prouvé par P5, le cycle complet
//! sauvegarde / rechargement d'un scénario par P8.
//!
//! La preuve « 0 ligne modifiée » est double : (1) ce fichier est le seul ajout ; (2) `the_core_names_no_category`
//! échoue si le code de `model`, `world`, `events` ou `sim` cite une catégorie par son identifiant.

mod support;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use pandora_model::{
    Category, CategoryId, DynamicsRole, EventId, Fidelity, MessageKey, ModelError, Object,
    ObjectId, ObjectStore, PropertyKey, PropertySpec, Provenance, Quantity, Region, RegionId,
    RenderHint, Selection, Unit,
};
use pandora_world::FrozenRegion;
use pandora_world::region::RegionPropagator;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::world::{RegionSlot, World, WorldConfig};
use support::{empty_frame, registry, state};

/// Catégorie factice n° 1 : une galaxie (grandeurs propres, ni masse ni rayon).
struct GalaxyTest {
    specs: Vec<PropertySpec>,
}

impl GalaxyTest {
    fn new() -> Self {
        let spec = |key: &str, unit, min_si, max_si| PropertySpec {
            key: PropertyKey::new(key),
            unit,
            required: true,
            editable: true,
            min_si,
            max_si,
        };
        Self {
            specs: vec![
                spec("diameter", Unit::M, 1.0, 1.0e27),
                spec("stellar-count", Unit::Dimensionless, 1.0, 1.0e13),
            ],
        }
    }
}

impl Category for GalaxyTest {
    fn id(&self) -> CategoryId {
        CategoryId::new("galaxy-test")
    }
    fn label(&self) -> MessageKey {
        MessageKey::from_static("category-galaxy-test")
    }
    fn properties(&self) -> &[PropertySpec] {
        &self.specs
    }
    fn dynamics_role(&self) -> DynamicsRole {
        DynamicsRole::Static
    }
    fn render_hint(&self, _object: &Object) -> RenderHint {
        RenderHint::Marker
    }
}

/// Catégorie factice n° 2 : un terrain, avec une règle de validation propre (surcharge de `validate`).
struct TerrainTest {
    specs: Vec<PropertySpec>,
}

impl Category for TerrainTest {
    fn id(&self) -> CategoryId {
        CategoryId::new("terrain-test")
    }
    fn label(&self) -> MessageKey {
        MessageKey::from_static("category-terrain-test")
    }
    fn properties(&self) -> &[PropertySpec] {
        &self.specs
    }
    fn dynamics_role(&self) -> DynamicsRole {
        DynamicsRole::Static
    }
    fn render_hint(&self, _object: &Object) -> RenderHint {
        RenderHint::Sphere {
            texture: Some("terrain-tex".into()),
        }
    }
    fn validate(&self, object: &Object) -> Result<(), ModelError> {
        pandora_model::validate_against_specs(&self.id(), &self.specs, object)?;
        // Règle propre à la catégorie : l'altitude minimale doit rester sous la maximale.
        let lo = object
            .properties
            .get(&PropertyKey::new("altitude-min"))
            .map(|q| q.value_si);
        let hi = object
            .properties
            .get(&PropertyKey::new("altitude-max"))
            .map(|q| q.value_si);
        match (lo, hi) {
            (Some(lo), Some(hi)) if lo > hi => Err(ModelError::OutOfRange {
                key: PropertyKey::new("altitude-min"),
                value_si: lo,
            }),
            _ => Ok(()),
        }
    }
}

fn terrain() -> TerrainTest {
    let spec = |key: &str| PropertySpec {
        key: PropertyKey::new(key),
        unit: Unit::M,
        required: true,
        editable: true,
        min_si: -1.0e4,
        max_si: 1.0e4,
    };
    TerrainTest {
        specs: vec![spec("altitude-min"), spec("altitude-max")],
    }
}

fn full_registry() -> pandora_model::CategoryRegistry {
    // Une ligne par catégorie, comme `content::builtin()`.
    registry()
        .register(Arc::new(GalaxyTest::new()))
        .unwrap()
        .register(Arc::new(terrain()))
        .unwrap()
}

fn created(event: u64) -> Provenance {
    Provenance::Created {
        event: EventId(event),
    }
}

fn quantity(value_si: f64, unit: Unit) -> Quantity {
    Quantity {
        value_si,
        unit,
        provenance: created(1),
    }
}

fn galaxy(id: u64, diameter_m: f64) -> Object {
    let mut properties = BTreeMap::new();
    properties.insert(PropertyKey::new("diameter"), quantity(diameter_m, Unit::M));
    properties.insert(
        PropertyKey::new("stellar-count"),
        quantity(1.0e11, Unit::Dimensionless),
    );
    Object {
        id: ObjectId(id),
        category: CategoryId::new("galaxy-test"),
        name: format!("galaxy-{id}"),
        horizons_id: None,
        region: RegionId(0),
        provenance: created(1),
        state_provenance: created(1),
        properties,
    }
}

fn terrain_patch(id: u64, lo: f64, hi: f64) -> Object {
    let mut properties = BTreeMap::new();
    properties.insert(PropertyKey::new("altitude-min"), quantity(lo, Unit::M));
    properties.insert(PropertyKey::new("altitude-max"), quantity(hi, Unit::M));
    Object {
        category: CategoryId::new("terrain-test"),
        name: "patch".into(),
        properties,
        ..galaxy(id, 1.0)
    }
}

#[test]
fn a_new_category_is_registered_validated_and_stored_by_the_unchanged_core() {
    let reg = full_registry();
    assert!(reg.get(&CategoryId::new("galaxy-test")).is_some());
    let store = ObjectStore::empty()
        .with_object(galaxy(1, 9.0e20), &reg)
        .unwrap();
    // Ses propres PropertySpec : bornes, unités, grandeurs obligatoires.
    assert_eq!(
        store.with_object(galaxy(2, 2.0e27), &reg).unwrap_err(),
        ModelError::OutOfRange {
            key: PropertyKey::new("diameter"),
            value_si: 2.0e27
        }
    );
    let mut no_count = galaxy(3, 1.0e21);
    no_count
        .properties
        .remove(&PropertyKey::new("stellar-count"));
    assert_eq!(
        store.with_object(no_count, &reg).unwrap_err(),
        ModelError::MissingProperty(PropertyKey::new("stellar-count"))
    );
    // Modification d'une grandeur propre à la catégorie.
    let bigger = store
        .with_property(
            ObjectId(1),
            PropertyKey::new("diameter"),
            quantity(1.0e21, Unit::M),
            &reg,
        )
        .unwrap();
    assert_eq!(
        bigger.get(ObjectId(1)).unwrap().properties[&PropertyKey::new("diameter")].value_si,
        1.0e21
    );
    assert_eq!(
        store.get(ObjectId(1)).unwrap().properties[&PropertyKey::new("diameter")].value_si,
        9.0e20
    );
    // Règle de validation surchargée par la catégorie.
    assert!(
        ObjectStore::empty()
            .with_object(terrain_patch(5, -10.0, 30.0), &reg)
            .is_ok()
    );
    assert!(
        ObjectStore::empty()
            .with_object(terrain_patch(5, 50.0, 30.0), &reg)
            .is_err()
    );
}

#[test]
fn an_object_of_a_new_category_is_saved_and_reloaded() {
    let reg = full_registry();
    let store = ObjectStore::empty()
        .with_object(galaxy(1, 9.0e20), &reg)
        .unwrap()
        .with_object(terrain_patch(2, -5.0, 5.0), &reg)
        .unwrap();
    // Sauvegarde : liste d'objets sérialisée ; la catégorie est écrite par son identifiant texte (ADR-0011 §5).
    let saved: Vec<String> = store
        .iter()
        .map(|o| serde_json::to_string(o).unwrap())
        .collect();
    assert!(saved[0].contains("\"galaxy-test\"") && saved[1].contains("\"terrain-test\""));
    // Rechargement : mêmes objets, validés par le registre ; une catégorie inconnue est refusée avec message.
    let objects: Vec<Object> = saved
        .iter()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    let reloaded = ObjectStore::empty()
        .with_objects(objects.clone(), &reg)
        .unwrap();
    assert_eq!(
        reloaded.iter().cloned().collect::<Vec<_>>(),
        store.iter().cloned().collect::<Vec<_>>()
    );
    let without_category = registry();
    let err = ObjectStore::empty()
        .with_objects(objects, &without_category)
        .unwrap_err();
    assert_eq!(
        err,
        ModelError::UnknownCategory(CategoryId::new("galaxy-test"))
    );
    assert_eq!(err.message_key(), "model-unknown-category");
}

#[test]
fn an_object_of_a_new_category_is_selectable_and_published_through_its_own_hint() {
    let reg = full_registry();
    let store = ObjectStore::empty()
        .with_object(galaxy(1, 9.0e20), &reg)
        .unwrap()
        .with_object(terrain_patch(2, -5.0, 5.0), &reg)
        .unwrap();
    let slot = RegionSlot {
        region: Region {
            id: RegionId(0),
            name: "extragalactic".into(),
            origin: pandora_model::galactic::solar_system_origin(),
            fidelity: Fidelity::Frozen,
            primary: None,
        },
        propagator: Box::new(
            FrozenRegion::new(
                0.0,
                vec![
                    state([1.0e9, 0.0, 0.0], [0.0; 3]),
                    state([0.0; 3], [0.0; 3]),
                ],
            )
            .unwrap(),
        ) as Box<dyn RegionPropagator>,
        locals: vec![ObjectId(1), ObjectId(2)],
    };
    let world = World::from_parts(
        reg,
        store,
        vec![slot],
        0.0,
        WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads: 1,
        },
    )
    .unwrap();

    // Sélection : l'identifiant suffit ; le panneau (`state_of`) fonctionne sans connaître la catégorie.
    let selection = Selection::Object(ObjectId(1));
    let Selection::Object(id) = selection else {
        unreachable!()
    };
    let panel = world.state_of(id).unwrap();
    // Région sans primaire : état et distance « héliocentriques » sans objet (E5), l'état local reste lisible.
    assert!(panel.heliocentric.is_none() && panel.distance_to_sun_m.is_none());
    assert_eq!(
        world
            .local_state_of(id, world.time_tdb_s())
            .unwrap()
            .position_m,
        [1.0e9, 0.0, 0.0]
    );
    assert_eq!(
        world.objects().get(id).unwrap().category,
        CategoryId::new("galaxy-test")
    );

    // Publication vers le rendu : l'indice vient de la catégorie ; pas de rayon déclaré -> 0.
    let mut frame = empty_frame();
    world.publish(0.0, &mut frame).unwrap();
    assert_eq!(frame.objects.len(), 2);
    assert_eq!(frame.objects[0].hint, RenderHint::Marker);
    assert_eq!(frame.objects[0].radius_m, 0.0);
    assert_eq!(
        frame.objects[1].hint,
        RenderHint::Sphere {
            texture: Some("terrain-tex".into())
        }
    );
}

// ---------------------------------------------------------------------------- « 0 ligne de noyau modifiée »

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Identifiants de catégorie : les catégories factices de ce fichier et celles que livre `content`
/// (`docs/architecture/contrat-api-e1.1.md` § content).
const CATEGORY_LITERALS: &[&str] = &[
    "\"galaxy-test\"",
    "\"terrain-test\"",
    "\"galaxy\"",
    "\"terrain\"",
    "\"biosphere\"",
    "\"star\"",
    "\"planet\"",
    "\"dwarf-planet\"",
    "\"dwarf_planet\"",
    "\"moon\"",
    "\"asteroid\"",
    "\"test-mass\"",
    "\"test_mass\"",
    "\"spawned\"",
];

#[test]
fn the_core_names_no_category() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for krate in ["model", "world", "events", "sim"] {
        rust_files(&root.join(krate).join("src"), &mut files);
    }
    assert!(
        files.len() > 15,
        "fichiers du noyau trouvés : {}",
        files.len()
    );
    for file in files {
        let text = fs::read_to_string(&file).unwrap().replace("\r\n", "\n");
        for (n, line) in text.lines().enumerate() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            for literal in CATEGORY_LITERALS {
                assert!(
                    !line.contains(literal),
                    "{}:{} cite la catégorie {literal} : le noyau doit rester ignorant des catégories (ENF-25)",
                    file.display(),
                    n + 1
                );
            }
        }
    }
}
