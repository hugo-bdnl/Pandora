//! Tests GPU sans fenêtre (adaptateur Vulkan réel, couches de validation actives) : graphe de frame, timestamps,
//! et PREUVE que le compteur de validation compte.

use pandora_coords::UniversePos;
use pandora_render::device::{GpuContext, SWAPCHAIN_FORMAT, create_instance};
use pandora_render::frame_graph::{FrameGraph, PASS_NAMES};
use pandora_render::pass::{CameraInput, FrameInputs};
use pandora_render::validation;

fn context() -> GpuContext {
    validation::install();
    GpuContext::new(create_instance(true), None).expect("adaptateur Vulkan requis")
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
    let camera = CameraInput::new(
        UniversePos {
            cell: [0; 3],
            offset_m: [0.0; 3],
        },
        glam::Mat4::IDENTITY,
        glam::Mat4::IDENTITY,
        glam::Vec3::NEG_Z,
        1.0,
        0.05,
    );
    let frames = 12u64;
    let mut samples = Vec::new();
    let mut ui_calls = 0;
    for frame_index in 0..frames {
        let inputs = FrameInputs {
            frame_index,
            wall_time_s: frame_index as f64 / 60.0,
            t_tdb_s: 0.0,
            camera,
            bodies: &[],
            objects: &[],
        };
        let report = graph.render(&gpu, &inputs, &view, &mut |_slot| ui_calls += 1);
        samples.extend(report.gpu_samples);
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
    // Le compteur d'une exécution `--validation off` reste donc à zéro, et la liste du chargeur (qui dit seulement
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
