//! Lot 4 d'E2.1, mesures sur le graphe complet (adaptateur réel) : orientation des cubes, même luminance qu'une teinte
//! unie de même albédo sous deux étoiles, aucun surcoût d'image excessif, captures.

#![allow(clippy::disallowed_methods)]

mod support;

use std::path::PathBuf;

use glam::{DQuat, DVec3};
use pandora_coords::CameraView;
use pandora_render::device::GpuContext;
use pandora_render::frame::{BodyDraw, MaterialKey, RenderFrame};
use pandora_render::photometry as ph;
use pandora_render::planet::surface::{SurfaceHub, SurfaceImage};
use pandora_render::{Emission, LightSource, Tint, TintClass, validation};
use support::{Harness, Rendered, camera, pos};

const R: f64 = 6.371e6;
const ENCODING_MAX: f32 = 3.0;

/// Surface de test : une couleur unie par face (réflectance relative linéaire), sans relief.
fn faces_image(face: u32, colours: [[f32; 3]; 6]) -> SurfaceImage {
    let levels = face.ilog2() + 1;
    let albedo = (0..levels)
        .map(|l| {
            let side = (face >> l) as usize;
            colours
                .iter()
                .flat_map(|c| {
                    let [r, g, b] = c.map(|v| ((v / ENCODING_MAX).sqrt() * 255.0).round() as u8);
                    [r, g, b, 255].repeat(side * side)
                })
                .collect()
        })
        .collect();
    SurfaceImage {
        face_size: face,
        albedo,
        relief: Vec::new(),
        encoding_max: ENCODING_MAX,
        reflectance_scale: 1.0,
        reflectance_peak: 1.0,
    }
}

fn planet(key: u64, albedo: f32) -> BodyDraw {
    BodyDraw {
        key,
        position: pos(DVec3::ZERO),
        radius_m: R,
        orientation: DQuat::IDENTITY,
        material: MaterialKey("planet".into()),
        shape: None,
        emission: None,
        tint: Some(Tint {
            class: TintClass::Rock,
            bond_albedo: albedo,
        }),
    }
}

fn frame<'a>(
    cam: CameraView,
    lights: &'a [LightSource],
    bodies: &'a [BodyDraw],
) -> RenderFrame<'a> {
    RenderFrame {
        camera: cam,
        lights,
        bodies,
        points: &[],
        markers: &[],
        radius_scale: 1.0,
        t_tdb_s: 0.0,
        light_time: None,
    }
}

/// Rend jusqu'à ce que les copies de la surface soient finies (une face de 2048 avec relief : environ 150 images).
fn settle(h: &mut Harness, f: &RenderFrame<'_>) -> Rendered {
    for _ in 0..200 {
        let _ = h.submit_only(f, 0.0);
    }
    h.render(f)
}

fn centre_hdr(image: &Rendered) -> [f64; 3] {
    let p = image.hdr_at(image.size[0] / 2, image.size[1] / 2);
    [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])]
}

fn luma(c: [f64; 3]) -> f64 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// La face du cube lue à l'écran est celle de la direction du corps : +X, -X, +Y, -Y, +Z, -Z.
#[test]
fn the_cube_faces_follow_the_body_axes() {
    let mut h = Harness::new([64, 64], None);
    let marks: [[f32; 3]; 6] = [
        [2.0, 0.2, 0.2],
        [0.2, 2.0, 0.2],
        [0.2, 0.2, 2.0],
        [2.0, 2.0, 0.2],
        [2.0, 0.2, 2.0],
        [0.2, 2.0, 2.0],
    ];
    h.graph
        .surface_hub()
        .stage(1, &faces_image(16, marks))
        .expect("surface");
    let bodies = [planet(1, 0.4)];
    let axes = [
        DVec3::X,
        DVec3::NEG_X,
        DVec3::Y,
        DVec3::NEG_Y,
        DVec3::Z,
        DVec3::NEG_Z,
    ];
    for (i, axis) in axes.into_iter().enumerate() {
        // Haut de caméra hors de l'axe de visée.
        let up = if axis.y.abs() > 0.5 {
            DVec3::Z
        } else {
            DVec3::Y
        };
        let cam = CameraView::looking_along(pos(axis * 4.0 * R), -axis, up, 0.5);
        let lights = [LightSource::sun(pos(axis * ph::AU_M))];
        let c = centre_hdr(&settle(&mut h, &frame(cam, &lights, &bodies)));
        let top = c[0].max(c[1]).max(c[2]);
        let seen: Vec<bool> = c.iter().map(|&v| v > 0.5 * top).collect();
        let want: Vec<bool> = marks[i].iter().map(|&v| v > 1.0).collect();
        assert_eq!(seen, want, "axe {i} : {c:?}");
    }
}

/// Un motif uni de réflectance relative 1 rend la luminance de la teinte unie de même albédo, sous deux étoiles.
#[test]
fn a_flat_pattern_is_as_bright_as_the_uniform_tint_under_two_stars() {
    let mut h = Harness::new([128, 128], None);
    let stars = [Emission::star(3500.0), Emission::star(9000.0)];
    let at = [
        DVec3::new(0.6, 0.0, 0.8) * 0.1 * ph::AU_M,
        DVec3::new(-0.6, 0.0, 0.8) * 3.0 * ph::AU_M,
    ];
    let lights = [
        LightSource::new(11, pos(at[0]), 0.3 * ph::SUN_RADIUS_M, &stars[0]),
        LightSource::new(12, pos(at[1]), 2.0 * ph::SUN_RADIUS_M, &stars[1]),
    ];
    let cam = camera(DVec3::Z * 3.0 * R, DVec3::ZERO, 0.8);
    let bodies = [planet(1, 0.25)];
    let uniform = luma(centre_hdr(&settle(&mut h, &frame(cam, &lights, &bodies))));
    h.graph
        .surface_hub()
        .stage(1, &faces_image(16, [[1.0; 3]; 6]))
        .expect("surface");
    let generated = luma(centre_hdr(&settle(&mut h, &frame(cam, &lights, &bodies))));
    let gap = (generated / uniform - 1.0).abs();
    println!(
        "teinte unie {uniform:.5}, motif uni {generated:.5} : écart {gap:.2e} (tolérance 1e-2)"
    );
    assert!(gap < 0.01, "{gap}");
    // Retirée, la surface rend la teinte unie au bit près.
    h.graph.surface_hub().remove(1);
    let back = luma(centre_hdr(&settle(&mut h, &frame(cam, &lights, &bodies))));
    assert_eq!(back.to_bits(), uniform.to_bits());
}

/// Mémoire vidéo épuisée (simulée : wgpu refuse toute ressource au-delà de 10 % du budget de son tas) : `stage` rend
/// une erreur, rien n'est transmis à la scène et aucune erreur GPU n'échappe.
#[test]
fn an_exhausted_video_memory_is_refused_by_stage() {
    validation::install();
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::VULKAN;
    desc.flags = wgpu::InstanceFlags::DEBUG | wgpu::InstanceFlags::VALIDATION;
    desc.memory_budget_thresholds.for_resource_creation = Some(10);
    let gpu = GpuContext::new(wgpu::Instance::new(desc), None).expect("adaptateur Vulkan requis");
    let hub = SurfaceHub::new(&gpu.device);
    let before = validation::snapshot();

    // Les surfaces préparées restent en attente : à 256 Mio de textures l'une, le seuil est vite atteint.
    let large = faces_image(2048, [[1.0; 3]; 6]);
    let error = (0..64)
        .find_map(|key| hub.stage(key, &large).err())
        .expect("allocation impossible");
    assert!(error.contains("mémoire vidéo"), "{error}");
    assert_eq!(validation::snapshot().errors, before.errors);
    assert_eq!(hub.resident_bytes(), 0);
}

/// Surface lourde (face de 2048, deux cubes) : mémoire et nombre d'images avant sa mise en service.
#[test]
#[ignore = "mesure de performance (GPU exclusif)"]
fn upload_and_frame_cost() {
    let mut h = Harness::new([1920, 1080], None);
    let hub = h.graph.surface_hub();
    let mut image = faces_image(2048, [[1.0; 3]; 6]);
    image.relief = image
        .albedo
        .iter()
        .map(|l| [128_u8, 128, 128, 255].repeat(l.len() / 4))
        .collect();
    let small = faces_image(128, [[1.0; 3]; 6]);
    let bodies = [planet(1, 0.25)];
    let lights = [LightSource::sun(pos(DVec3::new(0.5, 0.2, 0.84) * ph::AU_M))];
    let cam = camera(DVec3::Z * 2.2 * R, DVec3::ZERO, 1.0);
    let f = frame(cam, &lights, &bodies);
    let planets = pandora_render::frame_graph::PASS_NAMES
        .iter()
        .position(|p| *p == "planets")
        .expect("passe");
    let run = |h: &mut Harness, frames: usize| {
        let (mut cpu, mut gpu) = (Vec::new(), Vec::new());
        for _ in 0..frames {
            let report = h.submit_only(&f, 0.0);
            cpu.push(report.cpu_record_ms);
            gpu.extend(report.gpu_samples.iter().map(|s| s.pass_ms[planets]));
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
        cpu.sort_by(f64::total_cmp);
        gpu.sort_by(f64::total_cmp);
        (cpu, gpu)
    };
    let median = |v: &[f64]| v.get(v.len() / 2).copied().unwrap_or(f64::NAN);
    let max = |v: &[f64]| v.last().copied().unwrap_or(f64::NAN);
    run(&mut h, 30);
    let (cpu, gpu) = run(&mut h, 120);
    println!(
        "teinte unie : CPU méd {:.3} ms, GPU planets méd {:.3} ms",
        median(&cpu),
        median(&gpu)
    );
    hub.stage(1, &small).expect("surface");
    run(&mut h, 30);
    let (cpu, gpu) = run(&mut h, 120);
    println!(
        "surface 128 : CPU méd {:.3} ms, GPU planets méd {:.3} ms",
        median(&cpu),
        median(&gpu)
    );
    let begun = std::time::Instant::now();
    hub.stage(1, &image).expect("surface");
    println!(
        "préparation hors fil de rendu (2048, deux cubes) : {:?}, {:.0} Mio",
        begun.elapsed(),
        image.gpu_bytes() as f64 / 1_048_576.0
    );
    // Images pendant les copies. La passe `planets` porte les copies ; ses mesures arrivent avec quelques images de
    // retard, d'où la queue de 8 images.
    let mut frames = 0;
    let mut during = Vec::new();
    let mut during_gpu = Vec::new();
    let mut tail = 0;
    while tail < 8 && frames < 600 {
        if hub.resident_bytes() >= image.gpu_bytes() {
            tail += 1;
        }
        let report = h.submit_only(&f, 0.0);
        during.push(report.cpu_record_ms);
        during_gpu.extend(report.gpu_samples.iter().map(|s| s.pass_ms[planets]));
        frames += 1;
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    during.sort_by(f64::total_cmp);
    during_gpu.sort_by(f64::total_cmp);
    println!(
        "mise en service en {} images : CPU méd {:.3} ms, max {:.3} ms ; GPU planets méd {:.3} ms, max {:.3} ms",
        frames - tail,
        median(&during),
        max(&during),
        median(&during_gpu),
        max(&during_gpu)
    );
    let mut rest = Vec::new();
    for _ in 0..60 {
        let report = h.submit_only(&f, 0.0);
        rest.extend(report.gpu_samples.iter().map(|s| s.pass_ms[planets]));
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    rest.sort_by(f64::total_cmp);
    println!(
        "au repos, même cadence : GPU planets méd {:.3} ms, max {:.3} ms",
        median(&rest),
        max(&rest)
    );
    let (cpu, gpu) = run(&mut h, 120);
    println!(
        "surface 2048 : CPU méd {:.3} ms, max {:.3} ms, GPU planets méd {:.3} ms ; {:.0} Mio en service",
        median(&cpu),
        max(&cpu),
        median(&gpu),
        hub.resident_bytes() as f64 / 1_048_576.0
    );
}

struct Loaded {
    name: String,
    image: SurfaceImage,
    albedo: f32,
    radius_m: f64,
}

fn load(path: &std::path::Path) -> Loaded {
    let bytes = std::fs::read(path).expect("lecture");
    let word = |at: usize| <[u8; 4]>::try_from(&bytes[at..at + 4]).expect("4 octets");
    let face = u32::from_le_bytes(word(0));
    let has_relief = u32::from_le_bytes(word(4)) == 1;
    let [encoding_max, scale, peak, albedo] =
        [8, 12, 16, 20].map(|at| f32::from_le_bytes(word(at)));
    let radius_m = f64::from_le_bytes(bytes[24..32].try_into().expect("8 octets"));
    let mut at = 32;
    let mut levels = |count: u32| {
        (0..count)
            .map(|l| {
                let side = (face >> l) as usize;
                let len = side * side * 4 * 6;
                at += len;
                bytes[at - len..at].to_vec()
            })
            .collect::<Vec<_>>()
    };
    let albedo_maps = levels(face.ilog2() + 1);
    let relief = levels(if has_relief { face.ilog2() + 1 } else { 0 });
    Loaded {
        name: path
            .file_stem()
            .and_then(|n| n.to_str())
            .expect("nom")
            .to_owned(),
        image: SurfaceImage {
            face_size: face,
            albedo: albedo_maps,
            relief,
            encoding_max,
            reflectance_scale: scale,
            reflectance_peak: peak,
        },
        albedo,
        radius_m,
    }
}

fn write_png(dir: &std::path::Path, name: &str, image: &Rendered) {
    let file = std::fs::File::create(dir.join(format!("{name}.png"))).expect("fichier");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), image.size[0], image.size[1]);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .expect("en-tête")
        .write_image_data(&image.rgba)
        .expect("pixels");
}

/// Trois vues par planète : orbite (disque entier), orbite vue du pôle, proche à 0,1 rayon d'altitude.
#[test]
#[ignore = "captures de CA-198 ; PANDORA_E21_4_MAPS et PANDORA_E21_4_SHOTS"]
fn captures() {
    let maps = PathBuf::from(std::env::var_os("PANDORA_E21_4_MAPS").expect("PANDORA_E21_4_MAPS"));
    let out = PathBuf::from(std::env::var_os("PANDORA_E21_4_SHOTS").expect("PANDORA_E21_4_SHOTS"));
    std::fs::create_dir_all(&out).expect("dossier");
    let mut files: Vec<_> = std::fs::read_dir(&maps)
        .expect("dossier des cartes")
        .map(|e| e.expect("entrée").path())
        .filter(|p| p.extension().is_some_and(|e| e == "surf"))
        .collect();
    files.sort();
    assert!(!files.is_empty());
    for file in files {
        let surface = load(&file);
        let mut h = Harness::new([1280, 720], None);
        h.graph
            .surface_hub()
            .stage(1, &surface.image)
            .expect("surface");
        let mut body = planet(1, surface.albedo);
        body.radius_m = surface.radius_m;
        // Pôle incliné vers l'observateur : les bandes et les calottes se lisent.
        body.orientation = DQuat::from_rotation_x(0.35) * DQuat::from_rotation_z(0.15);
        let r = surface.radius_m;
        let bodies = [body];
        let lights = [LightSource::sun(pos(DVec3::new(0.62, 0.22, 0.75)
            .normalize()
            * ph::AU_M))];
        let orbit = camera(DVec3::Z * 3.3 * r, DVec3::ZERO, 0.72);
        let pole = camera(
            DVec3::new(0.25, 0.9, 0.36).normalize() * 3.3 * r,
            DVec3::ZERO,
            0.72,
        );
        // À 0,1 rayon d'altitude, près du terminateur pour que le relief porte, regard oblique vers l'avant.
        let eye = DVec3::new(0.05, 0.12, 0.99).normalize() * 1.1 * r;
        let ahead = DVec3::new(-0.20, 0.34, 0.92).normalize() * r;
        let near = CameraView::looking_along(pos(eye), ahead - eye, eye.normalize(), 1.0);
        for (view, cam) in [("orbite", orbit), ("pole", pole), ("proche", near)] {
            // De près, lumière rasante venue de l'avant gauche : éclairé par le bas de l'image, un creux se lit
            // comme une bosse.
            let low = [LightSource::sun(pos(DVec3::new(-0.88, -0.05, 0.43)
                .normalize()
                * ph::AU_M))];
            let lit = if view == "proche" { &low } else { &lights };
            let image = settle(&mut h, &frame(cam, lit, &bodies));
            write_png(&out, &format!("{}_{view}", surface.name), &image);
        }
    }
}
