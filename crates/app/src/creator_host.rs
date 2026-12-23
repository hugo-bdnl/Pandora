//! Branchement du créateur au produit : l'évaluation se fait sur un fil à part (la réserve du fil de rendu est de
//! 0,15 ms et un monde porte 10⁴ objets), à la saisie et non à chaque image.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use pandora_events::{EventLog, Registries};
use pandora_model::{EventId, ObjectId, PropertyKey, Selection, keys};
use pandora_ui::creator::{BodyInfo, CreatorEvaluation, Draft, HostFeed};
use pandora_ui::{EventStatusesView, Ui};
use pandora_world::PublishView;

use crate::creator_eval::{Equilibrium, body_info, equilibrium_of, evaluate_draft, with_context};
use crate::creator_preview::OrbitPreview;

/// Quand le temps défile ou que le monde avance, une saisie inchangée est réévaluée au plus à cette période.
const REFRESH: Duration = Duration::from_millis(250);

struct Job {
    view: Arc<PublishView>,
    t_tdb_s: f64,
    draft: Option<Draft>,
    equilibrium_of: Option<ObjectId>,
}

#[derive(Default)]
struct Done {
    evaluation: Option<(CreatorEvaluation, Option<OrbitPreview>)>,
    equilibrium: Option<Equilibrium>,
}

/// Ce qui déclenche une évaluation immédiate, et ce qui n'en déclenche qu'une par période.
#[derive(Clone, Copy, PartialEq, Default)]
struct Sent {
    revision: Option<u64>,
    selected: Option<ObjectId>,
    view: usize,
    t_bits: u64,
}

fn run(registries: Arc<Registries>, jobs: Receiver<Job>, done: Sender<Done>) {
    while let Ok(mut job) = jobs.recv() {
        // Seule la dernière demande compte.
        while let Ok(newer) = jobs.try_recv() {
            job = newer;
        }
        let out = with_context(&job.view, &registries, job.t_tdb_s, |ctx| Done {
            evaluation: job.draft.as_ref().map(|d| evaluate_draft(d, ctx)),
            equilibrium: job.equilibrium_of.and_then(|id| equilibrium_of(id, ctx)),
        });
        if done.send(out).is_err() {
            return;
        }
    }
}

/// Ce que l'image connaît du monde ; la vue est relue à chaque image, jamais gardée.
pub struct FrameInput<'a> {
    pub view: Option<Arc<PublishView>>,
    /// Date présentée.
    pub t_tdb_s: f64,
    pub selected: Option<Selection>,
    pub log: &'a EventLog,
    pub statuses: &'a EventStatusesView,
}

impl FrameInput<'_> {
    fn selected_object(&self) -> Option<ObjectId> {
        match self.selected {
            Some(Selection::Object(id)) => Some(id),
            _ => None,
        }
    }
}

pub struct CreatorHost {
    jobs: Sender<Job>,
    done: Receiver<Done>,
    sent: Sent,
    sent_at: Option<Instant>,
    evaluation: Option<CreatorEvaluation>,
    equilibrium: Option<Equilibrium>,
    preview: Option<OrbitPreview>,
    revisions: u64,
}

impl CreatorHost {
    pub fn new(registries: Arc<Registries>) -> Self {
        let (jobs, job_rx) = channel();
        let (done_tx, done) = channel();
        let spawned = std::thread::Builder::new()
            .name("creator-eval".to_owned())
            .spawn(move || run(registries, job_rx, done_tx));
        if let Err(e) = spawned {
            log::error!("fil d'évaluation du créateur absent : {e}");
        }
        Self {
            jobs,
            done,
            sent: Sent::default(),
            sent_at: None,
            evaluation: None,
            equilibrium: None,
            preview: None,
            revisions: 0,
        }
    }

    /// Aperçu à tracer : présent tant qu'une saisie admise est ouverte.
    pub fn preview(&self) -> Option<&OrbitPreview> {
        self.preview.as_ref()
    }

    pub fn evaluation(&self) -> Option<&CreatorEvaluation> {
        self.evaluation.as_ref()
    }

    fn set_preview(&mut self, next: Option<OrbitPreview>) {
        let unchanged = matches!((&self.preview, &next), (Some(a), Some(b)) if a.same_geometry(b));
        if unchanged {
            return;
        }
        self.preview = next.map(|p| {
            self.revisions += 1;
            OrbitPreview {
                revision: self.revisions,
                ..p
            }
        });
    }

    fn receive(&mut self) {
        while let Ok(done) = self.done.try_recv() {
            self.equilibrium = done.equilibrium.or(self.equilibrium.take());
            let Some((evaluation, preview)) = done.evaluation else {
                continue;
            };
            // Une réponse à une saisie fermée depuis ne rouvre pas l'aperçu.
            if self.sent.revision.is_some() {
                self.evaluation = Some(evaluation);
                self.set_preview(preview);
            }
        }
    }

    /// Avant l'interface : réponse à la saisie, corps sélectionné, vitesse réelle (`None` en pause).
    pub fn before_ui(&mut self, ui: &mut Ui, input: &FrameInput<'_>, actual_warp: Option<f64>) {
        self.receive();
        ui.set_feed(HostFeed {
            evaluation: self.evaluation.clone(),
            body: self.body(input),
            actual_warp_s_per_s: actual_warp,
        });
    }

    /// Après l'interface : la saisie de cette image part à l'évaluation, si elle ou le monde a changé.
    pub fn after_ui(&mut self, ui: &Ui, input: &FrameInput<'_>) {
        let draft = ui.creator_draft();
        // Un champ illisible garde le dernier aperçu ; la fermeture du formulaire le retire.
        if !ui.creator_open() {
            self.sent.revision = None;
            self.evaluation = None;
            self.set_preview(None);
        }
        let Some(view) = &input.view else {
            return;
        };
        let wants_equilibrium = input.selected_object().filter(|id| {
            view.objects().get(*id).is_some_and(|o| {
                o.properties
                    .contains_key(&PropertyKey::new(keys::BOND_ALBEDO))
            })
        });
        if draft.is_none() && wants_equilibrium.is_none() {
            return;
        }
        let next = Sent {
            revision: draft.map(|d| d.revision),
            selected: wants_equilibrium,
            view: Arc::as_ptr(view) as usize,
            t_bits: input.t_tdb_s.to_bits(),
        };
        let asked = next.revision != self.sent.revision || next.selected != self.sent.selected;
        let moved = next != self.sent && self.sent_at.is_none_or(|at| at.elapsed() >= REFRESH);
        if !(asked || moved) {
            return;
        }
        let job = Job {
            view: Arc::clone(view),
            t_tdb_s: input.t_tdb_s,
            draft: draft.cloned(),
            equilibrium_of: wants_equilibrium,
        };
        if self.jobs.send(job).is_ok() {
            self.sent = next;
            self.sent_at = Some(Instant::now());
        }
    }

    /// Le corps sélectionné, pour le panneau et le formulaire de modification.
    fn body(&self, input: &FrameInput<'_>) -> Option<BodyInfo> {
        let view = input.view.as_ref()?;
        let object = view.objects().get(input.selected_object()?)?;
        let skipped: BTreeSet<EventId> = input.statuses.skipped.keys().copied().collect();
        let info = body_info(object, input.log, &skipped, input.t_tdb_s);
        let equilibrium = self
            .equilibrium
            .as_ref()
            .filter(|e| e.object == info.object);
        Some(BodyInfo {
            equilibrium_temperature_k: equilibrium.map(|e| e.temperature_k),
            off_model_inputs: equilibrium.map_or_else(Vec::new, |e| e.off_model_inputs.clone()),
            ..info
        })
    }
}
