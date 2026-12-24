//! `CommandEncoder::finish` de la scène sur un fil à part (CA-192). La traduction des commandes par wgpu et le pilote
//! (environ 0,2 ms) se recouvre ainsi avec l'attente de l'image de la swapchain (D46), où le fil de rendu est bloqué :
//! mêmes commandes, même ordre, même soumission unique. Un travail à la fois ; sans fil, `finish` se fait sur place.

use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::thread::JoinHandle;

use crate::profiling::{Zone, zone};

type Job = (wgpu::CommandEncoder, SyncSender<wgpu::CommandBuffer>);

/// Tampon de commandes en cours de fermeture, à reprendre par [`Finishing::wait`]. L'abandonner est sans effet sur
/// les images suivantes.
pub(crate) enum Finishing {
    Done(wgpu::CommandBuffer),
    Running(Receiver<wgpu::CommandBuffer>),
}

impl Finishing {
    /// Attend la fin au besoin. `None` : le fil s'est arrêté sans rendre le tampon (`finish` a paniqué).
    pub(crate) fn wait(self) -> Option<wgpu::CommandBuffer> {
        match self {
            Self::Done(commands) => Some(commands),
            Self::Running(done) => done.recv().ok(),
        }
    }
}

pub(crate) struct Finisher {
    jobs: Option<Sender<Job>>,
    thread: Option<JoinHandle<()>>,
}

fn finish(encoder: wgpu::CommandEncoder) -> wgpu::CommandBuffer {
    let _wgpu = zone(Zone::Wgpu);
    encoder.finish()
}

impl Finisher {
    pub(crate) fn new() -> Self {
        let (jobs, incoming) = channel::<Job>();
        let spawned = std::thread::Builder::new()
            .name("scene-finish".to_owned())
            .spawn(move || {
                for (encoder, done) in incoming {
                    // Personne n'attend plus (image abandonnée) : le tampon est détruit sans être soumis.
                    let _ = done.send(finish(encoder));
                }
            });
        match spawned {
            Ok(thread) => Self {
                jobs: Some(jobs),
                thread: Some(thread),
            },
            Err(e) => {
                log::warn!(
                    "fil de fermeture des commandes absent, fermeture sur le fil de rendu : {e}"
                );
                Self {
                    jobs: None,
                    thread: None,
                }
            }
        }
    }

    pub(crate) fn start(&self, encoder: wgpu::CommandEncoder) -> Finishing {
        let Some(jobs) = &self.jobs else {
            return Finishing::Done(finish(encoder));
        };
        let (done, result) = sync_channel(1);
        match jobs.send((encoder, done)) {
            Ok(()) => Finishing::Running(result),
            Err(returned) => Finishing::Done(finish(returned.0.0)),
        }
    }
}

impl Drop for Finisher {
    /// Ferme la file puis attend le fil : aucun appel wgpu ne survit au device.
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            log::error!("le fil de fermeture des commandes a paniqué");
        }
    }
}
