//! CA-121 / `TOL-77` côté GPU : transmission d'une traversée des anneaux (a), rayon du point d'intersection rayon-plan (b),
//! fraction transmise sur le globe, du shader (`ring_shadow.part.wgsl`, f32, noyau de calcul sur l'adaptateur réel) contre le
//! modèle CPU f64 (`rings::shadow`). La classification dans l'ombre de Saturne (c) est dans `ellipsoid_gpu_tests.rs`.

#![allow(clippy::disallowed_methods)]

use bytemuck::Pod;
use glam::{DQuat, DVec3};

use super::gpu_tests::context;
use super::{RING_SHADER_PART, SHADER_PART};
use crate::device::GpuContext;
use crate::photometry::{AU_M, SUN_RADIUS_M};
use crate::planet::ring_shadow::RingShadowInstance;
use crate::rings::SATURN_RINGS;
use crate::rings::shadow::{plane_hit, ring_shadow_fraction, ring_shadow_reference, transmission};
use crate::shadows::disc::SphereM;

const STRIP_WIDTH: u32 = 256;

const KERNEL: &str = "
@group(0) @binding(0) var<storage, read> a: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read> b: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read> rings: array<RingShadow>;
@group(0) @binding(3) var<storage, read_write> out: array<vec4<f32>>;
@group(1) @binding(0) var ring_strip: texture_2d_array<f32>;
@group(1) @binding(1) var ring_sampler: sampler;
@compute @workgroup_size(64)
fn transmission(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= arrayLength(&a)) { return; }
    out[id.x] = vec4<f32>(ring_transmission(a[id.x].x, a[id.x].y), 0.0, 0.0, 0.0);
}
@compute @workgroup_size(64)
fn plane_hit(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= arrayLength(&a)) { return; }
    let hit = ring_plane_hit(a[id.x].xyz, b[id.x].xyz, rings[id.x].axis.xyz);
    out[id.x] = vec4<f32>(hit, 0.0, 0.0);
}
@compute @workgroup_size(64)
fn alpha_dump(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= arrayLength(&a)) { return; }
    out[id.x] = textureSampleLevel(ring_strip, ring_sampler, vec2<f32>(a[id.x].x, 0.5), 0, 0.0);
}
@compute @workgroup_size(64)
fn factor(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= arrayLength(&a)) { return; }
    out[id.x] = vec4<f32>(ring_shadow_factor(rings[id.x], a[id.x].xyz), 0.0, 0.0, 0.0);
}
";

fn storage<T: Pod>(gpu: &GpuContext, data: &[T], copy_src: bool) -> wgpu::Buffer {
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("ring-test"),
        size: std::mem::size_of_val(data).max(16) as u64,
        usage: wgpu::BufferUsages::STORAGE
            | wgpu::BufferUsages::COPY_DST
            | if copy_src {
                wgpu::BufferUsages::COPY_SRC
            } else {
                wgpu::BufferUsages::empty()
            },
        mapped_at_creation: false,
    });
    gpu.queue
        .write_buffer(&buffer, 0, bytemuck::cast_slice(data));
    buffer
}

/// Alpha de la bande de test (8 bits), le détail radial lu par le shader.
fn strip_alpha_bytes() -> Vec<u8> {
    (0..STRIP_WIDTH)
        .map(|i| (255.0 * (0.55 + 0.45 * (f64::from(i) * 0.37).sin())).round() as u8)
        .collect()
}

/// Même lecture que l'échantillonneur : interpolation bilinéaire entre centres de texels, bords prolongés.
fn strip_alpha(u: f64) -> f64 {
    let bytes = strip_alpha_bytes();
    let position = u.clamp(0.0, 1.0) * f64::from(STRIP_WIDTH) - 0.5;
    let i0 = position.floor().max(0.0) as usize;
    let i1 = (i0 + 1).min(STRIP_WIDTH as usize - 1);
    let t = (position - position.floor()).clamp(0.0, 1.0);
    let t = if position < 0.0 { 0.0 } else { t };
    let at = |i: usize| f64::from(bytes[i]) / 255.0;
    at(i0.min(STRIP_WIDTH as usize - 1)) * (1.0 - t) + at(i1) * t
}

fn run(
    gpu: &GpuContext,
    entry: &str,
    a: &[[f32; 4]],
    b: &[[f32; 4]],
    rings: &[RingShadowInstance],
) -> Vec<[f32; 4]> {
    run_with(gpu, entry, a, b, rings, &test_strip_texture(gpu))
}

/// Bande de test synthétique (`STRIP_WIDTH` x 1, RGBA8) : alpha de `strip_alpha_bytes`.
fn test_strip_texture(gpu: &GpuContext) -> wgpu::Texture {
    let pixels: Vec<u8> = strip_alpha_bytes()
        .iter()
        .flat_map(|&a| [255, 255, 255, a])
        .collect();
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ring-strip-test"),
        size: wgpu::Extent3d {
            width: STRIP_WIDTH,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    gpu.queue.write_texture(
        texture.as_image_copy(),
        &pixels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(STRIP_WIDTH * 4),
            rows_per_image: Some(1),
        },
        wgpu::Extent3d {
            width: STRIP_WIDTH,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    texture
}

/// Fichier de la bande LIVRÉE : `<dossier d'assets>/textures/saturn_rings.ktx2`, le dossier étant `PANDORA_2B_ASSETS` (les
/// `.ktx2` sont générés hors git, donc absents d'un worktree), sinon `assets/` du dépôt. Si la variable est définie et que le
/// fichier est absent, PANIQUE (une faute de chemin ne doit pas passer pour un succès) ; sans variable, `None` si `assets/` n'a pas
/// le fichier (le test est alors ignoré avec un message).
fn delivered_strip_path() -> Option<std::path::PathBuf> {
    let explicit = std::env::var_os("PANDORA_2B_ASSETS");
    let root = explicit.clone().map_or_else(
        || std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"),
        std::path::PathBuf::from,
    );
    let path = root.join("textures/saturn_rings.ktx2");
    if path.is_file() {
        return Some(path);
    }
    assert!(
        explicit.is_none(),
        "PANDORA_2B_ASSETS est définie mais {} est absent",
        path.display()
    );
    None
}

/// La bande livrée, envoyée au GPU par le chargeur du produit (BC7, mips) ; le noyau l'échantillonne comme le shader.
fn delivered_strip_texture(gpu: &GpuContext, path: &std::path::Path) -> wgpu::Texture {
    let bytes = std::fs::read(path).expect("lecture de la bande livrée");
    let image = crate::planet::texture::view_ktx2(&bytes).expect("KTX2 de la bande livrée");
    crate::planet::texture::upload(gpu, "ring-strip-delivered", &image).expect("envoi GPU")
}

fn run_with(
    gpu: &GpuContext,
    entry: &str,
    a: &[[f32; 4]],
    b: &[[f32; 4]],
    rings: &[RingShadowInstance],
    texture: &wgpu::Texture,
) -> Vec<[f32; 4]> {
    let count = a.len();
    let module = gpu
        .device
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ring-kernel"),
            source: wgpu::ShaderSource::Wgsl(
                format!("{SHADER_PART}\n{RING_SHADER_PART}\n{KERNEL}").into(),
            ),
        });
    let entry_layout = |binding, read_only| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let bgl0 = gpu
        .device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                entry_layout(0, true),
                entry_layout(1, true),
                entry_layout(2, true),
                entry_layout(3, false),
            ],
        });
    let bgl1 = gpu
        .device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
    let layout = gpu
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&bgl0), Some(&bgl1)],
            immediate_size: 0,
        });
    let pipeline = gpu
        .device
        .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(entry),
            layout: Some(&layout),
            module: &module,
            entry_point: Some(entry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });
    let view = texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    });
    let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let (buf_a, buf_b, buf_r) = (
        storage(gpu, a, false),
        storage(gpu, b, false),
        storage(gpu, rings, false),
    );
    let out = storage(gpu, &vec![[0.0_f32; 4]; count], true);
    let group0 = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &bgl0,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: buf_a.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: buf_b.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: buf_r.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: out.as_entire_binding(),
            },
        ],
    });
    let group1 = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &bgl1,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
        ],
    });
    let readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (count * 16) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: None,
            timestamp_writes: None,
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group0, &[]);
        pass.set_bind_group(1, &group1, &[]);
        pass.dispatch_workgroups((count as u32).div_ceil(64), 1, 1);
    }
    encoder.copy_buffer_to_buffer(&out, 0, &readback, 0, (count * 16) as u64);
    gpu.queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    readback.slice(..).map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    gpu.device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(crate::device::GPU_WAIT_TIMEOUT),
        })
        .expect("attente");
    rx.recv().expect("canal").expect("mappage");
    let mapped = readback.slice(..).get_mapped_range().expect("plage");
    let values = bytemuck::cast_slice::<u8, [f32; 4]>(&mapped).to_vec();
    drop(mapped);
    readback.unmap();
    values
}

fn v4(v: DVec3, w: f64) -> [f32; 4] {
    [v.x as f32, v.y as f32, v.z as f32, w as f32]
}

fn f64v(a: [f32; 4]) -> DVec3 {
    DVec3::new(f64::from(a[0]), f64::from(a[1]), f64::from(a[2]))
}

/// Saturne : pôle +Z, Soleil à `b_deg` au-dessus du plan des anneaux, à 9,4628 au.
fn instance(b_deg: f64) -> (RingShadowInstance, SphereM) {
    let b = b_deg.to_radians();
    let sun = SphereM {
        center: DVec3::new(b.cos(), 0.0, b.sin()) * 9.4628 * AU_M,
        radius: SUN_RADIUS_M,
    };
    let orientation = DQuat::from_rotation_x(std::f64::consts::FRAC_PI_2);
    (
        RingShadowInstance::new(&SATURN_RINGS, orientation, sun.center, sun.radius),
        sun,
    )
}

#[test]
fn tol_77_a_transmission_matches_the_formula() {
    let gpu = context();
    let mut cases = Vec::new();
    for tau in [0.0, 0.082, 0.3, 0.438, 1.0, 2.0] {
        for mu0 in [0.05, 0.1096, 0.3, 0.7, 1.0] {
            cases.push([tau as f32, mu0 as f32, 0.0, 0.0]);
        }
    }
    let rings = vec![RingShadowInstance::INACTIVE; cases.len()];
    let out = run(&gpu, "transmission", &cases, &cases, &rings);
    let (mut worst_gpu, mut worst_cpu): (f64, f64) = (0.0, 0.0);
    for (case, value) in cases.iter().zip(&out) {
        let (tau, mu0) = (f64::from(case[0]), f64::from(case[1]));
        let expected = (-tau / mu0).exp();
        // CPU : la fonction du modèle contre la formule, `TOL-77` (a) <= 1e-6 relatif.
        worst_cpu = worst_cpu.max(((transmission(tau, mu0) - expected) / expected).abs());
        // GPU : relatif <= 1e-3 ; les valeurs < 1e-30 sont comparées en absolu.
        worst_gpu =
            worst_gpu.max(((f64::from(value[0]) - expected).abs() / expected.max(1e-30)).min(1.0));
    }
    println!("TOL-77 (a) : CPU {worst_cpu:.2e}, GPU {worst_gpu:.2e} (relatif)");
    assert!(worst_cpu <= 1.0e-6, "CPU : {worst_cpu:.2e}");
    assert!(worst_gpu <= 1.0e-3, "GPU : {worst_gpu:.2e}");
}

#[test]
fn tol_77_b_ring_plane_intersection_radius_matches_to_one_kilometre() {
    let gpu = context();
    let (mut a, mut b, mut rings) = (Vec::new(), Vec::new(), Vec::new());
    for b_deg in [-26.7, -6.29, -3.0, 3.58, 20.0] {
        let (instance, sun) = instance(b_deg);
        for lat in [0.5, 2.0, 5.0, 12.0, 30.0, 60.0] {
            for lon in [-80.0, -20.0, 30.0, 75.0] {
                let (la, lo) = (f64::to_radians(lat), f64::to_radians(lon));
                // Point du globe (rayon moyen) et rayon vers le centre du Soleil.
                let x = DVec3::new(la.cos() * lo.cos(), la.cos() * lo.sin(), la.sin()) * 5.82e7;
                let d = (sun.center - x).normalize();
                let (xf, df) = (f64v(v4(x, 0.0)), f64v(v4(d, 0.0)));
                if let Some((_, t)) = plane_hit(xf, df, DVec3::Z)
                    && t > 0.0
                {
                    a.push(v4(x, 0.0));
                    b.push(v4(d, 0.0));
                    rings.push(instance);
                }
            }
        }
    }
    let out = run(&gpu, "plane_hit", &a, &b, &rings);
    let mut worst: f64 = 0.0;
    for (value, (xa, da)) in out.iter().zip(a.iter().zip(&b)) {
        // Référence f64 sur les entrées arrondies en f32 (le noyau lit les mêmes).
        let (radius, _) = plane_hit(f64v(*xa), f64v(*da), DVec3::Z).unwrap();
        worst = worst.max((f64::from(value[0]) - radius).abs());
    }
    println!(
        "TOL-77 (b) : {} rayons, pire écart du rayon d'intersection {worst:.1} m",
        out.len()
    );
    assert!(out.len() > 60);
    assert!(worst <= 1000.0, "TOL-77 (b) : {worst:.1} m");
}

/// Points du globe (rayon 6e7 m) du test (d) : latitudes de l'ombre des anneaux, cinq longitudes.
fn globe_points() -> Vec<DVec3> {
    let mut points = Vec::new();
    for lat in [0.2, 0.8, 1.3, 1.6, 2.0, 2.6, 3.0, 3.8, 4.5, 5.2, 5.9] {
        for lon in [-60.0, -20.0, 0.0, 25.0, 55.0] {
            let (la, lo) = (f64::to_radians(lat), f64::to_radians(lon));
            points.push(DVec3::new(la.cos() * lo.cos(), la.cos() * lo.sin(), la.sin()) * 6.0e7);
        }
    }
    points
}

/// NSSDC : bord extérieur de l'anneau A à 136 780 km. Au-delà, le shader ne doit assombrir aucun point.
#[test]
fn the_gpu_ring_shadow_stops_at_the_outer_edge_of_ring_a() {
    let gpu = context();
    let (instance, sun) = instance(-6.29);
    let radii_m = [135_500.0e3, 137_500.0e3, 139_000.0e3];
    let a: Vec<[f32; 4]> = radii_m
        .iter()
        .map(|&r| {
            v4(
                DVec3::new(0.0, r, 0.0) - sun.center.normalize() * 2.0e7,
                0.0,
            )
        })
        .collect();
    let b = vec![[0.0; 4]; a.len()];
    let out = run(&gpu, "factor", &a, &b, &vec![instance; a.len()]);
    println!(
        "bord de A : facteur à 135 500 / 137 500 / 139 000 km = {} / {} / {}",
        out[0][0], out[1][0], out[2][0]
    );
    assert!(out[0][0] < 0.5, "{}", out[0][0]);
    assert_eq!(out[1][0], 1.0);
    assert_eq!(out[2][0], 1.0);
}

/// `TOL-77` (d) : fraction du shader contre le modèle CPU f64 sur les mêmes données f32, avec la bande `texture` dont l'alpha
/// vaut `alpha_at`. Renvoie (pire écart, points dans l'ombre).
fn globe_gpu_vs_cpu(
    gpu: &GpuContext,
    texture: &wgpu::Texture,
    alpha_at: &dyn Fn(f64) -> f64,
) -> (f64, usize) {
    let (instance, _) = instance(-6.29);
    let points = globe_points();
    let a: Vec<[f32; 4]> = points.iter().map(|x| v4(*x, 0.0)).collect();
    let b = vec![[0.0; 4]; a.len()];
    let rings = vec![instance; a.len()];
    let out = run_with(gpu, "factor", &a, &b, &rings, texture);
    let sun_rounded = SphereM {
        center: f64v(instance.sun),
        radius: f64::from(instance.sun[3]),
    };
    let (mut worst, mut shadowed): (f64, usize) = (0.0, 0);
    for (value, x) in out.iter().zip(&a) {
        let model = ring_shadow_fraction(&SATURN_RINGS, alpha_at, f64v(*x), sun_rounded, DVec3::Z);
        shadowed += usize::from(model < 0.99);
        worst = worst.max((f64::from(value[0]) - model).abs());
    }
    (worst, shadowed)
}

#[test]
fn tol_77_d_the_gpu_ring_shadow_factor_matches_the_cpu_model_on_the_globe() {
    let gpu = context();
    let (worst, shadowed) = globe_gpu_vs_cpu(&gpu, &test_strip_texture(&gpu), &strip_alpha);
    println!(
        "TOL-77 (d), bande de test : 55 points ({shadowed} dans l'ombre), pire écart GPU / CPU {worst:.2e}"
    );
    assert!(shadowed >= 10, "{shadowed}");
    assert!(worst <= 1.0e-4, "{worst:.2e}");
}

/// Alpha de chaque texel de la bande, tel que le GPU le décode (BC7 compris) : un échantillon au centre de chaque texel.
fn decode_alpha(gpu: &GpuContext, texture: &wgpu::Texture) -> Vec<f64> {
    let width = texture.width() as usize;
    let u: Vec<[f32; 4]> = (0..width)
        .map(|i| [((i as f64 + 0.5) / width as f64) as f32, 0.0, 0.0, 0.0])
        .collect();
    let rings = vec![RingShadowInstance::INACTIVE; width];
    run_with(gpu, "alpha_dump", &u, &u, &rings, texture)
        .iter()
        .map(|v| f64::from(v[3]))
        .collect()
}

/// Lecture bilinéaire de l'alpha décodé, comme l'échantillonneur (centres de texels, bords prolongés).
fn lookup(alpha: &[f64], u: f64) -> f64 {
    let last = alpha.len() - 1;
    let position = (u.clamp(0.0, 1.0) * alpha.len() as f64 - 0.5).max(0.0);
    let i0 = (position.floor() as usize).min(last);
    let t = position - position.floor();
    alpha[i0] * (1.0 - t) + alpha[(i0 + 1).min(last)] * t
}

/// Rayons (m) des bords nets de la bande : limites d'extension, limites de zones et sauts d'alpha entre texels voisins > 0,1.
fn edge_radii(alpha: &[f64]) -> Vec<f64> {
    let span = SATURN_RINGS.outer_m - SATURN_RINGS.inner_m;
    let at_u = |u: f64| SATURN_RINGS.inner_m + u * span;
    let mut edges = vec![SATURN_RINGS.inner_m, SATURN_RINGS.edge_m];
    edges.extend(
        SATURN_RINGS.layers[..3]
            .iter()
            .map(|l| at_u(f64::from(l.u_max))),
    );
    for (i, pair) in alpha.windows(2).enumerate() {
        if (pair[1] - pair[0]).abs() > 0.1 {
            edges.push(at_u((i as f64 + 1.0) / alpha.len() as f64));
        }
    }
    edges
}

/// Étendue (m) des rayons dans le plan des anneaux, sur le bord du disque solaire vu de `x`.
fn ring_radius_span(x: DVec3, sun: SphereM) -> (f64, f64) {
    let s = sun.center - x;
    let (e1, e2) = crate::rings::shadow::disc_basis(s / s.length(), DVec3::Z);
    let (mut lo, mut hi) = (f64::MAX, 0.0_f64);
    for i in 0..72 {
        let phi = f64::from(i) * std::f64::consts::TAU / 72.0;
        let point = s + (e1 * phi.cos() + e2 * phi.sin()) * sun.radius;
        if let Some((radius, _)) = plane_hit(x, point.normalize(), DVec3::Z) {
            lo = lo.min(radius);
            hi = hi.max(radius);
        }
    }
    (lo, hi)
}

/// `TOL-77` (d) et (e) avec la bande LIVRÉE (`PANDORA_2B_ASSETS`, voir `delivered_strip_path`) : GPU contre CPU sur le globe, puis
/// 48 rayons contre la quadrature 2 048 x 2 048 le long du méridien subsolaire, dans la bande de ~10 km d'un bord net (<= 5e-2) et hors
/// de cette bande (cible 1e-3, voir l'assertion).
#[test]
fn tol_77_d_and_e_with_the_delivered_strip() {
    let Some(path) = delivered_strip_path() else {
        eprintln!("bande livrée absente (PANDORA_2B_ASSETS) : TOL-77 (d)/(e) rejoués ignorés");
        return;
    };
    let gpu = context();
    let texture = delivered_strip_texture(&gpu, &path);
    let alpha = decode_alpha(&gpu, &texture);
    let alpha_at = |u: f64| lookup(&alpha, u);
    let (worst_d, shadowed) = globe_gpu_vs_cpu(&gpu, &texture, &alpha_at);
    println!(
        "TOL-77 (d), bande livrée : {shadowed} points dans l'ombre, pire écart GPU / CPU {worst_d:.2e}"
    );
    assert!(shadowed >= 10, "{shadowed}");
    assert!(worst_d <= 1.0e-4, "(d) {worst_d:.2e}");

    let (_, sun) = instance(-6.29);
    let edges = edge_radii(&alpha);
    let band_m = 10_000.0;
    let (mut worst_band, mut worst_out): (f64, f64) = (0.0, 0.0);
    let (mut in_band, mut outside) = (0usize, 0usize);
    let mut k = 0usize;
    // Balayage fin de la latitude : le pas de 0,01 degré (~1 km au sol) traverse chaque bord de l'ombre plusieurs fois.
    for step in 0..620 {
        let lat = (0.02 + f64::from(step) * 0.01).to_radians();
        let x = DVec3::new(lat.cos(), 0.0, lat.sin()) * 6.0e7;
        let (lo, hi) = ring_radius_span(x, sun);
        let near_edge = edges.iter().any(|e| *e >= lo - band_m && *e <= hi + band_m);
        // Tous les points de bande ; un point sur 6 hors bande (coût de la référence).
        k += usize::from(!near_edge);
        if !near_edge && !k.is_multiple_of(6) {
            continue;
        }
        let model = ring_shadow_fraction(&SATURN_RINGS, &alpha_at, x, sun, DVec3::Z);
        let reference =
            ring_shadow_reference(&SATURN_RINGS, &alpha_at, x, sun, DVec3::Z, 2048, 2048);
        let error = (model - reference).abs();
        if error > 5.0e-4 {
            println!(
                "  lat {:.2} deg : rayons {:.0} a {:.0} km, bord a portee {near_edge}, modele {model:.5} reference {reference:.5}",
                lat.to_degrees(),
                lo / 1e3,
                hi / 1e3
            );
        }
        if near_edge {
            in_band += 1;
            worst_band = worst_band.max(error);
        } else {
            outside += 1;
            worst_out = worst_out.max(error);
        }
    }
    println!(
        "TOL-77 (e), bande livrée : {in_band} points dans la bande (pire {worst_band:.2e}), {outside} hors bande (pire {worst_out:.2e})"
    );
    assert!(in_band >= 5 && outside >= 20, "{in_band} / {outside}");
    assert!(worst_band <= 5.0e-2, "(e) dans la bande : {worst_band:.2e}");
    // TOL-77 (e) hors bande : 2,5e-3 (porté de 1e-3 par l'astrophysicien, commit 2086edb) ; 1,9e-3 mesuré, voir measurements/e12-2b/README.md. L'empreinte du Soleil fait
    // 190 a 290 km dans le plan (25 a 35 texels de 7,6 km) et la bande a du détail à l'échelle du texel : l'erreur de 48 rayons y est
    // du bruit d'échantillonnage (0,5 niveau de 255). Borne = TOL-77 (e) arbitré.
    assert!(worst_out <= 2.5e-3, "(e) hors bande : {worst_out:.2e}");
}
