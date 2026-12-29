//! « Forcer la rupture » côté produit (EF-65) : l'astre qui l'offre et la prévision du moteur, la même fonction que
//! l'application (`content::events::disruption`). Rien n'est calculé ici.

use std::sync::{Arc, Weak};

use pandora_content::events::disruption::{Cause, forecast, is_disruptable};
use pandora_events::{EventError, Registries};
use pandora_model::ObjectId;
use pandora_ui::{DisruptionFeed, Forecast, ForecastError, ForecastView, Ui};
use pandora_world::PublishView;

use crate::creator_eval::with_context;

/// La dernière prévision et ce qui l'a produite : le calcul parcourt les objets, il ne se refait que si le monde ou la
/// date changent, et seulement tant que le formulaire est ouvert.
#[derive(Default)]
pub struct DisruptionHost {
    cached: Option<(Weak<PublishView>, u64, bool, Forecast)>,
}

impl DisruptionHost {
    fn forecast_of(
        &mut self,
        object: ObjectId,
        destroy: bool,
        view: &Arc<PublishView>,
        registries: &Arc<Registries>,
        t_tdb_s: f64,
    ) -> Forecast {
        if let Some((held, t, held_destroy, known)) = &self.cached
            && held.ptr_eq(&Arc::downgrade(view))
            && *t == t_tdb_s.to_bits()
            && known.object == object
            && *held_destroy == destroy
        {
            return *known;
        }
        let cause = if destroy {
            Cause::Destroy
        } else {
            Cause::Forced
        };
        let outcome = with_context(view, registries, t_tdb_s, |ctx| {
            forecast(ctx, object, cause)
        });
        let next = Forecast {
            object,
            outcome: outcome
                .map(|f| ForecastView {
                    clusters: f.clusters,
                    off_model: f.off_model,
                })
                .map_err(|e| match e {
                    EventError::RequiresNBody(_) => ForecastError::RequiresNBody,
                    other => {
                        log::warn!("rupture de {} : pas de prévision : {other}", object.0);
                        ForecastError::Unavailable
                    }
                }),
        };
        self.cached = Some((Arc::downgrade(view), t_tdb_s.to_bits(), destroy, next));
        next
    }

    /// Avant l'image de l'interface : `selected` offre-t-il la rupture, et que prévoit le moteur pour le formulaire
    /// ouvert ?
    pub fn before_ui(
        &mut self,
        ui: &mut Ui,
        view: Option<&Arc<PublishView>>,
        selected: Option<ObjectId>,
        registries: &Arc<Registries>,
        t_tdb_s: f64,
    ) {
        let offered = view
            .and_then(|v| selected.filter(|id| v.objects().get(*id).is_some_and(is_disruptable)));
        let forecast = view.zip(ui.disruption_target()).map(|(v, object)| {
            let destroy = ui.disruption_destroys();
            self.forecast_of(object, destroy, v, registries, t_tdb_s)
        });
        ui.set_disruption_feed(DisruptionFeed { offered, forecast });
    }
}

#[cfg(test)]
mod tests {
    use pandora_sim::testmass::PbConfig;
    use pandora_ui::disruption::is_body_limit;

    /// Le texte que le moteur rend quand la région est pleine est bien celui que l'interface reconnaît.
    #[test]
    fn the_engine_body_limit_message_is_recognized() {
        let full = PbConfig::default()
            .validate(1_000)
            .expect_err("plafond P-B");
        assert!(
            is_body_limit(full.message_key(), &full.message_args()),
            "{full}"
        );
        let other = vec![("detail".to_owned(), "rayon nul".to_owned())];
        assert!(!is_body_limit(full.message_key(), &other));
    }
}
