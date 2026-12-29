//! E2.1 lot 5a, cas dur : échec au milieu d'un retour arrière à deux régions (ADR-0021 règle 6, ADR-0030 point 3). L'état
//! d'avant est rétabli, que l'échec vienne de la restauration de la deuxième région ou de la ré-avance.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use pandora_content::builtin;
use pandora_events::Change;
use pandora_model::galactic::solar_system_origin;
use pandora_model::{
    CategoryId, Fidelity, ModelId, Object, ObjectId, ObjectStore, PropertyKey, Provenance,
    Quantity, Region, RegionId, StateVector, Unit, keys,
};
use pandora_sim::constants::{DAY_S, GM_SUN_NOMINAL_M3_PER_S2};
use pandora_sim::{Contact, SimError};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::world::{RegionBody, RegionBuild, RegionSlot, solar_nbody_region};
use pandora_world::{PropagatorSnapshot, RegionPropagator, World, WorldConfig, WorldError};
use sha2::Sha256;

#[derive(Default)]
struct Faults {
    restore: AtomicBool,
    advance: AtomicBool,
}

struct Faulty {
    inner: Box<dyn RegionPropagator>,
    faults: Arc<Faults>,
}

fn injected() -> WorldError {
    WorldError::Sim(SimError::Invalid("panne injectée".into()))
}

impl RegionPropagator for Faulty {
    fn fidelity(&self) -> Fidelity {
        self.inner.fidelity()
    }
    fn model(&self) -> ModelId {
        self.inner.model()
    }
    fn time_tdb_s(&self) -> f64 {
        self.inner.time_tdb_s()
    }
    fn advance_to(&mut self, t: f64) -> Result<Vec<Contact>, WorldError> {
        if self.faults.advance.load(Ordering::Relaxed) {
            return Err(injected());
        }
        self.inner.advance_to(t)
    }
    fn state(&self, local: usize, t: f64) -> Result<StateVector, WorldError> {
        self.inner.state(local, t)
    }
    fn apply(&mut self, change: &Change, local: Option<usize>) -> Result<(), WorldError> {
        self.inner.apply(change, local)
    }
    fn snapshot(&self) -> Box<dyn PropagatorSnapshot> {
        self.inner.snapshot()
    }
    fn restore(&mut self, s: &dyn PropagatorSnapshot) -> Result<(), WorldError> {
        if self.faults.restore.load(Ordering::Relaxed) {
            return Err(injected());
        }
        self.inner.restore(s)
    }
    fn can_restore(&self, s: &dyn PropagatorSnapshot) -> Result<(), WorldError> {
        self.inner.can_restore(s)
    }
    fn hash_into(&self, h: &mut Sha256) {
        self.inner.hash_into(h);
    }
    fn primary_local(&self) -> Option<usize> {
        self.inner.primary_local()
    }
}

fn star(id: u64, region: u32) -> Object {
    let quantity = |value_si, unit| Quantity {
        value_si,
        unit,
        provenance: Provenance::Created {
            event: pandora_model::EventId(0),
        },
    };
    Object {
        id: ObjectId(id),
        category: CategoryId::new("star"),
        name: format!("étoile {id}"),
        horizons_id: None,
        region: RegionId(region),
        provenance: Provenance::Created {
            event: pandora_model::EventId(0),
        },
        state_provenance: Provenance::Created {
            event: pandora_model::EventId(0),
        },
        properties: [
            (
                PropertyKey::new(keys::GM),
                quantity(GM_SUN_NOMINAL_M3_PER_S2, Unit::M3PerS2),
            ),
            (PropertyKey::new(keys::RADIUS), quantity(6.957e8, Unit::M)),
        ]
        .into(),
    }
}

fn world(faults: &Arc<Faults>, faulty: u32) -> World {
    let categories = builtin().expect("registres").categories;
    let store = [star(0, 0), star(1, 1)]
        .into_iter()
        .fold(ObjectStore::empty(), |s, o| {
            s.with_object(o, &categories).expect("objet")
        });
    let slots = (0_u32..2)
        .map(|region| {
            let id = ObjectId(u64::from(region));
            let build = RegionBuild {
                non_gravity: Vec::new(),
                t0_tdb_s: 0.0,
                grid_epoch_tdb_s: 0.0,
                primary: Some(id),
                bodies: vec![RegionBody {
                    id,
                    role: pandora_model::DynamicsRole::Massive,
                    state: StateVector {
                        position_m: [0.0; 3],
                        velocity_m_per_s: [1.0e3, 0.0, 0.0],
                    },
                    gm_m3_per_s2: GM_SUN_NOMINAL_M3_PER_S2,
                    radius_m: 6.957e8,
                }],
                solar_1pn: true,
                test_mass_categories: Vec::new(),
                zonal: None,
                systems: None,
                flat_planets: Arc::default(),
            };
            let inner = solar_nbody_region(&build, 1).expect("région");
            let propagator: Box<dyn RegionPropagator> = if region == faulty {
                Box::new(Faulty {
                    inner,
                    faults: Arc::clone(faults),
                })
            } else {
                inner
            };
            RegionSlot {
                region: Region {
                    id: RegionId(region),
                    name: format!("r{region}"),
                    origin: solar_system_origin(),
                    fidelity: Fidelity::NBody,
                    primary: Some(id),
                },
                propagator,
                locals: vec![id],
            }
        })
        .collect();
    let cfg = WorldConfig {
        snapshot_policy: SnapshotPolicy::default(),
        threads: 1,
    };
    World::from_parts(categories, store, slots, 0.0, cfg).expect("monde")
}

#[test]
fn a_failure_in_the_middle_of_a_rewind_restores_the_state_before() {
    let faults = Arc::new(Faults::default());
    let mut w = world(&faults, 1);
    w.advance_to(30.0 * DAY_S).expect("avance");
    let before = w.state_hash();
    for (label, flag) in [
        ("restauration", &faults.restore),
        ("ré-avance", &faults.advance),
    ] {
        flag.store(true, Ordering::Relaxed);
        assert!(w.rewind_to(10.0 * DAY_S).is_err(), "{label}");
        flag.store(false, Ordering::Relaxed);
        assert_eq!(w.state_hash(), before, "{label}");
        assert_eq!(w.time_tdb_s(), 30.0 * DAY_S, "{label}");
    }
    w.rewind_to(10.0 * DAY_S).expect("retour");
    w.advance_to(30.0 * DAY_S).expect("ré-avance");
    assert_eq!(w.state_hash(), before);
}

/// Avance ordinaire, sans événement : un échec d'une région ne laisse pas l'autre à la nouvelle date, quelle que soit celle
/// qui échoue.
#[test]
fn a_failed_plain_advance_leaves_the_two_region_world_unchanged() {
    for faulty in [0, 1] {
        let faults = Arc::new(Faults::default());
        let mut w = world(&faults, faulty);
        w.advance_to(30.0 * DAY_S).expect("avance");
        let before = w.state_hash();
        faults.advance.store(true, Ordering::Relaxed);
        assert!(w.advance_to(60.0 * DAY_S).is_err(), "région {faulty}");
        faults.advance.store(false, Ordering::Relaxed);
        assert_eq!(w.state_hash(), before, "région {faulty}");
        assert_eq!(w.time_tdb_s(), 30.0 * DAY_S, "région {faulty}");
        w.advance_to(60.0 * DAY_S).expect("reprise");
        let mut direct = world(&Arc::new(Faults::default()), faulty);
        direct.advance_to(60.0 * DAY_S).expect("avance directe");
        assert_eq!(w.state_hash(), direct.state_hash(), "région {faulty}");
    }
}
