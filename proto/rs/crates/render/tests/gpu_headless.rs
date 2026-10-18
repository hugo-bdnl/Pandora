//! Tests GPU sans fenêtre (adaptateur Vulkan réel, couches de validation actives) : graphe de frame, timestamps,
//! et PREUVE que le compteur de validation compte.

// D3 (déterminisme des fonctions mathématiques) concerne la physique ; ces tests comparent un rendu à une formule.
#![allow(clippy::disallowed_methods)]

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

/// Décode un flottant IEEE binaire16 (les valeurs finies suffisent ici).
fn f16_to_f32(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exponent = i32::from((bits >> 10) & 0x1f);
    let mantissa = f32::from(bits & 0x3ff);
    match exponent {
        0 => sign * mantissa * 2f32.powi(-24),
        31 => sign * f32::INFINITY,
        e => sign * (1.0 + mantissa / 1024.0) * 2f32.powi(e - 15),
    }
}

/// Flux total (somme du canal rouge de la cible HDR) du Soleil à 10^13 m, dont le centre est décalé de
/// (`dx_px`, `dy_px`) pixels par rapport au coin central des pixels.
fn sun_flux(gpu: &GpuContext, dx_px: f64, dy_px: f64) -> f64 {
    use pandora_render::device::{DEPTH_FORMAT, HDR_FORMAT, RenderTargets};
    use pandora_render::pass::{BodyInput, FrameTargets, TargetFormats};
    let size = [256u32, 128];
    let formats = TargetFormats {
        hdr: HDR_FORMAT,
        depth: DEPTH_FORMAT,
        swapchain: SWAPCHAIN_FORMAT,
    };
    let mut g3 = pandora_render::planet::create_g3_passes(gpu, &formats).expect("passes G3");
    let targets = RenderTargets::new(&gpu.device, size);
    let dummy = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("dummy"),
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
    let dummy_view = dummy.create_view(&wgpu::TextureViewDescriptor::default());
    // Projection reverse-Z à plan lointain infini, champ vertical de 90 degrés, rapport 2:1.
    let proj = glam::Mat4::from_cols(
        glam::Vec4::new(0.5, 0.0, 0.0, 0.0),
        glam::Vec4::new(0.0, 1.0, 0.0, 0.0),
        glam::Vec4::new(0.0, 0.0, 0.0, -1.0),
        glam::Vec4::new(0.0, 0.0, 0.05, 0.0),
    );
    let origin = UniversePos::from_meters(glam::DVec3::ZERO);
    let camera = CameraInput::new(
        origin,
        glam::Mat4::IDENTITY,
        proj,
        glam::Vec3::NEG_Z,
        std::f32::consts::FRAC_PI_2,
        0.05,
    );
    let distance = 1.0e13;
    let pixel_angle = 2.0 / f64::from(size[1]);
    let sun = BodyInput {
        id: "sun",
        position: UniversePos::from_meters(glam::DVec3::new(
            dx_px * pixel_angle * distance,
            -dy_px * pixel_angle * distance,
            -distance,
        )),
        radius_m: 6.957e8,
        orientation: glam::DQuat::IDENTITY,
    };
    let bodies = [sun];
    let inputs = FrameInputs {
        frame_index: 0,
        wall_time_s: 0.0,
        t_tdb_s: 0.0,
        camera,
        bodies: &bodies,
        objects: &[],
    };
    g3.atmosphere_lut.resize(gpu, size, &formats);
    g3.planets.resize(gpu, size, &formats);
    g3.atmosphere_lut.prepare(gpu, &inputs);
    g3.planets.prepare(gpu, &inputs);
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("clear"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &targets.hdr_view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &targets.depth_view,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(0.0),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    }));
    let frame_targets = FrameTargets {
        hdr_texture: &targets.hdr,
        hdr_view: &targets.hdr_view,
        depth_view: &targets.depth_view,
        swapchain_view: &dummy_view,
        size,
        formats,
    };
    g3.planets
        .record(gpu, &inputs, &frame_targets, &mut encoder);
    let row_bytes = size[0] * 8; // 256 px x 8 octets : déjà multiple de 256
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("hdr_readback"),
        size: u64::from(row_bytes * size[1]),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        targets.hdr.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row_bytes),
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
    let (tx, rx) = std::sync::mpsc::channel();
    buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    gpu.device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(pandora_render::device::GPU_WAIT_TIMEOUT),
        })
        .expect("attente GPU");
    rx.recv().expect("canal").expect("mappage");
    let mapped = buffer.slice(..).get_mapped_range().expect("plage");
    let flux = mapped
        .as_chunks::<8>()
        .0
        .iter()
        .map(|px| f64::from(f16_to_f32(u16::from_le_bytes([px[0], px[1]]))))
        .sum();
    drop(mapped);
    buffer.unmap();
    flux
}

#[test]
fn subpixel_body_flux_is_stable() {
    let gpu = context();
    let offsets = [
        (0.0, 0.0),
        (0.5, 0.0),
        (0.5, 0.5),
        (0.25, 0.75),
        (0.9, 0.1),
        (0.0, 0.5),
        (0.37, 0.61),
    ];
    let fluxes: Vec<f64> = offsets
        .iter()
        .map(|&(dx, dy)| sun_flux(&gpu, dx, dy))
        .collect();
    let mean = fluxes.iter().sum::<f64>() / fluxes.len() as f64;
    assert!(mean > 0.0, "{fluxes:?}");
    for (o, f) in offsets.iter().zip(&fluxes) {
        assert!((f / mean - 1.0).abs() <= 0.10, "{o:?} : {f} pour {mean}");
    }
    let snap = validation::snapshot();
    assert_eq!(
        (snap.errors, snap.warnings),
        (0, 0),
        "{:?}",
        snap.first_messages
    );
}

#[test]
fn transmittance_lut_at_zenith_from_the_ground_matches_the_analytic_column() {
    use pandora_render::atmosphere::luts::AtmosphereResources;
    use pandora_render::atmosphere::params::{AtmosphereParams, EARTH_RADIUS_KM};
    let gpu = context();
    let params = AtmosphereParams::earth(EARTH_RADIUS_KM);
    let resources = AtmosphereResources::new(&gpu.device, &gpu.queue, params);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("transmittance_texel"),
        size: 256,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    // Texel (0, 0) : r = rayon du sol, mu = 1 (zénith).
    encoder.copy_texture_to_buffer(
        resources.transmittance_texture().as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: None,
                rows_per_image: None,
            },
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    gpu.queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    gpu.device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(pandora_render::device::GPU_WAIT_TIMEOUT),
        })
        .expect("attente GPU");
    rx.recv().expect("canal").expect("mappage");
    let mapped = buffer.slice(..).get_mapped_range().expect("plage");
    let got: Vec<f64> = (0..3)
        .map(|c| {
            f64::from(f16_to_f32(u16::from_le_bytes([
                mapped[2 * c],
                mapped[2 * c + 1],
            ])))
        })
        .collect();
    drop(mapped);
    // Colonnes de zénith : Rayleigh 8 km, Mie 1,2 km (extinction), ozone 15 km (aire de la tente 10-40 km, pic 1).
    let expected: Vec<f64> = (0..3)
        .map(|c| {
            let rayleigh = f64::from(params.rayleigh_scattering[c]) * 8.0;
            let mie = f64::from(params.mie_extinction) * 1.2;
            let ozone = f64::from(params.ozone_absorption[c]) * 15.0;
            (-(rayleigh + mie + ozone)).exp()
        })
        .collect();
    // Valeurs attendues ~ (0,940 ; 0,868 ; 0,762). Tolérance 2e-3 : demi-ulp binary16 (~5e-4 vers 0,9), intégration
    // au point milieu à 40 pas de 2,5 km (erreur < 3e-4 sur la profondeur optique de Mie) et colonne de Rayleigh
    // tronquée à 100 km (e^-12,5 = 4e-6).
    for c in 0..3 {
        assert!(
            (got[c] - expected[c]).abs() < 2.0e-3,
            "canal {c} : {got:?} contre {expected:?}"
        );
    }
    assert!(
        (expected[0] - 0.94).abs() < 0.005
            && (expected[1] - 0.87).abs() < 0.005
            && (expected[2] - 0.76).abs() < 0.005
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
