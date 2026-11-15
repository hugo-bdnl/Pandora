//! Lot P7, CA-52 (volet noyau) : critère d'ENF-23 et reprise de CA-16 de la spec 002 (10⁴ objets, 3 ordres de visite,
//! hachage identique, version + 1 différente), côté `world` : les objets générés deviennent des `Object` avec la
//! provenance « généré » (graine + version), et le monde assemblé a le même hachage d'état quel que soit l'ordre de
//! visite. Les valeurs de référence du générateur et le test d'ordre sur `params_hash` sont dans
//! `crates/procgen/tests/reference_values.rs` (lot P1, porté) ; l'avertissement d'import « version de générateur
//! différente » est `scenario::ImportWarning::GeneratorVersion` (lot P8).

mod support;

use std::collections::BTreeMap;
use std::sync::Arc;

use pandora_coords::glam::DVec3;
use pandora_coords::{CELL_SIZE_M, UniversePos};
use pandora_model::{
    BadgeKind, Category, CategoryId, CategoryRegistry, DynamicsRole, Fidelity, MessageKey, Object,
    ObjectId, ObjectStore, PropertyKey, PropertySpec, Provenance, Quantity, Region, RegionId,
    RenderHint, SourceTable, StateVector, Unit,
};
use pandora_procgen::{
    GENERATOR_ID, GENERATOR_VERSION, GalaxyObject, VisitOrder, generate, generate_table,
    params_hash,
};
use pandora_world::FrozenRegion;
use pandora_world::region::RegionPropagator;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::world::{RegionSlot, World, WorldConfig};

const SEED: u64 = 42;
const REGIONS: u64 = 10;
const PER_REGION: u64 = 1000;

/// Catégorie des objets générés, définie ici : le noyau n'en connaît aucune.
struct Generated;

impl Category for Generated {
    fn id(&self) -> CategoryId {
        CategoryId::new("generated-test")
    }
    fn label(&self) -> MessageKey {
        MessageKey::from_static("category-generated-test")
    }
    fn properties(&self) -> &[PropertySpec] {
        static SPECS: std::sync::OnceLock<Vec<PropertySpec>> = std::sync::OnceLock::new();
        SPECS.get_or_init(|| {
            ["luminosity", "color"]
                .into_iter()
                .map(|key| PropertySpec {
                    key: PropertyKey::new(key),
                    unit: Unit::Dimensionless,
                    required: true,
                    editable: false,
                    min_si: 0.0,
                    max_si: 1.0,
                })
                .collect()
        })
    }
    fn dynamics_role(&self) -> DynamicsRole {
        DynamicsRole::Static
    }
    fn render_hint(&self, _object: &Object) -> RenderHint {
        RenderHint::Point
    }
}

fn pos_of(o: &GalaxyObject) -> UniversePos {
    UniversePos {
        cell: o.cell,
        offset_m: DVec3::from_array(o.offset_m),
    }
    .try_normalize()
    .unwrap()
}

fn generated_provenance(version: u32) -> Provenance {
    Provenance::Generated {
        generator: GENERATOR_ID.to_owned(),
        version,
        seed: SEED,
    }
}

fn dimensionless(value: f64, version: u32) -> Quantity {
    Quantity {
        value_si: value,
        unit: Unit::Dimensionless,
        provenance: generated_provenance(version),
    }
}

/// Assemble un monde : une région figée par région procédurale, objets dans l'ordre canonique.
fn world_from(table: &[GalaxyObject], version: u32, insertion: VisitOrder) -> World {
    let categories = CategoryRegistry::new()
        .register(Arc::new(Generated))
        .unwrap();
    let mut objects = Vec::with_capacity(table.len());
    let mut slots = Vec::new();
    for (region, chunk) in table.chunks(PER_REGION as usize).enumerate() {
        let origin = pos_of(&chunk[0]);
        let mut states = Vec::new();
        let mut locals = Vec::new();
        for (k, g) in chunk.iter().enumerate() {
            let id = ObjectId(region as u64 * PER_REGION + k as u64);
            let mut properties = BTreeMap::new();
            properties.insert(
                PropertyKey::new("luminosity"),
                dimensionless(g.luminosity_rel, version),
            );
            properties.insert(PropertyKey::new("color"), dimensionless(g.color_u, version));
            objects.push(Object {
                id,
                category: CategoryId::new("generated-test"),
                name: format!("generated-{}", id.0),
                horizons_id: None,
                region: RegionId(region as u32),
                provenance: generated_provenance(version),
                state_provenance: generated_provenance(version),
                properties,
            });
            let local = UniversePos::delta_m(origin, pos_of(g));
            states.push(StateVector {
                position_m: local.to_array(),
                velocity_m_per_s: [0.0; 3],
            });
            locals.push(id);
        }
        slots.push(RegionSlot {
            region: Region {
                id: RegionId(region as u32),
                name: format!("procedural-{region}"),
                origin,
                fidelity: Fidelity::Frozen,
                primary: None,
            },
            propagator: Box::new(FrozenRegion::new(0.0, states).unwrap())
                as Box<dyn RegionPropagator>,
            locals,
        });
    }
    // Insertion dans l'ordre de visite : le magasin et le monde ne doivent pas en dépendre.
    let visited: Vec<_> = insertion
        .indices(objects.len() as u64)
        .into_iter()
        .map(|i| objects[i as usize].clone())
        .collect();
    let store = ObjectStore::empty()
        .with_objects(visited, &categories)
        .unwrap();
    World::from_parts(
        categories,
        store,
        slots,
        0.0,
        WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads: 1,
        },
    )
    .unwrap()
}

fn world_for(order: VisitOrder, version: u32) -> World {
    world_from(
        &generate_table(SEED, REGIONS, PER_REGION, version, order),
        version,
        order,
    )
}

#[test]
fn ten_thousand_objects_in_three_visit_orders_give_the_same_world() {
    let version = GENERATOR_VERSION;
    let reference = world_for(VisitOrder::Forward, version).state_hash();
    for order in [
        VisitOrder::Reverse,
        VisitOrder::Shuffle(42),
        VisitOrder::Shuffle(7),
        VisitOrder::Forward,
    ] {
        assert_eq!(
            world_for(order, version).state_hash(),
            reference,
            "ordre {order:?}"
        );
    }
    // Reprise de CA-16 : paramètres bit-identiques et version + 1 différente.
    let params = |order, v| params_hash(&generate_table(SEED, REGIONS, PER_REGION, v, order));
    assert_eq!(
        params(VisitOrder::Forward, version),
        params(VisitOrder::Reverse, version)
    );
    assert_eq!(
        params(VisitOrder::Forward, version),
        params(VisitOrder::Shuffle(42), version)
    );
    assert_ne!(
        params(VisitOrder::Forward, version),
        params(VisitOrder::Forward, version + 1)
    );
    assert_ne!(
        world_for(VisitOrder::Forward, version + 1).state_hash(),
        reference,
        "version + 1 : monde différent"
    );
}

#[test]
fn an_object_is_a_pure_function_of_seed_region_index_and_version() {
    let version = GENERATOR_VERSION;
    let table = generate_table(SEED, REGIONS, PER_REGION, version, VisitOrder::Forward);
    // Accès isolé, sans visiter les autres objets : même résultat que dans la table.
    for slot in (0..table.len() as u64).step_by(97) {
        let (region, index) = (slot / PER_REGION, slot % PER_REGION);
        assert_eq!(generate(SEED, region, index, version), table[slot as usize]);
    }
}

#[test]
fn generated_objects_carry_their_seed_and_version() {
    let table = generate_table(SEED, 2, 5, GENERATOR_VERSION, VisitOrder::Shuffle(3));
    let w = world_from(&table, GENERATOR_VERSION, VisitOrder::Forward);
    let sources = SourceTable::default(); // `Generated` ne cite aucune source.
    assert!(w.objects().provenance_gaps(&sources).is_empty());
    for o in w.objects().iter() {
        assert_eq!(o.provenance.badge(), BadgeKind::Generated);
        assert_eq!(o.provenance, generated_provenance(GENERATOR_VERSION));
        let state = w.state_of(o.id).unwrap();
        assert_eq!(state.provenance.badge(), BadgeKind::Generated);
    }
}

#[test]
fn cells_of_procgen_and_coords_agree_and_regions_stay_compact() {
    assert_eq!(pandora_procgen::generator::CELL_SIZE_M, CELL_SIZE_M);
    let table = generate_table(
        SEED,
        REGIONS,
        PER_REGION,
        GENERATOR_VERSION,
        VisitOrder::Forward,
    );
    // Objets d'une même région : écart par axe <= 2 x 10^18 m (demi-étendue d'objet de la spec 002 § 2.3).
    for chunk in table.chunks(PER_REGION as usize) {
        let origin = pos_of(&chunk[0]);
        for g in chunk {
            let d = UniversePos::delta_m(origin, pos_of(g));
            assert!(d.abs().max_element() <= 2.0e18 + 1.0, "{d:?}");
        }
    }
}
