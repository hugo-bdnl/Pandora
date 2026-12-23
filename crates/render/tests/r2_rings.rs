//! Anneaux de Saturne du lot R2 : couche classique à diffusion simple ([cuzzi-filacchione-marouf-2018] éq. 3.5 et 3.6),
//! paramètres ajustés sur [salo-french-2010] Table 5. Mesure du tampon HDR du graphe complet : I/F = luminance /
//! (éclairement x pré-exposition / pi), anneaux C, B et A, comparé (1) à la formule en f64 (le shader calcule la formule) et
//! (2) aux I/F mesurés de la Table 5 dans les résidus annoncés (rendu-photometrie.md § 2.2). TOL-47 : rendu contre formule (bande uniforme) ; TOL-46 : Table 5 avec la bande livrée.

#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests construisent des poses et des mesures

mod support;

use glam::{DQuat, DVec3};
use pandora_coords::CameraView;
use pandora_render::frame::{BodyDraw, MaterialKey, RenderFrame};
use pandora_render::photometry as ph;
use pandora_render::planet::texture::{TextureImage, rgba8_with_mips};
use pandora_render::rings::{SATURN_RINGS, ring_i_over_f, ring_opacity};
use support::{Harness, pos};

const SIZE: [u32; 2] = [512, 512];
const SATURN_R_M: f64 = 60_268_000.0;
const STRIP_W: u32 = 4096;

fn srgb_encode(l: f64) -> u8 {
    let v = if l <= 0.003_130_8 {
        l * 12.92
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    };
    (v * 255.0).round().clamp(0.0, 255.0) as u8
}

fn srgb_decode(b: u8) -> f64 {
    let c = f64::from(b) / 255.0;
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Bande dont chaque zone est uniforme : luminance = `mean_luma`, alpha = `mean_alpha` de la zone (donc ϖP et τ effectifs
/// = ceux de la zone, à la quantification 8 bits près). Retourne aussi les valeurs réellement stockées par zone.
fn strip() -> (TextureImage, [(f64, f64); 4]) {
    let mut stored = [(0.0, 0.0); 4];
    let mut zone_bytes = [(0u8, 0u8); 4];
    for (i, layer) in SATURN_RINGS.layers.iter().enumerate() {
        let y = srgb_encode(f64::from(layer.mean_luma));
        let a = (f64::from(layer.mean_alpha) * 255.0).round() as u8;
        zone_bytes[i] = (y, a);
        stored[i] = (srgb_decode(y), f64::from(a) / 255.0);
    }
    let mut pixels = Vec::new();
    for _row in 0..2 {
        for x in 0..STRIP_W {
            let u = (f64::from(x) + 0.5) / f64::from(STRIP_W);
            let zone = SATURN_RINGS
                .layers
                .iter()
                .position(|l| u < f64::from(l.u_max))
                .unwrap_or(3);
            let (y, a) = zone_bytes[zone];
            pixels.extend_from_slice(&[y, y, y, a]);
        }
    }
    (
        rgba8_with_mips(STRIP_W, 2, &pixels, true).expect("bande"),
        stored,
    )
}

/// Rend les anneaux vus sous l'élévation `b_deg` (Soleil et caméra à la même élévation, phase `alpha_deg`) ; retourne
/// l'I/F (luminance de pixel / (E P / pi)) au centre de la zone `zone` et μ0 = μ. `sun_below` : Soleil sous le plan.
fn measure(
    h: &mut Harness,
    b_deg: f64,
    alpha_deg: f64,
    zone: usize,
    sun_below: bool,
) -> (f64, f64) {
    let layers = &SATURN_RINGS.layers;
    let lo = if zone == 0 {
        0.0
    } else {
        f64::from(layers[zone - 1].u_max)
    };
    let u = 0.5 * (lo + f64::from(layers[zone].u_max));
    let r = SATURN_RINGS.inner_m + u * (SATURN_RINGS.outer_m - SATURN_RINGS.inner_m);
    measure_radius(h, b_deg, alpha_deg, r, sun_below)
}

/// Comme `measure`, au rayon `r` (m) dans le plan des anneaux.
fn measure_radius(
    h: &mut Harness,
    b_deg: f64,
    alpha_deg: f64,
    r: f64,
    sun_below: bool,
) -> (f64, f64) {
    let b = b_deg.to_radians();
    let cos_phi = (alpha_deg.to_radians().cos() - b.sin() * b.sin()) / (b.cos() * b.cos());
    let phi = cos_phi.acos();
    let sun_dir = DVec3::new(b.cos(), if sun_below { -b.sin() } else { b.sin() }, 0.0);
    let cam_dir = DVec3::new(b.cos() * phi.cos(), b.sin(), b.cos() * phi.sin());
    // Caméra lointaine (rayons quasi parallèles) : μ = μ0 = sin B à l'ordre 2 près en r / D (0,02 %).
    let distance = 4.0e9;
    let sun_distance = 9.5 * ph::AU_M;
    let eye = cam_dir * distance;
    let side = DVec3::new(-phi.sin(), 0.0, phi.cos());
    let target = side * r;
    let cam = CameraView::looking_along(pos(eye), -cam_dir, DVec3::Y, 0.1);
    let body = BodyDraw {
        key: 1,
        position: pos(DVec3::ZERO),
        radius_m: SATURN_R_M,
        orientation: DQuat::IDENTITY,
        material: MaterialKey("saturn".to_owned()),
        shape: None,
        emission: None,
        tint: None,
    };
    let bodies = [body];
    let frame = RenderFrame {
        camera: cam,
        lights: &[pandora_render::LightSource::sun(
            pos(sun_dir * sun_distance),
        )],
        bodies: &bodies,
        points: &[],
        markers: &[],
        radius_scale: 1.0,
        t_tdb_s: 0.0,
        light_time: None,
    };
    let image = h.render(&frame);
    let p =
        pandora_render::markers::project_to_px(&cam, pos(target), SIZE).expect("devant la caméra");
    let px = image.hdr_at(p[0].floor() as u32, p[1].floor() as u32);
    let y = 0.2126 * f64::from(px[0]) + 0.7152 * f64::from(px[1]) + 0.0722 * f64::from(px[2]);
    (y / ph::lambert_hdr_scale(sun_distance), b.sin())
}

fn harness() -> (Harness, [(f64, f64); 4]) {
    let mut h = Harness::new(SIZE, None);
    let (image, stored) = strip();
    let albedo = rgba8_with_mips(2, 1, &[120, 120, 120, 255, 120, 120, 120, 255], true).unwrap();
    h.graph.register_material(
        &h.gpu,
        "saturn",
        Some(&albedo),
        Some((SATURN_RINGS, &image)),
    );
    (h, stored)
}

/// Zones de la table (C, B, A) -> indice de couche (C 0, B 1, A 3).
const ZONES: [(&str, usize); 3] = [("C", 0), ("B", 1), ("A", 3)];

/// ϖP et τ effectifs d'une zone avec la bande quantifiée.
fn effective(zone: usize, stored: &[(f64, f64); 4]) -> (f64, f64) {
    let l = SATURN_RINGS.layers[zone];
    (
        f64::from(l.varpi_p) * stored[zone].0 / f64::from(l.mean_luma),
        f64::from(l.tau) * stored[zone].1 / f64::from(l.mean_alpha),
    )
}

#[test]
fn the_rendered_ring_if_matches_the_single_scattering_formula_on_both_faces() {
    let (mut h, stored) = harness();
    let mut worst = 0.0f64;
    for (name, zone) in ZONES {
        let (varpi, tau) = effective(zone, &stored);
        for (b_deg, below) in [
            (3.58, false),
            (3.58, true),
            (10.2, false),
            (26.1, false),
            (26.1, true),
        ] {
            let (got, mu) = measure(&mut h, b_deg, 6.0, zone, below);
            let want = ring_i_over_f(varpi, tau, mu, mu, !below);
            if want < 1.0e-6 {
                // Anneau opaque vu par sa face non éclairée : rien ne traverse.
                assert!(got < 1.0e-4, "{name} {b_deg}° : {got}");
                continue;
            }
            let err = got / want - 1.0;
            worst = worst.max(err.abs());
            let face = if below {
                "non éclairée"
            } else {
                "éclairée"
            };
            eprintln!(
                "{name} B={b_deg:>5}° {face:<12} : I/F rendu {got:.5}, formule {want:.5} ({:+.2} %)",
                err * 100.0
            );
            assert!(
                err.abs() < 0.01, // TOL-47
                "{name} {b_deg}° {below} : {:+.2} %",
                err * 100.0
            );
        }
    }
    eprintln!("écart maximal rendu / formule : {:.2} %", worst * 100.0);
}

/// Bord extérieur de l'anneau A (NSSDC, *Saturnian Rings Fact Sheet*,
/// https://nssdc.gsfc.nasa.gov/planetary/factsheet/satringfact.html) : 136 780 km. La bande de texture garde au-delà un
/// alpha faible à couleur bleue résiduelle, que la normalisation de l'anneau A amplifiait en un liseré bleu.
#[test]
fn nothing_is_drawn_beyond_the_outer_edge_of_ring_a() {
    let (mut h, _) = harness();
    let (inside, _) = measure_radius(&mut h, 26.1, 6.0, 135_500.0e3, false);
    assert!(inside > 0.01, "anneau A absent à 135 500 km : {inside}");
    for r_km in [137_200.0, 138_500.0, 140_500.0] {
        let (got, _) = measure_radius(&mut h, 26.1, 6.0, r_km * 1.0e3, false);
        eprintln!("I/F à {r_km} km : {got:.3e} (à 135 500 km : {inside:.3e})");
        assert!(got < 1.0e-6, "anneau dessiné à {r_km} km : I/F {got:.3e}");
    }
}

/// I/F moyen (moyenne simple sur les pixels) des régions C, B, A de la Table 5 avec la BANDE LIVRÉE (KTX2 du produit,
/// chargée par le graphe depuis `assets/`), Soleil et caméra à l'élévation `b_deg`, α = 6°. Une image par région, la caméra
/// (lointaine, champ étroit de 16 Mm de large) visant le milieu de la région sur le côté de l'anneau : environ 1,4 texel de
/// la bande par pixel, donc sans filtrage de mip qui moyennerait l'alpha et la luminance avant la loi non linéaire.
fn region_mean(h: &mut Harness, b_deg: f64, (lo, hi): (f64, f64)) -> f64 {
    let b = b_deg.to_radians();
    let phi = ((6f64.to_radians().cos() - b.sin() * b.sin()) / (b.cos() * b.cos())).acos();
    let sun_dir = DVec3::new(b.cos(), b.sin(), 0.0);
    let cam_dir = DVec3::new(b.cos() * phi.cos(), b.sin(), b.cos() * phi.sin());
    let eye = cam_dir * 4.0e9;
    let side = DVec3::new(-phi.sin(), 0.0, phi.cos());
    let target = side * (0.5 * (lo + hi));
    let fov = 16.0e6 / 4.0e9;
    let cam = CameraView::looking_along(pos(eye), target - eye, DVec3::Y, fov);
    let sun_distance = 9.5 * ph::AU_M;
    let bodies = [BodyDraw {
        key: 1,
        position: pos(DVec3::ZERO),
        radius_m: SATURN_R_M,
        orientation: DQuat::IDENTITY,
        material: MaterialKey("saturn".to_owned()),
        shape: None,
        emission: None,
        tint: None,
    }];
    let frame = RenderFrame {
        camera: cam,
        lights: &[pandora_render::LightSource::sun(
            pos(sun_dir * sun_distance),
        )],
        bodies: &bodies,
        points: &[],
        markers: &[],
        radius_scale: 1.0,
        t_tdb_s: 0.0,
        light_time: None,
    };
    let image = h.render(&frame);
    let [w, hgt] = h.size;
    let tan = (fov * 0.5).tan();
    let scale = ph::lambert_hdr_scale(sun_distance);
    let (mut sum, mut count) = (0.0f64, 0u32);
    for y in 0..hgt {
        for x in 0..w {
            let nx = (2.0 * (f64::from(x) + 0.5) / f64::from(w) - 1.0) * tan;
            let ny = (1.0 - 2.0 * (f64::from(y) + 0.5) / f64::from(hgt)) * tan;
            let dir = (cam.orientation * DVec3::new(nx, ny, -1.0)).normalize();
            let t = -eye.y / dir.y;
            let hit = eye + dir * t;
            let r = hit.x.hypot(hit.z);
            if r >= lo && r < hi {
                let p = image.hdr_at(x, y);
                sum += (0.2126 * f64::from(p[0])
                    + 0.7152 * f64::from(p[1])
                    + 0.0722 * f64::from(p[2]))
                    / scale;
                count += 1;
            }
        }
    }
    assert!(count > 200, "région sous-échantillonnée : {count} pixels");
    sum / f64::from(count)
}

fn region_means(h: &mut Harness, b_deg: f64) -> [f64; 3] {
    [(78.0e6, 83.0e6), (100.0e6, 107.0e6), (127.0e6, 129.0e6)].map(|r| region_mean(h, b_deg, r))
}

#[test]
fn the_rendered_rings_with_the_delivered_strip_reproduce_salo_french_2010_table_5_tol_46() {
    // TOL-46 : bande livrée, six élévations de la Table 5 ([salo-french-2010], F555W, α = 6°, μ = μ0 = sin B_eff). Seuils :
    // C <= 3 %, A <= 3 %, B <= 23 % et <= 3 % à B_eff = 4,5°. Aucune marge ajoutée (elle est dans le seuil).
    if !delivered_strip_present() {
        return;
    }
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let table = [
        (26.1, [0.0412, 0.4696, 0.2924]),
        (23.6, [0.0437, 0.4650, 0.2970]),
        (20.1, [0.0480, 0.4580, 0.3072]),
        (15.4, [0.0580, 0.4477, 0.3182]),
        (10.2, [0.0765, 0.4294, 0.3342]),
        (4.5, [0.1088, 0.3665, 0.3387]),
    ];
    let mut h = Harness::new([1024, 1024], Some(&assets));
    let mut worst = [0.0f64; 3];
    let mut b_at_4_5 = 0.0f64;
    for (b_deg, measured) in table {
        let got = region_means(&mut h, b_deg);
        let errs = [0, 1, 2].map(|i| got[i] / measured[i] - 1.0);
        eprintln!(
            "B_eff {b_deg:>4}° : C {:.4} ({:+.1} %), B {:.4} ({:+.1} %), A {:.4} ({:+.1} %)",
            got[0],
            errs[0] * 100.0,
            got[1],
            errs[1] * 100.0,
            got[2],
            errs[2] * 100.0
        );
        for i in 0..3 {
            worst[i] = worst[i].max(errs[i].abs());
        }
        if b_deg == 4.5 {
            b_at_4_5 = errs[1].abs();
        }
    }
    eprintln!(
        "résidus maximaux : C {:.1} %, B {:.1} % (4,5° : {:.1} %), A {:.1} %",
        worst[0] * 100.0,
        worst[1] * 100.0,
        b_at_4_5 * 100.0,
        worst[2] * 100.0
    );
    assert!(worst[0] <= 0.03, "TOL-46 C : {:.1} %", worst[0] * 100.0);
    assert!(worst[2] <= 0.03, "TOL-46 A : {:.1} %", worst[2] * 100.0);
    assert!(worst[1] <= 0.23, "TOL-46 B : {:.1} %", worst[1] * 100.0);
    assert!(
        b_at_4_5 <= 0.03,
        "TOL-46 B à 4,5° : {:.1} %",
        b_at_4_5 * 100.0
    );
}

#[test]
fn the_ring_opacity_is_one_minus_exp_minus_tau_over_mu() {
    // C (τ = 0,09) vue à 4,5° : 1 - exp(-0,09 / sin 4,5°) = 0,68 ; B opaque.
    let mu = 4.5f64.to_radians().sin();
    assert!((ring_opacity(0.09, mu) - 0.683).abs() < 0.002);
    assert!(ring_opacity(2.0, mu) > 0.999);
}

/// Moyennes simples (luminance linéaire, alpha) de la bande LIVRÉE sur les régions C, B, A de la Table 5, mesurées par un
/// calcul GPU (`textureLoad` décode le BC7) : à comparer aux `mean_luma` / `mean_alpha` de `SATURN_RINGS`, mesurées sur la copie
/// WebP de la bande.
/// Bande livrée présente ? Les KTX2 sont générés hors git (D48, `tools/textures/`) : absents d'un clone neuf, le test est
/// ignoré, sauf si `PANDORA_REQUIRE_TEXTURES` est défini (même règle que `b7_earth_reduced_radius`, `ca60_image_diff`).
fn delivered_strip_present() -> bool {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/textures/saturn_rings.ktx2");
    if path.exists() {
        return true;
    }
    assert!(
        std::env::var_os("PANDORA_REQUIRE_TEXTURES").is_none(),
        "assets/textures/saturn_rings.ktx2 absent et PANDORA_REQUIRE_TEXTURES défini : TOL-46 non vérifiable"
    );
    eprintln!("assets/textures/saturn_rings.ktx2 absent (D48) : test ignoré");
    false
}

fn delivered_strip_means(gpu: &pandora_render::device::GpuContext) -> [(f64, f64); 4] {
    use pandora_render::planet::texture::{from_ktx2, upload};
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/textures/saturn_rings.ktx2");
    let bytes = std::fs::read(path).expect("bande livrée");
    let image = from_ktx2(&bytes).expect("KTX2");
    let texture = upload(gpu, "strip", &image.data()).expect("envoi");
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let w = image.width;
    let h = image.height;
    let km = |r: f64| (r - 72_633.0) / (140_886.0 - 72_633.0);
    let ranges: Vec<[u32; 2]> = [
        (78.0, 83.0),
        (100.0, 107.0),
        (127.0, 129.0),
        (118.418, 121.339),
    ]
    .iter()
    .flat_map(|&(lo, hi)| {
        [[
            (km(lo * 1000.0) * f64::from(w)) as u32,
            (km(hi * 1000.0) * f64::from(w)) as u32,
        ]]
    })
    .collect();
    let src = format!(
        "@group(0) @binding(0) var strip: texture_2d<f32>;
         @group(0) @binding(1) var<storage, read_write> out: array<vec2<f32>, 1024>;
         @compute @workgroup_size(256)
         fn main(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) li: u32) {{
            var lo = array<u32, 4>({}u, {}u, {}u, {}u);
            var hi = array<u32, 4>({}u, {}u, {}u, {}u);
            var acc = vec2<f32>(0.0);
            for (var x = lo[wg.x] + li; x < hi[wg.x]; x += 256u) {{
                for (var y = 0u; y < {h}u; y++) {{
                    let t = textureLoad(strip, vec2<i32>(i32(x), i32(y)), 0);
                    acc += vec2<f32>(dot(t.rgb, vec3<f32>(0.2126, 0.7152, 0.0722)), t.a);
                }}
            }}
            out[wg.x * 256u + li] = acc;
         }}",
        ranges[0][0],
        ranges[1][0],
        ranges[2][0],
        ranges[3][0],
        ranges[0][1],
        ranges[1][1],
        ranges[2][1],
        ranges[3][1]
    );
    let device = &gpu.device;
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(src.into()),
    });
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 1024 * 8,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let staging = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 1024 * 8,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: buffer.as_entire_binding(),
            },
        ],
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(4, 1, 1);
    }
    encoder.copy_buffer_to_buffer(&buffer, 0, &staging, 0, 1024 * 8);
    gpu.queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    staging.slice(..).map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("attente");
    rx.recv().unwrap().unwrap();
    let data = staging.slice(..).get_mapped_range().expect("plage");
    let floats: Vec<f32> = data
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes(*c))
        .collect();
    [0, 1, 2, 3].map(|z| {
        let n = f64::from((ranges[z][1] - ranges[z][0]) * h);
        let (l, a) = (0..256).fold((0.0f64, 0.0f64), |acc, t| {
            let i = (z * 256 + t) * 2;
            (
                acc.0 + f64::from(floats[i]),
                acc.1 + f64::from(floats[i + 1]),
            )
        });
        (l / n, a / n)
    })
}

#[test]
fn the_ring_normalisation_constants_are_the_means_of_the_delivered_strip() {
    // `mean_luma` / `mean_alpha` de `SATURN_RINGS` normalisent la bande : ce sont les moyennes simples de la bande LIVRÉE
    // (KTX2 BC7) sur les régions de la Table 5 (Cassini : zone u 0,6708-0,7136), à 1,5 % près. Mesure : calcul GPU.
    if !delivered_strip_present() {
        return;
    }
    let gpu = support::context();
    let means = delivered_strip_means(&gpu);
    for ((name, zone), (luma, alpha)) in [("C", 0), ("B", 1), ("A", 3), ("Cassini", 2)]
        .iter()
        .zip(means)
    {
        let l = SATURN_RINGS.layers[*zone];
        let (dl, da) = (
            luma / f64::from(l.mean_luma) - 1.0,
            alpha / f64::from(l.mean_alpha) - 1.0,
        );
        eprintln!(
            "bande livrée, région {name} : luminance {luma:.4} (constante {:.4}, {:+.1} %), alpha {alpha:.4} (constante {:.4}, {:+.1} %)",
            l.mean_luma,
            dl * 100.0,
            l.mean_alpha,
            da * 100.0
        );
        assert!(
            dl.abs() < 0.01 && da.abs() < 0.01,
            "{name} : constantes de normalisation écartées de la bande livrée"
        );
    }
}
