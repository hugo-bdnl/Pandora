//! Outils communs des tests du lot P5a : monde du système solaire à 18 masses-tests (échantillon versionné), registres
//! d'événements (types livrés de `content` et types factices pour les cas que les types livrés interdisent), comparaisons.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use pandora_data::testmasses::{TestMassIndex, TestMassSet, load_index_of};
use pandora_data::{DataRoot, DataSet, calendar, load, load_e11_scene, locate_root};
use pandora_events::{
    Change, EventContext, EventError, EventKind, EventLog, EventOutcome, EventRegistry, EventType,
    Registries,
};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{
    CategoryId, EventId, Object, ObjectId, Provenance, Quantity, RegionId, StateVector, Unit,
};
use pandora_model::{DynamicsRole, PropertyKey};
use pandora_sim::constants::DAY_S;
use pandora_sim::{ForceKernel, ForceModel, Ias15, Ias15Config};
use pandora_world::region::nbody::{NBodyRegion, default_step_params};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::solar_initial_conditions;
use pandora_world::world::RegionBuild;
use pandora_world::{SolarBuild, World, WorldConfig};
use serde_json::{Value, json};

pub struct Fixture {
    pub root: DataRoot,
    pub ds: DataSet,
    pub index: Arc<TestMassIndex>,
}

impl Fixture {
    /// Le monde du produit : les 26 corps massifs (E1.2 lot 1a).
    pub fn load() -> Self {
        Self::with(load)
    }

    /// La scène d'E1.1 (14 corps, barycentres de système) pour les binaires dont le critère est celui d'E1.1 (REBOUND,
    /// tables T16, nombres de corps figés) ; chaque binaire qui l'emploie en donne la raison.
    pub fn load_e11() -> Self {
        Self::with(load_e11_scene)
    }

    fn with(loader: fn(&DataRoot) -> Result<DataSet, pandora_data::DataError>) -> Self {
        let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let root = locate_root(Some(&dir), Path::new(".")).expect("racine des données");
        let ds = loader(&root).expect("chargement");
        let index = load_index_of(&root, &ds.sources, TestMassSet::Sample).expect("échantillon");
        assert_eq!(index.entries.len(), 18, "l'échantillon versionné");
        Self {
            root,
            ds,
            index: Arc::new(index),
        }
    }
}

/// T0 des tests : 2026-01-01 00:00 TDB (nœud de la grille Horizons, les blocs de 32 jours partent de là).
pub fn t0() -> f64 {
    calendar::jan_1_tdb_s(2026)
}

/// `days` jours après T0.
pub fn t(days: f64) -> f64 {
    t0() + days * DAY_S
}

pub fn default_policy() -> SnapshotPolicy {
    SnapshotPolicy::default()
}

/// Ancre seule : aucune place « événement », « récent » ni « historique ».
pub fn anchor_only() -> SnapshotPolicy {
    SnapshotPolicy {
        event_slots: 0,
        recent_slots: 0,
        history_slots: 0,
        ..SnapshotPolicy::default()
    }
}

/// Peu de places et un plafond bas.
pub fn tight_policy() -> SnapshotPolicy {
    SnapshotPolicy {
        event_slots: 2,
        recent_slots: 2,
        history_slots: 1,
        hard_cap_bytes: 64 * 1024,
        ..SnapshotPolicy::default()
    }
}

// ------------------------------------------------------------------------------------------ types factices

type ApplyFn = fn(&Value, &EventContext<'_>) -> Result<EventOutcome, EventError>;

/// Type d'événement de test : `apply` est une fonction libre ; `assign` attribue `payload.object` à la saisie.
struct Fake {
    kind: &'static str,
    apply: ApplyFn,
    assign: bool,
}

impl EventType for Fake {
    fn kind(&self) -> EventKind {
        EventKind(self.kind.to_owned())
    }

    fn schema_version(&self) -> u32 {
        1
    }

    fn validate(&self, _: &Value, _: &EventContext<'_>) -> Result<(), EventError> {
        Ok(())
    }

    fn apply(&self, payload: &Value, ctx: &EventContext<'_>) -> Result<EventOutcome, EventError> {
        (self.apply)(payload, ctx)
    }

    fn migrate(&self, _: u32, payload: Value) -> Result<Value, EventError> {
        Ok(payload)
    }

    fn created_object_ids(&self, payload: &Value) -> Vec<u64> {
        if self.assign {
            payload["object"].as_u64().into_iter().collect()
        } else {
            Vec::new()
        }
    }

    fn assign_object_ids(
        &self,
        mut payload: Value,
        first_free: u64,
    ) -> Result<(Value, u64), EventError> {
        if !self.assign {
            return Ok((payload, first_free));
        }
        payload["object"] = json!(first_free);
        Ok((payload, first_free + 1))
    }
}

fn state_of(v: &Value) -> StateVector {
    serde_json::from_value(v.clone()).expect("état")
}

fn quantity(value_si: f64, unit: Unit, ctx: &EventContext<'_>) -> Quantity {
    Quantity {
        value_si,
        unit,
        provenance: Provenance::Created { event: ctx.event },
    }
}

pub fn runtime_object(id: u64, category: &str, gm: Option<f64>, ctx: &EventContext<'_>) -> Object {
    let mut properties = std::collections::BTreeMap::new();
    if let Some(gm) = gm {
        properties.insert(
            pandora_model::PropertyKey::new("gm"),
            quantity(gm, Unit::M3PerS2, ctx),
        );
    }
    Object {
        id: ObjectId(id),
        category: CategoryId::new(category),
        name: format!("runtime-{id}"),
        horizons_id: None,
        region: RegionId(0),
        provenance: Provenance::Created { event: ctx.event },
        state_provenance: Provenance::Created { event: ctx.event },
        properties,
    }
}

/// `fake-add` : ajoute une masse-test `payload.object` (attribué à la saisie) à `payload.state`. Facultatifs :
/// `category` (défaut `test_mass`), `gm`.
fn fake_add(payload: &Value, ctx: &EventContext<'_>) -> Result<EventOutcome, EventError> {
    let id = payload["object"].as_u64().expect("objet attribué");
    let category = payload["category"].as_str().unwrap_or("test_mass");
    let mut object = runtime_object(id, category, payload["gm"].as_f64(), ctx);
    // `provenance: "estimated"` : un objet ajouté SANS provenance `Created` (le monde ne doit pas la lire).
    if payload["provenance"].as_str() == Some("estimated") {
        let estimated = Provenance::Estimated {
            model: pandora_model::ModelId("test".to_owned()),
        };
        object.provenance = estimated.clone();
        object.state_provenance = estimated;
    }
    Ok(EventOutcome {
        changes: vec![Change::AddObject {
            object,
            state: Some(state_of(&payload["state"])),
        }],
        report: None,
    })
}

/// `fake-two` : `SetState` de `payload.a` (état `state`) puis de `payload.b` (état `state_b`, défaut `state` ; la cible
/// peut ne pas exister).
fn fake_two(payload: &Value, _: &EventContext<'_>) -> Result<EventOutcome, EventError> {
    let state = state_of(&payload["state"]);
    let state_b = payload.get("state_b").map_or(state, state_of);
    let set = |key: &str, state| Change::SetState {
        id: ObjectId(payload[key].as_u64().expect("cible")),
        state,
    };
    Ok(EventOutcome {
        changes: vec![set("a", state), set("b", state_b)],
        report: None,
    })
}

/// Nombre de corps massifs du monde du produit (E1.2 lot 1a : 26) ; la scène d'E1.1 en a 14. Les masses-tests ont les
/// identifiants `MASSIVE_BODIES..` et, dans la région, les indices locaux `MASSIVE_BODIES..`.
pub const MASSIVE_BODIES: usize = 26;

/// Corps massif utilisé par `fake-changes` (la Terre dans `bodies.json`).
pub const MASSIVE: ObjectId = ObjectId(3);

/// `fake-changes` : `payload.list` nomme les changements, `payload.tm` la masse-test visée.
fn fake_changes(payload: &Value, ctx: &EventContext<'_>) -> Result<EventOutcome, EventError> {
    let tm = ObjectId(payload["tm"].as_u64().expect("masse-test"));
    let massive = ObjectId(payload["massive"].as_u64().unwrap_or(MASSIVE.0));
    let state = state_of(&payload["state"]);
    let mut changes = Vec::new();
    for name in payload["list"].as_array().expect("liste") {
        let name = name.as_str().expect("nom");
        changes.push(match name {
            "tm_set_state" => Change::SetState { id: tm, state },
            "tm_set_property" => Change::SetProperty {
                id: tm,
                key: pandora_model::PropertyKey::new("mass"),
                quantity: quantity(1.0e12, Unit::Kg, ctx),
            },
            "tm_remove" => Change::RemoveObject { id: tm },
            "tm_add" => Change::AddObject {
                object: runtime_object(1 << 40, "test_mass", None, ctx),
                state: Some(state),
            },
            "massive_set_gm" => Change::SetProperty {
                id: massive,
                key: pandora_model::PropertyKey::new("gm"),
                quantity: quantity(4.0e14, Unit::M3PerS2, ctx),
            },
            "massive_set_radius" => Change::SetProperty {
                id: massive,
                key: pandora_model::PropertyKey::new("radius"),
                quantity: quantity(6.0e6, Unit::M, ctx),
            },
            "massive_set_state" => Change::SetState { id: massive, state },
            "massive_remove" => Change::RemoveObject { id: massive },
            "massive_add" => Change::AddObject {
                object: runtime_object(1 << 41, "planet", Some(1.0e12), ctx),
                state: Some(state),
            },
            "set_fidelity" => Change::SetFidelity {
                region: RegionId(0),
                level: pandora_model::Fidelity::Analytic,
            },
            other => panic!("changement inconnu : {other}"),
        });
    }
    Ok(EventOutcome {
        changes,
        report: None,
    })
}

/// Registres de `content::builtin()` (catégories livrées, `modify-body`, `remove-body`) et les types factices
/// `fake-add`, `fake-two`, `fake-changes`, pour ce que les types livrés interdisent.
pub fn registries() -> Registries {
    let categories = pandora_content::builtin()
        .expect("registres livrés")
        .categories;
    registries_with(categories)
}

/// Comme [`registries`] avec des catégories données (catégorie `Static` d'un test de classification).
pub fn registries_with(categories: pandora_model::CategoryRegistry) -> Registries {
    let fake = |kind, apply, assign| {
        Arc::new(Fake {
            kind,
            apply,
            assign,
        })
    };
    let events = EventRegistry::new()
        .register(Arc::new(pandora_content::events::ModifyBody))
        .and_then(|r| r.register(Arc::new(pandora_content::events::RemoveBody)))
        // Lot P6c2 : un contact devient un événement `impact` (le type livré, jamais un type factice).
        .and_then(|r| r.register(Arc::new(pandora_content::events::Impact)))
        .and_then(|r| r.register(fake("fake-add", fake_add, true)))
        .and_then(|r| r.register(fake("fake-two", fake_two, false)))
        .and_then(|r| r.register(fake("fake-changes", fake_changes, false)))
        .expect("registre");
    Registries { categories, events }
}

// ----------------------------------------------------------------------------------------------- mondes

pub fn config(threads: usize, policy: SnapshotPolicy) -> WorldConfig {
    WorldConfig {
        snapshot_policy: policy,
        threads,
    }
}

/// Le monde du système solaire à `t0()`, 14 corps massifs et 18 masses-tests, registres livrés + factices.
pub fn new_world(fx: &Fixture, threads: usize, policy: SnapshotPolicy) -> World {
    new_world_at(fx, t0(), threads, policy)
}

/// Comme [`new_world`] à l'instant `at` (nœud de la grille Horizons).
pub fn new_world_at(fx: &Fixture, at: f64, threads: usize, policy: SnapshotPolicy) -> World {
    new_world_with(fx, at, threads, policy, Some(Arc::clone(&fx.index)))
}

/// Monde du système solaire sans aucune masse-test.
pub fn new_bare_world(fx: &Fixture, threads: usize) -> World {
    new_bare_world_at(fx, t0(), threads)
}

/// Monde du système solaire sans masse-test à l'instant `at`.
pub fn new_bare_world_at(fx: &Fixture, at: f64, threads: usize) -> World {
    new_world_with(fx, at, threads, default_policy(), None)
}

/// Monde à 18 masses-tests avec des registres donnés (catégories particulières d'un test).
pub fn new_world_registries(fx: &Fixture, registries: Registries) -> World {
    let build = SolarBuild {
        root: &fx.root,
        ds: &fx.ds,
        test_masses: Some(Arc::clone(&fx.index)),
        origin: solar_system_origin(),
        cfg: config(2, default_policy()),
    };
    World::new_solar(Arc::new(registries), &build, t0(), &mut |_| {}).expect("monde")
}

fn new_world_with(
    fx: &Fixture,
    at: f64,
    threads: usize,
    policy: SnapshotPolicy,
    index: Option<Arc<TestMassIndex>>,
) -> World {
    let build = SolarBuild {
        root: &fx.root,
        ds: &fx.ds,
        test_masses: index,
        origin: solar_system_origin(),
        cfg: config(threads, policy),
    };
    World::new_solar(Arc::new(registries()), &build, at, &mut |_| {}).expect("monde")
}

/// Monde de référence (EF-15) : monde neuf avec exactement les enveloppes de `log` (ids et `seq` conservés).
pub fn reference(fx: &Fixture, threads: usize, policy: SnapshotPolicy, log: EventLog) -> World {
    new_world(fx, threads, policy)
        .with_event_log(log)
        .expect("journal de référence")
}

/// Identifiants des masses-tests du monde, croissants.
pub fn tm_ids(w: &World) -> Vec<ObjectId> {
    w.objects()
        .iter()
        .filter(|o| o.category.0 == "test_mass")
        .map(|o| o.id)
        .collect()
}

pub fn all_objects(w: &World) -> Vec<Object> {
    w.objects().iter().cloned().collect()
}

/// Avance par tranches de `step_days` jusqu'à `to`, en comptant `compute_s` de calcul par tranche (cadence des snapshots).
pub fn advance_sliced(w: &mut World, to: f64, step_days: f64, compute_s: f64) {
    while w.time_tdb_s() < to {
        let next = to.min(w.time_tdb_s() + step_days * DAY_S);
        w.advance_to(next).expect("avance");
        w.account_compute(compute_s);
    }
}

/// Un état dynamique d'une masse-test lointaine du plan et des planètes, décalé par `k`.
pub fn state_json(k: f64) -> Value {
    json!({
        "position_m": [2.0e11 + k * 1.0e9, 1.0e11, 6.0e10],
        "velocity_m_per_s": [-5.0e3, 2.5e4 + k * 10.0, 1.0e3],
    })
}

pub fn modify_state(id: ObjectId, k: f64) -> Value {
    json!({ "object": id.0, "state": state_json(k) })
}

pub fn modify_mass(id: ObjectId, kg: f64) -> Value {
    json!({ "object": id.0, "properties": [{ "key": "mass", "value_si": kg, "unit": "Kg" }] })
}

pub fn kind(k: &str) -> EventKind {
    EventKind(k.to_owned())
}

/// Bits de l'état héliocentrique publié d'un objet à l'instant courant du monde.
pub fn state_bits(w: &World, id: ObjectId) -> Vec<u64> {
    let s = w.state_of(id).expect("état");
    // Sans primaire (Soleil retiré) l'état « héliocentrique » est sans objet : repère local de la région.
    let helio = s
        .heliocentric
        .or_else(|| w.local_state_of(id, w.time_tdb_s()))
        .expect("état");
    helio
        .position_m
        .iter()
        .chain(&helio.velocity_m_per_s)
        .map(|v| v.to_bits())
        .collect()
}

/// Deux mondes sont le même : instant, hachage D7, objets (provenances comprises), journal.
pub fn assert_same(a: &World, b: &World, what: &str) {
    assert_eq!(
        a.time_tdb_s().to_bits(),
        b.time_tdb_s().to_bits(),
        "{what} : instant"
    );
    assert_eq!(a.state_hash(), b.state_hash(), "{what} : hachage D7");
    assert_eq!(all_objects(a), all_objects(b), "{what} : objets");
    assert_eq!(a.event_log(), b.event_log(), "{what} : journal");
}

pub fn id_of(w: &World, e: EventId) -> u64 {
    w.event_log().get(e).expect("événement").payload["object"]
        .as_u64()
        .expect("objet")
}

/// Région N-corps concrète, construite comme le monde de production (mêmes conditions initiales).
pub fn region_build(fx: &Fixture, at: f64) -> RegionBuild {
    let init = solar_initial_conditions(&fx.root, &fx.ds, Some(&fx.index), at, 1, &mut |_| {})
        .expect("conditions initiales");
    let registry = pandora_content::builtin().unwrap().categories;
    let property = |o: &pandora_model::Object, key: &str| {
        o.properties
            .get(&PropertyKey::new(key))
            .map_or(0.0, |q| q.value_si)
    };
    RegionBuild {
        non_gravity: Vec::new(),
        flat_planets: Default::default(),
        zonal: None,
        systems: None,
        t0_tdb_s: init.t0_tdb_s,
        grid_epoch_tdb_s: init.grid_epoch_tdb_s,
        primary: Some(init.objects[0].0.id),
        solar_1pn: true,
        test_mass_categories: registry
            .iter()
            .filter(|c| c.dynamics_role() == DynamicsRole::TestMass)
            .map(|c| c.id())
            .collect(),
        bodies: init
            .objects
            .iter()
            .map(|(o, s)| pandora_world::world::RegionBody {
                id: o.id,
                role: registry.get(&o.category).unwrap().dynamics_role(),
                state: *s,
                gm_m3_per_s2: property(o, "gm"),
                radius_m: property(o, "radius"),
            })
            .collect(),
    }
}

pub fn concrete_region(build: &RegionBuild) -> NBodyRegion<Ias15> {
    NBodyRegion::new(
        build,
        Ias15::new(Ias15Config::default()).unwrap(),
        ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn: true,
        },
        default_step_params(build.grid_epoch_tdb_s, pandora_sim::constants::DEFAULT_EPS),
        1,
    )
    .expect("région")
}
