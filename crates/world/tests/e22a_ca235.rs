//! CA-235 (lot A6 d'E2.2a) : « hors modèle » si et seulement si l'astre est au-dessus de la limite. Les lots couvrent le sens
//! « au-dessus » (`e22a_disruption`) ; ici les deux côtés de la même limite, par la prévision (la fonction de l'application).

mod p6c_common;
mod p8b_common;

use p6c_common::{GM_EARTH, R_EARTH_M, R_SUN_M, categories, config, massive};
use p8b_common::registries;
use pandora_content::events::disruption::{Cause, forecast};
use pandora_data::InitialConditions;
use pandora_events::{EventContext, StateLookup};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{EventId, ObjectId, StateVector};
use pandora_sim::constants::GM_SUN_M3_PER_S2;
use pandora_sim::tidal::fluid_roche_limit_m;
use pandora_world::World;
use pandora_world::world::{RegionBuild, solar_nbody_region};

const BODY: ObjectId = ObjectId(1);

/// Soleil et une Terre au repos relatif à `distance_m`.
fn scene(distance_m: f64) -> World {
    let at = |x: f64| StateVector {
        position_m: [x, 0.0, 0.0],
        velocity_m_per_s: [0.0; 3],
    };
    let init = InitialConditions {
        t0_tdb_s: 0.0,
        grid_epoch_tdb_s: 0.0,
        objects: vec![
            massive(0, "star", GM_SUN_M3_PER_S2, R_SUN_M, at(0.0)),
            massive(BODY.0, "planet", GM_EARTH, R_EARTH_M, at(distance_m)),
        ],
        systems: Vec::new(),
        oblate: Vec::new(),
        digests: Vec::new(),
    };
    World::new_with_factory(
        categories(),
        init,
        solar_system_origin(),
        config(1),
        |build: &RegionBuild| solar_nbody_region(build, 1),
    )
    .expect("monde")
}

struct Now<'a>(&'a World);

impl StateLookup for Now<'_> {
    fn state(&self, id: ObjectId) -> Option<StateVector> {
        self.0.local_state_of(id, self.0.time_tdb_s())
    }
}

#[test]
fn ca235_off_model_if_and_only_if_above_the_limit() {
    let limit = fluid_roche_limit_m(R_EARTH_M, GM_SUN_M3_PER_S2, GM_EARTH);
    let registries = registries();
    for (factor, above) in [(0.99, false), (1.01, true)] {
        let w = scene(factor * limit);
        let states = Now(&w);
        let ctx = EventContext {
            t_tdb_s: 0.0,
            event: EventId(0),
            objects: w.objects(),
            states: &states,
            categories: &registries.categories,
            first_runtime_object_id: pandora_data::FIRST_RUNTIME_OBJECT_ID,
            known_message_keys: &[],
        };
        let seen = forecast(&ctx, BODY, Cause::Forced).expect("prévision");
        assert_eq!(seen.off_model, above, "à {factor} fois la limite");
        let destroy = forecast(&ctx, BODY, Cause::Destroy).expect("prévision");
        assert!(destroy.off_model, "« Détruire » : toujours hors modèle");
    }
}
