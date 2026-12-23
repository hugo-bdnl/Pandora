//! Marqueurs des objets trop petits à l'écran (lot R1, EF-11). Dossier du lot ; shaders dans `shaders/markers/`.
//!
//! Deux parties :
//! 1. des fonctions pures, en f64 (`project_to_px`, `apparent_diameter_px`, `needs_marker`, `pick_marker`) : `app`
//!    décide quels objets reçoivent un marqueur (diamètre apparent < 2 px, critère d'EF-11) et retrouve le marqueur
//!    sous un clic (EF-10 : « clic sur un corps ou son marqueur ») ;
//! 2. `MarkersRenderer` : dessine les `MarkerDraw` reçus (glyphe de taille fixe, par-dessus la scène, sans test de
//!    profondeur). Le texte des étiquettes (`MarkerDraw::label_px`) est peint par l'UI (egui), pas ici.
//!
//! Limite : les marqueurs sont dessinés dans la cible HDR, avant le tonemapping ; leur luminosité dépend de
//! l'exposition tant que la chaîne photométrique de R2 n'existe pas. À déplacer après le tonemapping (emplacement `ui`)
//! quand R2 livrera `tonemap`.

pub mod overlay;

use bytemuck::{Pod, Zeroable};
use glam::DVec3;
use pandora_coords::{CameraView, UniversePos};

use crate::device::{DEPTH_FORMAT, GpuContext};
use crate::frame::{BodyDraw, MarkerDraw, displayed_radius_m};
use crate::pass::{FrameInputs, PassResult, TargetFormats, with_validation_scope};
use crate::planet::view::{ViewBinding, ViewUniform};

const SHADER: &str = include_str!("../../shaders/markers/markers.wgsl");
const INITIAL_CAPACITY: usize = 32;
/// EF-11 : un corps de diamètre apparent inférieur à ce seuil (pixels) reçoit un marqueur.
pub const MARKER_THRESHOLD_PX: f64 = 2.0;
/// Demi-côté du glyphe d'un marqueur (pixels).
pub const MARKER_HALF_PX: f32 = 8.0;
/// Demi-côté du glyphe du marqueur sélectionné (pixels).
pub const SELECTED_HALF_PX: f32 = 11.0;

/// Pixel (origine en haut à gauche, comme les événements de souris) où se projette `position`, `None` si le point est
/// derrière la caméra. Pas de borne sur l'écran : un point hors champ donne des coordonnées hors de la cible.
pub fn project_to_px(
    camera: &CameraView,
    position: UniversePos,
    size_px: [u32; 2],
) -> Option<[f32; 2]> {
    let v = camera.orientation.conjugate() * UniversePos::delta_m(camera.position, position);
    if v.z >= 0.0 {
        return None;
    }
    let tan_y = (camera.fov_y_rad * 0.5).tan();
    let tan_x = tan_y * f64::from(size_px[0]) / f64::from(size_px[1].max(1));
    let ndc_x = v.x / (-v.z * tan_x);
    let ndc_y = v.y / (-v.z * tan_y);
    Some([
        ((ndc_x * 0.5 + 0.5) * f64::from(size_px[0])) as f32,
        ((0.5 - ndc_y * 0.5) * f64::from(size_px[1])) as f32,
    ])
}

/// Diamètre apparent (pixels) d'une sphère de rayon `radius_m` centrée en `position`, au centre de l'image : le cône
/// tangent a un demi-angle de sinus `R / d`, projeté par un sténopé (`tan(α) / tan(fov / 2)` fois la demi-hauteur).
/// Infini si la caméra est dans la sphère.
pub fn apparent_diameter_px(
    camera: &CameraView,
    position: UniversePos,
    radius_m: f64,
    height_px: u32,
) -> f64 {
    let distance = UniversePos::delta_m(camera.position, position).length();
    if distance <= radius_m {
        return f64::INFINITY;
    }
    let tan_alpha = radius_m / (distance * distance - radius_m * radius_m).sqrt();
    f64::from(height_px) * tan_alpha / (camera.fov_y_rad * 0.5).tan()
}

/// EF-11 : vrai si le corps (rayon affiché `radius_m`, échelle d'affichage comprise) est devant la caméra et de
/// diamètre apparent strictement inférieur à `MARKER_THRESHOLD_PX`.
pub fn needs_marker(
    camera: &CameraView,
    position: UniversePos,
    radius_m: f64,
    height_px: u32,
) -> bool {
    let in_front =
        (camera.orientation.conjugate() * UniversePos::delta_m(camera.position, position)).z < 0.0;
    in_front && apparent_diameter_px(camera, position, radius_m, height_px) < MARKER_THRESHOLD_PX
}

/// Vrai si le point `position` est caché par un corps dessiné plus proche : le segment caméra-point traverse la sphère
/// de rayon AFFICHÉ (`displayed_radius_m`, échelle comprise, comme la passe `planets`) d'un corps autre que celui du
/// marqueur. Le corps du marqueur est celui dont le centre est exactement `position` (même état de simulation, mêmes
/// bits) : il ne se masque pas lui-même. Analytique en f64 : la distance transversale est calculée par soustraction
/// vectorielle (erreur ~1 m à 10^5 au) et non par `d^2 - s^2` (erreur ~10^16 m^2 contre `R^2` = 4 x 10^13 m^2 pour la
/// Terre). Un corps n'occulte jamais un point situé à l'intérieur de sa sphère affichée.
pub fn is_occluded(
    camera: &CameraView,
    position: UniversePos,
    bodies: &[BodyDraw],
    radius_scale: f64,
) -> bool {
    let to_point = UniversePos::delta_m(camera.position, position);
    bodies.iter().filter(|b| b.position != position).any(|b| {
        let to_body = UniversePos::delta_m(camera.position, b.position);
        let radius = displayed_radius_m(b.radius_m, radius_scale, to_body.length());
        // Corps aplati (lot 3c d'E1.2, m2) : l'ellipsoïde dessiné (demi-axe équatorial `a`, pôle `orientation * Y`, comme
        // `sphere.wgsl`) devient une sphère de rayon `a` par l'étirement polaire ; l'application est affine, donc le segment
        // caméra-point et son ordre se conservent, et le test droite-sphère s'y applique tel quel.
        let (a, stretch, pole) = match b.shape {
            Some(shape) => (
                shape.equatorial_m * (radius / b.radius_m),
                1.0 / shape.polar_ratio - 1.0,
                b.orientation * DVec3::Y,
            ),
            None => (radius, 0.0, DVec3::Y),
        };
        let stretched = |v: DVec3| v + pole * (stretch * v.dot(pole));
        let (to_body, to_point) = (stretched(to_body), stretched(to_point));
        let distance = to_point.length();
        if distance <= 0.0 {
            return false;
        }
        let along = to_point / distance;
        let s = to_body.dot(along);
        if s <= 0.0 {
            return false;
        }
        // Un point dans l'ellipsoïde affiché (lune sur une orbite plus petite que le rayon agrandi) n'est pas occulté.
        if (to_point - to_body).length_squared() < a * a {
            return false;
        }
        let transverse_sq = (to_body - along * s).length_squared();
        if transverse_sq >= a * a {
            return false;
        }
        s - (a * a - transverse_sq).sqrt() < distance
    })
}

/// Indice du marqueur le plus proche de `click_px` à moins de `radius_px` pixels (le sélectionné a un glyphe plus
/// grand : on prend `radius_px` = demi-côté du glyphe en général), `None` sinon. En cas d'égalité, le premier.
pub fn pick_marker(
    markers: &[MarkerDraw],
    camera: &CameraView,
    size_px: [u32; 2],
    click_px: [f32; 2],
    radius_px: f32,
) -> Option<usize> {
    markers
        .iter()
        .enumerate()
        .filter_map(|(i, m)| {
            let p = project_to_px(camera, m.position, size_px)?;
            let d = ((p[0] - click_px[0]).powi(2) + (p[1] - click_px[1]).powi(2)).sqrt();
            (d <= radius_px).then_some((i, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MarkerInstance {
    /// xy : centre NDC ; z : demi-côté (pixels) ; w : 1 = sélectionné.
    centre_size_selected: [f32; 4],
}

const ATTRIBUTES: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0 => Float32x4];

pub struct MarkersRenderer {
    pipeline: wgpu::RenderPipeline,
    view: ViewBinding,
    buffer: wgpu::Buffer,
    capacity: usize,
    instances: Vec<MarkerInstance>,
}

impl MarkersRenderer {
    pub fn new(gpu: &GpuContext, formats: &TargetFormats) -> PassResult<Self> {
        with_validation_scope(&gpu.device, || Self::build(gpu, formats))
    }

    fn build(gpu: &GpuContext, formats: &TargetFormats) -> Self {
        let device = &gpu.device;
        let view = ViewBinding::new(device, "markers-view");
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("markers"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("markers"),
            bind_group_layouts: &[Some(&view.layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("markers"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<MarkerInstance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &ATTRIBUTES,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                cull_mode: None,
                ..Default::default()
            },
            // La passe a une pièce jointe de profondeur : le marqueur l'ignore (toujours visible, pas d'écriture).
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: formats.hdr,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent::OVER,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            view,
            buffer: Self::make_buffer(device, INITIAL_CAPACITY),
            capacity: INITIAL_CAPACITY,
            instances: Vec::new(),
        }
    }

    fn make_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("markers-instances"),
            size: (capacity * std::mem::size_of::<MarkerInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Marqueurs retenus cette frame (devant la caméra et dans la cible, marge du glyphe comprise).
    pub fn visible_count(&self) -> usize {
        self.instances.len()
    }

    pub fn prepare(&mut self, gpu: &GpuContext, frame: &FrameInputs<'_>, size_px: [u32; 2]) {
        let f = frame.frame;
        self.instances.clear();
        for marker in f.markers {
            let Some(p) = project_to_px(&f.camera, marker.position, size_px) else {
                continue;
            };
            if is_occluded(&f.camera, marker.position, f.bodies, f.radius_scale) {
                continue;
            }
            let half = if marker.selected {
                SELECTED_HALF_PX
            } else {
                MARKER_HALF_PX
            };
            let (w, h) = (size_px[0] as f32, size_px[1] as f32);
            if p[0] < -half || p[0] > w + half || p[1] < -half || p[1] > h + half {
                continue;
            }
            self.instances.push(MarkerInstance {
                centre_size_selected: [
                    p[0] / w * 2.0 - 1.0,
                    1.0 - p[1] / h * 2.0,
                    half,
                    f32::from(u8::from(marker.selected)),
                ],
            });
        }
        if self.instances.len() > self.capacity {
            self.capacity = self.instances.len().next_power_of_two();
            self.buffer = Self::make_buffer(&gpu.device, self.capacity);
        }
        self.view
            .write(&gpu.queue, &ViewUniform::new(&frame.camera, size_px));
        if !self.instances.is_empty() {
            gpu.queue
                .write_buffer(&self.buffer, 0, bytemuck::cast_slice(&self.instances));
        }
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.instances.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.view.bind_group, &[]);
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        pass.draw(0..4, 0..self.instances.len() as u32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DVec3;

    fn pos(x: f64, y: f64, z: f64) -> UniversePos {
        UniversePos::try_from_meters(DVec3::new(x, y, z)).expect("finie")
    }

    /// Caméra à l'origine regardant vers -X, haut +Z, champ vertical de 60 degrés.
    fn camera() -> CameraView {
        CameraView::looking_along(
            UniversePos::ORIGIN,
            DVec3::NEG_X,
            DVec3::Z,
            std::f64::consts::FRAC_PI_3,
        )
    }

    #[test]
    fn the_boresight_projects_to_the_image_centre() {
        let p = project_to_px(&camera(), pos(-1.0e9, 0.0, 0.0), [1920, 1080]).expect("devant");
        assert!(
            (p[0] - 960.0).abs() < 1.0e-3 && (p[1] - 540.0).abs() < 1.0e-3,
            "{p:?}"
        );
        assert!(project_to_px(&camera(), pos(1.0e9, 0.0, 0.0), [1920, 1080]).is_none());
    }

    #[test]
    fn projection_follows_screen_axes() {
        // Au-dessus (haut +Z) : y plus petit ; à droite de la visée (-X, haut +Z) : droite = -Y... on vérifie le signe.
        let cam = camera();
        let up = project_to_px(&cam, pos(-1.0e9, 0.0, 1.0e8), [1920, 1080]).expect("devant");
        assert!(up[1] < 540.0 && (up[0] - 960.0).abs() < 1.0e-3);
        let right = cam.right();
        let right_pt = pos(-1.0e9 + right.x * 1.0e8, right.y * 1.0e8, right.z * 1.0e8);
        let r = project_to_px(&cam, right_pt, [1920, 1080]).expect("devant");
        assert!(r[0] > 960.0 && (r[1] - 540.0).abs() < 1.0e-3);
        // Un point à tan(fov/2) au-dessus de la visée est au bord haut de l'image.
        let edge = project_to_px(
            &cam,
            pos(-1.0, 0.0, (30.0_f64).to_radians().tan()),
            [1920, 1080],
        )
        .expect("devant");
        assert!(edge[1].abs() < 1.0e-2, "{edge:?}");
    }

    #[test]
    fn apparent_diameter_matches_the_pinhole_formula() {
        let cam = camera();
        // R / d = 1e-3, fov 60 deg, 1080 px : 1080 * 1e-3 / tan(30 deg) = 1,8706 px (à R << d près).
        let d = apparent_diameter_px(&cam, pos(-1.0e9, 0.0, 0.0), 1.0e6, 1080);
        let expected =
            1080.0 * (1.0e6 / (1.0e18_f64 - 1.0e12).sqrt()) / (30.0_f64).to_radians().tan();
        assert!((d - expected).abs() < 1.0e-9, "{d} {expected}");
        assert!(apparent_diameter_px(&cam, pos(-1.0e3, 0.0, 0.0), 1.0e6, 1080).is_infinite());
    }

    #[test]
    fn ef11_the_marker_threshold_is_two_pixels() {
        let cam = camera();
        // Distance où le diamètre vaut exactement 2 px : tan(alpha) = 2 tan(30 deg) / 1080.
        let tan_alpha = 2.0 * (30.0_f64).to_radians().tan() / 1080.0;
        let r = 1.0e6;
        let d_exact = r * (1.0 + 1.0 / (tan_alpha * tan_alpha)).sqrt();
        assert!(needs_marker(&cam, pos(-d_exact * 1.001, 0.0, 0.0), r, 1080));
        assert!(!needs_marker(
            &cam,
            pos(-d_exact * 0.999, 0.0, 0.0),
            r,
            1080
        ));
        // Derrière la caméra : pas de marqueur.
        assert!(!needs_marker(&cam, pos(d_exact * 2.0, 0.0, 0.0), r, 1080));
    }

    #[test]
    fn picking_takes_the_nearest_marker_within_the_radius() {
        let cam = camera();
        let at = |dz: f64| MarkerDraw {
            position: pos(-1.0e9, 0.0, dz),
            label_px: None,
            selected: false,
        };
        // 1e8 m a 1e9 m : tan = 0,1 -> 0,1 / tan(30 deg) * 540 = 93,5 px au-dessus du centre.
        let markers = [at(0.0), at(1.0e8)];
        assert_eq!(
            pick_marker(&markers, &cam, [1920, 1080], [960.0, 540.0], 8.0),
            Some(0)
        );
        assert_eq!(
            pick_marker(&markers, &cam, [1920, 1080], [960.0, 450.0], 8.0),
            Some(1)
        );
        assert_eq!(
            pick_marker(&markers, &cam, [1920, 1080], [100.0, 100.0], 8.0),
            None
        );
    }

    fn sphere(x: f64, y: f64, radius_m: f64) -> BodyDraw {
        BodyDraw {
            key: 1,
            position: pos(x, y, 0.0),
            radius_m,
            orientation: glam::DQuat::IDENTITY,
            material: crate::frame::MaterialKey("earth".to_owned()),
            shape: None,
            emission: None,
            tint: None,
        }
    }

    #[test]
    fn a_marker_behind_a_nearer_disc_is_hidden_and_one_in_front_or_beside_is_not() {
        // Caméra à l'origine regardant -X ; Terre (6 371 km) à 400 km d'altitude : centre à 6 771 km.
        let cam = camera();
        let earth = [sphere(-6.771e6, 0.0, 6.371e6)];
        let hidden = |x: f64, y: f64| is_occluded(&cam, pos(x, y, 0.0), &earth, 1.0);
        assert!(hidden(-1.5e11, 0.0), "derrière le disque, au centre");
        assert!(
            hidden(-1.5e11, 1.0e11),
            "derrière le disque, 33 degres : sous le limbe (70 degres)"
        );
        assert!(!hidden(-1.5e11, 2.0e12), "hors du disque (85 degres)");
        assert!(
            !hidden(-3.0e5, 0.0),
            "devant la Terre (entre la caméra et la surface)"
        );
        assert!(!hidden(1.0e11, 0.0), "derrière la caméra");
    }

    #[test]
    fn a_marker_never_hides_behind_its_own_body_and_the_scale_is_the_displayed_one() {
        let cam = camera();
        let earth = [sphere(-6.771e6, 0.0, 6.371e6)];
        assert!(!is_occluded(&cam, pos(-6.771e6, 0.0, 0.0), &earth, 1.0));
        // Corps de 1 m à 1e9 m : un point derrière, à 1e-7 rad de l'axe, n'est caché qu'à l'échelle x1e4 (rayon 1e4 m).
        let small = [sphere(-1.0e9, 0.0, 1.0)];
        let behind = pos(-2.0e9, 2.0e2, 0.0);
        assert!(!is_occluded(&cam, behind, &small, 1.0));
        assert!(is_occluded(&cam, behind, &small, 1.0e4));
    }

    #[test]
    fn a_moon_inside_the_enlarged_sphere_of_its_planet_is_not_hidden() {
        // Caméra à 1e11 m, planète au centre de la visée ; la lune est derrière le centre vu de la caméra.
        // Ganymède : a = 1,0704e9 m ; Jupiter R = 7,1492e7 m (x20 = 1,43e9 m). Phobos : a = 9,376e6 m ; Mars R = 3,3895e6 m.
        let cam = camera();
        for (a, r) in [(1.0704e9, 7.1492e7), (9.376e6, 3.3895e6)] {
            let planet = [sphere(-1.0e11, 0.0, r)];
            let scale = 20.0;
            assert!(a < r * scale, "la lune est dans la sphère agrandie");
            for moon in [pos(-1.0e11 - a, 0.0, 0.0), pos(-1.0e11, a, 0.0)] {
                assert!(!is_occluded(&cam, moon, &planet, scale), "{a}");
            }
            // Hors de la sphère affichée et derrière le disque : toujours caché.
            assert!(is_occluded(
                &cam,
                pos(-1.0e11 - 1.5 * r * scale, 0.0, 0.0),
                &planet,
                scale
            ));
        }
    }

    #[test]
    fn occlusion_stays_exact_at_1e5_au() {
        // Caméra à 1,494e16 m de la Terre (R = 6,371e6 m) : le rayon angulaire est 4,26e-10 rad. Un point à 2e-10 rad
        // de l'axe, derrière, est caché ; à 8e-10 rad il ne l'est pas.
        let d = 1.494e16;
        let cam = camera();
        let earth = [sphere(-d, 0.0, 6.371e6)];
        let angle = |a: f64| pos(-2.0 * d, 2.0 * d * a, 0.0);
        assert!(is_occluded(&cam, angle(2.0e-10), &earth, 1.0));
        assert!(!is_occluded(&cam, angle(8.0e-10), &earth, 1.0));
    }

    #[test]
    fn instance_is_16_bytes() {
        assert_eq!(std::mem::size_of::<MarkerInstance>(), 16);
    }

    #[test]
    fn the_markers_shader_is_valid_wgsl() {
        let module = naga::front::wgsl::parse_str(SHADER).expect("WGSL valide");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("module valide");
    }
}
