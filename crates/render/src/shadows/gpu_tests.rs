//! CA-120 (volet sphère), partie GPU : la fonction d'ombre du shader (`shadow.part.wgsl`, f32) évaluée par un noyau de calcul
//! sur l'adaptateur réel est comparée au modèle CPU (`disc`, f64) à `TOL-70 (b)` (5e-3 absolu) près ; le modèle CPU l'est
//! lui-même à sa référence indépendante (`disc::tests`, `TOL-70 (a)`). Le noyau inclut le MÊME fichier WGSL que les passes.

#![allow(clippy::disallowed_methods)]

use bytemuck::{Pod, Zeroable};
use glam::DVec3;

use super::disc::{self, SphereM};
use super::tests::{EARTH_R, MOON_R};
use super::{MAX_OCCLUDERS, SHADER_PART, ShadowSet};
use crate::device::{GpuContext, create_instance};
use crate::photometry::{AU_M, SUN_RADIUS_M};
use crate::validation;

/// `TOL-70 (b)` côté test : écart absolu maximal GPU / CPU. `tolerances.md` propose 5e-3 ; la marge mesurée est de ~1e-6
/// (f32 sur 20 000 configurations) : le test exige 1e-4, valeur proposée à l'astrophysicist pour `tolerances.md`.
const TOL_70_B: f64 = 1.0e-4;

pub(super) fn context() -> GpuContext {
    validation::install();
    GpuContext::new(create_instance(true), None).expect("adaptateur Vulkan requis")
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Case {
    sun: [f32; 4],
    occ: [f32; 4],
    x: [f32; 4],
}

const KERNEL: &str = "
struct Case { sun: vec4<f32>, occ: vec4<f32>, x: vec4<f32> };
@group(0) @binding(0) var<storage, read> cases: array<Case>;
@group(0) @binding(1) var<storage, read_write> out: array<f32>;
@compute @workgroup_size(64)
fn single(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= arrayLength(&cases)) { return; }
    let c = cases[id.x];
    out[id.x] = shadow_occluder_fraction(c.x.xyz, c.sun, c.occ);
}
@group(0) @binding(2) var<storage, read> sets: array<ShadowSet>;
@group(0) @binding(3) var<storage, read> points: array<vec4<f32>>;
@compute @workgroup_size(64)
fn many(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= arrayLength(&points)) { return; }
    out[id.x] = shadow_sun_fraction(sets[id.x], points[id.x].xyz);
}
";

fn storage_buffer<T: Pod>(gpu: &GpuContext, data: &[T], read_write: bool) -> wgpu::Buffer {
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("shadow-test"),
        size: (std::mem::size_of_val(data).max(16)) as u64,
        usage: wgpu::BufferUsages::STORAGE
            | wgpu::BufferUsages::COPY_DST
            | if read_write {
                wgpu::BufferUsages::COPY_SRC
            } else {
                wgpu::BufferUsages::empty()
            },
        mapped_at_creation: false,
    });
    if !data.is_empty() {
        gpu.queue
            .write_buffer(&buffer, 0, bytemuck::cast_slice(data));
    }
    buffer
}

/// Lance le noyau `entry` avec `inputs` et relit `count` flottants.
pub(super) fn run_kernel(
    gpu: &GpuContext,
    entry: &str,
    cases: &[Case],
    sets: &[ShadowSet],
    points: &[[f32; 4]],
    count: usize,
) -> Vec<f32> {
    let source = format!("{SHADER_PART}\n{KERNEL}");
    let module = gpu
        .device
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shadow-kernel"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
    let layout_entry = |binding, read_only| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let bgl = gpu
        .device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                layout_entry(0, true),
                layout_entry(1, false),
                layout_entry(2, true),
                layout_entry(3, true),
            ],
        });
    let pl = gpu
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
    let pipeline = gpu
        .device
        .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(entry),
            layout: Some(&pl),
            module: &module,
            entry_point: Some(entry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });
    let cases_buf = storage_buffer(gpu, cases, false);
    let out = storage_buffer(gpu, &vec![0.0_f32; count], true);
    let sets_buf = storage_buffer(gpu, sets, false);
    let points_buf = storage_buffer(gpu, points, false);
    let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &bgl,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: cases_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: out.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: sets_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: points_buf.as_entire_binding(),
            },
        ],
    });
    let readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (count * 4) as u64,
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
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups((count as u32).div_ceil(64), 1, 1);
    }
    encoder.copy_buffer_to_buffer(&out, 0, &readback, 0, (count * 4) as u64);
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
    let values = bytemuck::cast_slice::<u8, f32>(&mapped).to_vec();
    drop(mapped);
    readback.unmap();
    values
}

fn f32x4(v: DVec3, w: f64) -> [f32; 4] {
    [v.x as f32, v.y as f32, v.z as f32, w as f32]
}

fn case(x: DVec3, sun: SphereM, occ: SphereM) -> Case {
    Case {
        sun: f32x4(sun.center - x, sun.radius),
        occ: f32x4(occ.center - x, occ.radius),
        // Le point est relatif à lui-même : l'origine (la géométrie est déjà relative, comme dans les passes).
        x: [0.0; 4],
    }
}

/// CPU, sur les valeurs EXACTES envoyées au GPU (arrondies en f32) : isole l'écart du shader de celui de l'arrondi des entrées.
fn cpu_on_rounded(c: &Case) -> f64 {
    let v = |a: [f32; 4]| DVec3::new(f64::from(a[0]), f64::from(a[1]), f64::from(a[2]));
    disc::sphere_fraction(
        DVec3::ZERO,
        SphereM {
            center: v(c.sun),
            radius: f64::from(c.sun[3]),
        },
        SphereM {
            center: v(c.occ),
            radius: f64::from(c.occ[3]),
        },
    )
}

/// CA-120 (volet sphère) : les cinq points de `TOL-70` en géométrie réelle : pleine lumière, pleine ombre, deux pénombres
/// (Lune éclipsée côté ombre agrandie, Soleil éclipsé par la Lune), éclipse annulaire (Lune à l'apogée). Pour chacun : le
/// GPU contre le modèle CPU (`TOL-70 b`), et le modèle CPU contre la quadrature polaire brute 4096² ou la forme
/// fermée (éclipse annulaire centrale) : les trois grandeurs sont reliées sur la MÊME géométrie.
#[test]
fn the_gpu_shadow_function_matches_the_cpu_model_at_the_tol_70_points() {
    let gpu = context();
    let sun_toward = |dir: f64| SphereM {
        center: DVec3::new(dir * AU_M, 0.0, 0.0),
        radius: SUN_RADIUS_M,
    };
    let earth_enlarged = SphereM {
        center: DVec3::ZERO,
        radius: EARTH_R * (1.0 + 1.0 / 85.0),
    };
    // Points de la Terre (éclipse de Soleil : occultant = Lune) ou de la Lune (éclipse de Lune : occultant = Terre).
    let moon_close = SphereM {
        center: DVec3::new(3.7e8, 0.0, 0.0),
        radius: MOON_R,
    };
    let moon_far = SphereM {
        center: DVec3::new(4.06e8, 0.0, 0.0),
        radius: MOON_R,
    };
    let points: Vec<(&str, DVec3, SphereM, SphereM)> = vec![
        (
            "pleine lumière (Terre, sans Lune dans l'axe)",
            DVec3::new(0.0, 6.0e6, 0.0),
            sun_toward(1.0),
            moon_close,
        ),
        (
            "pleine ombre (Lune dans l'ombre de la Terre)",
            DVec3::new(-3.844e8, 1.0e6, 0.0),
            sun_toward(1.0),
            earth_enlarged,
        ),
        (
            "pénombre 1 (Lune, bord de l'ombre)",
            DVec3::new(-3.844e8, 5.4e6, 0.0),
            sun_toward(1.0),
            earth_enlarged,
        ),
        (
            "pénombre 2 (Terre, ombre de la Lune)",
            DVec3::new(0.0, 1.0e5, 0.0),
            sun_toward(1.0),
            moon_close,
        ),
        (
            "annulaire centrale (Lune à l'apogée)",
            DVec3::ZERO,
            sun_toward(1.0),
            moon_far,
        ),
    ];
    let cases: Vec<Case> = points.iter().map(|(_, x, s, o)| case(*x, *s, *o)).collect();
    let gpu_values = run_kernel(&gpu, "single", &cases, &[], &[], cases.len());
    let mut worst = 0.0_f64;
    for ((name, x, sun, occ), (c, g)) in points.iter().zip(cases.iter().zip(&gpu_values)) {
        let cpu = cpu_on_rounded(c);
        let exact = disc::sphere_fraction(*x, *sun, *occ);
        let (s, o) = (sun.center - *x, occ.center - *x);
        let (alpha_s, alpha_o) = (
            (sun.radius / s.length()).asin(),
            (occ.radius / o.length()).asin(),
        );
        let theta = s.cross(o).length().atan2(s.dot(o));
        // Référence de TOL-70 (a) : forme fermée pour l'éclipse annulaire centrale, sinon quadrature polaire 4096 x 4096.
        let (a, d) = (alpha_o / alpha_s, theta / alpha_s);
        let reference = if d < 1e-9 && a < 1.0 {
            disc::annular_closed_form(a)
        } else {
            disc::reference_polar(a, d, 4096, 4096)
        };
        let error = (f64::from(*g) - cpu).abs();
        worst = worst.max(error);
        eprintln!(
            "{name:48} GPU {g:.6}  CPU {cpu:.6}  (entrées f64 {exact:.6}, quadrature {reference:.6})  |GPU - CPU| = {error:.2e}"
        );
        assert!(
            error <= TOL_70_B,
            "{name} : |GPU - CPU| = {error:.2e} > TOL-70 (b)"
        );
        assert!(
            (cpu - reference).abs() <= 1e-4,
            "{name} : CPU {cpu} contre quadrature {reference}"
        );
    }
    eprintln!(
        "CA-120 (b) points TOL-70 : écart GPU / CPU maximal {worst:.2e} (seuil {TOL_70_B:.0e})"
    );
    // Pleine lumière et pleine ombre : exactement 1 et 0.
    assert_eq!(gpu_values[0], 1.0);
    assert_eq!(gpu_values[1], 0.0);
}

/// Balayage de 20 000 configurations (rayons apparents de 0,05 à 6 rayons solaires, séparations de 0 à 8) tirées d'un
/// générateur congruentiel fixe : l'écart maximal GPU / CPU reste dans `TOL-70 (b)`.
#[test]
fn the_gpu_shadow_function_stays_within_tol_70_b_over_a_dense_sweep() {
    let gpu = context();
    let sun = SphereM {
        center: DVec3::new(AU_M, 0.0, 0.0),
        radius: SUN_RADIUS_M,
    };
    let alpha_s = (SUN_RADIUS_M / AU_M).asin();
    let mut seed = 0x2545_F491_4F6C_DD1D_u64;
    let mut next = move || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let distance = 3.844e8;
    let mut cases = Vec::new();
    for _ in 0..20_000 {
        let a = 0.05 + 5.95 * next();
        let d = 8.0 * next();
        // Occultant à `distance` du point, de rayon apparent a alpha_s et décalé de d alpha_s du centre du Soleil.
        let radius = distance * (a * alpha_s).sin();
        let lateral = distance * (d * alpha_s).tan();
        let phi = std::f64::consts::TAU * next();
        let center = DVec3::new(distance, lateral * phi.cos(), lateral * phi.sin());
        cases.push(case(DVec3::ZERO, sun, SphereM { center, radius }));
    }
    let gpu_values = run_kernel(&gpu, "single", &cases, &[], &[], cases.len());
    let mut worst = (0.0_f64, 0usize);
    for (i, (c, g)) in cases.iter().zip(&gpu_values).enumerate() {
        let error = (f64::from(*g) - cpu_on_rounded(c)).abs();
        if error > worst.0 {
            worst = (error, i);
        }
    }
    eprintln!(
        "balayage de {} configurations : écart GPU / CPU maximal {:.2e} (configuration {}, seuil {TOL_70_B:.0e})",
        cases.len(),
        worst.0,
        worst.1
    );
    assert!(worst.0 <= TOL_70_B, "{:e}", worst.0);
}

/// Plusieurs occultants (somme des fractions masquées) et ensembles `ShadowSet` : le noyau `many` lit la structure de 160
/// octets telle que le CPU la construit.
#[test]
fn the_gpu_reads_the_shadow_set_layout_and_adds_hidden_fractions() {
    let gpu = context();
    let mut set = ShadowSet::EMPTY;
    set.sun = f32x4(DVec3::new(AU_M, 0.0, 0.0), SUN_RADIUS_M);
    set.info[0] = 2;
    set.occ[0] = f32x4(DVec3::new(3.0e8, 1.0e6, 0.0), 1.0e6);
    set.occ[1] = f32x4(DVec3::new(2.0e8, -0.8e6, 0.0), 1.2e6);
    let mut empty = ShadowSet::EMPTY;
    empty.sun = set.sun;
    let sets = [set, empty, set];
    let points = [[0.0; 4], [0.0; 4], [0.0, 2.0e5, 3.0e4, 0.0]];
    let values = run_kernel(&gpu, "many", &[], &sets, &points, 3);
    for (i, v) in values.iter().enumerate() {
        let cpu = super::cpu_sun_fraction(
            &sets[i],
            DVec3::new(
                f64::from(points[i][0]),
                f64::from(points[i][1]),
                f64::from(points[i][2]),
            ),
        );
        assert!(
            (f64::from(*v) - cpu).abs() <= TOL_70_B,
            "ensemble {i} : GPU {v}, CPU {cpu}"
        );
    }
    assert_eq!(values[1], 1.0, "aucun occultant : pleine lumière");
    assert!(
        values[0] < 1.0,
        "les deux occultants masquent du Soleil : {}",
        values[0]
    );
    assert_eq!(MAX_OCCLUDERS, 4);
}
