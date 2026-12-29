//! « Forcer une supernova » côté produit (EF-56) : l'étoile qui l'offre et la prévision du moteur, la même fonction que
//! la saisie puis l'application (`content::events::supernova`). Rien n'est calculé ici.

use std::sync::{Arc, Weak};

use pandora_content::end_of_life::Nature;
use pandora_content::events::supernova::{
    Forecast as Engine, default_seed, forecast, is_explodable,
};
use pandora_events::{EventContext, EventError, Registries};
use pandora_model::ObjectId;
use pandora_navigation::MAX_DISTANCE_FROM_SUN_M;
use pandora_ui::Ui;
use pandora_ui::supernova::{
    Forecast, ForecastError, ForecastView, KickView, RemnantNature, RemnantView, Request,
    SupernovaFeed,
};
use pandora_world::PublishView;

use crate::creator_eval::with_context;
use crate::product_events::event_limits;

fn view_of(engine: &Engine) -> ForecastView {
    let nature = match engine.end.forced.nature {
        Nature::Destroyed => None,
        Nature::NeutronStar => Some(RemnantNature::NeutronStar),
        Nature::BlackHole => Some(RemnantNature::BlackHole),
    };
    ForecastView {
        remnant: nature
            .zip(engine.remnant_radius_m)
            .map(|(nature, radius_m)| RemnantView {
                nature,
                mass_solar: engine.end.forced.remnant_solar,
                radius_m,
            }),
        kick: engine.kick_applies.then_some(KickView {
            speed_m_per_s: engine.kick.speed_m_per_s,
            direction: engine.kick.direction,
        }),
        mentions: engine.mentions.clone(),
    }
}

fn error_of(request: &Request, error: &EventError) -> ForecastError {
    match error {
        EventError::RequiresNBody(_) => ForecastError::RequiresNBody,
        EventError::RemovesLastMassive(_) => ForecastError::LastMassive,
        EventError::OutOfBounds { quantity, .. } if quantity == "velocity" => {
            ForecastError::SpeedOutOfRange
        }
        other => {
            log::warn!(
                "supernova de {} : pas de prévision : {other}",
                request.object.0
            );
            ForecastError::Unavailable
        }
    }
}

/// L'astre est-il au-delà de la limite de la caméra, mesurée depuis le barycentre du système solaire ? La fiche le dit
/// (PO-4) ; le moteur, lui, le calcule toujours.
fn out_of_reach(ctx: &EventContext<'_>, id: ObjectId) -> bool {
    let Some(object) = ctx.objects.get(id) else {
        return false;
    };
    let Some((state, offset)) = ctx
        .states
        .state(id)
        .zip(ctx.states.region_offset_m(object.region))
    else {
        return false;
    };
    beyond_reach(offset, state.position_m)
}

fn beyond_reach(region_offset_m: [f64; 3], position_m: [f64; 3]) -> bool {
    let squared: f64 = (0..3)
        .map(|k| (region_offset_m[k] + position_m[k]).powi(2))
        .sum();
    squared > MAX_DISTANCE_FROM_SUN_M * MAX_DISTANCE_FROM_SUN_M
}

/// La dernière prévision et ce qui l'a produite : le calcul parcourt les objets, il ne se refait que si le monde, la
/// date ou la demande changent, et seulement tant que le formulaire est ouvert.
#[derive(Default)]
pub struct SupernovaHost {
    cached: Option<(Weak<PublishView>, u64, Forecast)>,
}

impl SupernovaHost {
    fn forecast_of(
        &mut self,
        request: Request,
        view: &Arc<PublishView>,
        registries: &Arc<Registries>,
        t_tdb_s: f64,
    ) -> Forecast {
        if let Some((held, t, known)) = &self.cached
            && held.ptr_eq(&Arc::downgrade(view))
            && *t == t_tdb_s.to_bits()
            && known.request == request
        {
            return known.clone();
        }
        let seed = request
            .seed
            .unwrap_or_else(|| default_seed(request.object, t_tdb_s));
        let outcome = with_context(view, registries, t_tdb_s, |ctx| {
            forecast(
                ctx,
                request.object,
                seed,
                request.speed_m_per_s,
                request.direction,
            )
        });
        let next = Forecast {
            request,
            seed,
            outcome: outcome
                .map(|engine| view_of(&engine))
                .map_err(|e| error_of(&request, &e)),
        };
        self.cached = Some((Arc::downgrade(view), t_tdb_s.to_bits(), next.clone()));
        next
    }

    /// Avant l'image de l'interface : `selected` peut-il exploser, et que prévoit le moteur pour le formulaire ouvert ?
    pub fn before_ui(
        &mut self,
        ui: &mut Ui,
        view: Option<&Arc<PublishView>>,
        selected: Option<ObjectId>,
        registries: &Arc<Registries>,
        t_tdb_s: f64,
    ) {
        let offered = view
            .and_then(|v| selected.filter(|id| v.objects().get(*id).is_some_and(is_explodable)));
        let request = ui.supernova_request(event_limits().speed_max_m_per_s);
        let forecast = view
            .zip(request)
            .map(|(v, request)| self.forecast_of(request, v, registries, t_tdb_s));
        let out_of_reach = view.zip(selected).and_then(|(v, id)| {
            with_context(v, registries, t_tdb_s, |ctx| out_of_reach(ctx, id)).then_some(id)
        });
        ui.set_supernova_feed(SupernovaFeed {
            offered,
            forecast,
            out_of_reach,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// PO-4 : la limite de la caméra se compte depuis le barycentre, décalage de la région compris.
    #[test]
    fn po4_the_camera_limit_counts_the_region_offset() {
        let limit = MAX_DISTANCE_FROM_SUN_M;
        assert!(!beyond_reach([0.0; 3], [0.99 * limit, 0.0, 0.0]));
        assert!(beyond_reach([0.0; 3], [0.0, 1.01 * limit, 0.0]));
        assert!(beyond_reach(
            [0.6 * limit, 0.0, 0.0],
            [0.6 * limit, 0.0, 0.0]
        ));
        assert!(!beyond_reach(
            [0.6 * limit, 0.0, 0.0],
            [-0.6 * limit, 0.0, 0.0]
        ));
    }
}
