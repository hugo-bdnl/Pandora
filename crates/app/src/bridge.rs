//! Pont `FrameState` -> données du rendu (lots R0 puis R1). Le rendu lit l'état, il ne le modifie jamais.
//! R0 : sphères seulement, une clé de matériau par texture (ou par catégorie) ; points et repères viennent en R1.

use pandora_coords::UniversePos;
use pandora_model::RenderHint;
use pandora_render::{BodyDraw, MaterialKey};
use pandora_world::FrameState;

/// Catégorie dont le premier objet éclaire la scène.
const STAR_CATEGORY: &str = "star";

/// Ce que le rendu reçoit d'un `FrameState`.
#[derive(Debug, Clone, PartialEq)]
pub struct Bridged {
    pub bodies: Vec<BodyDraw>,
    pub points: Vec<UniversePos>,
    /// Position de la source de lumière : première étoile de la frame, sinon l'origine.
    pub sun: UniversePos,
}

/// Traduit `state` (positions déjà hiérarchiques).
pub fn bridge(state: &FrameState) -> Bridged {
    let sun = state
        .objects
        .iter()
        .find(|o| o.category.0 == STAR_CATEGORY)
        .map_or(UniversePos::ORIGIN, |o| o.position);
    let bodies = state
        .objects
        .iter()
        .filter_map(|o| {
            let material = match &o.hint {
                RenderHint::Sphere { texture } => {
                    texture.clone().unwrap_or_else(|| o.category.0.clone())
                }
                _ => return None,
            };
            Some(BodyDraw {
                key: o.id.0,
                position: o.position,
                radius_m: o.radius_m,
                orientation: o.orientation,
                material: MaterialKey(material),
            })
        })
        .collect();
    Bridged {
        bodies,
        points: state.test_mass_positions.clone(),
        sun,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pandora_coords::glam::{DQuat, DVec3};
    use pandora_model::{CategoryId, ObjectId};
    use pandora_world::ObjectSample;

    fn sample(id: u64, category: &str, x: f64, hint: RenderHint) -> ObjectSample {
        ObjectSample {
            id: ObjectId(id),
            position: UniversePos::try_from_meters(DVec3::new(x, 0.0, 0.0)).expect("finie"),
            radius_m: 1.0,
            orientation: DQuat::IDENTITY,
            category: CategoryId(category.to_owned()),
            horizons_id: None,
            hint,
        }
    }

    #[test]
    fn spheres_become_bodies_and_the_first_star_is_the_sun() {
        let state = FrameState {
            t_tdb_s: 0.0,
            objects: vec![
                sample(1, "planet", 5.0, RenderHint::Sphere { texture: None }),
                sample(
                    2,
                    "star",
                    9.0,
                    RenderHint::Sphere {
                        texture: Some("sun".into()),
                    },
                ),
                sample(3, "asteroid", 7.0, RenderHint::Point),
            ],
            test_mass_positions: Vec::new(),
            fidelity_by_region: Vec::new(),
        };
        let b = bridge(&state);
        assert_eq!(b.bodies.len(), 2);
        assert_eq!(b.bodies[0].material, MaterialKey("planet".into()));
        assert_eq!(b.bodies[1].material, MaterialKey("sun".into()));
        assert_eq!(b.sun, state.objects[1].position);
    }

    #[test]
    fn without_a_star_the_light_is_at_the_origin() {
        let state = FrameState {
            t_tdb_s: 0.0,
            objects: Vec::new(),
            test_mass_positions: Vec::new(),
            fidelity_by_region: Vec::new(),
        };
        assert_eq!(bridge(&state).sun, UniversePos::ORIGIN);
    }
}
