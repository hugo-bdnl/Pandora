//! Pont `FrameState` -> données du rendu (lots R0 puis R1). Le rendu lit l'état, il ne le modifie jamais.
//!
//! R0 : sphères, une clé de matériau par texture (ou par catégorie). R1 : points (masses-tests), marqueurs EF-11,
//! échelle d'affichage EF-12. Les positions passent telles quelles de l'état au rendu : ni l'échelle ni les marqueurs
//! n'en modifient une seule (EF-12 : positions bit-identiques avant et après la bascule).

use std::collections::BTreeMap;

use pandora_content::categories::appearance;
use pandora_content::categories::black_hole::BLACK_HOLE_ID;
use pandora_content::categories::debris_cluster::DEBRIS_CLUSTER_ID;
use pandora_content::categories::neutron_star::NEUTRON_STAR_ID;
use pandora_coords::{CameraView, UniversePos};
use pandora_data::DataSet;
use pandora_model::emission::{SUN_HORIZONS_ID, TEMPERATURE_SUN_NOMINAL_K};
use pandora_model::{CompositionClass, Emission, ObjectId, Quantity, RenderHint, UniformTint};
use pandora_render::markers as render_markers;
use pandora_render::shape::BodyShape;
use pandora_render::{
    BodyDraw, ENLARGED_RADIUS_SCALE, LightSource, MarkerDraw, MaterialKey, Tint, TintClass,
};
use pandora_ui::{MarkerAnchor, ScaleMode};
use pandora_world::{FrameState, ObjectSample};

use crate::surfaces::SurfaceBody;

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
    /// Sources de lumière de la frame (ADR-0031), une par corps émissif. Aucun émetteur : liste vide, aucune lumière.
    pub lights: Vec<LightSource>,
    /// Position du Soleil s'il éclaire, sinon de la première source : repère jour / nuit des zones non cartographiées
    /// (lot 3e d'E1.2). `None` sans aucune source.
    pub sun: Option<UniversePos>,
    /// Planètes créées à surface générée : ce que le gestionnaire des surfaces suit (`surfaces.rs`).
    pub surfaces: Vec<SurfaceBody>,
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

/// Demi-axes pck00011 d'un corps aplati et rayon de référence des données (lot 2c d'E1.2).
#[derive(Debug, Clone, Copy, PartialEq)]
struct PckShape {
    equatorial_m: f64,
    polar_m: f64,
    reference_radius_m: f64,
}

/// Formes aplaties des corps, lues dans les données (`subsystems.json`, pck00011 `BODY*_RADII`) : les MÊMES `a` et `c` et le même
/// rayon de référence que la forme de collision de la simulation (`crates/world/src/region/nbody_aim.rs`, `planet_shapes`,
/// `SystemDef::equatorial_polar_m` et `planet_radius_m`). Le rendu ne possède aucune table : chaque `BodyDraw` reçoit sa forme du pont.
/// Un corps absent de la table (ou sans aplatissement, Vénus, Pluton) est une sphère.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ShapeTable {
    by_object: BTreeMap<ObjectId, PckShape>,
}

impl ShapeTable {
    /// Table des corps de `data` dont pck00011 donne `a != c` : planètes de `bodies` (Mars à Neptune), Terre et Mercure (`extras`).
    pub fn from_data(data: &DataSet) -> Self {
        let mut by_object = BTreeMap::new();
        let Some(subs) = &data.subsystems else {
            return Self { by_object };
        };
        // Rayon de référence : celui du corps massif (`SystemDef::planet_radius_m`, `nbody_aim.rs`), pour que `k = 1` à rayon inchangé.
        let reference_of = |horizons_id: &str| {
            data.bodies
                .iter()
                .find(|b| b.horizons_id == horizons_id)
                .map(|b| (b.id, b.radius_m.value_si))
        };
        let mut insert = |horizons_id: &str, shape: &Option<(Quantity, Quantity)>| {
            let (Some((equatorial, polar)), Some((id, reference_radius_m))) =
                (shape, reference_of(horizons_id))
            else {
                return;
            };
            if equatorial.value_si != polar.value_si {
                by_object.insert(
                    id,
                    PckShape {
                        equatorial_m: equatorial.value_si,
                        polar_m: polar.value_si,
                        reference_radius_m,
                    },
                );
            }
        };
        for body in &subs.bodies {
            insert(&body.horizons_id, &body.equatorial_polar_m);
        }
        for extra in &subs.extras {
            insert(&extra.horizons_id, &extra.equatorial_polar_m);
        }
        Self { by_object }
    }

    /// Forme dessinée de l'objet `o`. Un amas de débris ou un reste est une sphère, quel que soit l'astre qu'il était
    /// (`J_n = 0`).
    pub fn shape_of_object(&self, o: &ObjectSample) -> Option<BodyShape> {
        if is_debris_cluster(o) || remnant_key(o).is_some() {
            return None;
        }
        self.shape_of(o.id, o.radius_m)
    }

    /// Forme dessinée de l'objet `id` au rayon courant `radius_m` de la simulation : `a k`, `c / a` (`BodyShape::from_pck`, règle de
    /// `nbody_aim.rs`). `None` : sphère.
    pub fn shape_of(&self, id: ObjectId, radius_m: f64) -> Option<BodyShape> {
        let pck = self.by_object.get(&id)?;
        BodyShape::from_pck(
            pck.equatorial_m,
            pck.polar_m,
            pck.reference_radius_m,
            radius_m,
        )
    }
}

/// Astre rompu (CA-236) : identifiant, numéro Horizons et grandeurs d'aspect d'avant restent sur l'objet ; seule la
/// catégorie le distingue, et rien d'autre ne doit choisir son aspect.
fn is_debris_cluster(o: &ObjectSample) -> bool {
    o.category.0 == DEBRIS_CLUSTER_ID
}

/// Reste de supernova (CA-244) : sa clé de matériau. Comme un amas, il garde l'identifiant et le numéro Horizons de
/// l'étoile (« 10 » pour le Soleil) : seule sa catégorie le distingue.
fn remnant_key(o: &ObjectSample) -> Option<&'static str> {
    [NEUTRON_STAR_ID, BLACK_HOLE_ID]
        .into_iter()
        .find(|id| o.category.0 == *id)
}

/// Clé de matériau d'un corps sans texture : sa catégorie, sauf si elle est aussi la clé d'un corps réel (`moon`), pour
/// qu'aucun corps créé n'en prenne l'aspect (ADR-0032 point 4).
fn untextured_key(category: &str) -> String {
    if appearance::is_texture_key(category) {
        format!("category:{category}")
    } else {
        category.to_owned()
    }
}

/// Ce que le corps émet, pour le rendu. Le Soleil non modifié (numéro Horizons 10 à 5 772 K) est le blanc de référence :
/// l'image d'E1.2 (EF-51 (2)). Modifié, il suit ses valeurs comme toute étoile. Un trou noir n'émet rien, quoi qu'il porte ;
/// un reste n'est jamais le blanc de référence.
pub fn render_emission(o: &ObjectSample) -> Option<pandora_render::Emission> {
    if o.category.0 == BLACK_HOLE_ID {
        return None;
    }
    let Emission {
        effective_temperature_k,
        ..
    } = o.emission?;
    let reference = o.horizons_id.as_deref() == Some(SUN_HORIZONS_ID)
        && remnant_key(o).is_none()
        && effective_temperature_k == TEMPERATURE_SUN_NOMINAL_K;
    Some(if reference {
        pandora_render::Emission::sun()
    } else {
        pandora_render::Emission::star(effective_temperature_k)
    })
}

/// Teinte unie d'un corps créé, pour le rendu (ADR-0032 point 4).
pub(crate) fn render_tint(tint: UniformTint) -> Tint {
    let class = match tint.composition.class() {
        CompositionClass::Rock => TintClass::Rock,
        CompositionClass::Ice => TintClass::Ice,
        CompositionClass::Gas => TintClass::Gas,
    };
    Tint {
        class,
        bond_albedo: tint.bond_albedo as f32,
    }
}

/// Traduit `state` (positions déjà hiérarchiques) ; `shapes` donne la forme aplatie des corps (`ShapeTable::default()` : sphères).
///
/// Seul un corps qui porte une émission éclaire : sans lui (Soleil supprimé, ou absorbé par un corps qui n'émet pas),
/// la scène est noire. Aucune source n'est inventée.
pub fn bridge(state: &FrameState, shapes: &ShapeTable) -> Bridged {
    Bridged {
        points: state.test_mass_positions.clone(),
        ..bridge_without_points(state, shapes)
    }
}

/// [`bridge`] sans la copie des masses-tests (`points` vide) : le produit garde l'image et le rendu y lit les positions
/// (`FrameSource::points`). Les copier à chaque image (10^4 positions, 480 Ko) pesait sur le fil de rendu (CA-192).
pub fn bridge_without_points(state: &FrameState, shapes: &ShapeTable) -> Bridged {
    let bodies: Vec<BodyDraw> = state
        .objects
        .iter()
        .filter_map(|o| {
            let material = match &o.hint {
                RenderHint::Sphere { texture } => texture
                    .clone()
                    .unwrap_or_else(|| untextured_key(&o.category.0)),
                // La teinte unie reste l'aspect tant que la surface n'est pas calculée.
                RenderHint::GeneratedSurface { .. } => untextured_key(&o.category.0),
                // Seule masse-test publiée parmi les objets : celle que l'utilisateur a créée. De près, un disque éclairé
                // à sa taille (CA-208) ; la passe planètes ne dessine rien sous un pixel. Sans rayon : le point seul.
                RenderHint::Point if o.radius_m > 0.0 => untextured_key(&o.category.0),
                _ => return None,
            };
            // Amas ou reste : ni carte, ni anneaux, ni atmosphère ; tout cela suit la clé de matériau.
            let cluster = is_debris_cluster(o);
            let material = match remnant_key(o) {
                Some(key) => key.to_owned(),
                None if cluster => DEBRIS_CLUSTER_ID.to_owned(),
                None => material,
            };
            Some(BodyDraw {
                key: o.id.0,
                position: o.position,
                radius_m: o.radius_m,
                orientation: o.orientation,
                material: MaterialKey(material),
                shape: shapes.shape_of_object(o),
                emission: render_emission(o),
                tint: match o.category.0.as_str() {
                    DEBRIS_CLUSTER_ID => Some(Tint::debris_cluster()),
                    BLACK_HOLE_ID => Some(Tint::black_hole()),
                    NEUTRON_STAR_ID => None,
                    _ => o.tint.map(render_tint),
                },
            })
        })
        .collect();
    let lights: Vec<LightSource> = bodies
        .iter()
        .filter_map(|b| {
            let emission = b.emission.as_ref()?;
            Some(LightSource::new(b.key, b.position, b.radius_m, emission))
        })
        .collect();
    let is_sun = |key: u64| {
        state.objects.iter().any(|o| {
            o.id.0 == key
                && o.horizons_id.as_deref() == Some(SUN_HORIZONS_ID)
                && remnant_key(o).is_none()
        })
    };
    let sun = lights
        .iter()
        .find(|l| is_sun(l.key))
        .or(lights.first())
        .map(|l| l.position);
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
        points: Vec::new(),
        lights,
        sun,
        surfaces: state.objects.iter().filter_map(SurfaceBody::of).collect(),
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

/// Marqueurs à libeller (lot 3c d'E1.2, CA-133) : ceux que le rendu dessine, soit les marqueurs EF-11 (`markers`) qui ne
/// sont cachés par aucun disque (`is_occluded`, mêmes rayons affichés que la passe `markers`), dans la fenêtre, avec leur
/// pixel. Une seule définition du « marqueur visible » pour le glyphe et pour son libellé.
pub fn label_anchors(
    camera: &CameraView,
    viewport_px: [u32; 2],
    radius_scale: f64,
    sources: &[MarkerSource],
    bodies: &[BodyDraw],
) -> Vec<MarkerAnchor> {
    sources
        .iter()
        .filter(|s| {
            render_markers::needs_marker(
                camera,
                s.position,
                s.radius_m * radius_scale,
                viewport_px[1],
            ) && !render_markers::is_occluded(camera, s.position, bodies, radius_scale)
        })
        .filter_map(|s| {
            let px = render_markers::project_to_px(camera, s.position, viewport_px)?;
            let inside = (0.0..viewport_px[0] as f32).contains(&px[0])
                && (0.0..viewport_px[1] as f32).contains(&px[1]);
            inside.then_some(MarkerAnchor { id: s.id, px })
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
            emission: None,
            tint: None,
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
    fn spheres_become_bodies_and_only_an_emitting_body_lights_the_scene() {
        // La première étoile de catégorie n'éclaire pas sans émission ; le corps qui en porte une le fait.
        let mut emitter = sample(4, "planet", 11.0, RenderHint::Sphere { texture: None });
        emitter.emission = Some(Emission {
            radius_m: 1.0,
            effective_temperature_k: 3000.0,
            luminosity_w: 1.0,
        });
        let state = state(vec![
            sample(1, "planet", 5.0, RenderHint::Sphere { texture: None }),
            sample(
                2,
                "star",
                9.0,
                RenderHint::Sphere {
                    texture: Some("sun".into()),
                },
            ),
            sample_sized(3, "asteroid", 7.0, 0.0, RenderHint::Point),
            emitter,
        ]);
        let b = bridge(&state, &ShapeTable::default());
        // Le point sans rayon n'a pas de disque.
        assert_eq!(b.bodies.len(), 3);
        assert_eq!(b.bodies[0].material, MaterialKey("planet".into()));
        assert_eq!(b.bodies[1].material, MaterialKey("sun".into()));
        assert_eq!(b.lights.len(), 1);
        assert_eq!(b.lights[0].key, 4);
        assert_eq!(b.sun, Some(state.objects[3].position));
        // Tous les objets, y compris les points, sont candidats à un marqueur.
        assert_eq!(b.marker_sources.len(), 4);
    }

    #[test]
    fn an_untextured_body_never_takes_the_key_of_a_real_one() {
        let b = bridge(
            &state(vec![sample(
                1,
                "moon",
                5.0,
                RenderHint::Sphere { texture: None },
            )]),
            &ShapeTable::default(),
        );
        assert_eq!(b.bodies[0].material, MaterialKey("category:moon".into()));
    }

    #[test]
    fn without_an_emitting_body_there_is_no_light() {
        let b = bridge(&state(Vec::new()), &ShapeTable::default());
        assert!(b.lights.is_empty(), "aucune source : {:?}", b.lights);
        assert_eq!(b.sun, None);
        // Un corps de catégorie « star » sans émission n'éclaire pas davantage.
        let dark = state(vec![sample(
            1,
            "star",
            5.0,
            RenderHint::Sphere { texture: None },
        )]);
        assert!(bridge(&dark, &ShapeTable::default()).lights.is_empty());
    }

    #[test]
    fn test_masses_pass_through_unchanged() {
        let p = UniversePos::try_from_meters(DVec3::new(1.0e11, 2.0e10, -3.0e9)).expect("finie");
        let mut s = state(Vec::new());
        s.test_mass_positions = vec![p, p];
        assert_eq!(bridge(&s, &ShapeTable::default()).points, vec![p, p]);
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
        let b = bridge(&s, &ShapeTable::default());
        // De loin un point et un marqueur ; de près un disque à sa taille (CA-208).
        assert_eq!((b.bodies.len(), b.bodies[0].radius_m), (1, 1.5));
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
        let b = bridge(&merged, &ShapeTable::default());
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
        let before = bridge(&s, &ShapeTable::default());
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
        let after = bridge(&s, &ShapeTable::default());
        assert_eq!(before, after);
        for m in real.iter().chain(&big) {
            assert!(sources.iter().any(|s| s.position == m.position));
        }
        // L'agrandissement ne peut que retirer des marqueurs (les corps grossissent).
        assert!(big.len() <= real.len());
    }

    // ---- Lot 2c d'E1.2 : la forme dessinée est la forme de collision (EF-04 (4), D104) -------------------------------------------

    fn real_data() -> DataSet {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let root =
            pandora_data::locate_root(Some(&dir), std::path::Path::new(".")).expect("racine");
        pandora_data::load(&root).expect("données")
    }

    /// Forme de collision de la planète `id` au rayon `radius_m`, lue à la source unique côté monde
    /// (`SystemsContext::collision_ellipsoid`, qui couvre les systèmes et les planètes aplaties sans système). `None` : sphère.
    fn collision_shape(
        data: &DataSet,
        id: ObjectId,
        radius_m: f64,
    ) -> Option<pandora_sim::ellipsoid::Ellipsoid> {
        pandora_world::solar_systems::systems_context(data)
            .expect("contexte")
            .expect("systèmes")
            .collision_ellipsoid(id, radius_m)
            .expect("ellipsoïde")
    }

    fn planet_id(data: &DataSet, horizons_id: &str) -> (ObjectId, f64) {
        let record = data
            .bodies
            .iter()
            .find(|b| b.horizons_id == horizons_id)
            .expect("planète");
        (record.id, record.radius_m.value_si)
    }

    fn rel(a: f64, b: f64) -> f64 {
        (a / b - 1.0).abs()
    }

    #[test]
    fn the_drawn_shape_is_the_collision_shape_for_every_flat_planet_after_a_radius_edit() {
        let data = real_data();
        let table = ShapeTable::from_data(&data);
        for horizons_id in ["199", "399", "499", "599", "699", "799", "899"] {
            let (id, data_radius_m) = planet_id(&data, horizons_id);
            // Rayon des données, doublé, vingt fois (mode agrandi par édition) et réduit de moitié.
            for factor in [1.0, 2.0, 20.0, 0.5] {
                let radius_m = data_radius_m * factor;
                let collision = collision_shape(&data, id, radius_m)
                    .unwrap_or_else(|| panic!("{horizons_id} aplatie : pas de collision"));
                let drawn = table
                    .shape_of(id, radius_m)
                    .unwrap_or_else(|| panic!("{horizons_id} aplatie : pas de forme"));
                assert!(
                    rel(drawn.equatorial_m, collision.equatorial_m()) < 1e-15,
                    "{horizons_id} x{factor} : a dessiné {} contre collision {}",
                    drawn.equatorial_m,
                    collision.equatorial_m()
                );
                assert!(
                    rel(drawn.polar_m(), collision.polar_m()) < 1e-15,
                    "{horizons_id} x{factor} : c dessiné {} contre collision {}",
                    drawn.polar_m(),
                    collision.polar_m()
                );
            }
        }
    }

    #[test]
    fn the_drawn_earth_has_the_pck_radii_scaled_like_the_planets_also_after_a_radius_edit() {
        // Valeurs absolues de pck00011 `BODY399_RADII` (6 378,1366 / 6 356,7519 km), en plus de l'égalité avec la collision
        // (lot 1h : la Terre a un ellipsoïde de collision, `SystemsContext::collision_ellipsoid`) vérifiée ci-dessus.
        let data = real_data();
        let table = ShapeTable::from_data(&data);
        let (id, data_radius_m) = planet_id(&data, "399");
        for factor in [1.0, 3.0] {
            let radius_m = data_radius_m * factor;
            let drawn = table.shape_of(id, radius_m).expect("Terre aplatie");
            assert!(rel(drawn.equatorial_m, 6_378_136.6 * factor) < 1e-15);
            assert!(rel(drawn.polar_m(), 6_356_751.9 * factor) < 1e-15);
        }
        // À rayon inchangé : exactement les rayons de pck00011.
        assert_eq!(
            table.shape_of(id, data_radius_m).unwrap().equatorial_m,
            6_378_136.6
        );
    }

    #[test]
    fn venus_is_a_sphere_both_drawn_and_in_collision() {
        let data = real_data();
        let table = ShapeTable::from_data(&data);
        let (id, data_radius_m) = planet_id(&data, "299");
        for factor in [1.0, 2.0, 0.5] {
            let radius_m = data_radius_m * factor;
            assert!(table.shape_of(id, radius_m).is_none(), "x{factor}");
            assert!(collision_shape(&data, id, radius_m).is_none(), "x{factor}");
        }
    }

    #[test]
    fn a_body_without_flattening_or_without_data_is_a_sphere() {
        let data = real_data();
        let table = ShapeTable::from_data(&data);
        for horizons_id in ["299", "999", "301", "501", "10"] {
            let (id, radius_m) = planet_id(&data, horizons_id);
            assert!(table.shape_of(id, radius_m).is_none(), "{horizons_id}");
        }
        assert!(ShapeTable::default().shape_of(ObjectId(7), 5.8e7).is_none());
    }

    #[test]
    fn the_bridge_hands_the_shape_to_the_body_draw() {
        let data = real_data();
        let table = ShapeTable::from_data(&data);
        let (saturn, radius_m) = planet_id(&data, "699");
        let mut sample = sample_sized(
            saturn.0,
            "planet",
            1.0,
            radius_m,
            RenderHint::Sphere { texture: None },
        );
        sample.id = saturn;
        let drawn = bridge(&state(vec![sample]), &table);
        let shape = drawn.bodies[0].shape.expect("forme de Saturne");
        assert_eq!(shape.equatorial_m, 60_268.0e3);
        assert_eq!(
            drawn.bodies[0].radius_m, radius_m,
            "le rayon de la simulation reste celui du corps"
        );
    }
}
