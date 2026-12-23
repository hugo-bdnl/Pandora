//! Tests GPU (adaptateur Vulkan réel, comme `tests/gpu_headless.rs`) : la passe découpée par corps produit la même
//! image que la passe de R0 (cubes englobants, `geometry.rs`) sur des poses variées, et n'ouvre aucune passe de rendu
//! quand rien n'est visible.

// D3 (déterminisme des fonctions mathématiques) concerne la physique ; ces tests construisent des poses.
#![allow(clippy::disallowed_methods)]

use glam::{DQuat, DVec3};
use pandora_coords::{CameraView, UniversePos};

use super::PlanetsPass;
use crate::device::{DEPTH_FORMAT, GpuContext, create_instance};
use crate::frame::{BodyDraw, RenderFrame};
use crate::geometry::{BodiesPass, MeshKind, test_material};
use crate::pass::{CameraInput, FrameInputs, FrameTargets, RenderPass, TargetFormats};
use crate::validation;

pub(super) const SIZE: [u32; 2] = [320, 180];
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

pub(super) fn context() -> GpuContext {
    validation::install();
    GpuContext::new(create_instance(true), None).expect("adaptateur Vulkan requis")
}

pub(super) fn formats() -> TargetFormats {
    TargetFormats {
        hdr: FORMAT,
        depth: DEPTH_FORMAT,
        swapchain: FORMAT,
    }
}

fn body(key: u64, center: DVec3, radius_m: f64, material: crate::frame::MaterialKey) -> BodyDraw {
    BodyDraw {
        key,
        position: UniversePos::try_from_meters(center).expect("position finie"),
        radius_m,
        orientation: DQuat::from_rotation_y(0.4) * DQuat::from_rotation_x(0.3),
        material,
        shape: None,
        emission: None,
        tint: None,
    }
}

fn sphere(key: u64, center: DVec3, radius_m: f64, rgb: [u8; 3]) -> BodyDraw {
    body(
        key,
        center,
        radius_m,
        test_material(MeshKind::Sphere, rgb, false),
    )
}

/// Rend `bodies` avec `pass` dans une cible hors écran RGBA8 (fond noir transparent) et relit l'image.
fn render(
    gpu: &GpuContext,
    pass: &mut dyn RenderPass,
    bodies: &[BodyDraw],
    camera: CameraView,
) -> Vec<u8> {
    render_scaled(gpu, pass, bodies, camera, 1.0)
}

fn render_scaled(
    gpu: &GpuContext,
    pass: &mut dyn RenderPass,
    bodies: &[BodyDraw],
    camera: CameraView,
    radius_scale: f64,
) -> Vec<u8> {
    let frame = RenderFrame {
        camera,
        lights: &[crate::LightSource::sun(
            UniversePos::try_from_meters(DVec3::new(5.0e6, 8.0e6, 2.0e6)).expect("finie"),
        )],
        bodies,
        points: &[],
        markers: &[],
        radius_scale,
        t_tdb_s: 0.0,
        light_time: None,
    };
    render_frame(gpu, pass, &frame)
}

/// Rend une frame complète (corps, points, marqueurs) avec `pass` dans une cible RGBA8 et relit l'image.
pub(super) fn render_frame(
    gpu: &GpuContext,
    pass: &mut dyn RenderPass,
    frame: &RenderFrame<'_>,
) -> Vec<u8> {
    render_frame_sized(gpu, pass, frame, SIZE)
}

/// Comme `render_frame`, pour une cible de taille `size` (captures d'illustration).
pub(super) fn render_frame_sized(
    gpu: &GpuContext,
    pass: &mut dyn RenderPass,
    frame: &RenderFrame<'_>,
    size: [u32; 2],
) -> Vec<u8> {
    render_passes(gpu, &mut [pass], frame, size)
}

/// Rend `frame` avec plusieurs passes dans l'ordre (comme le graphe : `prepare` de toutes, puis `record` de chacune
/// sur les mêmes cibles) et relit l'image.
pub(super) fn render_passes(
    gpu: &GpuContext,
    passes: &mut [&mut dyn RenderPass],
    frame: &RenderFrame<'_>,
    size: [u32; 2],
) -> Vec<u8> {
    let inputs = FrameInputs {
        frame_index: 0,
        wall_time_s: 0.0,
        camera: CameraInput::from_view(&frame.camera, size[0] as f32 / size[1] as f32),
        frame,
    };
    let make = |label: &str, format, usage| {
        gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
    };
    let color = make(
        "test-color",
        FORMAT,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    );
    let depth = make(
        "test-depth",
        DEPTH_FORMAT,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
    );
    let color_view = color.create_view(&wgpu::TextureViewDescriptor::default());
    let depth_view = depth.create_view(&wgpu::TextureViewDescriptor::default());
    let readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("test-readback"),
        size: u64::from(size[0] * 4 * size[1]),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    for pass in passes.iter_mut() {
        pass.resize(gpu, size, &formats());
        pass.prepare(gpu, &inputs);
    }
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("test"),
        });
    {
        let _clear = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("test-clear"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &color_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(crate::depth::CLEAR_DEPTH),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }
    let targets = FrameTargets {
        hdr_texture: &color,
        hdr_view: &color_view,
        depth_view: &depth_view,
        swapchain_view: Some(&color_view),
        size,
        formats: formats(),
    };
    for pass in passes.iter_mut() {
        pass.record(gpu, &inputs, &targets, &mut encoder);
    }
    encoder.copy_texture_to_buffer(
        color.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size[0] * 4),
                rows_per_image: Some(size[1]),
            },
        },
        wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
    );
    gpu.queue.submit([encoder.finish()]);
    let (sender, receiver) = std::sync::mpsc::channel();
    readback.slice(..).map_async(wgpu::MapMode::Read, move |r| {
        let _ = sender.send(r);
    });
    gpu.device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(crate::device::GPU_WAIT_TIMEOUT),
        })
        .expect("attente GPU");
    receiver.recv().expect("relecture").expect("mappage");
    let pixels = readback
        .slice(..)
        .get_mapped_range()
        .expect("plage mappée")
        .to_vec();
    readback.unmap();
    pixels
}

struct Comparison {
    covered_reference: usize,
    covered_planets: usize,
    /// Pixels couverts d'un côté seulement.
    coverage_differences: usize,
    /// Plus grand écart de canal sur les pixels couverts des deux côtés.
    max_channel_difference: u8,
}

fn compare(reference: &[u8], candidate: &[u8]) -> Comparison {
    let mut c = Comparison {
        covered_reference: 0,
        covered_planets: 0,
        coverage_differences: 0,
        max_channel_difference: 0,
    };
    for (a, b) in reference
        .as_chunks::<4>()
        .0
        .iter()
        .zip(candidate.as_chunks::<4>().0.iter())
    {
        let (cover_a, cover_b) = (a[3] != 0, b[3] != 0);
        c.covered_reference += usize::from(cover_a);
        c.covered_planets += usize::from(cover_b);
        if cover_a != cover_b {
            c.coverage_differences += 1;
        } else if cover_a {
            for i in 0..3 {
                c.max_channel_difference = c.max_channel_difference.max(a[i].abs_diff(b[i]));
            }
        }
    }
    c
}

fn default_camera() -> CameraView {
    CameraView::looking_along(
        UniversePos::ORIGIN,
        DVec3::NEG_Z,
        DVec3::Y,
        std::f64::consts::FRAC_PI_3,
    )
}

fn assert_same_image(name: &str, bodies: &[BodyDraw]) -> Comparison {
    assert_same_image_from(name, bodies, default_camera())
}

fn assert_same_image_from(name: &str, bodies: &[BodyDraw], camera: CameraView) -> Comparison {
    assert_same_image_scaled(name, bodies, camera, 1.0)
}

fn assert_same_image_scaled(
    name: &str,
    bodies: &[BodyDraw],
    camera: CameraView,
    radius_scale: f64,
) -> Comparison {
    let gpu = context();
    let mut reference = BodiesPass::new(&gpu, &formats()).expect("passe de R0");
    let mut planets = unit_planets(&gpu);
    check_frame(
        &gpu,
        name,
        &mut reference,
        &mut planets,
        bodies,
        camera,
        radius_scale,
    )
}

/// Rend `bodies` avec les deux passes (deja creees : l'etat entre frames est conserve) et compare.
fn check_frame(
    gpu: &GpuContext,
    name: &str,
    reference: &mut BodiesPass,
    planets: &mut PlanetsPass,
    bodies: &[BodyDraw],
    camera: CameraView,
    radius_scale: f64,
) -> Comparison {
    let expected = render_scaled(gpu, reference, bodies, camera, radius_scale);
    let got = render_scaled(gpu, planets, bodies, camera, radius_scale);
    let c = compare(&expected, &got);
    // Les deux méthodes calculent le même rayon en f32 par des chemins différents (interpolation du cube / rayon
    // issu du NDC) : au plus quelques pixels de silhouette (0,1 % de la surface couverte) et 2 / 255 de couleur.
    let tolerance = c.covered_reference / 1000 + 4;
    assert!(
        c.coverage_differences <= tolerance,
        "{name} : {} pixels de couverture différents sur {} (tolérance {tolerance})",
        c.coverage_differences,
        c.covered_reference
    );
    assert!(
        c.max_channel_difference <= 2,
        "{name} : écart de couleur {}",
        c.max_channel_difference
    );
    c
}

#[test]
fn a_centred_sphere_matches_the_r0_pass() {
    let c = assert_same_image(
        "sphère centrée",
        &[sphere(1, DVec3::new(0.0, 0.0, -30.0), 10.0, [200, 80, 60])],
    );
    assert!(
        c.covered_planets > 1000,
        "la sphère doit couvrir des pixels"
    );
}

#[test]
fn overlapping_spheres_keep_their_depth_order() {
    let c = assert_same_image(
        "sphères qui se recouvrent",
        &[
            sphere(1, DVec3::new(0.0, 0.0, -60.0), 20.0, [60, 200, 80]),
            sphere(2, DVec3::new(9.0, 3.0, -35.0), 8.0, [220, 220, 40]),
            sphere(3, DVec3::new(-14.0, -4.0, -90.0), 18.0, [80, 80, 230]),
        ],
    );
    assert!(c.covered_planets > 1000);
}

#[test]
fn a_sphere_cut_by_the_screen_edge_matches() {
    let c = assert_same_image(
        "sphère coupée par le bord",
        &[sphere(
            1,
            DVec3::new(30.0, 4.0, -45.0),
            14.0,
            [90, 160, 220],
        )],
    );
    assert!(c.covered_planets > 500);
}

#[test]
fn an_earth_sized_body_at_1e7_m_altitude_matches() {
    let c = assert_same_image(
        "Terre à 1e7 m",
        &[sphere(
            1,
            DVec3::new(0.0, 0.0, -1.64e7),
            6.371e6,
            [60, 110, 190],
        )],
    );
    assert!(c.covered_planets > 10_000);
}

#[test]
fn a_sphere_larger_than_the_screen_and_a_camera_inside_one_match() {
    assert_same_image(
        "sphère plus grande que l'écran",
        &[sphere(
            1,
            DVec3::new(0.0, 0.0, -6.0e6 - 2.0),
            6.0e6,
            [60, 110, 190],
        )],
    );
    // Caméra dans la sphère : rien n'est dessiné, des deux côtés.
    let c = assert_same_image(
        "caméra dans la sphère",
        &[sphere(1, DVec3::new(0.0, 0.0, -1.0), 5.0, [60, 110, 190])],
    );
    assert_eq!(c.covered_planets, 0);
}

#[test]
fn spheres_and_cubes_share_one_pass_with_correct_depth() {
    let cube =
        |key, center, half, rgb| body(key, center, half, test_material(MeshKind::Cube, rgb, false));
    let c = assert_same_image(
        "sphères et cubes",
        &[
            sphere(1, DVec3::new(0.0, 0.0, -50.0), 15.0, [200, 80, 60]),
            cube(2, DVec3::new(10.0, 2.0, -30.0), 6.0, [60, 140, 230]),
            cube(3, DVec3::new(-20.0, -5.0, -70.0), 9.0, [230, 140, 40]),
        ],
    );
    assert!(c.covered_planets > 1000);
}

#[test]
fn bodies_without_any_covered_pixel_record_no_render_pass() {
    let gpu = context();
    let mut planets = unit_planets(&gpu);
    // Derrière la caméra, hors champ, plus petit qu'un pixel (Soleil à 1e14 m), cube de 1 m à 1e8 m.
    let bodies = [
        sphere(1, DVec3::new(0.0, 0.0, 100.0), 10.0, [255, 255, 255]),
        sphere(2, DVec3::new(5.0e3, 0.0, -100.0), 10.0, [255, 255, 255]),
        sphere(3, DVec3::new(0.0, 0.0, -1.0e14), 7.0e8, [255, 255, 255]),
        body(
            4,
            DVec3::new(0.0, 0.0, -1.0e8),
            0.5,
            test_material(MeshKind::Cube, [255, 255, 255], false),
        ),
    ];
    let image = render(&gpu, &mut planets, &bodies, default_camera());
    assert_eq!(planets.visible_count(), 0);
    assert!(image.as_chunks::<4>().0.iter().all(|p| p[3] == 0));
}

#[test]
fn each_visible_sphere_gets_its_own_scissor_rectangle() {
    let gpu = context();
    let mut planets = unit_planets(&gpu);
    let bodies = [
        sphere(1, DVec3::new(-30.0, 0.0, -60.0), 10.0, [255, 0, 0]),
        sphere(2, DVec3::new(30.0, 0.0, -60.0), 10.0, [0, 255, 0]),
    ];
    let image = render(&gpu, &mut planets, &bodies, default_camera());
    let scissors = planets.sphere_scissors();
    assert_eq!(scissors.len(), 2);
    let screen = u64::from(SIZE[0]) * u64::from(SIZE[1]);
    assert!(
        scissors.iter().all(|r| r.area() < screen / 4),
        "{scissors:?}"
    );
    // Aucun pixel couvert hors des rectangles.
    for (index, px) in image.as_chunks::<4>().0.iter().enumerate() {
        if px[3] == 0 {
            continue;
        }
        let (x, y) = (index as u32 % SIZE[0], index as u32 / SIZE[0]);
        assert!(
            scissors
                .iter()
                .any(|r| x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height),
            "pixel ({x}, {y}) hors des rectangles de ciseau"
        );
    }
}

#[test]
fn a_tilted_camera_away_from_the_origin_lights_and_places_spheres_like_the_r0_pass() {
    // Caméra décalée, orientée et inclinée (repère vue non trivial) : la position, le rayon, l'éclairage (Soleil à
    // (5e6, 8e6, 2e6)) et la profondeur doivent suivre la rotation de la vue.
    let camera = CameraView::looking_along(
        UniversePos::try_from_meters(DVec3::new(4.0e6, 7.0e6, 1.0e6)).expect("finie"),
        DVec3::new(0.8, 0.5, 0.33),
        DVec3::Z,
        std::f64::consts::FRAC_PI_3,
    );
    let forward = DVec3::new(0.8, 0.5, 0.33).normalize();
    let at =
        |distance: f64, side: DVec3| DVec3::new(4.0e6, 7.0e6, 1.0e6) + forward * distance + side;
    let c = assert_same_image_from(
        "caméra inclinée",
        &[
            sphere(1, at(80.0, DVec3::ZERO), 25.0, [60, 110, 190]),
            sphere(2, at(50.0, DVec3::new(-6.0, 5.0, 3.0)), 9.0, [230, 200, 80]),
            sphere(
                3,
                at(300.0, DVec3::new(40.0, -30.0, 10.0)),
                70.0,
                [200, 80, 80],
            ),
        ],
        camera,
    );
    assert!(c.covered_planets > 2000);
}

#[test]
fn a_radius_scale_other_than_one_enlarges_spheres_but_not_cubes_like_the_r0_pass() {
    let bodies = [
        sphere(1, DVec3::new(-8.0, 0.0, -60.0), 6.0, [200, 80, 60]),
        body(
            2,
            DVec3::new(14.0, 0.0, -60.0),
            5.0,
            test_material(MeshKind::Cube, [60, 140, 230], false),
        ),
    ];
    let small = assert_same_image_scaled("echelle 1", &bodies, default_camera(), 1.0);
    let big = assert_same_image_scaled("echelle 2,5", &bodies, default_camera(), 2.5);
    assert!(
        big.covered_planets > small.covered_planets + 500,
        "la sphere doit grossir : {} contre {}",
        big.covered_planets,
        small.covered_planets
    );
}

#[test]
fn a_frame_above_the_cull_limit_draws_every_mesh_and_still_matches() {
    // 260 cubes (au-dela de MESH_CULL_MAX_BODIES : aucun test d'empreinte) + des spheres.
    let mut bodies = vec![
        sphere(1, DVec3::new(0.0, 0.0, -90.0), 15.0, [200, 80, 60]),
        sphere(2, DVec3::new(20.0, 5.0, -70.0), 6.0, [220, 220, 40]),
    ];
    for i in 0..260u64 {
        let (col, row) = ((i % 20) as f64, (i / 20) as f64);
        bodies.push(body(
            10 + i,
            DVec3::new(-30.0 + col * 3.0, -20.0 + row * 3.0, -50.0),
            0.8,
            test_material(MeshKind::Cube, [60, 140, 230], false),
        ));
    }
    assert!(bodies.len() > super::MESH_CULL_MAX_BODIES);
    let c = assert_same_image("plus de 256 corps", &bodies);
    assert!(c.covered_planets > 2000);
    // Que des cubes : la tranche d'origine est passee sans copie, meme image.
    let c = assert_same_image("plus de 256 cubes", &bodies[2..]);
    assert!(c.covered_planets > 500);
}

#[test]
fn the_mesh_scratch_is_reused_between_frames_without_stale_cubes() {
    let gpu = context();
    let mut reference = BodiesPass::new(&gpu, &formats()).expect("passe de R0");
    let mut planets = unit_planets(&gpu);
    let cube = |key, x, rgb| {
        body(
            key,
            DVec3::new(x, 0.0, -50.0),
            4.0,
            test_material(MeshKind::Cube, rgb, false),
        )
    };
    let ball = sphere(1, DVec3::new(0.0, 12.0, -60.0), 8.0, [200, 80, 60]);
    let frames = [
        vec![
            ball.clone(),
            cube(2, -20.0, [60, 140, 230]),
            cube(3, 20.0, [230, 140, 40]),
        ],
        // Moins de cubes : le tampon est tronque, aucun cube de la frame precedente ne subsiste.
        vec![ball.clone(), cube(4, 0.0, [90, 200, 90])],
        vec![
            ball.clone(),
            cube(5, -25.0, [10, 20, 30]),
            cube(6, -8.0, [250, 250, 250]),
            cube(7, 8.0, [120, 30, 200]),
            cube(8, 25.0, [30, 200, 200]),
        ],
        // Aucun cube : la sphere seule.
        vec![ball],
    ];
    for (n, bodies) in frames.iter().enumerate() {
        let c = check_frame(
            &gpu,
            &format!("frame {n}"),
            &mut reference,
            &mut planets,
            bodies,
            default_camera(),
            1.0,
        );
        assert!(c.covered_planets > 500, "frame {n}");
    }
}

#[test]
fn no_render_pass_is_opened_when_no_body_covers_a_pixel_and_one_is_when_a_body_does() {
    let gpu = context();
    let mut planets = unit_planets(&gpu);
    let hidden = [
        sphere(1, DVec3::new(0.0, 0.0, 100.0), 10.0, [255, 255, 255]),
        sphere(2, DVec3::new(0.0, 0.0, -1.0e14), 7.0e8, [255, 255, 255]),
    ];
    let _ = render(&gpu, &mut planets, &hidden, default_camera());
    let _ = render(&gpu, &mut planets, &hidden, default_camera());
    assert_eq!(planets.render_passes_opened(), 0);
    let shown = [sphere(
        3,
        DVec3::new(0.0, 0.0, -30.0),
        10.0,
        [255, 255, 255],
    )];
    let _ = render(&gpu, &mut planets, &shown, default_camera());
    assert_eq!(planets.render_passes_opened(), 1);
    let _ = render(&gpu, &mut planets, &hidden, default_camera());
    assert_eq!(planets.render_passes_opened(), 1, "pas de nouvelle passe");
}

/// Passe `planets` en éclairement unitaire (`E x P / pi = 1` : la couleur écrite est albédo x cosinus d'incidence), la
/// convention de R1 sous laquelle ces tests comparent des octets (la photométrique physique est testée par R2).
pub(super) fn unit_planets(gpu: &GpuContext) -> PlanetsPass {
    let mut pass = PlanetsPass::new(gpu, &formats()).expect("passe planètes");
    pass.set_lambert_override(Some(1.0));
    pass
}
