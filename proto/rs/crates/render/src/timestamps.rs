//! Timestamps GPU par passe (F1/F2) : un jeu de requêtes par emplacement, anneau de tampons de relecture asynchrone.
//! Le graphe écrit les horodatages ; les résultats arrivent avec quelques frames de retard.
//!
//! Alignement frame / mesure (défaut G1 corrigé en G5) : résoudre les requêtes dans la commande qui vient d'écrire
//! l'horodatage de fin laissait, sur Vulkan, la copie des résultats devancer l'écriture de la dernière requête (aucune
//! barrière n'existe entre une écriture d'horodatage et `vkCmdCopyQueryPoolResults`) : la dernière valeur restait celle
//! de l'utilisation précédente de l'emplacement, soit 4 frames plus tôt. Les requêtes de la frame N sont donc résolues
//! dans la commande de la frame N + `LAG`, après attente CPU de la fin de la soumission de la frame N ; deux frames
//! au plus sont en vol. Chaque mesure porte le numéro de SA frame (`GpuSample::frame`).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::device::GPU_WAIT_TIMEOUT;
use crate::frame_graph::PASS_NAMES;

/// Nombre d'emplacements de passe (dont `ui`).
pub const PASS_COUNT: usize = PASS_NAMES.len();
/// Requêtes par frame : début, (début, fin) par passe, fin.
pub const QUERY_COUNT: u32 = (2 + 2 * PASS_COUNT) as u32;
const RING: usize = 4;
/// Retard (en frames) entre l'enregistrement des requêtes et leur résolution.
const LAG: u64 = 2;
const RESOLVE_BYTES: u64 = 256; // alignement imposé au décalage de résolution
const READ_BYTES: u64 = QUERY_COUNT as u64 * 8;

/// Durées GPU d'une frame.
#[derive(Debug, Clone, PartialEq)]
pub struct GpuSample {
    pub frame: u64,
    pub total_ms: f64,
    pub pass_ms: [f64; PASS_COUNT],
}

/// Résolution faite : copie vers le tampon de relecture soumise, mappage demandé.
struct Resolved {
    submission: wgpu::SubmissionIndex,
    ready: Arc<AtomicBool>,
}

struct Pending {
    frame: u64,
    /// Soumission qui a écrit les requêtes.
    recorded: wgpu::SubmissionIndex,
    resolved: Option<Resolved>,
}

pub struct TimestampProfiler {
    /// Un jeu de requêtes PAR emplacement : les frames en vol ne partagent jamais de requêtes.
    query_sets: Vec<wgpu::QuerySet>,
    resolve: Vec<wgpu::Buffer>,
    readback: Vec<wgpu::Buffer>,
    pending: Vec<Option<Pending>>,
    /// Emplacements à résoudre dans la commande en cours d'enregistrement (fin de soumission déjà attendue).
    due: Vec<usize>,
    /// Emplacements résolus dans la commande en cours d'enregistrement (finalisés par `after_submit`).
    resolving: Vec<usize>,
    period_ns: f64,
    device: wgpu::Device,
    queue: wgpu::Queue,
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

fn wait_for(device: &wgpu::Device, submission: &wgpu::SubmissionIndex) {
    let _ = device.poll(wgpu::PollType::Wait {
        submission_index: Some(submission.clone()),
        timeout: Some(GPU_WAIT_TIMEOUT),
    });
}

impl TimestampProfiler {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let query_sets = (0..RING)
            .map(|_| {
                device.create_query_set(&wgpu::QuerySetDescriptor {
                    label: Some("timestamps"),
                    ty: wgpu::QueryType::Timestamp,
                    count: QUERY_COUNT,
                })
            })
            .collect();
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
            query_sets,
            resolve,
            readback,
            pending: (0..RING).map(|_| None).collect(),
            due: Vec::new(),
            resolving: Vec::new(),
            period_ns: f64::from(queue.get_timestamp_period()),
            device: device.clone(),
            queue: queue.clone(),
        };
        profiler.warm_up();
        profiler
    }

    /// Passe à vide chaque emplacement une fois (écriture, résolution, copie, mappage) : sans cela, les
    /// RING premières frames reviennent à zéro (constaté avec wgpu 30.0.1).
    fn warm_up(&self) {
        for slot in 0..RING {
            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("ts-warmup"),
                });
            for index in 0..QUERY_COUNT {
                encoder.write_timestamp(&self.query_sets[slot], index);
            }
            self.encode_resolve(&mut encoder, slot);
            self.queue.submit([encoder.finish()]);
            self.readback[slot]
                .slice(..)
                .map_async(wgpu::MapMode::Read, |_| {});
            let _ = self.device.poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(GPU_WAIT_TIMEOUT),
            });
            self.readback[slot].unmap();
        }
    }

    /// Jeu de requêtes de l'emplacement `slot` (celui rendu par `begin_frame`).
    pub fn query_set(&self, slot: usize) -> &wgpu::QuerySet {
        &self.query_sets[slot]
    }

    /// Réserve l'emplacement de la frame ; attend (et retourne) le résultat de l'ancienne frame qui l'occupait.
    pub fn begin_frame(&mut self, frame: u64) -> (usize, Option<GpuSample>) {
        let slot = (frame % RING as u64) as usize;
        // Ancienne frame jamais résolue (frame intermédiaire absente) : résolution autonome.
        self.flush_unresolved(Some(slot));
        if let Some(resolved) = self.pending[slot]
            .as_ref()
            .and_then(|p| p.resolved.as_ref())
        {
            // Attente de LA soumission de résolution de l'ancienne frame, pas de tout le device.
            wait_for(&self.device, &resolved.submission);
            self.wait_ready(slot);
        }
        // Résultat perdu (GPU bloqué) : mesure abandonnée, le chien de garde de l'application tranche.
        let old = self.take_if_ready(slot);
        self.pending[slot] = None;
        // Frames d'au moins `LAG` frames plus anciennes : attente CPU de la fin de leur soumission (hors du chrono de
        // soumission de l'appelant), résolution dans la commande de cette frame.
        self.due = (0..RING)
            .filter(|&s| {
                self.pending[s]
                    .as_ref()
                    .is_some_and(|p| p.resolved.is_none() && p.frame + LAG <= frame)
            })
            .collect();
        for &s in &self.due {
            if let Some(p) = &self.pending[s] {
                wait_for(&self.device, &p.recorded);
            }
        }
        (slot, old)
    }

    /// À appeler dans la commande de la frame en cours : résout les requêtes des frames désignées par `begin_frame`.
    pub fn encode_deferred_resolve(&mut self, encoder: &mut wgpu::CommandEncoder) {
        self.resolving = std::mem::take(&mut self.due);
        for &slot in &self.resolving {
            self.encode_resolve(encoder, slot);
        }
    }

    fn encode_resolve(&self, encoder: &mut wgpu::CommandEncoder, slot: usize) {
        encoder.resolve_query_set(
            &self.query_sets[slot],
            0..QUERY_COUNT,
            &self.resolve[slot],
            0,
        );
        encoder.copy_buffer_to_buffer(&self.resolve[slot], 0, &self.readback[slot], 0, READ_BYTES);
    }

    /// Demande le mappage du tampon de relecture de `slot` et note la résolution comme soumise.
    fn mark_resolved(&mut self, slot: usize, submission: wgpu::SubmissionIndex) {
        let ready = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&ready);
        self.readback[slot]
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                if result.is_ok() {
                    flag.store(true, Ordering::Release);
                }
            });
        if let Some(p) = &mut self.pending[slot] {
            p.resolved = Some(Resolved { submission, ready });
        }
    }

    /// À appeler après `queue.submit` de la frame `frame` (emplacement `slot`).
    pub fn after_submit(&mut self, slot: usize, frame: u64, submission: wgpu::SubmissionIndex) {
        for resolved in std::mem::take(&mut self.resolving) {
            self.mark_resolved(resolved, submission.clone());
        }
        self.pending[slot] = Some(Pending {
            frame,
            recorded: submission,
            resolved: None,
        });
    }

    /// Résout, dans une soumission autonome, les frames en attente (`only` : un seul emplacement).
    fn flush_unresolved(&mut self, only: Option<usize>) {
        let slots: Vec<usize> = (0..RING)
            .filter(|&s| only.is_none_or(|o| o == s))
            .filter(|&s| {
                self.pending[s]
                    .as_ref()
                    .is_some_and(|p| p.resolved.is_none())
            })
            .collect();
        if slots.is_empty() {
            return;
        }
        for &slot in &slots {
            if let Some(p) = &self.pending[slot] {
                wait_for(&self.device, &p.recorded);
            }
        }
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ts-flush"),
            });
        for &slot in &slots {
            self.encode_resolve(&mut encoder, slot);
        }
        let submission = self.queue.submit([encoder.finish()]);
        for slot in slots {
            self.mark_resolved(slot, submission.clone());
        }
    }

    fn wait_ready(&self, slot: usize) {
        let started = std::time::Instant::now();
        while !self.is_ready(slot) && started.elapsed() < GPU_WAIT_TIMEOUT {
            let _ = self.device.poll(wgpu::PollType::Poll);
            std::thread::yield_now();
        }
    }

    /// Récupère les résultats disponibles sans attendre.
    pub fn collect(&mut self) -> Vec<GpuSample> {
        let _ = self.device.poll(wgpu::PollType::Poll);
        (0..RING)
            .filter_map(|slot| self.take_if_ready(slot))
            .collect()
    }

    /// Attend et retourne tous les résultats encore en vol (fin de run).
    pub fn drain(&mut self) -> Vec<GpuSample> {
        self.flush_unresolved(None);
        for slot in 0..RING {
            if let Some(r) = self.pending[slot]
                .as_ref()
                .and_then(|p| p.resolved.as_ref())
            {
                wait_for(&self.device, &r.submission);
                self.wait_ready(slot);
            }
        }
        self.collect()
    }

    fn is_ready(&self, slot: usize) -> bool {
        self.pending[slot]
            .as_ref()
            .and_then(|p| p.resolved.as_ref())
            .is_some_and(|r| r.ready.load(Ordering::Acquire))
    }

    fn take_if_ready(&mut self, slot: usize) -> Option<GpuSample> {
        if !self.is_ready(slot) {
            return None;
        }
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
