//! Rapport d'impact depuis des grandeurs scalaires (sous-commande `pandora-sim impact`, lot P6a) : construit les deux
//! objets et leurs états au contact, puis appelle `impact_report`. Le projectile est une masse-test de masse connue.

use std::collections::BTreeMap;

pub use pandora_events::Report;
use pandora_model::{
    CategoryId, EventId, Object, ObjectId, PropertyKey, Provenance, Quantity, RegionId,
    StateVector, Unit, keys,
};
use pandora_sim::det_math;

use crate::impact::report::{ImpactInputs, impact_mass_m3_per_s2, impact_report};

const PI: f64 = std::f64::consts::PI;

/// Cible (survivant) et projectile sphérique de densité uniforme ; la cible est au repos.
#[derive(Debug, Clone, PartialEq)]
pub struct ScalarImpact {
    pub target_category: String,
    pub target_horizons_id: Option<String>,
    pub target_gm_m3_per_s2: f64,
    pub target_radius_m: f64,
    pub projectile_radius_m: f64,
    pub projectile_density_kg_m3: f64,
    pub speed_m_per_s: f64,
    pub angle_from_horizontal_rad: f64,
}

fn quantity(value_si: f64, unit: Unit) -> Quantity {
    Quantity {
        value_si,
        unit,
        provenance: Provenance::Created { event: EventId(0) },
    }
}

fn object(
    id: u64,
    category: &str,
    horizons: Option<String>,
    props: [(&str, f64, Unit); 3],
) -> Object {
    let properties: BTreeMap<PropertyKey, Quantity> = props
        .into_iter()
        .filter(|(_, v, _)| *v > 0.0)
        .map(|(k, v, u)| (PropertyKey::new(k), quantity(v, u)))
        .collect();
    Object {
        id: ObjectId(id),
        category: CategoryId::new(category),
        name: format!("scalar-{id}"),
        horizons_id: horizons,
        region: RegionId(0),
        provenance: Provenance::Created { event: EventId(0) },
        state_provenance: Provenance::Created { event: EventId(0) },
        properties,
    }
}

/// Rapport du contact décrit par `input` : projectile en `(R_t + R_p) x̂`, vitesse relative
/// `V (−sin θ, 0, cos θ)` (`sin θ = |v̂ · n̂|`, impacts.md § Paramètres d'entrée).
pub fn scalar_impact_report(input: &ScalarImpact) -> Report {
    let mass = (4.0 / 3.0)
        * PI
        * input.projectile_density_kg_m3
        * input.projectile_radius_m
        * input.projectile_radius_m
        * input.projectile_radius_m;
    let target = object(
        1,
        &input.target_category,
        input.target_horizons_id.clone(),
        [
            (keys::GM, input.target_gm_m3_per_s2, Unit::M3PerS2),
            (keys::MASS, 0.0, Unit::Kg),
            (keys::RADIUS, input.target_radius_m, Unit::M),
        ],
    );
    let projectile = object(
        2,
        "test_mass",
        None,
        [
            (keys::GM, 0.0, Unit::M3PerS2),
            (keys::MASS, mass, Unit::Kg),
            (keys::RADIUS, input.projectile_radius_m, Unit::M),
        ],
    );
    let theta = input.angle_from_horizontal_rad;
    let contact = input.target_radius_m + input.projectile_radius_m;
    impact_report(&ImpactInputs {
        survivor: &target,
        absorbed: &projectile,
        survivor_state: StateVector {
            position_m: [0.0; 3],
            velocity_m_per_s: [0.0; 3],
        },
        absorbed_state: StateVector {
            position_m: [contact, 0.0, 0.0],
            velocity_m_per_s: [
                -input.speed_m_per_s * det_math::sin(theta),
                0.0,
                input.speed_m_per_s * det_math::cos(theta),
            ],
        },
        mu_survivor_m3_per_s2: impact_mass_m3_per_s2(&target),
        mu_absorbed_m3_per_s2: impact_mass_m3_per_s2(&projectile),
        r_survivor_m: input.target_radius_m,
        r_absorbed_m: input.projectile_radius_m,
        third_body_energy_j: 0.0,
        event: EventId(0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_meteor_report_has_the_energy_item() {
        let report = scalar_impact_report(&ScalarImpact {
            target_category: "moon".to_owned(),
            target_horizons_id: Some("301".to_owned()),
            target_gm_m3_per_s2: 4_902_800_118_457.551,
            target_radius_m: 1_737_400.0,
            projectile_radius_m: 10.0,
            projectile_density_kg_m3: 3000.0,
            speed_m_per_s: 20_000.0,
            angle_from_horizontal_rad: PI / 4.0,
        });
        assert!(report.items.iter().any(|(k, _)| k.0 == "impact-energy"));
    }
}
