//! `CommandEncoder::finish` de la scène sur un fil à part (CA-192). La traduction des commandes par wgpu et le pilote
//! (environ 0,2 ms) se recouvre ainsi avec l'attente de l'image de la swapchain (D46), où le fil de rendu est bloqué :
//! mêmes commandes, même ordre, même soumission unique. Un travail à la fois ; sans fil, `finish` se fait sur place.
//! Une panique de `finish` est reprise sur le fil de rendu : comme sans ce fil, elle arrête le programme.

use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::thread::JoinHandle;

use crate::profiling::{Zone, zone};

type Finished = std::thread::Result<wgpu::CommandBuffer>;
type Job = (wgpu::CommandEncoder, SyncSender<Finished>);

/// Tampon de commandes en cours de fermeture, à reprendre par [`Finishing::wait`]. L'abandonner est sans effet sur
/// les images suivantes.
pub(crate) enum Finishing {
    Done(wgpu::CommandBuffer),
    Running(Receiver<Finished>),
}

impl Finishing {
    /// Attend la fin au besoin. Panique si `finish` a paniqué : jamais d'image soumise sans sa scène.
    pub(crate) fn wait(self) -> wgpu::CommandBuffer {
        match self {
            Self::Done(commands) => commands,
            Self::Running(done) => match done.recv() {
                Ok(Ok(commands)) => commands,
                Ok(Err(panic)) => resume_unwind(panic),
                Err(_) => panic!("fil de fermeture des commandes arrêté sans résultat"),
            },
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
                    let _ = done.send(catch_unwind(AssertUnwindSafe(|| finish(encoder))));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_of_finish_is_raised_again_on_the_waiting_thread() {
        let (done, result) = sync_channel::<Finished>(1);
        done.send(Err(Box::new("pilote"))).expect("envoi");
        let raised = catch_unwind(AssertUnwindSafe(|| Finishing::Running(result).wait()));
        let payload = raised.expect_err("panique reprise");
        assert_eq!(payload.downcast_ref::<&str>(), Some(&"pilote"));
    }
}
