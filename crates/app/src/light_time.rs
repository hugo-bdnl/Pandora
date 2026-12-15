//! Temps de lumière des ombres, côté application (lot 2e d'E1.2, EF-04b (3), CA-122 volet rendu, QO-2 d'ADR-0029).
//!
//! Le calcul est celui de la vue de publication (`PublishView::retarded_positions_into`, lot 1e) ; le rendu ne dépend pas de
//! `pandora-world` : l'application lui tend cette lecture par `RenderFrame::light_time`. La vue est celle de l'image
//! (`HostHandle::frame_view`) et l'instant celui de `RenderFrame::t_tdb_s` : positions dessinées et ombres s'accordent.
//!
//! Une lecture impossible (instant retardé antérieur à `earliest_readable_tdb_s`, objet pas encore créé) rend `None` : le rendu
//! prend la position géométrique à `t` pour la paire et la compte (`ShadowStats::light_time_fallbacks`). Ici, chaque repli est
//! compté et journalisé au plus une fois toutes les `LOG_PERIOD` : jamais muet, jamais un message par image à 60 i/s.

use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::time::{Duration, Instant};

use pandora_coords::UniversePos;
use pandora_model::ObjectId;
use pandora_render::shadows::{LightTimeSource, V_OVER_C_MAX};
use pandora_world::light_time::Retarded;
use pandora_world::{FrameState, PublishView};

use crate::bridge::STAR_CATEGORY;

/// Réserve sur la vitesse des objets de l'image pour la borne du pré-filtre : la vitesse à `t` ne borne pas exactement celle sur
/// `[t - tau, t]` (un corps rapide peut accélérer pendant la traversée de la lumière). Un facteur 1,5 couvre une variation de 50 %
/// de la vitesse sur `tau` (au plus quelques heures pour Pluton, quelques secondes pour une lune) ; ce n'est pas une garantie,
/// voir `pandora_render::shadows::light_time`.
pub const SPEED_RESERVE: f64 = 1.5;

/// Intervalle minimal entre deux messages de repli.
pub const LOG_PERIOD: Duration = Duration::from_secs(5);

/// Source des positions retardées d'une image : une vue, la clé de la source de lumière, un tampon réutilisé (aucune allocation
/// par image au régime établi).
#[derive(Default)]
pub struct ViewLight {
    view: Option<Arc<PublishView>>,
    sun: Option<ObjectId>,
    /// Borne `|v| / c` des objets de l'image, réserve comprise, plancher `V_OVER_C_MAX`.
    speed_bound: f64,
    no_star_logged: bool,
    out: RefCell<Vec<Retarded>>,
    fallbacks: Cell<u64>,
    last_log: Cell<Option<Instant>>,
}

impl std::fmt::Debug for ViewLight {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ViewLight")
            .field("view", &self.view.is_some())
            .field("sun", &self.sun)
            .field("fallbacks", &self.fallbacks.get())
            .finish()
    }
}

impl ViewLight {
    /// Pose la vue et la source de lumière (première étoile de `state`, comme `bridge`) de l'image qui suit.
    pub fn set_frame(&mut self, view: Option<Arc<PublishView>>, state: &FrameState) {
        self.speed_bound = view.as_ref().map_or(V_OVER_C_MAX, |v| {
            let fastest = state
                .objects
                .iter()
                .filter_map(|o| v.state_at(o.id, state.t_tdb_s))
                .map(|s| norm(s.local.velocity_m_per_s))
                .fold(0.0, f64::max);
            speed_bound_over_c(fastest)
        });
        self.view = view;
        self.sun = state
            .objects
            .iter()
            .find(|o| o.category.0 == STAR_CATEGORY)
            .map(|o| o.id);
        // Scène sans étoile (légitime : mesures du lab) : pas de source de lumière à retarder, donc pas de temps de lumière ; dit
        // UNE fois, jamais un repli par image.
        if self.view.is_some() && self.sun.is_none() && !self.no_star_logged {
            self.no_star_logged = true;
            log::warn!(
                "temps de lumière : aucune étoile dans l'image, ombres à positions géométriques"
            );
        }
    }

    /// Vrai si le rendu peut demander des positions retardées : une vue ET une source de lumière.
    pub fn is_ready(&self) -> bool {
        self.view.is_some() && self.sun.is_some()
    }

    /// La source à donner à `RenderFrame::light_time`, ou `None` si elle n'est pas prête.
    pub fn source(&self) -> Option<&dyn LightTimeSource> {
        self.is_ready().then_some(self as &dyn LightTimeSource)
    }

    /// Lectures impossibles depuis le début.
    pub fn fallbacks(&self) -> u64 {
        self.fallbacks.get()
    }

    fn read(&self, receiver: UniversePos, t_tdb_s: f64, id: ObjectId) -> Option<UniversePos> {
        let view = self.view.as_ref()?;
        let mut out = self.out.borrow_mut();
        match view.retarded_positions_into(receiver, t_tdb_s, &[id], &mut out) {
            Ok(()) => out.first().map(|r| r.position),
            Err(error) => {
                self.note_fallback(id, t_tdb_s, &error);
                None
            }
        }
    }

    fn note_fallback(&self, id: ObjectId, t_tdb_s: f64, error: &dyn std::fmt::Debug) {
        self.fallbacks.set(self.fallbacks.get() + 1);
        let due = self
            .last_log
            .get()
            .is_none_or(|at| at.elapsed() >= LOG_PERIOD);
        if due {
            self.last_log.set(Some(Instant::now()));
            log::warn!(
                "temps de lumière : lecture retardée de l'objet {} impossible à t = {t_tdb_s} s ({error:?}) ; position géométrique \
                 utilisée pour l'ombre ({} replis depuis le départ)",
                id.0,
                self.fallbacks.get()
            );
        }
    }
}

fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// Borne `v / c` du pré-filtre pour des objets dont le plus rapide va à `fastest_m_per_s` : réserve [`SPEED_RESERVE`], plancher
/// [`V_OVER_C_MAX`] (une vitesse non finie donne le plafond 0,1 c des événements, `VELOCITY_MAX_OVER_C`).
pub fn speed_bound_over_c(fastest_m_per_s: f64) -> f64 {
    let ratio = if fastest_m_per_s.is_finite() {
        fastest_m_per_s / pandora_sim::constants::SPEED_OF_LIGHT_M_PER_S
    } else {
        0.1
    };
    (SPEED_RESERVE * ratio).max(V_OVER_C_MAX)
}

impl LightTimeSource for ViewLight {
    fn max_speed_over_c(&self) -> f64 {
        self.speed_bound.max(V_OVER_C_MAX)
    }

    fn sun(&self, receiver: UniversePos, t_tdb_s: f64) -> Option<UniversePos> {
        self.read(receiver, t_tdb_s, self.sun?)
    }

    fn body(&self, receiver: UniversePos, t_tdb_s: f64, key: u64) -> Option<UniversePos> {
        self.read(receiver, t_tdb_s, ObjectId(key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_speed_bound_has_a_floor_a_reserve_and_a_ceiling() {
        const C: f64 = pandora_sim::constants::SPEED_OF_LIGHT_M_PER_S;
        assert_eq!(
            speed_bound_over_c(5.0e4),
            V_OVER_C_MAX,
            "planètes : plancher"
        );
        assert!(
            (speed_bound_over_c(0.05 * C) - 0.075).abs() < 1e-12,
            "0,05 c, réserve 1,5"
        );
        assert!(
            (speed_bound_over_c(f64::NAN) - 0.15).abs() < 1e-12,
            "non fini : plafond des événements"
        );
    }

    #[test]
    fn a_scene_without_a_star_has_no_light_time_source() {
        let mut light = ViewLight::default();
        let state = FrameState {
            t_tdb_s: 0.0,
            objects: Vec::new(),
            test_mass_positions: Vec::new(),
            fidelity_by_region: Vec::new(),
        };
        light.set_frame(None, &state);
        assert!(light.source().is_none());
    }
}
