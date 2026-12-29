//! Outils communs des tests de `set-fidelity` (lot P5d, plan-p5d.md § S3) : systèmes synthétiques (stand-in du système
//! solaire et système fictif à 1 pc), mondes assemblés par `from_parts`, monde du produit et constantes. Les tests sont
//! répartis dans `p5d_fidelity.rs` (critères 1 à 7) et `p5d_fidelity_refusals.rs` (critères 8 et 9, région reconstruite).
#![allow(dead_code)]

use std::sync::Arc;

use crate::p5a_common::{Fixture, config, default_policy, t, t0};
use crate::support::{self, TestCategory, object, state};
use pandora_coords::UniversePos;
use pandora_coords::glam::DVec3;
use pandora_model::galactic::solar_system_origin;
use pandora_model::{
    CategoryId, CategoryRegistry, DynamicsRole, EventId, Fidelity, ObjectId, ObjectStore, Region,
    RegionId, RenderHint, StateVector,
};
use pandora_sim::constants::{AU_M, DEFAULT_EPS, GM_SUN_M3_PER_S2};
use pandora_sim::{ForceKernel, ForceModel, Ias15, Ias15Config};
use pandora_world::region::nbody::default_step_params;
use pandora_world::region::{AnalyticRegion, FrozenRegion, NBodyRegion, RegionPropagator};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::world::{RegionBody, RegionBuild, RegionSlot};
use pandora_world::{EventStatus, FrameState, SolarBuild, World};
use serde_json::{Value, json};

pub const PARSEC_M: f64 = 3.085_677_581e16;
pub const GM_STAR: f64 = 1.2e20;
pub const GM_EARTH: f64 = 3.986_004_418e14;
pub const GM_MARS: f64 = 4.282_837e13;
/// ENF-22 (`docs/00-cadrage/exigences.md`) : saut de position toléré vers l'analytique pour le système fictif.
pub const ENF_22_JUMP_M: f64 = 1.0;
pub const FIDELITY_KIND: &str = "set-fidelity";
pub const NOT_MODELLED: &str = "event-warning-fidelity-not-modelled";

pub fn kind(name: &str) -> pandora_events::EventKind {
    pandora_events::EventKind(name.to_owned())
}

pub fn level_payload(region: u32, level: Fidelity) -> Value {
    json!({ "region": region, "level": serde_json::to_value(level).expect("niveau") })
}

pub fn bits(s: &StateVector) -> [u64; 6] {
    let (p, v) = (s.position_m, s.velocity_m_per_s);
    [p[0], p[1], p[2], v[0], v[1], v[2]].map(f64::to_bits)
}

/// Un ulp de `x` (écart au flottant suivant, en valeur absolue).
pub fn ulp(x: f64) -> f64 {
    let x = x.abs();
    f64::from_bits(x.to_bits() + 1) - x
}

pub fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

pub fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// TOL-41 (`docs/physics/tolerances.md`) : `|dr| <= 20 eps a (1 + 0,05/(1 - e))`, eps = 2^-52.
pub fn tol_41_m(a_m: f64, e: f64) -> f64 {
    20.0 * f64::EPSILON * a_m * (1.0 + 0.05 / (1.0 - e))
}

pub fn status(w: &World, e: EventId) -> EventStatus {
    w.event_status(e).expect("événement du journal")
}

// ------------------------------------------------------------------------------------- systèmes synthétiques

/// Un système de test : une région, ses corps dans l'ordre des indices locaux, ses objets du magasin.
#[derive(Clone)]
pub struct Sys {
    pub region: u32,
    pub origin: UniversePos,
    pub primary: Option<ObjectId>,
    pub bodies: Vec<RegionBody>,
    pub objects: Vec<pandora_model::Object>,
}

pub const T0_TDB_S: f64 = 0.0;

pub fn circular_speed(gm: f64, r: f64) -> f64 {
    (gm / r).sqrt()
}

/// Étoile (indice local 0), planètes `(a, gm)` sur orbites circulaires puis masses-tests `(r, facteur de vitesse)`.
/// Angles par rotation répétée d'un angle rationnel (pas de trigonométrie hors `det_math`).
pub fn system(
    region: u32,
    origin: UniversePos,
    first_id: u64,
    star_gm: f64,
    planets: &[(f64, f64)],
    specks: &[(f64, f64)],
) -> Sys {
    let mut sys = Sys {
        region,
        origin,
        primary: Some(ObjectId(first_id)),
        bodies: Vec::new(),
        objects: Vec::new(),
    };
    let mut push = |id: u64, role, category: &str, st: StateVector, gm: f64, radius: f64| {
        sys.bodies.push(RegionBody {
            id: ObjectId(id),
            role,
            state: st,
            gm_m3_per_s2: gm,
            radius_m: radius,
        });
        sys.objects
            .push(object(id, category, "o", region, gm, radius));
    };
    push(
        first_id,
        DynamicsRole::Massive,
        "star",
        state([0.0; 3], [0.0; 3]),
        star_gm,
        7.0e8,
    );
    let (mut cx, mut cy) = (1.0_f64, 0.0_f64);
    for (k, (a, gm)) in planets.iter().enumerate() {
        let v = circular_speed(star_gm + gm, *a);
        push(
            first_id + 1 + k as u64,
            DynamicsRole::Massive,
            "planet",
            state([a * cx, a * cy, 0.0], [-v * cy, v * cx, 0.0]),
            *gm,
            6.0e6,
        );
        (cx, cy) = (0.6 * cx - 0.8 * cy, 0.8 * cx + 0.6 * cy);
    }
    for (k, (r, factor)) in specks.iter().enumerate() {
        let v = circular_speed(star_gm, *r) * factor;
        push(
            first_id + 10 + k as u64,
            DynamicsRole::TestMass,
            "speck",
            state([r * cx, r * cy, 0.0], [-v * cy, v * cx, 0.02 * v * cy]),
            0.0,
            0.0,
        );
        (cx, cy) = (0.8 * cx - 0.6 * cy, 0.6 * cx + 0.8 * cy);
    }
    sys
}

/// Le système solaire de stand-in (région 0) : le Soleil, la Terre, Mars et 40 masses-tests liées.
pub fn solar_like() -> Sys {
    let specks: Vec<(f64, f64)> = (0..40)
        .map(|k| {
            (
                (1.7 + 0.03 * k as f64) * AU_M,
                1.0 + 0.03 * f64::from(k % 7),
            )
        })
        .collect();
    system(
        0,
        solar_system_origin(),
        0,
        GM_SUN_M3_PER_S2,
        &[(AU_M, GM_EARTH), (1.52 * AU_M, GM_MARS)],
        &specks,
    )
}

/// Le système fictif à 1 pc (région 1) : une étoile, une planète et trois masses-tests liées (une excentrique).
pub fn fictitious() -> Sys {
    fictitious_with(3.0e14)
}

pub fn fictitious_with(planet_gm: f64) -> Sys {
    let origin = solar_system_origin()
        .try_add(DVec3::new(PARSEC_M, 0.0, 0.0))
        .expect("origine");
    system(
        1,
        origin,
        100,
        GM_STAR,
        &[(1.2e11, planet_gm)],
        &[(2.0e11, 1.0), (1.6e11, 0.8), (3.0e11, 1.1)],
    )
}

pub fn test_registry() -> CategoryRegistry {
    use std::sync::Arc;
    support::registry()
        .register(Arc::new(TestCategory::new(
            "monolith",
            DynamicsRole::Static,
            RenderHint::Point,
        )))
        .expect("catégorie")
}

pub fn build_of(sys: &Sys) -> RegionBuild {
    RegionBuild {
        non_gravity: Vec::new(),
        flat_planets: Default::default(),
        zonal: None,
        systems: None,
        t0_tdb_s: T0_TDB_S,
        grid_epoch_tdb_s: T0_TDB_S,
        primary: sys.primary,
        bodies: sys.bodies.clone(),
        solar_1pn: sys.primary.is_some(),
        test_mass_categories: vec![CategoryId::new("speck")],
    }
}

pub fn standalone_nbody(build: &RegionBuild) -> NBodyRegion<Ias15> {
    NBodyRegion::new(
        build,
        Ias15::new(Ias15Config::default()).expect("intégrateur"),
        ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn: build.solar_1pn,
        },
        default_step_params(build.grid_epoch_tdb_s, DEFAULT_EPS),
        1,
    )
    .expect("région N-corps")
}

pub fn slot(sys: &Sys, level: Fidelity) -> RegionSlot {
    let states: Vec<StateVector> = sys.bodies.iter().map(|b| b.state).collect();
    let gm: Vec<f64> = sys.bodies.iter().map(|b| b.gm_m3_per_s2).collect();
    let propagator: Box<dyn RegionPropagator> = match level {
        Fidelity::NBody => Box::new(standalone_nbody(&build_of(sys))),
        Fidelity::Analytic => Box::new(
            AnalyticRegion::with_masses(T0_TDB_S, 0, gm, states).expect("région analytique"),
        ),
        Fidelity::Frozen => Box::new(FrozenRegion::new(T0_TDB_S, states).expect("région figée")),
    };
    RegionSlot {
        region: Region {
            id: RegionId(sys.region),
            name: format!("region-{}", sys.region),
            origin: sys.origin,
            fidelity: level,
            primary: sys.primary,
        },
        propagator,
        locals: sys.bodies.iter().map(|b| b.id).collect(),
    }
}

/// Monde assemblé de régions `(système, niveau)`, avec les registres livrés (donc `set-fidelity`).
pub fn world_of(parts: &[(&Sys, Fidelity)], threads: usize) -> World {
    let categories = test_registry();
    let store = parts
        .iter()
        .flat_map(|(s, _)| s.objects.iter().cloned())
        .fold(ObjectStore::empty(), |st, o| {
            st.with_object(o, &categories).expect("objet")
        });
    let slots = parts.iter().map(|(s, l)| slot(s, *l)).collect();
    World::from_parts(
        categories,
        store,
        slots,
        T0_TDB_S,
        config(threads, default_policy()),
    )
    .expect("monde")
    .with_registries(Arc::new(pandora_content::builtin().expect("registres")))
}

pub fn submit_level(w: &mut World, region: u32, level: Fidelity, at_s: f64) -> EventId {
    w.submit(kind(FIDELITY_KIND), at_s, level_payload(region, level))
        .expect("saisie")
}

// ---------------------------------------------------------------------------------------------- monde du produit

pub fn real_world_at(fx: &Fixture, at: f64, threads: usize, policy: SnapshotPolicy) -> World {
    let build = SolarBuild {
        root: &fx.root,
        ds: &fx.ds,
        test_masses: Some(Arc::clone(&fx.index)),
        origin: solar_system_origin(),
        cfg: config(threads, policy),
    };
    World::new_solar(
        Arc::new(pandora_content::builtin().expect("registres")),
        &build,
        at,
        &mut |_| {},
    )
    .expect("monde")
}

pub fn real_world(fx: &Fixture, threads: usize, policy: SnapshotPolicy) -> World {
    real_world_at(fx, t0(), threads, policy)
}

/// Les trois transitions du critère 3 : analytique à +40 j, figé à +60 j, N-corps à +80 j.
pub fn three_transitions(w: &mut World) -> [EventId; 3] {
    [
        submit_level(w, 0, Fidelity::Analytic, t(40.0)),
        submit_level(w, 0, Fidelity::Frozen, t(60.0)),
        submit_level(w, 0, Fidelity::NBody, t(80.0)),
    ]
}

pub fn empty_frame() -> FrameState {
    support::empty_frame()
}
