//! Tests GPU sans fenêtre (adaptateur Vulkan réel, couches de validation actives) : graphe de frame, timestamps,
//! et PREUVE que le compteur de validation compte.

// D3 (déterminisme des fonctions mathématiques) concerne la physique ; ces tests comparent un rendu à une formule.
#![allow(clippy::disallowed_methods)]

use pandora_coords::UniversePos;
use pandora_render::device::{GpuContext, SWAPCHAIN_FORMAT, create_instance};
use pandora_render::frame_graph::{FrameGraph, PASS_NAMES};
use pandora_render::pass::{BodyInput, CameraInput, FrameInputs};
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

const IMG: [u32; 2] = [256, 128];
/// Angle d'un pixel (rad) de la caméra des tests (champ vertical de 90 degrés).
const PIXEL_ANGLE: f64 = 2.0 / IMG[1] as f64;

/// Flux total (somme du canal rouge de la cible HDR) du Soleil à 10^13 m, dont le centre est décalé de
/// (`dx_px`, `dy_px`) pixels par rapport au coin central des pixels.
fn sun_flux(gpu: &GpuContext, dx_px: f64, dy_px: f64) -> f64 {
    let distance = 1.0e13;
    let sun = BodyInput {
        id: "sun",
        position: UniversePos::from_meters(glam::DVec3::new(
            dx_px * PIXEL_ANGLE * distance,
            -dy_px * PIXEL_ANGLE * distance,
            -distance,
        )),
        radius_m: 6.957e8,
        orientation: glam::DQuat::IDENTITY,
    };
    render_red(gpu, &[sun]).iter().sum()
}

fn body_at(id: &'static str, position: glam::DVec3, radius_m: f64) -> BodyInput<'static> {
    BodyInput {
        id,
        position: UniversePos::from_meters(position),
        radius_m,
        orientation: glam::DQuat::IDENTITY,
    }
}

/// Passes enregistrées par une prise de vue.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// `planets` seule.
    Planets,
    /// `atmosphere_lut` + `atmosphere` sur un fond noir (la profondeur effacée tient lieu de géométrie).
    Atmosphere,
    /// Ordre du graphe : `atmosphere_lut`, `planets`, `atmosphere`.
    Full,
}

/// Prise de vue : caméra regardant -Z, fond transparent noir.
#[derive(Clone, Copy)]
struct Shot {
    camera_m: glam::DVec3,
    /// Valeur d'effacement de la profondeur (reverse-Z : 0 = infini).
    depth_clear: f32,
    mode: Mode,
    /// Tangente du demi-champ vertical (1 : 90 degrés).
    tan_y: f64,
}

const PLANETS_SHOT: Shot = Shot {
    camera_m: glam::DVec3::ZERO,
    depth_clear: 0.0,
    mode: Mode::Planets,
    tan_y: 1.0,
};

/// Canal rouge (ligne par ligne) de la cible HDR après la passe `planets` seule, caméra à l'origine regardant -Z.
fn render_red(gpu: &GpuContext, bodies: &[BodyInput<'_>]) -> Vec<f64> {
    render_rgb(gpu, bodies, PLANETS_SHOT)
        .iter()
        .map(|p| p[0])
        .collect()
}

fn render_rgb(gpu: &GpuContext, bodies: &[BodyInput<'_>], shot: Shot) -> Vec<[f64; 3]> {
    use pandora_render::device::{DEPTH_FORMAT, HDR_FORMAT, RenderTargets};
    use pandora_render::pass::{FrameTargets, TargetFormats};
    let size = IMG;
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
        glam::Vec4::new((0.5 / shot.tan_y) as f32, 0.0, 0.0, 0.0),
        glam::Vec4::new(0.0, (1.0 / shot.tan_y) as f32, 0.0, 0.0),
        glam::Vec4::new(0.0, 0.0, 0.0, -1.0),
        glam::Vec4::new(0.0, 0.0, 0.05, 0.0),
    );
    let origin = UniversePos::from_meters(shot.camera_m);
    let camera = CameraInput::new(
        origin,
        glam::Mat4::IDENTITY,
        proj,
        glam::Vec3::NEG_Z,
        std::f32::consts::FRAC_PI_2,
        0.05,
    );
    let inputs = FrameInputs {
        frame_index: 0,
        wall_time_s: 0.0,
        t_tdb_s: 0.0,
        camera,
        bodies,
        objects: &[],
    };
    g3.atmosphere_lut.resize(gpu, size, &formats);
    g3.planets.resize(gpu, size, &formats);
    g3.atmosphere.resize(gpu, size, &formats);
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
                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &targets.depth_view,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(shot.depth_clear),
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
    if shot.mode != Mode::Planets {
        g3.atmosphere_lut
            .record(gpu, &inputs, &frame_targets, &mut encoder);
    }
    if shot.mode != Mode::Atmosphere {
        g3.planets
            .record(gpu, &inputs, &frame_targets, &mut encoder);
    }
    if shot.mode != Mode::Planets {
        g3.atmosphere
            .record(gpu, &inputs, &frame_targets, &mut encoder);
    }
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
    let channel = |px: &[u8; 8], c: usize| {
        f64::from(f16_to_f32(u16::from_le_bytes([px[2 * c], px[2 * c + 1]])))
    };
    let red = mapped
        .as_chunks::<8>()
        .0
        .iter()
        .map(|px| [channel(px, 0), channel(px, 1), channel(px, 2)])
        .collect();
    drop(mapped);
    buffer.unmap();
    red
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

/// Somme du canal rouge dans la fenêtre de `(2 * half + 1)^2` pixels autour du centre de l'image, pondérée par l'angle
/// solide du pixel relatif à celui du centre, (1 + u^2 + v^2)^-1,5 (u, v : tangentes du rayon) : c'est le flux (somme
/// des luminances fois l'angle solide) en unités de l'angle solide du pixel central.
fn window_sum(red: &[f64], half: usize) -> f64 {
    let (w, h) = (IMG[0] as usize, IMG[1] as usize);
    let mut sum = 0.0;
    for y in h / 2 - half..=h / 2 + half {
        for x in w / 2 - half..=w / 2 + half {
            let u = 2.0 * ((x as f64 + 0.5) / w as f64 * 2.0 - 1.0);
            let v = 1.0 - 2.0 * (y as f64 + 0.5) / h as f64;
            sum += red[y * w + x] * (1.0 + u * u + v * v).powf(-1.5);
        }
    }
    sum
}

#[test]
fn small_planet_flux_follows_the_lambert_phase_law() {
    // Mars (albédo de Bond 0,25, diffus pur) à 3e9 m, de rayon apparent 0,74 (gonflé), 0,76, 1, 2, 3, 4, 6, 8 et 12 px :
    // on encadre le rayon minimal de 0,75 px (passage gonflé -> résolu). Soleil à 1 UA (E = pi) dans le plan (y, z), angle
    // de phase 0, 60, 120 ou 150 degrés. Flux absolu attendu (somme des luminances des pixels) :
    // albedo * E * (2 R^2 / 3) * phi(a) / (D^2 * pixel^2), phi(a) = (sin a + (pi - a) cos a) / pi, à ±10 %. Le Soleil, hors
    // de la fenêtre de 29 x 29 pixels, n'entre pas dans la somme. Le flux d'un disque résolu est renormalisé par le CPU
    // sur la grille de pixels réelle. La somme est pondérée par l'angle solide des pixels (`window_sum`).
    use std::f64::consts::PI;
    const AU: f64 = 149_597_870_700.0;
    let gpu = context();
    let (distance, albedo) = (3.0e9, 0.25);
    for r_px in [0.74, 0.76, 1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0] {
        let radius = r_px * PIXEL_ANGLE * distance;
        for phase_deg in [0.0_f64, 60.0, 120.0, 150.0] {
            let a = phase_deg.to_radians();
            let phi = (a.sin() + (PI - a) * a.cos()) / PI;
            let expected = albedo * PI * (2.0 * radius * radius / 3.0) * phi
                / (distance * distance * PIXEL_ANGLE.powi(2));
            for (dx, dy) in [(0.0, 0.0), (0.37, 0.61)] {
                let mars = glam::DVec3::new(
                    dx * PIXEL_ANGLE * distance,
                    -dy * PIXEL_ANGLE * distance,
                    -distance,
                );
                let sun = mars + AU * glam::DVec3::new(0.0, a.sin(), a.cos());
                let red = render_red(
                    &gpu,
                    &[body_at("sun", sun, 6.957e8), body_at("mars", mars, radius)],
                );
                let flux = window_sum(&red, 14);
                eprintln!(
                    "r {r_px} px, phase {phase_deg}, ({dx}, {dy}) : {:.3}",
                    flux / expected
                );
                assert!(
                    (flux / expected - 1.0).abs() <= 0.10,
                    "r {r_px} px, phase {phase_deg} deg, decalage ({dx}, {dy}) : {flux} pour {expected}"
                );
            }
        }
    }
    let snap = validation::snapshot();
    assert_eq!(
        (snap.errors, snap.warnings),
        (0, 0),
        "{:?}",
        snap.first_messages
    );
}

/// Somme du canal rouge de la fenêtre de pixels `rows` x `cols` (indices inclus).
fn region_sum(
    red: &[f64],
    rows: std::ops::RangeInclusive<usize>,
    cols: std::ops::RangeInclusive<usize>,
) -> f64 {
    let w = IMG[0] as usize;
    rows.map(|y| cols.clone().map(|x| red[y * w + x]).sum::<f64>())
        .sum()
}

#[test]
fn small_moon_keeps_a_visible_terminator() {
    // Lune de 4 px de rayon (éclairement par pixel, au-delà de 1,5 px), phase de 90 degrés (moitié supérieure éclairée, le Soleil étant dans la direction +y) : la
    // moitié éclairée doit être nettement plus claire que l'autre. Un éclairement moyen uniforme (sans terminateur)
    // donnerait des moitiés égales.
    const AU: f64 = 149_597_870_700.0;
    let gpu = context();
    let distance = 3.0e9;
    let moon = glam::DVec3::new(0.0, 0.0, -distance);
    let sun = moon + AU * glam::DVec3::new(0.0, 1.0, 0.0);
    let red = render_red(
        &gpu,
        &[
            body_at("sun", sun, 6.957e8),
            body_at("moon", moon, 4.0 * PIXEL_ANGLE * distance),
        ],
    );
    let upper = region_sum(&red, 50..=63, 116..=140);
    let lower = region_sum(&red, 64..=77, 116..=140);
    eprintln!("lune : haut {upper:.4}, bas {lower:.4}");
    assert!(upper > 0.0 && lower >= 0.0);
    assert!(
        upper > 4.0 * lower,
        "pas de terminateur : {upper} contre {lower}"
    );
}

#[test]
fn small_crescent_earth_shows_its_night_lights() {
    // Terre de 0,74 px (gonflée), 3 px et 8 px de rayon, Soleil derrière (phase 160 degrés) : la lumière diffusée est
    // quasi nulle, le flux vient des lumières de villes (gain d'affichage 0,2) et doit rester présent à toute taille.
    const AU: f64 = 149_597_870_700.0;
    let gpu = context();
    let radius = 6_371_008.4;
    let phase = 160.0_f64.to_radians();
    let mut per_area = Vec::new();
    for r_px in [0.74, 3.0, 8.0] {
        let distance = radius / (r_px * PIXEL_ANGLE);
        let earth = glam::DVec3::new(0.0, 0.0, -distance);
        let sun = earth + AU * glam::DVec3::new(0.0, phase.sin(), phase.cos());
        let red = render_red(
            &gpu,
            &[
                body_at("sun", sun, 6.957e8),
                body_at("earth", earth, radius),
            ],
        );
        let flux = region_sum(&red, 52..=76, 116..=140);
        eprintln!(
            "terre {r_px} px : flux {flux:.5}, par aire {:.5}",
            flux / (r_px * r_px)
        );
        assert!(flux > 0.0, "r {r_px} px : pas de lumières de villes");
        per_area.push(flux / (r_px * r_px));
    }
    // Terre de 4 px en quadrature (phase 90 degrés) : moitié éclairée nettement plus claire, moitié sombre encore éclairée
    // par ses lumières de villes (non nulle).
    let distance = radius / (4.0 * PIXEL_ANGLE);
    let earth = glam::DVec3::new(0.0, 0.0, -distance);
    let sun = earth + AU * glam::DVec3::new(0.0, 1.0, 0.0);
    let red = render_red(
        &gpu,
        &[
            body_at("sun", sun, 6.957e8),
            body_at("earth", earth, radius),
        ],
    );
    let (upper, lower) = (
        region_sum(&red, 56..=63, 120..=136),
        region_sum(&red, 64..=71, 120..=136),
    );
    eprintln!("terre en quadrature : haut {upper:.4}, bas {lower:.5}");
    assert!(lower > 0.0 && upper > 4.0 * lower, "{upper} contre {lower}");
    // Les lumières de villes (gain 0,2, pâles : ~0,007 par px^2 mesuré à 0,74 et 3 px) suivent l'aire du disque : au moins
    // 0,003 par px^2 à toute taille (à 8 px, le crépuscule du terminateur ajoute de la lumière diffusée).
    for (r_px, v) in [0.74, 3.0, 8.0].iter().zip(&per_area) {
        assert!(*v > 0.003, "r {r_px} px : {v} par px^2");
    }
}

#[test]
fn moon_limb_in_front_of_a_day_sky_is_not_tinted_by_the_horizon() {
    // Lune (six fois son rayon réel, 9 px) à 8 degrés au-dessus de l'horizon, vue du sol sous un ciel de jour. Le
    // pixel de bord de la Lune n'appartient pas à la Terre : il doit valoir ciel + couverture * (Lune - ciel), sans mélange
    // avec la couleur de l'horizon (plus claire et plus jaune).
    let gpu = context();
    let elevation = 8.0_f64.to_radians();
    let tan_y = 0.2;
    let distance = 3.844e8;
    let radius = 6.0 * 1.7374e6;
    let camera = glam::DVec3::new(0.0, EARTH_M + 2.0, 0.0);
    let moon = camera + distance * glam::DVec3::new(0.0, elevation.sin(), -elevation.cos());
    let [earth, sun] = earth_and_sun();
    let shot = Shot {
        camera_m: camera,
        depth_clear: 0.0,
        mode: Mode::Full,
        tan_y,
    };
    let pixels = render_rgb(&gpu, &[earth, sun, body_at("moon", moon, radius)], shot);
    let angular = (radius / distance).asin();
    let r_px = angular / (2.0 * tan_y / f64::from(IMG[1]));
    let centre = (
        f64::from(IMG[0]) / 2.0,
        (1.0 - elevation.tan() / tan_y) / 2.0 * f64::from(IMG[1]),
    );
    let w = IMG[0] as usize;
    let mean = |v: &[[f64; 3]]| {
        let n = v.len() as f64;
        [0, 1, 2].map(|c| v.iter().map(|p| p[c]).sum::<f64>() / n)
    };
    let mut rim = Vec::new();
    for y in 0..IMG[1] as usize {
        for x in 0..w {
            let rho =
                ((x as f64 + 0.5 - centre.0).powi(2) + (y as f64 + 0.5 - centre.1).powi(2)).sqrt();
            if (rho - r_px).abs() <= 0.5 {
                // Pixel de la Lune 2 px plus près du centre, sur le même rayon : sa couleur sans mélange avec le ciel.
                let k = (r_px - 2.0) / rho;
                let inner = (
                    (centre.0 + (x as f64 + 0.5 - centre.0) * k).floor() as usize,
                    (centre.1 + (y as f64 + 0.5 - centre.1) * k).floor() as usize,
                );
                rim.push((
                    y,
                    (0.5 + r_px - rho).clamp(0.0, 1.0),
                    pixels[y * w + x],
                    pixels[inner.1 * w + inner.0],
                ));
            }
        }
    }
    // Ciel local : pixels de la même rangée, à plus de 3 px du bord de la Lune (le ciel varie avec la hauteur).
    let sky_of_row = |y: usize| {
        let row: Vec<[f64; 3]> = (0..w)
            .filter(|&x| (x as f64 + 0.5 - centre.0).abs() > r_px + 3.0)
            .map(|x| pixels[y * w + x])
            .collect();
        mean(&row)
    };
    // Écart moyen (relatif au ciel) entre les pixels de bord et le mélange linéaire ciel + couverture * (Lune - ciel).
    let mut error = 0.0;
    for (y, coverage, p, inner) in &rim {
        let sky = sky_of_row(*y);
        for c in 0..3 {
            error += (p[c] - (sky[c] + coverage * (inner[c] - sky[c]))).abs() / sky[c];
        }
    }
    let error = error / (3.0 * rim.len() as f64);
    eprintln!("lune limbe : erreur {:.2} %", 100.0 * error);
    assert!(
        error < LIMB_ERROR_MAX,
        "erreur de mélange {:.2} %",
        100.0 * error
    );
}

/// Écart relatif moyen admis entre un pixel de limbe de Lune et le mélange linéaire ciel/Lune.
const LIMB_ERROR_MAX: f64 = 0.05;

#[test]
fn full_moon_absolute_flux_matches_its_bond_albedo() {
    // Lune pleine (Soleil derrière la caméra, E = pi) de 12 px de rayon : la luminance moyenne du disque vaut
    // albédo de Bond * E / pi * (2/3) ; flux attendu = 0,11 * pi * (2 R^2 / 3) / (D^2 pixel^2). Un double décodage sRGB de la
    // texture (matériel + shader) fausserait l'albédo d'un facteur 3 à 10 ; la texture varie d'un hémisphère à l'autre
    // (la normalisation vise la moyenne de la sphère entière), d'où la tolérance de 30 %.
    const AU: f64 = 149_597_870_700.0;
    let gpu = context();
    let (distance, radius) = (3.0e9, 12.0 * PIXEL_ANGLE * 3.0e9);
    let moon = glam::DVec3::new(0.0, 0.0, -distance);
    let sun = moon + AU * glam::DVec3::new(0.0, 0.0, 1.0);
    let red = render_red(
        &gpu,
        &[body_at("sun", sun, 6.957e8), body_at("moon", moon, radius)],
    );
    let flux = window_sum(&red, 16);
    let expected = 0.11 * std::f64::consts::PI * (2.0 * radius * radius / 3.0)
        / (distance * distance * PIXEL_ANGLE.powi(2));
    eprintln!(
        "lune pleine : {flux:.4} pour {expected:.4} ({:.3})",
        flux / expected
    );
    assert!(
        (flux / expected - 1.0).abs() <= 0.30,
        "{flux} pour {expected}"
    );
}

#[test]
fn off_axis_small_planet_flux_matches_the_solid_angle() {
    // Mars à 40 degrés de l'axe (tan = 0,84 sur une demi-largeur de tan 2) : un pixel y couvre un angle solide
    // pixel^2 / (1 + u^2)^1,5 ; la somme des luminances attendue est le flux divisé par cet angle solide. Voir le
    // `shortcut:` de `bodies.rs` (angle de pixel pris au centre de l'écran). Tolérance 15 %.
    use std::f64::consts::PI;
    const AU: f64 = 149_597_870_700.0;
    let gpu = context();
    let (distance, albedo) = (3.0e9, 0.25);
    let azimuth = 40.0_f64.to_radians();
    let u = azimuth.tan();
    let to_camera = glam::DVec3::new(-azimuth.sin(), 0.0, azimuth.cos());
    let (cx, cy) = (
        ((u / 2.0 + 1.0) / 2.0 * f64::from(IMG[0])) as usize,
        IMG[1] as usize / 2,
    );
    for r_px in [0.74, 2.0, 6.0] {
        let radius = r_px * PIXEL_ANGLE * distance;
        let phase = 60.0_f64.to_radians();
        let mars = distance * glam::DVec3::new(azimuth.sin(), 0.0, -azimuth.cos());
        let sun = mars + AU * (phase.cos() * to_camera + phase.sin() * glam::DVec3::Y);
        let red = render_red(
            &gpu,
            &[body_at("sun", sun, 6.957e8), body_at("mars", mars, radius)],
        );
        let w = IMG[0] as usize;
        let flux: f64 = (cy - 14..=cy + 14)
            .map(|y| (cx - 14..=cx + 14).map(|x| red[y * w + x]).sum::<f64>())
            .sum();
        let phi = (phase.sin() + (PI - phase) * phase.cos()) / PI;
        let solid_angle = PIXEL_ANGLE.powi(2) / (1.0 + u * u).powf(1.5);
        let expected =
            albedo * PI * (2.0 * radius * radius / 3.0) * phi / (distance * distance * solid_angle);
        eprintln!("hors axe r {r_px} px : {:.3}", flux / expected);
        assert!(
            (flux / expected - 1.0).abs() <= 0.15,
            "r {r_px} px : {flux} pour {expected}"
        );
    }
}

#[test]
fn overlapping_subpixel_disks_do_not_hide_each_other() {
    // La Terre et le Soleil, sub-pixel à 4e13 m, sur le même pixel (1 UA d'écart en profondeur). Le corps réel
    // couvre une fraction infime du pixel : le flux du Soleil doit rester celui du Soleil seul, que la Terre soit
    // devant (dessinée après, plus proche) ou derrière.
    let gpu = context();
    let distance = 4.0e13;
    let sun_pos = glam::DVec3::new(0.0, 0.0, -distance);
    let alone: f64 = render_red(&gpu, &[body_at("sun", sun_pos, 6.957e8)])
        .iter()
        .sum();
    assert!(alone > 0.0);
    for offset in [-1.495_978_707e11, 1.495_978_707e11] {
        let earth = sun_pos + glam::DVec3::new(0.0, 0.0, offset);
        let both: f64 = render_red(
            &gpu,
            &[
                body_at("sun", sun_pos, 6.957e8),
                body_at("earth", earth, 6_371_008.4),
            ],
        )
        .iter()
        .sum();
        assert!(
            (both / alone - 1.0).abs() <= 0.02,
            "Terre à {offset:+e} m du Soleil : {both} contre {alone} pour le Soleil seul"
        );
    }
    let snap = validation::snapshot();
    assert_eq!(
        (snap.errors, snap.warnings),
        (0, 0),
        "{:?}",
        snap.first_messages
    );
}

/// Pixel proche du centre d'un froxel (15, 15) de 32 x 32 (centre à (132, 62) px, écart de 0,5 px) : l'interpolation entre
/// froxels pèse au plus 12 % d'un voisin.
const ALIGNED_PIXEL: (usize, usize) = (131, 62);
/// Pixel central : entre quatre froxels, dont deux voisins touchent le sol quand le rayon passe près de l'horizon.
const STRADDLING_PIXEL: (usize, usize) = (128, 64);
const EARTH_M: f64 = 6_371_008.4;

fn earth_and_sun() -> [BodyInput<'static>; 2] {
    [
        body_at("earth", glam::DVec3::ZERO, EARTH_M),
        body_at(
            "sun",
            149_597_870_700.0 * glam::DVec3::new(0.6, 0.6, 0.52).normalize(),
            6.957e8,
        ),
    ]
}

/// Luminance diffusée (RGB) au pixel `pixel`, vue à `height_m` d'altitude, rayon du pixel à `elevation_deg` au-dessus de la
/// verticale locale horizontale (négatif : vers le sol), pour une géométrie opaque à `distance_km` le long du rayon
/// (profondeur effacée à la valeur correspondante), fond noir.
fn aerial_inscatter(
    gpu: &GpuContext,
    pixel: (usize, usize),
    elevation_deg: f64,
    height_m: f64,
    distance_km: f64,
) -> [f64; 3] {
    let (w, h) = (f64::from(IMG[0]), f64::from(IMG[1]));
    let ndc = (
        (pixel.0 as f64 + 0.5) / w * 2.0 - 1.0,
        1.0 - (pixel.1 as f64 + 0.5) / h * 2.0,
    );
    let raw = glam::DVec3::new(ndc.0 * 0.5, ndc.1, -1.0);
    let dir = raw.normalize();
    // Verticale locale `up` telle que dot(dir, up) = sin(élévation).
    let elevation = elevation_deg.to_radians();
    let w_axis = (glam::DVec3::Y - dir * dir.dot(glam::DVec3::Y)).normalize();
    let up = dir * elevation.sin() + w_axis * elevation.cos();
    let shot = Shot {
        camera_m: up * (EARTH_M + height_m),
        // t_scene = near / depth * 0.001 * |rayon non normalisé| (composite.part.wgsl).
        depth_clear: (0.05 * 0.001 * raw.length() / distance_km) as f32,
        mode: Mode::Atmosphere,
        tan_y: 1.0,
    };
    let pixels = render_rgb(gpu, &earth_and_sun(), shot);
    pixels[pixel.1 * IMG[0] as usize + pixel.0]
}

#[test]
fn aerial_perspective_is_continuous_across_slices_and_at_the_sky_view_switch() {
    // Le froxel k contient la valeur cumulée à (k + 1) * 4 km, intégrée sur toute la longueur depuis la caméra. Un pas
    // décalé (échantillon à 0,3 / n) ou une tranche partiellement intégrée créerait un saut aux frontières de
    // tranche ; la bascule vers `march_path` au-delà de 128 km ne doit pas en créer non plus, et comme `march_path` est
    // l'intégration directe, la continuité à 128 km compare AUSSI la valeur absolue de la perspective aérienne à
    // l'intégration directe. À chaque frontière b, on compare le saut entre b - 0,1 et b + 0,1 km au saut sur un
    // intervalle de même largeur au milieu de la tranche précédente (b - 2 km) : la pente physique s'élimine.
    // Trois cas : pixel aligné sur un froxel à 1 degré de l'horizon ; pixel central à cheval sur l'horizon (intégré
    // directement car son empreinte contient des froxels au sol) ; pixel de sol (rayon à -20 degrés depuis 50 km).
    let gpu = context();
    let cases = [
        ("aligne, +1 deg", ALIGNED_PIXEL, 1.0, 2.0),
        ("horizon, +1 deg", STRADDLING_PIXEL, 1.0, 2.0),
        ("sol, -20 deg", ALIGNED_PIXEL, -20.0, 50_000.0),
    ];
    for (name, pixel, elevation, height_m) in cases {
        let mut worst = (0.0_f64, 0.0_f64, 0usize);
        for boundary in [8.0, 32.0, 64.0, 100.0, 124.0, 128.0, 132.0] {
            let at = |d: f64| aerial_inscatter(&gpu, pixel, elevation, height_m, d);
            let (below, above) = (at(boundary - 0.1), at(boundary + 0.1));
            let (mid_below, mid_above) = (at(boundary - 2.1), at(boundary - 1.9));
            for c in 0..3 {
                let at_boundary = above[c] / below[c] - 1.0;
                let reference = mid_above[c] / mid_below[c] - 1.0;
                let spurious = (at_boundary - reference).abs();
                eprintln!(
                    "{name} frontiere {boundary:>5} km canal {c} : saut {:+.3} %, reference {:+.3} %",
                    100.0 * at_boundary,
                    100.0 * reference
                );
                if spurious > worst.0 {
                    worst = (spurious, boundary, c);
                }
            }
        }
        assert!(
            worst.0 < TOLERANCE_AERIAL,
            "{name} : saut parasite maximal {:.2} % a {} km (canal {})",
            100.0 * worst.0,
            worst.1,
            worst.2
        );
    }
    let snap = validation::snapshot();
    assert_eq!(
        (snap.errors, snap.warnings),
        (0, 0),
        "{:?}",
        snap.first_messages
    );
}

/// Saut parasite admis (fraction) : voir le test de continuité.
const TOLERANCE_AERIAL: f64 = 0.015;

#[test]
fn nadir_ground_aerial_perspective_is_smooth_with_altitude() {
    // Caméra au nadir, sol à h km : la luminance diffusée varie très peu avec l'altitude. Une tranche plafond intégrée
    // le long d'un rayon horizontal (rayon rasant) donnait une dent de scie d'un facteur 5 de période 4 km entre 40 et
    // 44 km. Résidu connu, présent dès HEAD (erreur de quadrature entre tranches de 20 et 24 pas) : +-5 %, soit un rapport
    // max/min de 1,12 ; critère : rapport max/min < 1,15 sur chaque plage (40-44 et 60-64 km, pas de 0,5 km).
    let gpu = context();
    for range in [(40.0_f64, 44.0_f64), (60.0, 64.0)] {
        let mut green = Vec::new();
        let mut h = range.0;
        while h <= range.1 + 1e-9 {
            let shot = Shot {
                camera_m: glam::DVec3::new(0.0, 0.0, EARTH_M + h * 1000.0),
                // t_scene = h + 1 km : le sol (à h km) est touché avant.
                depth_clear: (0.05 * 0.001 / (h + 1.0)) as f32,
                mode: Mode::Atmosphere,
                tan_y: 1.0,
            };
            let pixels = render_rgb(&gpu, &earth_and_sun(), shot);
            green.push(pixels[(IMG[1] as usize / 2) * IMG[0] as usize + IMG[0] as usize / 2][1]);
            h += 0.5;
        }
        let (min, max) = green
            .iter()
            .fold((f64::MAX, 0.0_f64), |(lo, hi), &v| (lo.min(v), hi.max(v)));
        assert!(min > 0.0 && max / min < 1.15, "plage {range:?} : {green:?}");
    }
}

#[test]
fn horizon_rows_have_no_dark_line() {
    // Le pixel de bord de la Terre (couverture partielle) écrit la profondeur : sa part de ciel (1 - couverture) doit
    // lire le ciel, sinon une ligne sombre apparaît à l'horizon (constaté sur shot-1-sol : ligne 622 à (57, 69, 94)
    // entre (182, 176, 158) et (80, 96, 134)). Champ vertical étroit (tan = 0,1) et caméra à 2 m : l'horizon tombe au
    // milieu de la rangée 64. Aucune rangée n'est plus sombre (vert) que ses deux voisines.
    // Altitudes 1,6 à 2,4 m : la position f32 de la caméra (km, résolution 0,5 m) fait varier la distance d'horizon de
    // plus de 10 % d'une altitude à l'autre ; le critère de pixel de bord de la planète doit y résister.
    let gpu = context();
    for height in [1.6, 1.8, 2.0, 2.2, 2.4] {
        let shot = Shot {
            camera_m: glam::DVec3::new(0.0, EARTH_M + height, 0.0),
            depth_clear: 0.0,
            mode: Mode::Full,
            tan_y: 0.1,
        };
        let pixels = render_rgb(&gpu, &earth_and_sun(), shot);
        let column = IMG[0] as usize / 2;
        let green = |row: usize| pixels[row * IMG[0] as usize + column][1];
        for row in 62..68 {
            eprintln!("h {height} rangee {row} : vert {:.5}", green(row));
        }
        for row in 59..69 {
            let (above, here, below) = (green(row - 1), green(row), green(row + 1));
            assert!(
                here >= above.min(below) * 0.97,
                "h {height} rangee {row} plus sombre que ses voisines : {above:.5} {here:.5} {below:.5}"
            );
        }
        if height == 2.0 {
            // La rangée d'horizon (couverture ~0,5) mélange sol et ciel : elle vaut la moyenne de ses voisines à 15 % près
            // (mesuré : -4 % ; sans la lecture du ciel : -33 %, car la part de ciel est alors noire).
            let mean = 0.5 * (green(63) + green(65));
            assert!(
                (green(64) / mean - 1.0).abs() <= 0.15,
                "rangee d'horizon {:.5} pour une moyenne de voisines {mean:.5}",
                green(64)
            );
        }
    }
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
