//! Outils communs des tests d'impact du lot P6c2 : monde synthétique Soleil, Terre, Lune (registres livrés de
//! `content::builtin()`), corps de passage, région de référence construite comme celle du monde, résolution du
//! contact par cette région (états exacts à `t_c`).
//!
//! Valeurs : GM Terre 3,986 004 355 07e14 et GM Lune 4,902 800 118e12 m^3/s^2 (constantes.md § masses, DE440) ;
//! rayons Terre 6 371 008,4 m, Lune 1 737 400 m, Soleil 6,957e8 m (constantes.md § rayons) ; GM Mars 4,282 837e13.
//! Les distances de départ, vitesses d'approche et phases sont des paramètres de scène.
#![allow(dead_code)]

use std::sync::Arc;

use pandora_data::InitialConditions;
use pandora_events::{EventEnvelope, EventKind, EventOrigin};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{
    CategoryRegistry, DynamicsRole, EventId, Object, ObjectId, PropertyKey, Provenance, Quantity,
    RegionId, StateVector, Unit,
};
use pandora_sim::constants::{AU_M, GM_SUN_M3_PER_S2};
use pandora_sim::det_math::{cos, sin};
use pandora_sim::testmass::TestMassProps;
use pandora_sim::tidal::impact_mass_m3_per_s2;
use pandora_world::World;
use pandora_world::region::{Occurrence, RegionPropagator};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::world::{RegionBody, RegionBuild, WorldConfig, solar_nbody_region};

pub const GM_EARTH: f64 = 3.986_004_355_07e14;
pub const GM_MOON: f64 = 4.902_800_118e12;
pub const GM_MARS: f64 = 4.282_837e13;
pub const R_SUN_M: f64 = 6.957e8;
pub const R_EARTH_M: f64 = 6_371_008.4;
pub const R_MOON_M: f64 = 1_737_400.0;
pub const R_MARS_M: f64 = 3_389_500.0;
pub const MOON_DISTANCE_M: f64 = 3.844e8;
pub const EARTH_PHASE_RAD: f64 = 0.3;
pub const MOON_PHASE_RAD: f64 = 4.141_592_653_589_793;
/// Vitesse d'approche d'une masse-test sur la Lune, m/s, et distance de départ au-dessus d'elle, m.
pub const STRIKE_SPEED_M_PER_S: f64 = 5.0e3;
pub const STRIKE_DISTANCE_M: f64 = 5.0e7;

pub const SUN: u64 = 0;
pub const EARTH: u64 = 1;
pub const MOON: u64 = 2;

pub type Vec3 = [f64; 3];

pub fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn norm(a: Vec3) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

pub fn st(position_m: Vec3, velocity_m_per_s: Vec3) -> StateVector {
    StateVector {
        position_m,
        velocity_m_per_s,
    }
}

pub fn circular(center: &StateVector, gm: f64, radius_m: f64, phase: f64) -> StateVector {
    let v = (gm / radius_m).sqrt();
    st(
        add(
            center.position_m,
            [radius_m * cos(phase), radius_m * sin(phase), 0.0],
        ),
        add(
            center.velocity_m_per_s,
            [-v * sin(phase), v * cos(phase), 0.0],
        ),
    )
}

pub fn quantity(value_si: f64, unit: Unit) -> Quantity {
    Quantity {
        value_si,
        unit,
        provenance: Provenance::Created { event: EventId(0) },
    }
}

pub fn object(
    id: u64,
    category: &str,
    horizons: Option<&str>,
    props: &[(&str, f64, Unit)],
) -> Object {
    Object {
        id: ObjectId(id),
        category: pandora_model::CategoryId::new(category),
        name: format!("o{id}"),
        horizons_id: horizons.map(str::to_owned),
        region: RegionId(0),
        provenance: Provenance::Created { event: EventId(0) },
        state_provenance: Provenance::Created { event: EventId(0) },
        properties: props
            .iter()
            .map(|(k, v, u)| (PropertyKey::new(k), quantity(*v, *u)))
            .collect(),
    }
}

pub fn massive(
    id: u64,
    category: &str,
    gm: f64,
    radius_m: f64,
    s: StateVector,
) -> (Object, StateVector) {
    let props = [("gm", gm, Unit::M3PerS2), ("radius", radius_m, Unit::M)];
    (object(id, category, None, &props), s)
}

/// Soleil (0, primaire), Terre (1) et Lune (2) sur des orbites circulaires, à `t0 = 0`.
pub fn solar_scene() -> Vec<(Object, StateVector)> {
    let sun = st([0.0; 3], [0.0; 3]);
    let earth = circular(&sun, GM_SUN_M3_PER_S2, AU_M, EARTH_PHASE_RAD);
    let moon = circular(&earth, GM_EARTH, MOON_DISTANCE_M, MOON_PHASE_RAD);
    vec![
        (
            object(
                SUN,
                "star",
                Some("10"),
                &[
                    ("gm", GM_SUN_M3_PER_S2, Unit::M3PerS2),
                    ("radius", R_SUN_M, Unit::M),
                ],
            ),
            sun,
        ),
        (
            object(
                EARTH,
                "planet",
                Some("399"),
                &[
                    ("gm", GM_EARTH, Unit::M3PerS2),
                    ("radius", R_EARTH_M, Unit::M),
                ],
            ),
            earth,
        ),
        (
            object(
                MOON,
                "moon",
                Some("301"),
                &[
                    ("gm", GM_MOON, Unit::M3PerS2),
                    ("radius", R_MOON_M, Unit::M),
                ],
            ),
            moon,
        ),
    ]
}

/// État d'un corps de `scene` par identifiant.
pub fn state_in(scene: &[(Object, StateVector)], id: u64) -> StateVector {
    scene
        .iter()
        .find(|(o, _)| o.id.0 == id)
        .map(|(_, s)| *s)
        .expect("corps de la scène")
}

/// Masse-test qui tombe sur la Lune : à `STRIKE_DISTANCE_M` au-dessus (axe z), vitesse d'approche `STRIKE_SPEED`,
/// décalage `b_m`, grandeurs `props`.
pub fn moon_strike(
    scene: &[(Object, StateVector)],
    id: u64,
    props: &[(&str, f64, Unit)],
    b_m: f64,
) -> (Object, StateVector) {
    let moon = state_in(scene, MOON);
    let s = st(
        add(moon.position_m, [b_m, 0.0, STRIKE_DISTANCE_M]),
        sub(moon.velocity_m_per_s, [0.0, 0.0, STRIKE_SPEED_M_PER_S]),
    );
    (object(id, "test_mass", None, props), s)
}

/// Masse-test en chute vers le Soleil depuis 1 au, périhélie `q_m` (apoapsis = départ, vitesse tangentielle).
pub fn sun_fall(id: u64, props: &[(&str, f64, Unit)], q_m: f64) -> (Object, StateVector) {
    let k = q_m / AU_M;
    let v_t = (2.0 * k * GM_SUN_M3_PER_S2 / ((1.0 + k) * AU_M)).sqrt();
    let p = 2.0;
    (
        object(id, "test_mass", None, props),
        st(
            [AU_M * cos(p), AU_M * sin(p), 0.0],
            [-v_t * sin(p), v_t * cos(p), 0.0],
        ),
    )
}

pub fn categories() -> CategoryRegistry {
    pandora_content::builtin()
        .expect("registres livrés")
        .categories
}

pub fn config(threads: usize) -> WorldConfig {
    WorldConfig {
        snapshot_policy: SnapshotPolicy::default(),
        threads,
    }
}

/// Monde de `objects` (le premier est le primaire) avec les registres livrés, `t0 = 0`.
pub fn world_of(objects: Vec<(Object, StateVector)>, threads: usize) -> World {
    world_with_registries(
        objects,
        threads,
        pandora_content::builtin().expect("registres"),
    )
}

pub fn world_with_registries(
    objects: Vec<(Object, StateVector)>,
    threads: usize,
    registries: pandora_events::Registries,
) -> World {
    let init = InitialConditions {
        t0_tdb_s: 0.0,
        grid_epoch_tdb_s: 0.0,
        objects,
        systems: Vec::new(),
        oblate: Vec::new(),
        digests: Vec::new(),
    };
    World::new_with_factory(
        categories(),
        init,
        solar_system_origin(),
        config(threads),
        move |build: &RegionBuild| solar_nbody_region(build, threads),
    )
    .expect("monde")
    .with_registries(Arc::new(registries))
}

pub fn kind(k: &str) -> EventKind {
    EventKind(k.to_owned())
}

/// Événements de simulation du journal, dans l'ordre des clés.
pub fn simulation_events(w: &World) -> Vec<EventEnvelope> {
    w.event_log()
        .iter()
        .filter(|e| e.origin == EventOrigin::Simulation)
        .cloned()
        .collect()
}

/// Le contenu d'un événement de simulation indépendant de son `EventId` (qui change après un retour arrière) : époque en
/// bits, type, charge, version (le `seq` est un compteur monotone, jamais rejoué : exclu).
pub fn signature(e: &EventEnvelope) -> (u64, String, String, u32) {
    (
        e.epoch_tdb_s.to_bits(),
        e.kind.0.clone(),
        e.payload.to_string(),
        e.schema_version,
    )
}

pub fn quantity_of(w: &World, id: u64, key: &str) -> Option<f64> {
    w.objects()
        .get(ObjectId(id))?
        .properties
        .get(&PropertyKey::new(key))
        .map(|q| q.value_si)
}

// ------------------------------------------------------------------------------------- région de référence

pub fn region_build(objects: &[(Object, StateVector)]) -> RegionBuild {
    let categories = categories();
    let quantity = |o: &Object, key: &str| {
        o.properties
            .get(&PropertyKey::new(key))
            .map_or(0.0, |q| q.value_si)
    };
    RegionBuild {
        non_gravity: Vec::new(),
        flat_planets: Default::default(),
        zonal: None,
        systems: None,
        t0_tdb_s: 0.0,
        grid_epoch_tdb_s: 0.0,
        primary: Some(objects[0].0.id),
        solar_1pn: true,
        test_mass_categories: categories
            .iter()
            .filter(|c| c.dynamics_role() == DynamicsRole::TestMass)
            .map(|c| c.id())
            .collect(),
        bodies: objects
            .iter()
            .map(|(o, s)| RegionBody {
                id: o.id,
                role: categories
                    .get(&o.category)
                    .expect("catégorie")
                    .dynamics_role(),
                state: *s,
                gm_m3_per_s2: quantity(o, "gm"),
                radius_m: quantity(o, "radius"),
            })
            .collect(),
    }
}

/// Propriétés de contact d'une masse-test (règle A5) : rayon, masse d'impact, 0 si inconnue.
pub fn props_of(o: &Object) -> TestMassProps {
    let q = |key: &str| {
        o.properties
            .get(&PropertyKey::new(key))
            .map_or(0.0, |q| q.value_si)
    };
    TestMassProps {
        radius_m: q("radius"),
        gm_m3_per_s2: impact_mass_m3_per_s2(q("gm"), q("mass")).unwrap_or(0.0),
    }
}

/// Région construite comme celle du monde (`solar_nbody_region`), propriétés de contact des masses-tests posées.
pub fn reference_region(objects: &[(Object, StateVector)]) -> Box<dyn RegionPropagator> {
    let build = region_build(objects);
    let mut region = solar_nbody_region(&build, 1).expect("région de référence");
    for (local, (o, _)) in objects.iter().enumerate() {
        if build.bodies[local].role == DynamicsRole::TestMass {
            let props = props_of(o);
            if props != TestMassProps::default() {
                region.set_contact_props(local, props).unwrap();
            }
        }
    }
    region
}

/// Premier contact de la région de référence jusqu'à `until_s`, résolu : `(t_c, a, b)` avec les ÉTATS EXACTS à `t_c`
/// (coupe de la règle 5), la région étant laissée à `t_c`.
pub fn first_contact(
    region: &mut dyn RegionPropagator,
    until_s: f64,
) -> (f64, usize, usize, StateVector, StateVector) {
    let occ = region.occurrences_until(until_s).expect("survenues");
    let Some(Occurrence::Contact(c)) = occ.first().copied() else {
        panic!("un contact est attendu, survenues : {occ:?}");
    };
    let res = region.resolve_contact(c.t_tdb_s).expect("résolution");
    assert_eq!(res.contacts.len(), 1, "{res:?}");
    let (a, b) = (res.contacts[0].a, res.contacts[0].b);
    let (sa, sb) = (
        region.state(a, res.t_tdb_s).unwrap(),
        region.state(b, res.t_tdb_s).unwrap(),
    );
    (res.t_tdb_s, a, b, sa, sb)
}
