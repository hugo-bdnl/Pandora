//! Outils communs des tests du créateur d'astres (lot 1b-1 d'E2.1).
#![allow(dead_code)]

pub mod stability_cases;

use pandora_content::creator::{
    Host, OrbitElements, ReferencePlane, SystemBody, centre_of, reference_basis, state_from_orbit,
};
use pandora_model::{ObjectId, StateVector};
use pandora_sim::constants::{
    AU_M, EARTH_MASS_KG, EARTH_RADIUS_M, GM_SUN_NOMINAL_M3_PER_S2,
    GRAVITATIONAL_CONSTANT_M3_PER_KG_S2,
};

pub const G: f64 = GRAVITATIONAL_CONSTANT_M3_PER_KG_S2;
pub const MSUN: f64 = GM_SUN_NOMINAL_M3_PER_S2;
pub const AU: f64 = AU_M;
pub const MEARTH: f64 = G * EARTH_MASS_KG;
pub const MJUPITER: f64 = 1.266_865_34e17;
pub const RE: f64 = EARTH_RADIUS_M;
pub const DEG: f64 = std::f64::consts::PI / 180.0;

pub fn rel(measured: f64, reference: f64) -> f64 {
    (measured / reference - 1.0).abs()
}

pub fn id(n: u64) -> ObjectId {
    ObjectId(n)
}

/// Étoile de 1 M☉ au repos à l'origine.
pub fn root_star() -> SystemBody {
    SystemBody {
        id: id(0),
        gm_m3_per_s2: MSUN,
        radius_m: 6.957e8,
        state: StateVector {
            position_m: [0.0; 3],
            velocity_m_per_s: [0.0; 3],
        },
        changed: false,
        centre: None,
    }
}

/// Orbite coplanaire (plan ICRF) : `(a en m, e, i en degrés, anomalie moyenne en degrés)`.
pub fn orbit(a_m: f64, e: f64, i_deg: f64, m_deg: f64) -> OrbitElements {
    OrbitElements {
        semi_major_axis_m: a_m,
        eccentricity: e,
        inclination_rad: i_deg * DEG,
        ascending_node_rad: 0.0,
        arg_periapsis_rad: 0.0,
        mean_anomaly_rad: m_deg * DEG,
    }
}

/// Ajoute au système un corps posé autour de `host`, par la fonction de placement du produit.
pub fn place(
    system: &mut Vec<SystemBody>,
    n: u64,
    gm: f64,
    radius_m: f64,
    host: Host,
    elements: OrbitElements,
) {
    let centre = centre_of(system, host).expect("centre");
    let basis = reference_basis(ReferencePlane::Icrf, None).1;
    let state = state_from_orbit(&centre, gm, &basis, &elements, 0.0).expect("état");
    system.push(SystemBody {
        id: id(n),
        gm_m3_per_s2: gm,
        radius_m,
        state,
        changed: true,
        centre: Some(host),
    });
}
