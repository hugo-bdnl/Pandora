//! Lot 3y d'E1.2 : l'exposition automatique mesure aussi une grande surface faiblement éclairée (Miranda à 1,3 rayon, 19,5 ua :
//! gris neutre de la zone non cartographiée entre 1 et 10 cd/m²), au lieu de rester à la sensibilité maximale (écran blanc).
//!
//! - Les tests `shader_*` exécutent `exposure.wgsl` (le fichier du produit) sur un tampon HDR synthétique : surface uniforme de
//!   luminance et de couverture données, plus des « étoiles » isolées.
//! - Les tests `graph_*` passent par le graphe complet : ciel du vrai catalogue, face nuit de la Terre, Miranda avec sa texture.

#![allow(clippy::disallowed_methods)] // crate de rendu hors chemin déterministe (clippy.toml)

mod support;

use glam::DVec3;
use pandora_coords::UniversePos;
use pandora_render::frame::RenderFrame;
use pandora_render::photometry::{
    HDR_PRE_EXPOSURE as P, METER_CEILING_CD_M2, METER_FLOOR_CD_M2, MIDDLE_GREY, display_scale,
};
use support::pairs::{EARTH, MIRANDA, au};
use support::scene::{FOV, SIZE, catalogue_stars, sgr_a_direction};
use support::{Harness, camera, context, pos};

const EXPOSURE_WGSL: &str = include_str!("../shaders/tonemap/exposure.wgsl");
/// `LIT_LUM` du shader (cd/m²) : le test l'encadre (9,5 et 10,5) sans le lire dans le shader.
const LIT_LUM_CD_M2: f64 = 10.0;
/// `MIN_COVERAGE` du shader : part de l'image au-dessus de `LIT_LUM_CD_M2` à partir de laquelle la règle d'origine mesure.
const MIN_COVERAGE: f64 = 0.0005;
/// Écart toléré au gris moyen : une classe de l'histogramme (40 / 127 octaves) et la borne des hautes lumières.
const GREY_TOLERANCE_EV: f64 = 0.4;

// --- Mesure du shader sur un tampon synthétique --------------------------------------------------------------------------

struct Meter {
    gpu: pandora_render::device::GpuContext,
    layout: wgpu::BindGroupLayout,
    histogram: wgpu::ComputePipeline,
    resolve: wgpu::ComputePipeline,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    size: [u32; 2],
    bias_ev: f32,
    dt_s: f32,
    pre_exposure: f32,
    floor_lum: f32,
    ceil_lum: f32,
    middle_grey: f32,
    tau_s: f32,
    highlight_display: f32,
    highlight_tail: f32,
    ceil_bright_lum: f32,
}

#[derive(Debug, Clone, Copy)]
struct Readout {
    display_scale: f32,
    avg_lum: f32,
}

/// Un seul appareil GPU pour les tests du banc synthétique (une machine ne supporte pas bien une douzaine de contextes Vulkan
/// simultanés quand nextest lance tous les fichiers de tests en parallèle) ; les tests s'y succèdent.
fn meter() -> std::sync::MutexGuard<'static, Meter> {
    static METER: std::sync::OnceLock<std::sync::Mutex<Meter>> = std::sync::OnceLock::new();
    METER
        .get_or_init(|| std::sync::Mutex::new(Meter::new()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Meter {
    fn new() -> Self {
        let gpu = context();
        let d = &gpu.device;
        let c = wgpu::ShaderStages::COMPUTE;
        let buffer = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: c,
            ty: wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let storage = wgpu::BufferBindingType::Storage { read_only: false };
        let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("meter"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: c,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                buffer(1, storage),
                buffer(2, wgpu::BufferBindingType::Uniform),
                buffer(3, storage),
            ],
        });
        let module = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("meter"),
            source: wgpu::ShaderSource::Wgsl(EXPOSURE_WGSL.into()),
        });
        let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("meter"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |entry: &str| {
            d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&pl),
                module: &module,
                entry_point: Some(entry),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: None,
            })
        };
        Self {
            histogram: pipeline("histogram"),
            resolve: pipeline("resolve"),
            layout,
            gpu,
        }
    }

    /// Mesure une image de luminances (cd/m², gris) de taille `size`, sans compensation ni adaptation (saut immédiat).
    fn measure(&self, size: [u32; 2], luminance_cd_m2: &[f32]) -> Readout {
        assert_eq!(luminance_cd_m2.len(), (size[0] * size[1]) as usize);
        let d = &self.gpu.device;
        let texels: Vec<f32> = luminance_cd_m2
            .iter()
            .flat_map(|&l| {
                let v = l * P as f32;
                [v, v, v, 1.0]
            })
            .collect();
        let extent = wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        };
        let texture = d.create_texture(&wgpu::TextureDescriptor {
            label: Some("meter-hdr"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.gpu.queue.write_texture(
            texture.as_image_copy(),
            bytemuck::cast_slice(&texels),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size[0] * 16),
                rows_per_image: Some(size[1]),
            },
            extent,
        );
        let make = |label, bytes: u64, usage| {
            d.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: bytes,
                usage,
                mapped_at_creation: false,
            })
        };
        let hist = make("hist", 256 * 4, wgpu::BufferUsages::STORAGE);
        let state = make(
            "state",
            16,
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        );
        let uniform = make(
            "params",
            48,
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        );
        let staging = make(
            "staging",
            16,
            wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        );
        let params = Params {
            size,
            bias_ev: 0.0,
            dt_s: 0.0,
            pre_exposure: P as f32,
            floor_lum: METER_FLOOR_CD_M2 as f32,
            ceil_lum: METER_CEILING_CD_M2 as f32,
            middle_grey: MIDDLE_GREY as f32,
            tau_s: 0.4,
            highlight_display: pandora_render::photometry::HIGHLIGHT_DISPLAY as f32,
            highlight_tail: pandora_render::photometry::HIGHLIGHT_TAIL as f32,
            ceil_bright_lum: pandora_render::photometry::METER_CEILING_BRIGHT_CD_M2 as f32,
        };
        self.gpu
            .queue
            .write_buffer(&uniform, 0, bytemuck::bytes_of(&params));
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("meter"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: hist.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: state.as_entire_binding(),
                },
            ],
        });
        let mut enc = d.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        for (pipeline, groups) in [
            (
                &self.histogram,
                [size[0].div_ceil(32), size[1].div_ceil(32)],
            ),
            (&self.resolve, [1, 1]),
        ] {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: None,
                timestamp_writes: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.dispatch_workgroups(groups[0], groups[1], 1);
        }
        enc.copy_buffer_to_buffer(&state, 0, &staging, 0, 16);
        self.gpu.queue.submit([enc.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        staging.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.gpu
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("attente GPU");
        rx.recv().expect("canal").expect("mappage");
        let mapped = staging.slice(..).get_mapped_range().expect("plage");
        let f: &[f32] = bytemuck::cast_slice(&mapped);
        Readout {
            display_scale: f[0],
            avg_lum: f[1],
        }
    }
}

const METER_SIZE: [u32; 2] = [1920, 1080];

/// Image noire dont les `coverage` premières lignes (part de la hauteur) valent `l` cd/m².
fn surface(l: f64, coverage: f64) -> Vec<f32> {
    surface_in(METER_SIZE, l, coverage)
}

fn surface_in(size: [u32; 2], l: f64, coverage: f64) -> Vec<f32> {
    let rows = (coverage * f64::from(size[1])).round() as u32;
    (0..size[1])
        .flat_map(|y| std::iter::repeat_n(if y < rows { l as f32 } else { 0.0 }, size[0] as usize))
        .collect()
}

/// Image noire dont `n` échantillons du shader (pixels de coordonnées paires, en ordre de lecture) valent `l` cd/m².
fn patch(size: [u32; 2], l: f64, n: usize) -> Vec<f32> {
    let mut img = vec![0.0f32; (size[0] * size[1]) as usize];
    let per_row = size[0].div_ceil(2) as usize;
    for k in 0..n {
        let (x, y) = (2 * (k % per_row), 2 * (k / per_row));
        img[y * size[0] as usize + x] = l as f32;
    }
    img
}

/// Valeur d'affichage linéaire (avant la courbe) d'un pixel de luminance `l` cd/m².
fn shown(r: Readout, l: f64) -> f64 {
    l * P * f64::from(r.display_scale)
}

fn ev(x: f64) -> f64 {
    x.log2()
}

/// Sensibilité maximale de l'appareil : facteur d'affichage d'une scène sans surface éclairée notable.
fn floor_scale() -> f64 {
    display_scale(METER_FLOOR_CD_M2, 0.0)
}

fn assert_grey(r: Readout, l: f64, what: &str) {
    let off = ev(shown(r, l) / MIDDLE_GREY);
    assert!(
        off.abs() < GREY_TOLERANCE_EV,
        "{what} : {l} cd/m2 s'affiche à {:.4} (gris moyen {MIDDLE_GREY}), écart {off:+.2} EV",
        shown(r, l)
    );
}

#[test]
fn shader_uniform_surface_just_below_and_above_the_lit_threshold_shows_middle_grey() {
    let m = meter();
    for l in [LIT_LUM_CD_M2 * 0.95, LIT_LUM_CD_M2 * 1.05] {
        let r = m.measure(METER_SIZE, &surface(l, 1.0));
        eprintln!(
            "plein écran {l} cd/m2 : affichage {:.4}, mesure {:.3}",
            shown(r, l),
            r.avg_lum
        );
        assert_grey(r, l, "plein écran");
    }
}

const SWEEP_L_STEP_EV: f64 = 0.25;

/// Luminances de 0,01 à 100 cd/m² par quarts d'octave.
fn sweep() -> Vec<f64> {
    let n = ((100.0f64 / 0.01).log2() / SWEEP_L_STEP_EV).round() as usize;
    (0..=n)
        .map(|k| 0.01 * (k as f64 * SWEEP_L_STEP_EV).exp2())
        .collect()
}

#[test]
fn shader_exposure_follows_luminance_continuously_at_every_coverage() {
    let m = meter();
    for coverage in [1.0, 0.5, 0.1, 0.01] {
        let mut previous: Option<(f64, f64)> = None;
        let (mut worst_step, mut worst_display) = (0.0f64, 0.0f64);
        for l in sweep() {
            let r = m.measure(METER_SIZE, &surface(l, coverage));
            let scale_ev = ev(f64::from(r.display_scale));
            let display = shown(r, l);
            if let Some((l0, s0)) = previous {
                let step = (scale_ev - s0).abs();
                worst_step = worst_step.max(step);
                assert!(
                    step <= MAX_SCALE_STEP_EV,
                    "couverture {coverage} : saut d'exposition de {step:.2} EV entre {l0:.4} et {l:.4} cd/m2"
                );
            }
            previous = Some((l, scale_ev));
            // Au-dessus du plancher (la classe de l'histogramme la plus basse est comptée avec lui) et du bas de la rampe
            // (`MIN_SAMPLES` échantillons pondérés, ou moins dans une petite fenêtre : en deçà la surface est comptée comme
            // les étoiles, à la sensibilité maximale, par conception), la surface n'est jamais brûlée.
            let samples = f64::from((METER_SIZE[0] / 2) * (METER_SIZE[1] / 2));
            let weighted = coverage * samples * (l / LIT_LUM_CD_M2).min(1.0);
            let ramp_end = MIN_COVERAGE * samples;
            let ramp_start = (ramp_end / 16.0).max(MIN_SAMPLES).min(ramp_end / 2.0);
            if l >= 2.0 * METER_FLOOR_CD_M2 && weighted >= ramp_start {
                worst_display = worst_display.max(display);
                assert!(
                    display < MAX_SURFACE_DISPLAY,
                    "couverture {coverage} : {l:.4} cd/m2 s'affiche à {display:.3} (brûlé)"
                );
                // Pleinement mesurée (marge de 20 % sur le poids de la classe) : gris moyen.
                if weighted * 0.8 >= ramp_end {
                    assert_grey(r, l, &format!("couverture {coverage}"));
                }
            }
        }
        eprintln!(
            "couverture {coverage} : saut maximal {worst_step:.2} EV par quart d'octave, affichage maximal {worst_display:.3}"
        );
    }
}

/// Plus grand écart d'exposition (EV) entre deux luminances voisines (un quart d'octave) : une classe de l'histogramme
/// (0,31 EV) pour la moyenne, autant pour le centile des hautes lumières, et la rampe de poids.
const MAX_SCALE_STEP_EV: f64 = 1.0;
/// Valeur d'affichage linéaire maximale d'une surface au bas de la rampe (poids 0 : sensibilité maximale encore appliquée, par
/// exemple 1 % de l'image à 0,27 cd/m2 : 1,7). La courbe de tonemapping blanchit à 4,0 (`WHITE_POINT`) ; avant le correctif ces
/// surfaces s'affichaient jusqu'à 100 fois plus haut.
const MAX_SURFACE_DISPLAY: f64 = 2.5;

/// Le facteur est celui de la sensibilité maximale, à l'arrondi f32 de `exp2(log2(.))` du GPU près (pas de poids de mesure).
fn assert_floor(r: Readout) {
    let rel = f64::from(r.display_scale) / floor_scale() - 1.0;
    assert!(
        rel.abs() < 1e-6,
        "facteur {:.6e} au lieu de la sensibilité maximale {:.6e}",
        r.display_scale,
        floor_scale()
    );
}

#[test]
fn shader_sky_without_a_surface_keeps_the_maximum_sensitivity() {
    let m = meter();
    let size = SIZE;
    let mut img = vec![0.0f32; (size[0] * size[1]) as usize];
    // Étoiles d'un pixel (positions paires : le shader lit un pixel sur deux) : 80 faibles, 8 moyennes, 6 comme Sirius (~2 cd/m2) ;
    // le plan de la Galaxie du vrai catalogue (voir `graph_real_sky_...`) en compte au plus 1,7e-4 au-dessus du plancher.
    let mut put = |count: usize, l: f32, offset: usize| {
        for k in 0..count {
            let (x, y) = (2 * ((k * 37 + offset) % 900), 2 * ((k * 53 + offset) % 500));
            img[(y * size[0] as usize) + x] = l;
        }
    };
    put(80, 0.03, 1);
    put(8, 0.25, 2);
    put(6, 2.0, 3);
    let r = m.measure(size, &img);
    eprintln!(
        "ciel synthétique : facteur {:.6e}, attendu {:.6e}",
        r.display_scale,
        floor_scale()
    );
    assert_floor(r);
    assert_floor(m.measure(METER_SIZE, &surface(0.0, 0.0)));
}

#[test]
fn shader_a_previously_metered_surface_keeps_exactly_its_exposure() {
    // Règle d'origine vraie (au moins `MIN_COVERAGE` de l'image au-dessus de 10 cd/m2) : la mesure est celle d'avant (poids 1).
    // Valeurs de référence relevées sur le shader d'origine (HEAD) avec ce même banc : 0,5 % de l'image à 1000 cd/m2 etc.
    let m = meter();
    for (l, coverage) in [(20.0, 0.01), (100.0, 0.003), (1000.0, 1.0), (50.0, 0.5)] {
        let r = m.measure(METER_SIZE, &surface(l, coverage));
        // Pour une surface uniforme sur noir, la moyenne est celle de la classe de `l` et le centile aussi : le facteur est
        // 0,18 / (centre de la classe x P) borné par 1 / (borne haute x P).
        let step = 40.0f64 / 127.0;
        let class = ((l.log2() + 8.0) / step).floor();
        let centre = (-8.0 + (class + 0.5) * step).exp2();
        let top = (-8.0 + (class + 1.0) * step).exp2();
        let expected = (MIDDLE_GREY / (centre * P)).min(1.0 / (top * P));
        let got = f64::from(r.display_scale);
        assert!(
            (got / expected - 1.0).abs() < 1e-3,
            "{l} cd/m2 à {coverage} : facteur {got:.6e}, attendu {expected:.6e}"
        );
    }
}

// --- Graphe complet ------------------------------------------------------------------------------------------------------

fn assets() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

/// Graphe avec les textures du dépôt ; texture absente : message, et échec si `PANDORA_REQUIRE_TEXTURES` est défini.
fn harness_with(textures: &[&str]) -> Option<Harness> {
    let missing: Vec<_> = textures
        .iter()
        .filter(|t| !assets().join("textures").join(t).exists())
        .collect();
    if !missing.is_empty() {
        assert!(
            std::env::var_os("PANDORA_REQUIRE_TEXTURES").is_none(),
            "textures absentes et PANDORA_REQUIRE_TEXTURES défini : {missing:?}"
        );
        eprintln!("textures absentes ({missing:?}) : test ignoré");
        return None;
    }
    Some(Harness::new([960, 540], Some(&assets())))
}

fn frame<'a>(
    cam: pandora_render::CameraView,
    sun: DVec3,
    bodies: &'a [pandora_render::frame::BodyDraw],
) -> RenderFrame<'a> {
    RenderFrame {
        camera: cam,
        // Fuite bornée et assumée (outil de test) : la frame emprunte ses sources.
        lights: vec![pandora_render::LightSource::sun(pos(sun))].leak(),
        bodies,
        points: &[],
        markers: &[],
        radius_scale: 1.0,
        t_tdb_s: 0.0,
        light_time: None,
    }
}

fn luminance_cd_m2(c: [f32; 4]) -> f64 {
    f64::from(0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]) / P
}

/// Part de l'image au-dessus de `LIT_LUM` (règle d'origine du shader) et couverture pondérée par min(L / LIT_LUM, 1).
fn coverages(image: &support::Rendered) -> (f64, f64) {
    let n = image.hdr.len() as f64;
    let (mut lit, mut weighted) = (0.0, 0.0);
    for c in &image.hdr {
        let l = luminance_cd_m2(*c);
        if l >= METER_FLOOR_CD_M2 {
            weighted += (l / LIT_LUM_CD_M2).min(1.0);
        }
        if l > LIT_LUM_CD_M2 {
            lit += 1.0;
        }
    }
    (lit / n, weighted / n)
}

#[test]
fn graph_real_catalogue_sky_keeps_the_maximum_sensitivity() {
    let stars = catalogue_stars();
    let mut h = Harness::new(SIZE, None);
    h.graph.set_stars(&h.gpu, UniversePos::ORIGIN, &stars);
    let centre = sgr_a_direction();
    for (name, forward) in [("centre galactique", centre), ("anticentre", -centre)] {
        let cam = camera(DVec3::ZERO, forward * 1e12, FOV);
        let f = frame(cam, DVec3::X * au(1.0), &[]);
        let _ = h.render(&f);
        let image = h.render(&f);
        let (lit, weighted) = coverages(&image);
        let r = h.graph.exposure().read(&h.gpu).expect("exposition");
        eprintln!(
            "{name} : facteur {:.6e} (sensibilité maximale {:.6e}), couverture > 10 cd/m2 {lit:.2e}, pondérée {weighted:.2e} (début de rampe {:.2e})",
            r.display_scale,
            floor_scale(),
            MIN_COVERAGE / 16.0
        );
        assert_floor(Readout {
            display_scale: r.display_scale,
            avg_lum: r.avg_luminance_cd_m2,
        });
    }
}

/// La Terre vue de nuit, à 1,3 rayon (plein écran), le Soleil de l'autre côté : lumières nocturnes sur noir.
fn graph_earth_night_face_keeps_the_maximum_sensitivity_and_stays_dark(h: &mut Harness) {
    let from = DVec3::X * 1.3 * EARTH.radius_m;
    let cam = camera(from, DVec3::ZERO, 60f64.to_radians());
    let bodies = [EARTH.draw(1, DVec3::ZERO)];
    let f = frame(cam, -DVec3::X * au(1.0), &bodies);
    let _ = h.render(&f);
    let image = h.render(&f);
    let r = h.graph.exposure().read(&h.gpu).expect("exposition");
    let (lit, weighted) = coverages(&image);
    let n = image.rgba.len() / 4;
    let mut grey = image
        .rgba
        .chunks(4)
        .map(|p| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]))
        .collect::<Vec<_>>();
    grey.sort_unstable();
    let (median, p99, max) = (grey[n / 2] / 3, grey[n * 99 / 100] / 3, grey[n - 1] / 3);
    eprintln!(
        "Terre de nuit : facteur {:.6e} (maximale {:.6e}), couverture {lit:.2e} / pondérée {weighted:.2e}, valeurs finales médiane {median}, p99 {p99}, max {max}",
        r.display_scale,
        floor_scale()
    );
    assert_floor(Readout {
        display_scale: r.display_scale,
        avg_lum: r.avg_luminance_cd_m2,
    });
    assert!(median < 40, "face nuit grise : médiane {median}");
    assert!(max > 100, "lumières nocturnes absentes : max {max}");
}

/// Scènes de la Terre et de Miranda sur un seul graphe (un seul contexte Vulkan, voir `meter`).
#[test]
fn graph_dim_and_dark_surfaces_are_exposed_correctly() {
    let Some(mut h) = harness_with(&["earth.ktx2", "earth_night.ktx2", "miranda.ktx2"]) else {
        return;
    };
    graph_earth_night_face_keeps_the_maximum_sensitivity_and_stays_dark(&mut h);
    graph_miranda_unmapped_surface_at_1_3_and_1_5_radii_is_not_white(&mut h);
    graph_miranda_exposure_changes_smoothly_when_approaching(&mut h);
}

/// Miranda à 1,3 rayon reste corrigée à toutes les tailles de fenêtre.
#[test]
fn graph_miranda_is_not_white_in_every_window() {
    if harness_with(&["miranda.ktx2"]).is_none() {
        return;
    }
    for size in WINDOWS {
        let mut h = Harness::new(size, Some(&assets()));
        let (bodies, sun, cam) = miranda_view(1.3, 75.0, 40.0);
        let f = frame(cam, sun, &bodies);
        let _ = h.render(&f);
        let image = h.render(&f);
        let r = h.graph.exposure().read(&h.gpu).expect("exposition");
        let mean = image.rgba.chunks(4).map(|p| f64::from(p[1])).sum::<f64>()
            / (image.rgba.len() / 4) as f64;
        eprintln!(
            "Miranda {size:?} : facteur {:.4e}, moyenne du vert {mean:.1}",
            r.display_scale
        );
        assert!(
            mean > 40.0 && mean < 200.0,
            "{size:?} : image blanche ou noire, moyenne {mean:.1}"
        );
    }
}

/// Miranda à 19,5 ua, au-dessus de sa zone non cartographiée (gris neutre) : latitude `lat_deg`, `az_deg` degrés du Soleil en longitude.
fn miranda_view(
    radii: f64,
    lat_deg: f64,
    az_deg: f64,
) -> (
    Vec<pandora_render::frame::BodyDraw>,
    DVec3,
    pandora_render::CameraView,
) {
    let (lat, az) = (lat_deg.to_radians(), az_deg.to_radians());
    let from = DVec3::new(lat.cos() * az.cos(), lat.sin(), lat.cos() * az.sin())
        * radii
        * MIRANDA.radius_m;
    (
        vec![MIRANDA.draw(1, DVec3::ZERO)],
        DVec3::X * au(19.5),
        camera(from, DVec3::ZERO, 60f64.to_radians()),
    )
}

fn graph_miranda_unmapped_surface_at_1_3_and_1_5_radii_is_not_white(h: &mut Harness) {
    // Deux poses où la règle d'origine ne mesure pas (moins de 0,05 % de l'image au-dessus de 10 cd/m2).
    for (radii, lat_deg, az_deg) in [(1.3, 75.0, 40.0), (1.5, 85.0, 10.0)] {
        let (bodies, sun, cam) = miranda_view(radii, lat_deg, az_deg);
        let f = frame(cam, sun, &bodies);
        let _ = h.render(&f);
        let image = h.render(&f);
        let r = h.graph.exposure().read(&h.gpu).expect("exposition");
        let (lit, weighted) = coverages(&image);
        let centre = image.rgba_at(480, 270);
        let mean: f64 = image
            .rgba
            .chunks(4)
            .map(|p| f64::from(p[0]) + f64::from(p[1]) + f64::from(p[2]))
            .sum::<f64>()
            / (3.0 * (image.rgba.len() / 4) as f64);
        eprintln!(
            "Miranda {radii} rayon : facteur {:.4e}, mesure {:.3} cd/m2, > 10 cd/m2 {lit:.2e} (règle d'origine : {MIN_COVERAGE:.1e}), pondérée {weighted:.2e}, centre {centre:?}, moyenne {mean:.1}",
            r.display_scale, r.avg_luminance_cd_m2
        );
        assert!(
            lit < MIN_COVERAGE,
            "scène hors cas : la règle d'origine mesurerait ({lit:.2e})"
        );
        assert!(
            weighted > 0.1,
            "surface étendue attendue : couverture pondérée {weighted:.2e}"
        );
        assert!(
            mean > 40.0 && mean < 200.0,
            "image blanche ou noire : moyenne {mean:.1}"
        );
        assert!(centre[0] < 250, "pixel central blanc : {centre:?}");
    }
}

fn graph_miranda_exposure_changes_smoothly_when_approaching(h: &mut Harness) {
    let mut previous: Option<(f64, f64)> = None;
    let mut worst = 0.0f64;
    let mut radii = 6.0f64;
    while radii >= 1.299 {
        let (bodies, sun, cam) = miranda_view(radii, 75.0, 40.0);
        let f = frame(cam, sun, &bodies);
        let _ = h.render(&f);
        let image = h.render(&f);
        let r = h.graph.exposure().read(&h.gpu).expect("exposition");
        let scale_ev = ev(f64::from(r.display_scale));
        let mean: f64 = image.rgba.chunks(4).map(|p| f64::from(p[1])).sum::<f64>()
            / (image.rgba.len() / 4) as f64;
        eprintln!(
            "{radii:.3} rayons : facteur {:.4e} ({scale_ev:.2} EV), moyenne du vert {mean:.1}",
            r.display_scale
        );
        if let Some((r0, s0)) = previous {
            let step = (scale_ev - s0).abs();
            worst = worst.max(step);
            assert!(
                step <= MAX_APPROACH_STEP_EV,
                "saut de {step:.2} EV entre {r0:.3} et {radii:.3} rayons"
            );
        }
        previous = Some((radii, scale_ev));
        radii /= 1.04;
    }
    eprintln!("saut maximal : {worst:.2} EV par pas de 4 % de distance");
}

/// Un pas de 4 % de distance change la luminance de 8 % (0,11 EV) et le disque de quelques pour cent : l'exposition ne doit
/// pas varier de plus de ~ une classe d'histogramme (0,31 EV) et la rampe.
const MAX_APPROACH_STEP_EV: f64 = 0.75;

/// Coût GPU de la passe `tonemap` (exposition, bloom, courbe ; médiane, ms), 1080p : Miranda à 1,3 rayon. `PANDORA_E12_3Y_COST_S` :
/// secondes de mesure (défaut 6). `cargo nextest run -p pandora-render --locked --run-ignored only --no-capture e12_3y_cost`
#[test]
#[ignore = "mesure de performance (GPU exclusif)"]
fn e12_3y_cost() {
    use pandora_render::frame_graph::PASS_NAMES;
    let seconds: f64 = std::env::var("PANDORA_E12_3Y_COST_S")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(6.0);
    let index = PASS_NAMES
        .iter()
        .position(|n| *n == "tonemap")
        .expect("passe tonemap");
    let mut h = Harness::new(SIZE, Some(&assets()));
    let (bodies, sun, cam) = miranda_view(1.3, 75.0, 40.0);
    let mut samples = std::collections::HashMap::new();
    let started = std::time::Instant::now();
    while started.elapsed().as_secs_f64() < seconds {
        let f = frame(cam, sun, &bodies);
        for s in h
            .submit_only(&f, started.elapsed().as_secs_f64())
            .gpu_samples
        {
            samples.insert(s.frame, s.pass_ms[index]);
        }
    }
    for s in h.graph.drain_gpu_samples(&h.gpu) {
        samples.insert(s.frame, s.pass_ms[index]);
    }
    let mut v: Vec<f64> = samples.values().copied().collect();
    v.sort_by(f64::total_cmp);
    let at = |p: f64| v[((v.len() - 1) as f64 * p).round() as usize];
    println!(
        "tonemap GPU, Miranda 1,3 rayon : médiane {:.4} ms, p5 {:.4}, p95 {:.4} ({} images)",
        at(0.5),
        at(0.05),
        at(0.95),
        v.len()
    );
}

// --- Soleil ponctuel (D38 : le ciel seul garde la sensibilité maximale) ----------------------------------------------------

/// Luminance au-delà de laquelle un pixel est un émetteur, écarté de la mesure (`EMITTER_LUM` du shader).
const EMITTER_CD_M2: f64 = 262_144.0;

/// Échantillons (un pixel sur deux, comme le shader) pondérés par min(L / 10, 1), de `METER_FLOOR` à `EMITTER_CD_M2`.
fn weighted_samples(image: &support::Rendered) -> f64 {
    let mut total = 0.0;
    for y in (0..image.size[1]).step_by(2) {
        for x in (0..image.size[0]).step_by(2) {
            let l = luminance_cd_m2(image.hdr_at(x, y));
            if (METER_FLOOR_CD_M2..EMITTER_CD_M2).contains(&l) {
                total += (l / LIT_LUM_CD_M2).min(1.0);
            }
        }
    }
    total
}

/// Soleil à `distance_m` (+X), caméra visant le Soleil décalé de `offset_px` pixels (sous-pixel), fenêtre déjà dans `h`.
fn render_point_sun(
    h: &mut Harness,
    distance_m: f64,
    offset_px: [f64; 2],
    radius_scale: f64,
) -> support::Rendered {
    let pixel_m = distance_m * 2.0 * (FOV / 2.0).tan() / f64::from(h.size[1]);
    let target = DVec3::new(0.0, offset_px[0] * pixel_m, offset_px[1] * pixel_m);
    let bodies = [pandora_render::frame::BodyDraw {
        key: 1,
        position: UniversePos::ORIGIN,
        radius_m: pandora_render::photometry::SUN_RADIUS_M,
        orientation: glam::DQuat::IDENTITY,
        material: pandora_render::frame::MaterialKey("sun".to_owned()),
        shape: None,
        emission: Some(pandora_render::Emission::sun()),
        tint: None,
    }];
    let mut f = frame(
        camera(DVec3::new(distance_m, 0.0, 0.0), target, FOV),
        DVec3::ZERO,
        &bodies,
    );
    f.radius_scale = radius_scale;
    let _ = h.render(&f);
    h.render(&f)
}

const WINDOWS: [[u32; 2]; 6] = [
    [640, 480],
    [960, 540],
    [1280, 720],
    [1536, 864],
    [1920, 1080],
    [3840, 2160],
];

const POINT_SUN_PX: [f64; 3] = [1.99, 1.0, 0.3];
const POINT_SUN_SCALES: [f64; 2] = [1.0, 5.0];
/// `MIN_SAMPLES` du shader : plancher absolu (échantillons pondérés) du bas de la rampe.
const MIN_SAMPLES: f64 = 48.0;

/// Soleil ponctuel seul dans le ciel, avec et sans catalogue, dans six fenêtres, à plusieurs décalages sous-pixel et en mode
/// agrandi : l'anneau de ses ailes (10 à 2^18 cd/m2) ne fait jamais mesurer ; l'exposition reste la sensibilité maximale.
#[test]
fn graph_point_sun_keeps_the_maximum_sensitivity_in_every_window() {
    let stars = catalogue_stars();
    let mut report = Vec::new();
    for size in WINDOWS {
        let mut h = Harness::new(size, None);
        let mut ring_max = 0.0f64;
        for catalogue in [false, true] {
            h.graph.set_stars(
                &h.gpu,
                UniversePos::ORIGIN,
                if catalogue { &stars } else { &[] },
            );
            for scale in POINT_SUN_SCALES {
                for px in POINT_SUN_PX {
                    let tan_alpha = px / scale * (FOV * 0.5).tan() / f64::from(size[1]);
                    let d = pandora_render::photometry::SUN_RADIUS_M
                        * (1.0 + tan_alpha * tan_alpha).sqrt()
                        / tan_alpha;
                    for off in [[0.0, 0.0], [0.5, 0.5], [0.37, 0.11]] {
                        let image = render_point_sun(&mut h, d, off, scale);
                        ring_max = ring_max.max(weighted_samples(&image));
                        let r = h.graph.exposure().read(&h.gpu).expect("exposition");
                        assert_floor(Readout {
                            display_scale: r.display_scale,
                            avg_lum: r.avg_luminance_cd_m2,
                        });
                    }
                }
            }
        }
        // Marge : le plancher absolu vaut au moins 3 fois l'anneau mesuré (hors très petites fenêtres où il cède à la rampe).
        let samples = f64::from((size[0] / 2) * (size[1] / 2));
        let start = (0.0005 * samples / 16.0)
            .max(MIN_SAMPLES)
            .min(0.0005 * samples / 2.0);
        report.push(format!(
            "{size:?} : anneau {ring_max:.1}, bas de rampe {start:.1}"
        ));
        assert!(
            ring_max * 1.5 < start,
            "{size:?} : anneau {ring_max:.1} trop près du bas de rampe {start:.1}"
        );
    }
    eprintln!("Soleil ponctuel : {report:#?}");
}

#[test]
fn shader_dim_surfaces_stay_exposed_in_every_window() {
    let m = meter();
    for size in WINDOWS {
        for (l, coverage) in [(0.5, 1.0), (3.0, 1.0), (9.5, 1.0), (3.0, 0.1), (9.5, 0.1)] {
            let r = m.measure(size, &surface_in(size, l, coverage));
            assert_grey(r, l, &format!("{size:?}, couverture {coverage}"));
        }
    }
}

/// Rampe là où elle est la plus raide : de 1e-5 à 1e-3 de l'image (1080p), pour 1, 10 et 2 500 cd/m2.
#[test]
fn shader_ramp_decreases_without_a_jump_and_reaches_the_pure_measure() {
    let m = meter();
    let size = SIZE;
    let samples = f64::from((size[0] / 2) * (size[1] / 2));
    let ramp_end = MIN_COVERAGE * samples;
    let ramp_start = (ramp_end / 16.0).max(MIN_SAMPLES).min(ramp_end / 2.0);
    for l in [1.0, 10.0, 2500.0] {
        let weight = (l / LIT_LUM_CD_M2).min(1.0);
        // Pas d'un huitième d'octave de couverture, de 1e-5 à 1e-3 (et jusqu'à la mesure pure, pour la luminance qui l'atteint).
        let mut previous: Option<f64> = None;
        let floor_ev = ev(floor_scale());
        let mut c = 1e-5f64;
        let mut first = None;
        while c <= 1e-3 * 1.0001 {
            let n = (c * samples).round() as usize;
            let r = m.measure(size, &patch(size, l, n));
            let scale_ev = ev(f64::from(r.display_scale));
            first.get_or_insert(scale_ev);
            if let Some(p) = previous {
                assert!(
                    scale_ev <= p + 0.02,
                    "L {l} : l'exposition remonte à la couverture {c:.2e}"
                );
                // La pente maximale : le lissage (3/2) du gap total étalé sur la rampe, plus une classe d'histogramme.
                let gap = floor_ev - ev(display_scale(l, 0.0));
                let octaves = (ramp_end / ramp_start).log2();
                let bound = 1.5 * gap.abs() * 0.125 / octaves + 0.35;
                assert!(
                    (p - scale_ev) <= bound,
                    "L {l} : saut de {:.2} EV (borne {bound:.2}) à la couverture {c:.2e}",
                    p - scale_ev
                );
            }
            previous = Some(scale_ev);
            c *= 2f64.powf(0.125);
        }
        // Sous le bas de la rampe : sensibilité maximale ; à `ramp_end` échantillons pondérés : la mesure pure.
        assert!(
            (first.unwrap() - floor_ev).abs() < 1e-3,
            "L {l} : pas de sensibilité maximale sous la rampe"
        );
        // Le poids d'un pixel est celui du centre de sa classe d'histogramme (jusqu'à 0,16 octave sous L) : marge de 30 %.
        let n_end = (1.3 * ramp_end / weight).ceil() as usize;
        let pure = m.measure(size, &patch(size, l, n_end));
        let more = m.measure(size, &patch(size, l, n_end * 3));
        let rel = f64::from(pure.display_scale) / f64::from(more.display_scale) - 1.0;
        assert!(
            rel.abs() < 1e-5,
            "L {l} : la mesure n'est pas pure à la fin de la rampe ({rel:+.2e})"
        );
        eprintln!(
            "L {l} : rampe de {ramp_start:.0} à {ramp_end:.0} échantillons pondérés, facteur final {:.4e}",
            pure.display_scale
        );
    }
}
