//! PREUVE d'alignement des timestamps GPU (défaut G1 : décalage de 4 frames dans `frames.csv`) : l'échantillon rendu
//! pour la frame N décrit le travail GPU de la frame N. Des frames « lourdes » connues (nettoyages répétés d'un grand
//! tampon entre les deux horodatages) doivent ressortir sur LEUR numéro de frame, et sur aucun autre, y compris
//! quand la frame lourde est suivie, 4 frames plus tard, d'une frame légère qui réutilise le même emplacement.

use std::collections::HashMap;

use pandora_render::device::{GpuContext, create_instance};
use pandora_render::timestamps::{self, GpuSample, TimestampProfiler};
use pandora_render::validation;

const FRAMES: u64 = 64;
const HEAVY_FRAMES: [u64; 7] = [0, 1, 5, 17, 30, 31, 50];
const BUFFER_BYTES: u64 = 256 << 20;
const HEAVY_CLEARS: usize = 40;

fn run_frames(gpu: &GpuContext, frame_ids: &[u64]) -> HashMap<u64, GpuSample> {
    let mut profiler = TimestampProfiler::new(&gpu.device, &gpu.queue);
    let big = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("ts-big"),
        size: BUFFER_BYTES,
        usage: wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut samples = HashMap::new();
    for &frame in frame_ids {
        let (slot, old) = profiler.begin_frame(frame);
        samples.extend(old.map(|s| (s.frame, s)));
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        profiler.encode_deferred_resolve(&mut encoder);
        encoder.write_timestamp(profiler.query_set(slot), timestamps::frame_begin());
        if HEAVY_FRAMES.contains(&frame) {
            for _ in 0..HEAVY_CLEARS {
                encoder.clear_buffer(&big, 0, None);
            }
        }
        // Requêtes intermédiaires écrites à la suite : seules les bornes de frame comptent ici.
        for index in 1..timestamps::frame_end() {
            encoder.write_timestamp(profiler.query_set(slot), index);
        }
        encoder.write_timestamp(profiler.query_set(slot), timestamps::frame_end());
        let submission = gpu.queue.submit([encoder.finish()]);
        profiler.after_submit(slot, frame, submission);
        samples.extend(profiler.collect().into_iter().map(|s| (s.frame, s)));
    }
    samples.extend(profiler.drain().into_iter().map(|s| (s.frame, s)));
    samples
}

#[test]
fn gpu_samples_describe_their_own_frame() {
    validation::install();
    let gpu = GpuContext::new(create_instance(true), None).expect("adaptateur Vulkan requis");
    let samples = run_frames(&gpu, &(0..FRAMES).collect::<Vec<_>>());
    assert_eq!(samples.len() as u64, FRAMES, "une mesure par frame");
    let ms = |frame: u64| samples[&frame].total_ms;
    let heavy_min = HEAVY_FRAMES.iter().map(|&f| ms(f)).fold(f64::MAX, f64::min);
    let light_max = (0..FRAMES)
        .filter(|f| !HEAVY_FRAMES.contains(f))
        .map(ms)
        .fold(0.0, f64::max);
    eprintln!("lourdes : min {heavy_min:.3} ms ; légères : max {light_max:.3} ms");
    // Une frame lourde dure des dizaines de ms ; une frame légère, des dizaines de microsecondes.
    assert!(
        heavy_min > 5.0,
        "frame lourde sous-estimée : {heavy_min} ms"
    );
    assert!(light_max < 2.0, "frame légère trop longue : {light_max} ms");
    for frame in 0..FRAMES {
        assert_eq!(
            HEAVY_FRAMES.contains(&frame),
            ms(frame) > 5.0,
            "frame {frame} : {} ms",
            ms(frame)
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

/// Indices de frame non consécutifs (0, 1, 5, 6, 12) : exerce la résolution autonome des frames sans successeur.
#[test]
fn gpu_samples_stay_aligned_with_gaps_in_frame_indices() {
    validation::install();
    let gpu = GpuContext::new(create_instance(true), None).expect("adaptateur Vulkan requis");
    let ids = [0, 1, 5, 6, 12, 13, 50];
    let samples = run_frames(&gpu, &ids);
    let mut got: Vec<u64> = samples.keys().copied().collect();
    got.sort_unstable();
    assert_eq!(got, ids.to_vec());
    for id in ids {
        assert_eq!(
            HEAVY_FRAMES.contains(&id),
            samples[&id].total_ms > 5.0,
            "frame {id} : {} ms",
            samples[&id].total_ms
        );
    }
}
