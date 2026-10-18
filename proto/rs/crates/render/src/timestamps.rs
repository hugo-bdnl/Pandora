//! Timestamps GPU par passe (F1/F2) : un jeu de requêtes par frame, anneau de tampons de relecture asynchrone.
//! Le graphe écrit les horodatages ; les résultats arrivent avec quelques frames de retard.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::device::GPU_WAIT_TIMEOUT;
use crate::frame_graph::PASS_NAMES;

/// Nombre d'emplacements de passe (dont `ui`).
pub const PASS_COUNT: usize = PASS_NAMES.len();
/// Requêtes par frame : début, (début, fin) par passe, fin.
pub const QUERY_COUNT: u32 = (2 + 2 * PASS_COUNT) as u32;
const RING: usize = 4;
const RESOLVE_BYTES: u64 = 256; // alignement imposé au décalage de résolution
const READ_BYTES: u64 = QUERY_COUNT as u64 * 8;

/// Durées GPU d'une frame.
#[derive(Debug, Clone, PartialEq)]
pub struct GpuSample {
    pub frame: u64,
    pub total_ms: f64,
    pub pass_ms: [f64; PASS_COUNT],
}

struct Pending {
    frame: u64,
    submission: wgpu::SubmissionIndex,
    ready: Arc<AtomicBool>,
}

pub struct TimestampProfiler {
    query_set: wgpu::QuerySet,
    resolve: Vec<wgpu::Buffer>,
    readback: Vec<wgpu::Buffer>,
    pending: Vec<Option<Pending>>,
    period_ns: f64,
}

/// Indice de requête de début de frame.
pub const fn frame_begin() -> u32 {
    0
}

/// Indice de requête de fin de frame.
pub const fn frame_end() -> u32 {
    QUERY_COUNT - 1
}

/// Indices (début, fin) de la passe `slot`.
pub const fn pass_queries(slot: usize) -> (u32, u32) {
    (1 + 2 * slot as u32, 2 + 2 * slot as u32)
}

impl TimestampProfiler {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let query_set = device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("timestamps"),
            ty: wgpu::QueryType::Timestamp,
            count: QUERY_COUNT,
        });
        // Initialisation explicite (mapped_at_creation puis unmap) : évite l'initialisation paresseuse des
        // tampons par wgpu, qui laissait à zéro les résultats des RING premières frames.
        let buffer = |label: &str, size: u64, usage: wgpu::BufferUsages| {
            let b = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: true,
            });
            b.unmap();
            b
        };
        let resolve = (0..RING)
            .map(|_| {
                buffer(
                    "ts-resolve",
                    RESOLVE_BYTES,
                    wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                )
            })
            .collect();
        let readback = (0..RING)
            .map(|_| {
                buffer(
                    "ts-readback",
                    READ_BYTES,
                    wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                )
            })
            .collect();
        let profiler = Self {
            query_set,
            resolve,
            readback,
            pending: (0..RING).map(|_| None).collect(),
            period_ns: f64::from(queue.get_timestamp_period()),
        };
        profiler.warm_up(device, queue);
        profiler
    }

    /// Passe à vide chaque emplacement une fois (écriture, résolution, copie, mappage) : sans cela, les
    /// RING premières frames reviennent à zéro (constaté avec wgpu 30.0.1).
    fn warm_up(&self, device: &wgpu::Device, queue: &wgpu::Queue) {
        for slot in 0..RING {
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ts-warmup"),
            });
            for index in 0..QUERY_COUNT {
                encoder.write_timestamp(&self.query_set, index);
            }
            self.resolve(&mut encoder, slot);
            queue.submit([encoder.finish()]);
            self.readback[slot]
                .slice(..)
                .map_async(wgpu::MapMode::Read, |_| {});
            let _ = device.poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(GPU_WAIT_TIMEOUT),
            });
            self.readback[slot].unmap();
        }
    }

    pub fn query_set(&self) -> &wgpu::QuerySet {
        &self.query_set
    }

    /// Réserve l'emplacement de la frame ; attend (et retourne) le résultat de l'ancienne frame qui l'occupait.
    pub fn begin_frame(&mut self, device: &wgpu::Device, frame: u64) -> (usize, Option<GpuSample>) {
        let slot = (frame % RING as u64) as usize;
        let mut old = None;
        if let Some(pending) = &self.pending[slot] {
            // Attente de LA soumission de l'ancienne frame, pas de tout le device.
            let _ = device.poll(wgpu::PollType::Wait {
                submission_index: Some(pending.submission.clone()),
                timeout: Some(GPU_WAIT_TIMEOUT),
            });
            let started = std::time::Instant::now();
            while !self.is_ready(slot) && started.elapsed() < GPU_WAIT_TIMEOUT {
                let _ = device.poll(wgpu::PollType::Poll);
                std::thread::yield_now();
            }
            old = if self.is_ready(slot) {
                self.take(slot)
            } else {
                // Résultat perdu (GPU bloqué) : on abandonne cette mesure, le chien de garde de l'application tranche.
                self.pending[slot] = None;
                None
            };
        }
        (slot, old)
    }

    /// Résout les requêtes dans l'encodeur de la frame.
    pub fn resolve(&self, encoder: &mut wgpu::CommandEncoder, slot: usize) {
        encoder.resolve_query_set(&self.query_set, 0..QUERY_COUNT, &self.resolve[slot], 0);
        encoder.copy_buffer_to_buffer(&self.resolve[slot], 0, &self.readback[slot], 0, READ_BYTES);
    }

    /// À appeler après `queue.submit` : lance la relecture asynchrone.
    pub fn after_submit(&mut self, slot: usize, frame: u64, submission: wgpu::SubmissionIndex) {
        let ready = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&ready);
        self.readback[slot]
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                if result.is_ok() {
                    flag.store(true, Ordering::Release);
                }
            });
        self.pending[slot] = Some(Pending {
            frame,
            submission,
            ready,
        });
    }

    /// Récupère les résultats disponibles sans attendre.
    pub fn collect(&mut self, device: &wgpu::Device) -> Vec<GpuSample> {
        let _ = device.poll(wgpu::PollType::Poll);
        (0..RING)
            .filter_map(|slot| {
                if self.is_ready(slot) {
                    self.take(slot)
                } else {
                    None
                }
            })
            .collect()
    }

    /// Attend et retourne tous les résultats encore en vol (fin de run).
    pub fn drain(&mut self, device: &wgpu::Device) -> Vec<GpuSample> {
        for slot in 0..RING {
            if let Some(pending) = &self.pending[slot] {
                let _ = device.poll(wgpu::PollType::Wait {
                    submission_index: Some(pending.submission.clone()),
                    timeout: Some(GPU_WAIT_TIMEOUT),
                });
            }
        }
        let started = std::time::Instant::now();
        while (0..RING).any(|slot| self.pending[slot].is_some() && !self.is_ready(slot))
            && started.elapsed() < GPU_WAIT_TIMEOUT
        {
            let _ = device.poll(wgpu::PollType::Poll);
            std::thread::yield_now();
        }
        self.collect(device)
    }

    fn is_ready(&self, slot: usize) -> bool {
        self.pending[slot]
            .as_ref()
            .is_some_and(|p| p.ready.load(Ordering::Acquire))
    }

    fn take(&mut self, slot: usize) -> Option<GpuSample> {
        let pending = self.pending[slot].take()?;
        let ticks: Vec<u64> = {
            let view = self.readback[slot].slice(..).get_mapped_range().ok()?;
            let (chunks, _) = view.as_chunks::<8>();
            chunks.iter().map(|c| u64::from_le_bytes(*c)).collect()
        };
        self.readback[slot].unmap();
        Some(decode(pending.frame, &ticks, self.period_ns))
    }
}

fn decode(frame: u64, ticks: &[u64], period_ns: f64) -> GpuSample {
    let ms = |a: u32, b: u32| {
        ticks[b as usize].saturating_sub(ticks[a as usize]) as f64 * period_ns / 1.0e6
    };
    let mut pass_ms = [0.0; PASS_COUNT];
    for (slot, value) in pass_ms.iter_mut().enumerate() {
        let (begin, end) = pass_queries(slot);
        *value = ms(begin, end);
    }
    GpuSample {
        frame,
        total_ms: ms(frame_begin(), frame_end()),
        pass_ms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_is_declared() {}

    #[test]
    fn query_layout_is_contiguous() {
        assert_eq!(QUERY_COUNT, 16);
        assert_eq!(pass_queries(0), (1, 2));
        assert_eq!(pass_queries(PASS_COUNT - 1).1 + 1, frame_end());
    }

    #[test]
    fn decode_converts_ticks_to_milliseconds() {
        let mut ticks = vec![0u64; QUERY_COUNT as usize];
        ticks[frame_end() as usize] = 2_000_000; // 2e6 ticks de 1 ns = 2 ms
        ticks[2] = 500_000;
        let s = decode(7, &ticks, 1.0);
        assert_eq!(s.frame, 7);
        assert!((s.total_ms - 2.0).abs() < 1e-12);
        assert!((s.pass_ms[0] - 0.5).abs() < 1e-12);
    }
}
