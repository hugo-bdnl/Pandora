//! Pont `FrameState` -> données du rendu (lots R0 puis R1). Le rendu lit l'état, il ne le modifie jamais.
//!
//! R0 : sphères, une clé de matériau par texture (ou par catégorie). R1 : points (masses-tests), marqueurs EF-11,
//! échelle d'affichage EF-12. Les positions passent telles quelles de l'état au rendu : ni l'échelle ni les marqueurs
//! n'en modifient une seule (EF-12 : positions bit-identiques avant et après la bascule).

use pandora_coords::{CameraView, UniversePos};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{ObjectId, RenderHint};
use pandora_render::markers as render_markers;
use pandora_render::{BodyDraw, ENLARGED_RADIUS_SCALE, MarkerDraw, MaterialKey};
use pandora_ui::ScaleMode;
use pandora_world::FrameState;

/// Catégorie dont le premier objet éclaire la scène.
const STAR_CATEGORY: &str = "star";

/// Objet candidat à un marqueur : position et rayon RÉELS (l'échelle d'affichage est appliquée dans `markers`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkerSource {
    pub id: ObjectId,
    pub position: UniversePos,
    pub radius_m: f64,
}

/// Ce que le rendu reçoit d'un `FrameState`.
#[derive(Debug, Clone, PartialEq)]
pub struct Bridged {
    pub bodies: Vec<BodyDraw>,
    pub points: Vec<UniversePos>,
    /// Position de la source de lumière : première étoile de la frame ; sinon l'origine du système solaire.
    pub sun: UniversePos,
    /// Tous les objets de la frame : le choix de ceux qui reçoivent un marqueur dépend de la caméra (`markers`).
    pub marker_sources: Vec<MarkerSource>,
}

/// Facteur appliqué aux rayons affichés (EF-12) : 1,0 en échelle réelle (défaut au lancement), agrandi sinon.
pub fn radius_scale(mode: ScaleMode) -> f64 {
    match mode {
        ScaleMode::Real => 1.0,
        ScaleMode::Enlarged => ENLARGED_RADIUS_SCALE,
    }
}

/// Traduit `state` (positions déjà hiérarchiques).
///
/// Sans étoile dans la frame (scènes de mesure du lab), la lumière vient de l'origine du système solaire
/// (`solar_system_origin()`), pas de `UniversePos::ORIGIN` : l'origine de l'univers est Sgr A* (ADR-0013), à ~10²⁰ m
/// du Soleil, et n'a aucune raison d'éclairer quoi que ce soit.
pub fn bridge(state: &FrameState) -> Bridged {
    let sun = state
        .objects
        .iter()
        .find(|o| o.category.0 == STAR_CATEGORY)
        .map_or_else(solar_system_origin, |o| o.position);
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
    let marker_sources = state
        .objects
        .iter()
        .map(|o| MarkerSource {
            id: o.id,
            position: o.position,
            radius_m: o.radius_m,
        })
        .collect();
    Bridged {
        bodies,
        points: state.test_mass_positions.clone(),
        sun,
        marker_sources,
    }
}

/// Marqueurs de la frame (EF-11) : tout objet de diamètre apparent < 2 px, au rayon AFFICHÉ (`radius_scale` compris),
/// devant la caméra. `selected` : l'objet sélectionné (marqueur plus grand). Les positions sont celles de l'état.
pub fn markers(
    camera: &CameraView,
    viewport_px: [u32; 2],
    radius_scale: f64,
    sources: &[MarkerSource],
    selected: Option<ObjectId>,
) -> Vec<MarkerDraw> {
    sources
        .iter()
        .filter(|s| {
            render_markers::needs_marker(
                camera,
                s.position,
                s.radius_m * radius_scale,
                viewport_px[1],
            )
        })
        .map(|s| MarkerDraw {
            position: s.position,
            label_px: None,
            selected: selected == Some(s.id),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dispatch::DispatchState;
    use pandora_coords::glam::{DQuat, DVec3};
    use pandora_model::CategoryId;
    use pandora_world::ObjectSample;

    fn sample(id: u64, category: &str, x: f64, hint: RenderHint) -> ObjectSample {
        sample_sized(id, category, x, 1.0, hint)
    }

    fn sample_sized(
        id: u64,
        category: &str,
        x: f64,
        radius_m: f64,
        hint: RenderHint,
    ) -> ObjectSample {
        ObjectSample {
            id: ObjectId(id),
            position: UniversePos::try_from_meters(DVec3::new(x, 0.0, 0.0)).expect("finie"),
            radius_m,
            orientation: DQuat::IDENTITY,
            category: CategoryId(category.to_owned()),
            horizons_id: None,
            hint,
        }
    }

    fn state(objects: Vec<ObjectSample>) -> FrameState {
        FrameState {
            t_tdb_s: 0.0,
            objects,
            test_mass_positions: Vec::new(),
            fidelity_by_region: Vec::new(),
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
        // Tous les objets, y compris les points, sont candidats à un marqueur.
        assert_eq!(b.marker_sources.len(), 3);
    }

    #[test]
    fn without_a_star_the_light_comes_from_the_solar_system_origin_not_from_sgr_a_star() {
        let b = bridge(&state(Vec::new()));
        assert_eq!(b.sun, solar_system_origin());
        assert_ne!(b.sun, UniversePos::ORIGIN);
    }

    #[test]
    fn test_masses_pass_through_unchanged() {
        let p = UniversePos::try_from_meters(DVec3::new(1.0e11, 2.0e10, -3.0e9)).expect("finie");
        let mut s = state(Vec::new());
        s.test_mass_positions = vec![p, p];
        assert_eq!(bridge(&s).points, vec![p, p]);
    }

    /// Caméra à 1e9 m du centre de l'origine, regardant vers -X ; champ 60 degrés ; hauteur 1080 px.
    fn camera() -> CameraView {
        CameraView::looking_along(
            UniversePos::try_from_meters(DVec3::new(1.0e9, 0.0, 0.0)).expect("finie"),
            DVec3::NEG_X,
            DVec3::Z,
            std::f64::consts::FRAC_PI_3,
        )
    }

    fn source(id: u64, x: f64, radius_m: f64) -> MarkerSource {
        MarkerSource {
            id: ObjectId(id),
            position: UniversePos::try_from_meters(DVec3::new(x, 0.0, 0.0)).expect("finie"),
            radius_m,
        }
    }

    #[test]
    fn ef11_only_bodies_under_two_pixels_get_a_marker() {
        // À 1e9 m : un rayon de 1e6 m donne 1,87 px (marqueur) ; un rayon de 1e7 m donne 18,7 px (pas de marqueur).
        let sources = [source(1, 0.0, 1.0e6), source(2, 0.0, 1.0e7)];
        let m = markers(&camera(), [1920, 1080], 1.0, &sources, None);
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].position, sources[0].position);
        assert!(!m[0].selected);
    }

    #[test]
    fn ef11_every_body_of_the_scene_is_visible_by_a_sphere_or_a_marker() {
        // Un corps est dessiné par sa sphère (>= 2 px) OU par un marqueur (< 2 px) : jamais ni l'un ni l'autre.
        let cam = camera();
        for radius_m in [1.0e3, 1.0e5, 5.0e5, 1.0e6, 1.07e6, 2.0e6, 1.0e7, 1.0e8] {
            let has_marker =
                !markers(&cam, [1920, 1080], 1.0, &[source(1, 0.0, radius_m)], None).is_empty();
            let diameter_px = pandora_render::markers::apparent_diameter_px(
                &cam,
                source(1, 0.0, radius_m).position,
                radius_m,
                1080,
            );
            assert_eq!(
                has_marker,
                diameter_px < 2.0,
                "rayon {radius_m} : {diameter_px} px"
            );
        }
    }

    #[test]
    fn behind_the_camera_there_is_no_marker() {
        let m = markers(&camera(), [1920, 1080], 1.0, &[source(1, 5.0e9, 1.0)], None);
        assert!(m.is_empty());
    }

    /// U4 : le monde publie une masse-test créée par un événement comme objet (`objects`) ET comme point ; une masse-test
    /// du jeu de données n'est qu'un point ; une masse fusionnée (retirée du magasin) n'est plus publiée du tout.
    #[test]
    fn a_created_test_mass_has_a_selectable_marker_a_dataset_one_has_none_and_a_merged_one_no_longer()
     {
        let created = sample_sized(7, "test_mass", 0.0, 1.5, RenderHint::Point);
        let mut s = state(vec![created.clone()]);
        s.test_mass_positions = vec![created.position, created.position];
        let b = bridge(&s);
        // Pas de sphère : la masse reste un point dans le rendu, plus un marqueur.
        assert!(b.bodies.is_empty());
        assert_eq!(b.points.len(), 2);
        let m = markers(
            &camera(),
            [1920, 1080],
            1.0,
            &b.marker_sources,
            Some(ObjectId(7)),
        );
        assert_eq!(
            m.len(),
            1,
            "seule la masse créée a un marqueur, pas les points du jeu de données"
        );
        assert_eq!(m[0].position, created.position);
        assert!(
            m[0].selected,
            "le clic sur le marqueur la sélectionne : orange"
        );
        // Fusion : l'objet n'est plus dans l'image, son marqueur disparaît.
        let mut merged = state(Vec::new());
        merged.test_mass_positions = vec![created.position];
        let b = bridge(&merged);
        let m = markers(
            &camera(),
            [1920, 1080],
            1.0,
            &b.marker_sources,
            Some(ObjectId(7)),
        );
        assert!(m.is_empty());
    }

    #[test]
    fn the_selected_object_has_the_selected_marker() {
        let sources = [source(1, 0.0, 1.0e3), source(2, 0.0, 1.0e3)];
        let m = markers(&camera(), [1920, 1080], 1.0, &sources, Some(ObjectId(2)));
        assert_eq!(m.len(), 2);
        assert!(!m[0].selected && m[1].selected);
    }

    #[test]
    fn ef12_the_scale_is_real_at_launch_and_enlarged_only_on_request() {
        assert_eq!(radius_scale(DispatchState::default().scale_mode), 1.0);
        assert_eq!(radius_scale(ScaleMode::Real), 1.0);
        assert!(radius_scale(ScaleMode::Enlarged) > 1.0);
    }

    #[test]
    fn ef12_the_scale_toggle_changes_no_position() {
        // La bascule ne touche que le rayon affiché : les positions des marqueurs sont celles de l'état, au bit près,
        // et l'état traduit est le même quelle que soit l'échelle (le pont ne la reçoit même pas).
        let s = state(vec![
            sample_sized(
                1,
                "planet",
                1.5e11,
                6.371e6,
                RenderHint::Sphere { texture: None },
            ),
            sample_sized(
                2,
                "planet",
                7.8e11,
                7.15e7,
                RenderHint::Sphere { texture: None },
            ),
        ]);
        let before = bridge(&s);
        let sources = before.marker_sources.clone();
        let cam = camera();
        let real = markers(
            &cam,
            [1920, 1080],
            radius_scale(ScaleMode::Real),
            &sources,
            None,
        );
        let big = markers(
            &cam,
            [1920, 1080],
            radius_scale(ScaleMode::Enlarged),
            &sources,
            None,
        );
        let after = bridge(&s);
        assert_eq!(before, after);
        for m in real.iter().chain(&big) {
            assert!(sources.iter().any(|s| s.position == m.position));
        }
        // L'agrandissement ne peut que retirer des marqueurs (les corps grossissent).
        assert!(big.len() <= real.len());
    }
}
