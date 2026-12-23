//! Tests GPU sans fenêtre (adaptateur Vulkan réel, couches de validation actives) : graphe de frame, timestamps,
//! corps non texturés de R0, et PREUVE que le compteur de validation compte. Portés de `gpu_headless.rs` du prototype
//! (les tests de planètes et d'atmosphère reviennent avec T-E1, R1 et R2).

// D3 (déterminisme des fonctions mathématiques) concerne la physique ; ces tests comparent un rendu à une formule.
#![allow(clippy::disallowed_methods)]

use glam::DVec3;
use pandora_coords::{CameraView, UniversePos};
use pandora_render::device::{GpuContext, SWAPCHAIN_FORMAT, create_instance};
use pandora_render::frame_graph::{FrameGraph, PASS_NAMES};
use pandora_render::geometry::{
    GeometryRenderer, MeshKind, OFFSCREEN_FORMAT, OffscreenTarget, test_material,
};
use pandora_render::pass::{CameraInput, FrameInputs};
use pandora_render::{BodyDraw, MaterialKey, RenderFrame, validation};

fn context() -> GpuContext {
    validation::install();
    GpuContext::new(create_instance(true), None).expect("adaptateur Vulkan requis")
}

fn camera_at_origin_looking_down_minus_z() -> CameraView {
    CameraView::looking_along(
        UniversePos::ORIGIN,
        DVec3::NEG_Z,
        DVec3::Y,
        std::f64::consts::FRAC_PI_3,
    )
}

fn body(position_m: DVec3, radius_m: f64, material: MaterialKey) -> BodyDraw {
    BodyDraw {
        key: 0,
        position: UniversePos::try_from_meters(position_m).expect("position finie"),
        radius_m,
        orientation: glam::DQuat::IDENTITY,
        material,
        shape: None,
        emission: None,
        tint: None,
    }
}

#[test]
fn counter_counts_a_real_wgpu_validation_error() {
    let gpu = context();
    let before = validation::snapshot().errors;
    // Usage vide : erreur de validation wgpu volontaire (sonde).
    let _bad = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("sonde-invalide"),
        size: 16,
        usage: wgpu::BufferUsages::empty(),
        mapped_at_creation: false,
    });
    let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
    let after = validation::snapshot().errors;
    assert!(
        after > before,
        "le compteur n'a pas compté l'erreur de validation wgpu"
    );
}

#[test]
fn counter_counts_vulkan_style_log_records() {
    validation::install();
    let before = validation::snapshot();
    log::error!(target: "wgpu_hal::vulkan::instance", "VALIDATION [VUID-sonde (0x1)]\n\tmessage");
    log::error!(target: "wgpu_hal::vulkan::instance", "\tobjects: (contexte, non compté)");
    log::warn!(target: "wgpu_hal::vulkan::instance", "PERFORMANCE [sonde (0x2)]\n\tmessage");
    log::error!(target: "autre_crate", "ignoré");
    let after = validation::snapshot();
    assert_eq!(after.errors, before.errors + 1);
    assert_eq!(after.warnings, before.warnings + 1);
}

#[test]
fn frame_graph_renders_with_timestamps_and_no_validation_message() {
    let gpu = context();
    let size = [256, 128];
    let mut graph = FrameGraph::new(&gpu, size).expect("graphe");
    let names = graph.pass_names();
    assert_eq!(names, PASS_NAMES[..PASS_NAMES.len() - 1].to_vec());

    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("offscreen"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: SWAPCHAIN_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let camera = camera_at_origin_looking_down_minus_z();
    let bodies = [
        body(
            DVec3::new(0.0, 0.0, -10.0),
            2.0,
            test_material(MeshKind::Sphere, [255, 128, 0], false),
        ),
        body(
            DVec3::new(3.0, 0.0, -10.0),
            0.5,
            test_material(MeshKind::Cube, [0, 128, 255], false),
        ),
    ];
    let render_frame = RenderFrame {
        camera,
        lights: &[pandora_render::LightSource::sun(UniversePos::ORIGIN)],
        bodies: &bodies,
        points: &[],
        markers: &[],
        radius_scale: 1.0,
        t_tdb_s: 0.0,
        light_time: None,
    };
    let camera_input = CameraInput::from_view(&camera, 2.0);
    let frames = 12u64;
    let mut samples = Vec::new();
    let mut ui_calls = 0;
    for frame_index in 0..frames {
        let inputs = FrameInputs {
            frame_index,
            wall_time_s: frame_index as f64 / 60.0,
            camera: camera_input,
            frame: &render_frame,
        };
        let recorded = graph.record(&gpu, &inputs, &view, None, &mut |_slot| ui_calls += 1);
        samples.extend(graph.submit(&gpu, recorded).gpu_samples);
    }
    samples.extend(graph.drain_gpu_samples(&gpu));
    samples.sort_by_key(|s| s.frame);
    assert_eq!(ui_calls, frames);
    let got: Vec<u64> = samples.iter().map(|s| s.frame).collect();
    assert_eq!(got, (0..frames).collect::<Vec<_>>());
    assert!(
        samples.iter().all(|s| s.total_ms > 0.0),
        "durées GPU nulles : {samples:?}"
    );
    let snap = validation::snapshot();
    assert_eq!(
        (snap.errors, snap.warnings),
        (0, 0),
        "{:?}",
        snap.first_messages
    );
}

/// D46 : une frame dont la scène est enregistrée puis abandonnée (acquisition en Outdated / Timeout) ne fuit pas, ne bloque
/// pas, ne laisse aucune mesure fausse et n'empêche pas les frames suivantes (même numéro de frame, même emplacement).
#[test]
fn an_abandoned_scene_leaves_no_sample_and_the_next_frames_still_measure() {
    let gpu = context();
    let size = [256, 128];
    let mut graph = FrameGraph::new(&gpu, size).expect("graphe");
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("offscreen"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: SWAPCHAIN_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let camera = camera_at_origin_looking_down_minus_z();
    let bodies = [body(
        DVec3::new(0.0, 0.0, -10.0),
        2.0,
        test_material(MeshKind::Sphere, [255, 128, 0], false),
    )];
    let render_frame = RenderFrame {
        camera,
        lights: &[pandora_render::LightSource::sun(UniversePos::ORIGIN)],
        bodies: &bodies,
        points: &[],
        markers: &[],
        radius_scale: 1.0,
        t_tdb_s: 0.0,
        light_time: None,
    };
    let camera_input = CameraInput::from_view(&camera, 2.0);
    let mut samples = Vec::new();
    let mut frame_index = 0u64;
    let mut presented = Vec::new();
    for attempt in 0..16u32 {
        let inputs = FrameInputs {
            frame_index,
            wall_time_s: 0.0,
            camera: camera_input,
            frame: &render_frame,
        };
        let begun = graph.begin_frame(frame_index);
        let scene = graph.record_scene(&gpu, &inputs, begun);
        if attempt % 3 == 1 {
            // Acquisition sautée : la frame est abandonnée, son numéro sera réutilisé.
            samples.extend(graph.abandon_scene(scene));
            continue;
        }
        let recorded = graph.record_final(&gpu, &inputs, &view, None, scene, &mut |_slot| {});
        samples.extend(graph.submit(&gpu, recorded).gpu_samples);
        presented.push(frame_index);
        frame_index += 1;
    }
    samples.extend(graph.drain_gpu_samples(&gpu));
    samples.sort_by_key(|s| s.frame);
    let got: Vec<u64> = samples.iter().map(|s| s.frame).collect();
    assert_eq!(
        got, presented,
        "une mesure par frame présentée, aucune pour les abandonnées"
    );
    assert!(samples.iter().all(|s| s.total_ms > 0.0), "{samples:?}");
    let snap = validation::snapshot();
    assert_eq!(
        (snap.errors, snap.warnings),
        (0, 0),
        "{:?}",
        snap.first_messages
    );
}

#[test]
fn counter_counts_a_real_vulkan_validation_layer_error() {
    validation::install();
    let instance = create_instance(true);
    assert!(
        pandora_render::hal_trap::validation_layer_loaded(&instance),
        "couche VK_LAYER_KHRONOS_validation absente : installer le SDK Vulkan"
    );
    let gpu = GpuContext::new(instance, None).expect("adaptateur Vulkan requis");
    let before = validation::snapshot();
    // vkCreateBuffer de taille nulle hors de wgpu : VUID-VkBufferCreateInfo-size-00912 de la couche.
    assert!(pandora_render::hal_trap::provoke_vulkan_validation_error(
        &gpu.device
    ));
    let after = validation::snapshot();
    assert!(
        after.errors > before.errors,
        "la vraie erreur de la couche n'a pas été comptée : {:?}",
        after.first_messages
    );
    assert!(
        after.first_messages.iter().any(|m| m.contains("VUID")),
        "message sans VUID : {:?}",
        after.first_messages
    );
}

#[test]
fn layer_detection_is_false_without_validation_flag_effect() {
    // Sans le drapeau, wgpu-hal n'active pas la couche : la même erreur Vulkan brute n'est alors PAS signalée.
    // Le compteur d'une exécution sans `--validation` reste donc à zéro, et la liste du chargeur (qui dit seulement
    // « installée ») n'est pas confondue avec « chargée ».
    validation::install();
    let installed = pandora_render::hal_trap::validation_layer_loaded(&create_instance(true));
    let instance = create_instance(false);
    let gpu = GpuContext::new(instance, None).expect("adaptateur Vulkan requis");
    let before = validation::snapshot();
    assert!(pandora_render::hal_trap::provoke_vulkan_validation_error(
        &gpu.device
    ));
    let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
    let after = validation::snapshot();
    assert!(
        installed,
        "couche installée attendue sur la machine de mesure"
    );
    assert_eq!(
        (after.errors, after.warnings),
        (before.errors, before.warnings),
        "la couche a signalé une erreur alors que la validation n'était pas demandée"
    );
}

#[test]
fn startup_probe_is_received_then_removed_from_the_count() {
    validation::install();
    let gpu = GpuContext::new(create_instance(true), None).expect("adaptateur Vulkan requis");
    let before = validation::snapshot();
    assert!(validation::probe_received(|| {
        pandora_render::hal_trap::provoke_vulkan_validation_error(&gpu.device)
    }));
    assert_eq!(validation::snapshot(), before);
    // Une « sonde » qui ne déclenche rien n'est pas reçue.
    assert!(!validation::probe_received(|| true));
    assert_eq!(validation::snapshot(), before);
}

/// Rend `bodies` vus depuis l'origine vers -Z (champ 60°) dans une image `size` et la relit.
fn render_bodies(gpu: &GpuContext, size: [u32; 2], bodies: &[BodyDraw]) -> Vec<u8> {
    let target = OffscreenTarget::new(&gpu.device, size);
    let mut renderer = GeometryRenderer::new(gpu, OFFSCREEN_FORMAT).expect("moteur de géométrie");
    let camera = CameraInput::from_view(
        &camera_at_origin_looking_down_minus_z(),
        size[0] as f32 / size[1] as f32,
    );
    target
        .render_and_read(gpu, &mut renderer, &camera, bodies, wgpu::Color::BLACK)
        .expect("rendu hors écran")
}

fn red_pixels(image: &[u8]) -> usize {
    image
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0] > 127 && p[1] < 64 && p[2] < 64)
        .count()
}

/// Une sphère unie de rayon R à la distance D couvre `π (R f / D)²` pixels, `f = (h / 2) / tan(fov / 2)`.
#[test]
fn a_sphere_covers_the_area_predicted_by_its_angular_size() {
    let gpu = context();
    let size = [512u32, 256];
    let (radius_m, distance_m) = (3.0, 20.0);
    let image = render_bodies(
        &gpu,
        size,
        &[body(
            DVec3::new(0.0, 0.0, -distance_m),
            radius_m,
            test_material(MeshKind::Sphere, [255, 0, 0], true),
        )],
    );
    let focal_px = (f64::from(size[1]) / 2.0) / (std::f64::consts::FRAC_PI_3 / 2.0).tan();
    // Rayon apparent d'une sphère : R f / sqrt(D² - R²) (cône tangent).
    let apparent = radius_m * focal_px / (distance_m * distance_m - radius_m * radius_m).sqrt();
    let expected = std::f64::consts::PI * apparent * apparent;
    let got = red_pixels(&image) as f64;
    assert!(
        (got / expected - 1.0).abs() < 0.03,
        "pixels {got} contre {expected:.0}"
    );
}

/// Reverse-Z et profondeur de la sphère écrite par le shader : un cube plus proche cache la sphère, une sphère plus
/// proche cache le cube, quel que soit l'ordre de dessin.
#[test]
fn depth_orders_spheres_and_cubes_in_both_draw_orders() {
    let gpu = context();
    let size = [256u32, 128];
    let sphere = |z: f64| {
        body(
            DVec3::new(0.0, 0.0, z),
            2.0,
            test_material(MeshKind::Sphere, [255, 0, 0], true),
        )
    };
    let cube = |z: f64| {
        body(
            DVec3::new(0.0, 0.0, z),
            1.0,
            test_material(MeshKind::Cube, [0, 0, 255], true),
        )
    };
    let center = |image: &[u8]| {
        let at = ((size[1] / 2 * size[0] + size[0] / 2) * 4) as usize;
        [image[at], image[at + 1], image[at + 2]]
    };
    for (bodies, expected) in [
        ([sphere(-10.0), cube(-6.0)], [0, 0, 255]),
        ([cube(-6.0), sphere(-10.0)], [0, 0, 255]),
        ([sphere(-6.0), cube(-10.0)], [255, 0, 0]),
        ([cube(-10.0), sphere(-6.0)], [255, 0, 0]),
    ] {
        assert_eq!(center(&render_bodies(&gpu, size, &bodies)), expected);
    }
}

/// ENF-21 : une sphère à 10^26 m de l'origine, caméra à 2 m d'elle (positions hiérarchiques), reste visible et de la
/// taille prédite : la soustraction entière des cellules précède toute conversion en f32.
#[test]
fn a_sphere_at_1e26_m_is_rendered_relative_to_the_camera() {
    let gpu = context();
    let far = UniversePos::try_from_meters(DVec3::new(1.0e26, -3.0e25, 2.0e25)).expect("finie");
    let eye = far
        .try_add(DVec3::new(0.0, 0.0, 12.0))
        .expect("déplacement valide");
    let size = [256u32, 128];
    let target = OffscreenTarget::new(&gpu.device, size);
    let mut renderer = GeometryRenderer::new(&gpu, OFFSCREEN_FORMAT).expect("moteur");
    let view = CameraView::looking_along(eye, DVec3::NEG_Z, DVec3::Y, std::f64::consts::FRAC_PI_3);
    let camera = CameraInput::from_view(&view, 2.0);
    let sphere = BodyDraw {
        key: 0,
        position: far,
        radius_m: 2.0,
        orientation: glam::DQuat::IDENTITY,
        material: test_material(MeshKind::Sphere, [255, 0, 0], true),
        shape: None,
        emission: None,
        tint: None,
    };
    let image = target
        .render_and_read(&gpu, &mut renderer, &camera, &[sphere], wgpu::Color::BLACK)
        .expect("rendu");
    assert!(red_pixels(&image) > 1000, "sphère absente à 10^26 m");
}
