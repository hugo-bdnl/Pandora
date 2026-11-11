//! Données et aides communes des tests P6a (constantes.md, impacts.md).
#![allow(dead_code, unused_imports)]

use std::collections::BTreeMap;

use pandora_content::impact::crater::{
    Crater, CraterInput, CraterKind, crater, transition_diameter_m,
};
use pandora_content::impact::energy::{
    TNT_J_PER_KG, dissipated_energy_j, mutual_potential_energy_j, reduced_mass_kg,
    tnt_equivalent_kg, transferred_angular_momentum,
};
use pandora_content::impact::geometry::impact_geometry;
use pandora_content::impact::regime::{
    Material, Regime, RegimeInput, RegimeResult, interacting_fraction, largest_remnant_fraction,
    material_for_target_radius, regime,
};
use pandora_content::impact::report::{ImpactInputs, impact_mass_m3_per_s2, impact_report};
use pandora_content::impact::roche::fluid_roche_limit_m;
use pandora_events::Report;
use pandora_model::{
    CategoryId, EventId, Object, ObjectId, PropertyKey, Provenance, Quantity, RegionId,
    StateVector, Unit,
};
use pandora_sim::compensated_sum::kahan_add;
use pandora_sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 as G;
use pandora_sim::det_math;
use pandora_sim::tidal::{self, impact_mass_m3_per_s2 as sim_impact_mass};

// Données de constantes.md § Paramètres des corps R1 (valeurs complètes de data/bodies/bodies.json, DE440).
pub const MU_SUN: f64 = 1.327_124_400_412_794_7e20;
pub const R_SUN: f64 = 695_700_000.0;
pub const MU_EARTH: f64 = 398_600_435_507_022.7;
pub const R_EARTH: f64 = 6_371_008.4;
pub const MU_MOON: f64 = 4_902_800_118_457.551;
pub const R_MOON: f64 = 1_737_400.0;
pub const MU_MARS: f64 = 42_828_375_815_756.12;
pub const R_MARS: f64 = 3_389_500.0;
pub const MU_JUPITER: f64 = 1.267_127_641e17;
pub const R_JUPITER: f64 = 69_911_000.0;
pub const MU_CERES: f64 = 62_628_888_644.409_96;
pub const R_CERES: f64 = 469_700.0;
pub const MU_VESTA: f64 = 17_288_232_879.171_52;
pub const R_VESTA: f64 = 261_385.0;
pub const PI: f64 = std::f64::consts::PI;

pub fn assert_rel(actual: f64, expected: f64, tolerance: f64, what: &str) {
    let rel = ((actual - expected) / expected).abs();
    assert!(
        rel <= tolerance,
        "{what} : {actual:e} contre {expected:e}, écart relatif {rel:e} > {tolerance:e}"
    );
}

/// Compare à un nombre écrit avec `shown` (ex. `"2.5133e15"`, `"905.3"`) : l'écart doit tenir dans la demi-unité du
/// dernier chiffre affiché (impacts.md § Cas de référence : « comparer à la précision affichée »).
pub fn assert_displayed(actual: f64, shown: &str, what: &str) {
    let (mantissa, exponent) = shown.split_once('e').map_or((shown, 0), |(m, e)| {
        (m, e.parse::<i32>().expect("exposant"))
    });
    let decimals = mantissa
        .split_once('.')
        .map_or(0, |(_, d)| i32::try_from(d.len()).expect("chiffres"));
    let expected = shown.parse::<f64>().expect("nombre");
    let half_unit = 0.5 * det_math::pow(10.0, f64::from(exponent - decimals));
    assert!(
        (actual - expected).abs() <= half_unit * (1.0 + 1e-9),
        "{what} : {actual:e} contre {shown} (demi-unité {half_unit:e})"
    );
}

pub fn sphere_mass_kg(density_kg_m3: f64, radius_m: f64) -> f64 {
    density_kg_m3 * (4.0 / 3.0) * PI * radius_m * radius_m * radius_m
}

pub fn mean_density(mu: f64, radius_m: f64) -> f64 {
    mu / G / ((4.0 / 3.0) * PI * radius_m * radius_m * radius_m)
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
    gm: Option<f64>,
    mass: Option<f64>,
    radius: Option<f64>,
) -> Object {
    let mut properties = BTreeMap::new();
    for (key, value, unit) in [
        ("gm", gm, Unit::M3PerS2),
        ("mass", mass, Unit::Kg),
        ("radius", radius, Unit::M),
    ] {
        if let Some(v) = value {
            properties.insert(PropertyKey::new(key), quantity(v, unit));
        }
    }
    Object {
        id: ObjectId(id),
        category: CategoryId::new(category),
        name: format!("objet-{id}"),
        horizons_id: horizons.map(str::to_owned),
        region: RegionId(0),
        provenance: Provenance::Created { event: EventId(0) },
        state_provenance: Provenance::Created { event: EventId(0) },
        properties,
    }
}

pub fn moon() -> Object {
    object(4, "moon", Some("301"), Some(MU_MOON), None, Some(R_MOON))
}

/// Météore pierreux de la démo EF-30 (impacts.md, cas A) : R = 10 m, ρ = 3000 kg m⁻³, masse seule (sans GM).
pub fn meteor() -> Object {
    object(
        100,
        "test_mass",
        None,
        None,
        Some(sphere_mass_kg(3000.0, 10.0)),
        Some(10.0),
    )
}

/// Cible au repos à l'origine ; le projectile à `(R_s + R_a) n̂`, `n̂ = x̂`, vitesse relative `V (−sin θ, 0, cos θ)`
/// (angle à l'horizontale θ : `sin θ = |v̂ · n̂|`, impacts.md § Paramètres d'entrée).
pub fn states(r_sum: f64, speed: f64, theta_rad: f64) -> (StateVector, StateVector) {
    let target = StateVector {
        position_m: [0.0; 3],
        velocity_m_per_s: [0.0; 3],
    };
    let projectile = StateVector {
        position_m: [r_sum, 0.0, 0.0],
        velocity_m_per_s: [
            -speed * det_math::sin(theta_rad),
            0.0,
            speed * det_math::cos(theta_rad),
        ],
    };
    (target, projectile)
}

pub struct Scenario<'a> {
    pub survivor: &'a Object,
    pub absorbed: &'a Object,
    pub mu_survivor: Option<f64>,
    pub mu_absorbed: Option<f64>,
    pub r_survivor: f64,
    pub r_absorbed: f64,
    pub speed: f64,
    pub theta: f64,
}

impl Scenario<'_> {
    pub fn report(&self) -> Report {
        let (survivor_state, absorbed_state) =
            states(self.r_survivor + self.r_absorbed, self.speed, self.theta);
        impact_report(&ImpactInputs {
            survivor: self.survivor,
            absorbed: self.absorbed,
            survivor_state,
            absorbed_state,
            mu_survivor_m3_per_s2: self.mu_survivor,
            mu_absorbed_m3_per_s2: self.mu_absorbed,
            r_survivor_m: self.r_survivor,
            r_absorbed_m: self.r_absorbed,
            third_body_energy_j: 0.0,
            event: EventId(7),
        })
    }
}

pub fn case_a_report() -> Report {
    let (moon, meteor) = (moon(), meteor());
    Scenario {
        survivor: &moon,
        absorbed: &meteor,
        mu_survivor: Some(MU_MOON),
        mu_absorbed: impact_mass_m3_per_s2(&meteor),
        r_survivor: R_MOON,
        r_absorbed: 10.0,
        speed: 20_000.0,
        theta: PI / 4.0,
    }
    .report()
}

pub fn item(report: &Report, key: &str) -> Quantity {
    report
        .items
        .iter()
        .find(|(k, _)| k.0 == key)
        .unwrap_or_else(|| panic!("grandeur `{key}` absente : {:?}", keys(report)))
        .1
        .clone()
}

pub fn keys(report: &Report) -> Vec<String> {
    report.items.iter().map(|(k, _)| k.0.to_string()).collect()
}

pub fn has_warning(report: &Report, key: &str) -> bool {
    report.warnings.iter().any(|w| w.0 == key)
}

pub fn warnings(report: &Report) -> Vec<String> {
    report.warnings.iter().map(|w| w.0.to_string()).collect()
}

pub fn small_body_rocky(
    id: u64,
    category: &str,
    horizons: Option<&str>,
    mu: f64,
    r: f64,
) -> Object {
    object(id, category, horizons, Some(mu), None, Some(r))
}

/// Météore générique (masse seule) de rayon `r` et densité 3000 kg m⁻³.
pub fn rock(id: u64, r: f64) -> (Object, f64) {
    let mass = sphere_mass_kg(3000.0, r);
    (
        object(id, "test_mass", None, None, Some(mass), Some(r)),
        G * mass,
    )
}

pub fn hit(target: &Object, mu_t: f64, r_t: f64, r_p: f64, speed: f64, theta: f64) -> Report {
    let (projectile, mu_p) = rock(100, r_p);
    Scenario {
        survivor: target,
        absorbed: &projectile,
        mu_survivor: Some(mu_t),
        mu_absorbed: Some(mu_p),
        r_survivor: r_t,
        r_absorbed: r_p,
        speed,
        theta,
    }
    .report()
}

pub fn sphere_density(mass_kg: f64, radius_m: f64) -> f64 {
    mass_kg / ((4.0 / 3.0) * PI * radius_m * radius_m * radius_m)
}
