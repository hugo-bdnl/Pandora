//! Outils communs des tests du lot P7 : catégories de test (définies ici, hors du noyau), table de sources, propagateur
//! « N-corps » de test. Aucun import de `content` : le noyau et les tests n'enregistrent que leurs propres catégories.
#![allow(dead_code)]

use std::any::Any;
use std::collections::BTreeMap;
use std::sync::Arc;

use pandora_events::Change;
use pandora_model::{
    Category, CategoryId, CategoryRegistry, DynamicsRole, Fidelity, MessageKey, ModelId, Object,
    ObjectId, PropertyKey, PropertySpec, Provenance, Quantity, RegionId, RenderHint, Source,
    SourceId, SourceTable, StateVector, Unit,
};
use pandora_sim::{Contact, SimError};
use pandora_world::region::{PropagatorSnapshot, RegionPropagator};
use pandora_world::{FrameState, WorldError};
use sha2::Digest;

pub const GM: &str = "gm";
pub const RADIUS: &str = "radius";
pub const SRC_EPHEMERIS: SourceId = SourceId(1);
pub const SRC_IAU: SourceId = SourceId(2);

/// Catégorie de test générique : GM obligatoire pour les corps massifs, rayon facultatif.
pub struct TestCategory {
    id: &'static str,
    role: DynamicsRole,
    hint: RenderHint,
    specs: Vec<PropertySpec>,
}

impl TestCategory {
    pub fn new(id: &'static str, role: DynamicsRole, hint: RenderHint) -> Self {
        let specs = vec![
            PropertySpec {
                key: PropertyKey::new(GM),
                unit: Unit::M3PerS2,
                required: matches!(role, DynamicsRole::Massive),
                editable: true,
                min_si: 0.0,
                max_si: 1.0e30,
            },
            PropertySpec {
                key: PropertyKey::new(RADIUS),
                unit: Unit::M,
                required: false,
                editable: true,
                min_si: 0.0,
                max_si: 1.0e30,
            },
        ];
        Self {
            id,
            role,
            hint,
            specs,
        }
    }
}

impl Category for TestCategory {
    fn id(&self) -> CategoryId {
        CategoryId::new(self.id)
    }
    fn label(&self) -> MessageKey {
        MessageKey::from_static("category-test")
    }
    fn properties(&self) -> &[PropertySpec] {
        &self.specs
    }
    fn dynamics_role(&self) -> DynamicsRole {
        self.role
    }
    fn render_hint(&self, _object: &Object) -> RenderHint {
        self.hint.clone()
    }
}

/// Registre de test : `star`, `planet` (massifs, sphères), `speck` (masse-test, point).
pub fn registry() -> CategoryRegistry {
    CategoryRegistry::new()
        .register(Arc::new(TestCategory::new(
            "star",
            DynamicsRole::Massive,
            RenderHint::Sphere { texture: None },
        )))
        .unwrap()
        .register(Arc::new(TestCategory::new(
            "planet",
            DynamicsRole::Massive,
            RenderHint::Sphere {
                texture: Some("tex".into()),
            },
        )))
        .unwrap()
        .register(Arc::new(TestCategory::new(
            "speck",
            DynamicsRole::TestMass,
            RenderHint::Point,
        )))
        .unwrap()
}

pub fn sources() -> SourceTable {
    let mk = |id: SourceId, name: &str| Source {
        id,
        citation: format!("citation {name}"),
        url: format!("https://example.invalid/{name}"),
        retrieved_utc: "2026-10-27".into(),
        licence: "test".into(),
    };
    SourceTable::from_sources([mk(SRC_EPHEMERIS, "ephemeris"), mk(SRC_IAU, "iau")]).unwrap()
}

pub fn real(source: SourceId) -> Provenance {
    Provenance::Real { source }
}

pub fn quantity(value_si: f64, unit: Unit, source: SourceId) -> Quantity {
    Quantity {
        value_si,
        unit,
        provenance: real(source),
    }
}

/// Objet de test avec GM et rayon sourcés.
pub fn object(id: u64, category: &str, name: &str, region: u32, gm: f64, radius: f64) -> Object {
    let mut properties = BTreeMap::new();
    properties.insert(
        PropertyKey::new(GM),
        quantity(gm, Unit::M3PerS2, SRC_EPHEMERIS),
    );
    properties.insert(PropertyKey::new(RADIUS), quantity(radius, Unit::M, SRC_IAU));
    Object {
        id: ObjectId(id),
        category: CategoryId::new(category),
        name: name.to_owned(),
        horizons_id: Some(id.to_string()),
        region: RegionId(region),
        provenance: real(SRC_EPHEMERIS),
        state_provenance: real(SRC_EPHEMERIS),
        properties,
    }
}

pub fn state(position_m: [f64; 3], velocity_m_per_s: [f64; 3]) -> StateVector {
    StateVector {
        position_m,
        velocity_m_per_s,
    }
}

pub fn empty_frame() -> FrameState {
    FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    }
}

pub fn bits(v: [f64; 3]) -> [u64; 3] {
    v.map(f64::to_bits)
}

/// Propagateur « N-corps » de test : mouvement uniforme par pas fixes de 1000 s ; l'état dépend de l'instant et de
/// lui seul. Il joue le rôle du système solaire (région `NBody`) dans les tests d'indépendance : ce que l'on prouve,
/// c'est que `World` ne mélange jamais les régions, pas la justesse d'IAS15 (lot P3).
#[derive(Clone)]
pub struct DriftNBody {
    pub time_tdb_s: f64,
    pub states: Vec<StateVector>,
    pub steps_taken: u64,
}

pub const DRIFT_STEP_S: f64 = 1000.0;

impl DriftNBody {
    pub fn new(time_tdb_s: f64, states: Vec<StateVector>) -> Self {
        Self {
            time_tdb_s,
            states,
            steps_taken: 0,
        }
    }
}

struct DriftSnapshot(DriftNBody);

impl PropagatorSnapshot for DriftSnapshot {
    fn bytes(&self) -> usize {
        self.0.states.len() * std::mem::size_of::<StateVector>()
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl RegionPropagator for DriftNBody {
    fn fidelity(&self) -> Fidelity {
        Fidelity::NBody
    }
    fn model(&self) -> ModelId {
        ModelId("drift-test".into())
    }
    fn time_tdb_s(&self) -> f64 {
        self.time_tdb_s
    }
    fn advance_to(&mut self, t_tdb_s: f64) -> Result<Vec<Contact>, WorldError> {
        while self.time_tdb_s < t_tdb_s {
            let dt = DRIFT_STEP_S.min(t_tdb_s - self.time_tdb_s);
            for s in &mut self.states {
                for k in 0..3 {
                    s.position_m[k] += s.velocity_m_per_s[k] * dt;
                }
            }
            self.time_tdb_s += dt;
            self.steps_taken += 1;
        }
        Ok(Vec::new())
    }
    fn state(&self, local: usize, t_tdb_s: f64) -> Result<StateVector, WorldError> {
        let s = self
            .states
            .get(local)
            .ok_or_else(|| WorldError::Sim(SimError::Invalid(format!("local {local}"))))?;
        let dt = t_tdb_s - self.time_tdb_s;
        Ok(StateVector {
            position_m: [0, 1, 2].map(|k| s.position_m[k] + s.velocity_m_per_s[k] * dt),
            velocity_m_per_s: s.velocity_m_per_s,
        })
    }
    fn apply(&mut self, _change: &Change, _local: Option<usize>) -> Result<(), WorldError> {
        Ok(())
    }
    fn snapshot(&self) -> Box<dyn PropagatorSnapshot> {
        Box::new(DriftSnapshot(self.clone()))
    }
    fn restore(&mut self, s: &dyn PropagatorSnapshot) -> Result<(), WorldError> {
        let snap = s.as_any().downcast_ref::<DriftSnapshot>().ok_or_else(|| {
            WorldError::Sim(SimError::Invalid("snapshot d'un autre propagateur".into()))
        })?;
        *self = snap.0.clone();
        Ok(())
    }
    fn hash_into(&self, h: &mut sha2::Sha256) {
        h.update(b"drift-test");
        h.update(self.time_tdb_s.to_bits().to_le_bytes());
        for s in &self.states {
            for v in s.position_m.into_iter().chain(s.velocity_m_per_s) {
                h.update(v.to_bits().to_le_bytes());
            }
        }
    }
}

/// Registre de catégories du monde du produit pour les tests : les catégories massives de `bodies.json` et la
/// catégorie des masses-tests du constructeur de production (`TEST_MASS_CATEGORY`, lot P4b). Aucun import de `content`.
pub fn product_registry() -> CategoryRegistry {
    let massive = |id| {
        Arc::new(TestCategory::new(
            id,
            DynamicsRole::Massive,
            RenderHint::Sphere { texture: None },
        )) as Arc<dyn Category>
    };
    let mut r = CategoryRegistry::new();
    for id in ["star", "planet", "moon", "dwarf_planet", "asteroid"] {
        r = r.register(massive(id)).unwrap();
    }
    r.register(Arc::new(TestCategory::new(
        pandora_data::testmasses::TEST_MASS_CATEGORY,
        DynamicsRole::TestMass,
        RenderHint::Point,
    )))
    .unwrap()
}
