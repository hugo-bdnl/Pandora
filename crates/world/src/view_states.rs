//! Lecture du monde pour le créateur d'astres (E2.1) : le [`StateLookup`] d'une vue publiée, avec lequel l'interface
//! appelle l'aperçu et l'évaluation de `content` sans verrou ni monde modifié. Mêmes lectures qu'à l'application d'un
//! événement (`world_events.rs`), plus les systèmes de lunes vivants (TX-09, TX-10).

use pandora_events::StateLookup;
use pandora_model::{ObjectId, Region, RegionId, StateVector};
use pandora_sim::IauPole;

use crate::publish_view::PublishView;
use crate::world::World;
use crate::world_regions::region_offset_m;

/// `(α0, δ0)` en radians du pôle à `t_tdb_s`.
pub(crate) fn pole_radec_rad(pole: &IauPole, t_tdb_s: f64) -> (f64, f64) {
    let (alpha_deg, delta_deg) = pole.angles_deg(t_tdb_s);
    let rad = std::f64::consts::PI / 180.0;
    (alpha_deg * rad, delta_deg * rad)
}

impl World {
    /// Systèmes de lunes encore intégrés à part : `(planète, lunes)`.
    pub(crate) fn live_moon_systems(&self) -> Vec<(ObjectId, Vec<ObjectId>)> {
        let Some(systems) = &self.systems else {
            return Vec::new();
        };
        systems
            .defs
            .iter()
            .enumerate()
            .filter(|(rank, _)| {
                self.engines
                    .iter()
                    .any(|e| e.propagator.has_live_subsystem(*rank))
            })
            .map(|(_, d)| (d.planet, d.members.clone()))
            .collect()
    }
}

/// États d'une vue publiée à un instant.
pub struct ViewStates<'a> {
    pub(crate) view: &'a PublishView,
    pub(crate) t_tdb_s: f64,
}

impl StateLookup for ViewStates<'_> {
    fn state(&self, id: ObjectId) -> Option<StateVector> {
        self.view.state_at(id, self.t_tdb_s).map(|s| s.local)
    }

    fn pole_radec_rad(&self, id: ObjectId) -> Option<(f64, f64)> {
        self.view
            .pole_of(id)
            .map(|pole| pole_radec_rad(pole, self.t_tdb_s))
    }

    fn primary(&self, region: RegionId) -> Option<ObjectId> {
        self.view.regions().iter().find(|r| r.id == region)?.primary
    }

    fn regions(&self) -> Vec<Region> {
        self.view.regions().to_vec()
    }

    fn region_offset_m(&self, region: RegionId) -> Option<[f64; 3]> {
        region_offset_m(self.view.regions(), region)
    }

    fn live_moon_systems(&self) -> Vec<(ObjectId, Vec<ObjectId>)> {
        self.view.live_systems().to_vec()
    }
}
