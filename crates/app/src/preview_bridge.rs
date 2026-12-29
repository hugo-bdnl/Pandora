//! Pont `OrbitPreview` -> aperçu du rendu : le centre est résolu dans la scène affichée à chaque image (l'aperçu suit
//! son étoile). Lecture seule.

use std::sync::Arc;

use pandora_coords::UniversePos;
use pandora_model::{Object, ObjectId, PropertyKey, keys};
use pandora_render::PreviewDraw;
use pandora_sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2;
use pandora_world::HostHandle;

use crate::bridge::MarkerSource;
use crate::creator_preview::{OrbitPreview, PreviewCentre};

/// Aperçu de l'image et, pour un centre double, les GM que la scène ne porte pas.
#[derive(Debug, Clone, Copy)]
pub struct PreviewSource<'a> {
    pub preview: &'a OrbitPreview,
    pub pair_gm_m3_per_s2: Option<[f64; 2]>,
}

/// GM d'un objet du magasin : propriété `gm`, sinon `G` fois sa masse ; `None` si aucune n'est strictement positive.
pub fn gm_of(object: &Object) -> Option<f64> {
    let positive = |key: &str| {
        object
            .properties
            .get(&PropertyKey::new(key))
            .map(|q| q.value_si)
            .filter(|v| v.is_finite() && *v > 0.0)
    };
    positive(keys::GM)
        .or_else(|| positive(keys::MASS).map(|m| m * GRAVITATIONAL_CONSTANT_M3_PER_KG_S2))
}

/// Complète `preview` pour le rendu. La vue de l'hôte n'est prise que pour un centre double, et rendue aussitôt
/// (ADR-0028).
pub fn preview_source<'a>(
    preview: &'a OrbitPreview,
    host: Option<&HostHandle>,
) -> PreviewSource<'a> {
    let pair_gm_m3_per_s2 = match preview.centre {
        PreviewCentre::Pair(a, b) => host.and_then(HostHandle::view).and_then(|view| {
            let gm = |id: ObjectId| view.objects().get(id).and_then(gm_of);
            Some([gm(a)?, gm(b)?])
        }),
        PreviewCentre::Body(_) | PreviewCentre::Fixed(_) => None,
    };
    PreviewSource {
        preview,
        pair_gm_m3_per_s2,
    }
}

/// Ce que le rendu dessine ; `None` si le centre n'existe pas (ou plus) dans la scène. `objects` : tous les objets de
/// l'image (`Bridged::marker_sources`), à leurs positions réelles.
pub fn preview_draw(source: &PreviewSource<'_>, objects: &[MarkerSource]) -> Option<PreviewDraw> {
    let preview = source.preview;
    let position = |id: ObjectId| objects.iter().find(|o| o.id == id).map(|o| o.position);
    let centre = match preview.centre {
        PreviewCentre::Body(id) => position(id)?,
        PreviewCentre::Pair(a, b) => {
            let [gm_a, gm_b] = source.pair_gm_m3_per_s2?;
            let from = position(a)?;
            let share = gm_b / (gm_a + gm_b);
            from.try_add(UniversePos::delta_m(from, position(b)?) * share)
                .ok()?
        }
        PreviewCentre::Fixed(at) => at,
    };
    Some(PreviewDraw {
        revision: preview.revision,
        centre,
        closed: preview.closed,
        points_from_centre_m: Arc::clone(&preview.points_from_centre_m),
        body_from_centre_m: preview.body_from_centre_m,
        body_radius_m: preview.body_radius_m,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pandora_coords::glam::DVec3;

    fn at(x: f64) -> UniversePos {
        UniversePos::try_from_meters(DVec3::new(x, 0.0, 0.0)).expect("finie")
    }

    fn objects(shift_m: f64) -> Vec<MarkerSource> {
        [(1, 0.0), (2, 4.0e9)]
            .map(|(id, x)| MarkerSource {
                id: ObjectId(id),
                position: at(x + shift_m),
                radius_m: 1.0,
            })
            .to_vec()
    }

    fn preview(centre: PreviewCentre) -> OrbitPreview {
        OrbitPreview {
            revision: 3,
            centre,
            closed: true,
            points_from_centre_m: Arc::new([[1.0, 0.0, 0.0]]),
            body_from_centre_m: [1.0, 0.0, 0.0],
            body_radius_m: 2.0,
        }
    }

    fn centre_of(centre: PreviewCentre, gm: Option<[f64; 2]>, shift_m: f64) -> Option<UniversePos> {
        let preview = preview(centre);
        let source = PreviewSource {
            preview: &preview,
            pair_gm_m3_per_s2: gm,
        };
        preview_draw(&source, &objects(shift_m)).map(|d| d.centre)
    }

    #[test]
    fn the_centre_follows_the_body_shown_in_the_scene() {
        let body = PreviewCentre::Body(ObjectId(2));
        assert_eq!(centre_of(body, None, 0.0), Some(at(4.0e9)));
        assert_eq!(centre_of(body, None, 1.0e15), Some(at(1.0e15 + 4.0e9)));
        assert_eq!(centre_of(PreviewCentre::Body(ObjectId(9)), None, 0.0), None);
    }

    #[test]
    fn a_pair_is_centred_on_its_barycentre_weighted_by_gm() {
        let pair = PreviewCentre::Pair(ObjectId(1), ObjectId(2));
        assert_eq!(centre_of(pair, Some([3.0, 1.0]), 0.0), Some(at(1.0e9)));
        assert_eq!(centre_of(pair, Some([1.0, 3.0]), 0.0), Some(at(3.0e9)));
        assert_eq!(centre_of(pair, None, 0.0), None, "sans GM : rien");
        let gone = PreviewCentre::Pair(ObjectId(1), ObjectId(9));
        assert_eq!(centre_of(gone, Some([1.0, 1.0]), 0.0), None);
    }

    #[test]
    fn a_fixed_centre_is_taken_as_is_and_the_geometry_passes_through() {
        let fixed = preview(PreviewCentre::Fixed(at(5.0e14)));
        let source = preview_source(&fixed, None);
        let draw = preview_draw(&source, &[]).expect("centre fixe");
        assert_eq!(draw.centre, at(5.0e14));
        assert_eq!(draw.revision, 3);
        assert!(Arc::ptr_eq(
            &draw.points_from_centre_m,
            &fixed.points_from_centre_m
        ));
        assert_eq!(
            (draw.body_from_centre_m, draw.body_radius_m),
            ([1.0, 0.0, 0.0], 2.0)
        );
    }
}
