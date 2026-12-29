//! Branchement du créateur au produit : l'évaluation se fait sur un fil à part (la réserve du fil de rendu est de
//! 0,15 ms et un monde porte 10⁴ objets), à la saisie et non à chaque image.

use std::collections::BTreeSet;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use pandora_events::{EventLog, Registries};
use pandora_model::{EventId, ObjectId, Selection};
use pandora_ui::creator::{BodyInfo, CreatorEvaluation, Draft, HostFeed};
use pandora_ui::{EventStatusesView, Ui, VisitorAnswer, VisitorDraft};
use pandora_world::PublishView;

use crate::creator_eval::{
    Equilibrium, body_info, equilibrium_of, evaluate_draft, lit_by_two_stars, with_context,
};
use crate::creator_preview::OrbitPreview;
use crate::disruption_host::DisruptionHost;
use crate::supernova_host::SupernovaHost;
use crate::visitor_eval::evaluate_visitor_at;

/// Quand le temps défile ou que le monde avance, une saisie inchangée est réévaluée au plus à cette période.
const REFRESH: Duration = Duration::from_millis(250);

struct Job {
    view: Arc<PublishView>,
    t_tdb_s: f64,
    draft: Option<Draft>,
    visitor: Option<VisitorDraft>,
    /// Corps sélectionné, pour le panneau.
    selected: Option<ObjectId>,
}

#[derive(Default)]
struct Done {
    evaluation: Option<(CreatorEvaluation, Option<OrbitPreview>)>,
    visitor: Option<(VisitorAnswer, Option<OrbitPreview>)>,
    equilibrium: Option<Equilibrium>,
    lit: Option<(ObjectId, bool)>,
}

/// Ce qui déclenche une évaluation immédiate, et ce qui n'en déclenche qu'une par période.
#[derive(Clone, Default)]
struct Sent {
    revision: Option<u64>,
    visitor: Option<u64>,
    selected: Option<ObjectId>,
    /// Référence faible : la vue n'est pas gardée en vie, mais son adresse ne peut pas resservir pour une autre (sinon,
    /// en pause, un monde changé passerait pour le même).
    view: Weak<PublishView>,
    t_bits: u64,
}

impl Sent {
    fn same(&self, other: &Self) -> bool {
        self.revision == other.revision
            && self.visitor == other.visitor
            && self.selected == other.selected
            && self.view.ptr_eq(&other.view)
            && self.t_bits == other.t_bits
    }
}

fn run(registries: Arc<Registries>, jobs: Receiver<Job>, done: Sender<Done>) {
    while let Ok(mut job) = jobs.recv() {
        // Seule la dernière demande compte.
        while let Ok(newer) = jobs.try_recv() {
            job = newer;
        }
        // Le visiteur s'évalue à la date de son événement : son contexte est le sien.
        let visitor = job
            .visitor
            .as_ref()
            .map(|d| evaluate_visitor_at(d, &job.view, &registries, job.t_tdb_s));
        let out = with_context(&job.view, &registries, job.t_tdb_s, |ctx| Done {
            evaluation: job.draft.as_ref().map(|d| evaluate_draft(d, ctx)),
            visitor,
            equilibrium: job.selected.and_then(|id| equilibrium_of(id, ctx)),
            lit: job.selected.map(|id| (id, lit_by_two_stars(id, ctx))),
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
    visitor: Option<VisitorAnswer>,
    equilibrium: Option<Equilibrium>,
    preview: Option<OrbitPreview>,
    revisions: u64,
    lit: Option<(ObjectId, bool)>,
    /// Le fil de calcul a disparu : plus aucune réponse ne viendra.
    lost: bool,
    /// « Forcer la rupture » : offre et prévision, fournies avec le reste de ce que l'image reçoit.
    disruption: DisruptionHost,
    supernova: SupernovaHost,
    registries: Option<Arc<Registries>>,
}

impl CreatorHost {
    pub fn new(registries: Arc<Registries>) -> Self {
        let (jobs, job_rx) = channel();
        let (done_tx, done) = channel();
        let kept = Arc::clone(&registries);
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
            visitor: None,
            equilibrium: None,
            preview: None,
            revisions: 0,
            lit: None,
            lost: false,
            disruption: DisruptionHost::default(),
            supernova: SupernovaHost::default(),
            registries: Some(kept),
        }
    }

    /// Pour les tests : un créateur dont le fil de calcul a disparu.
    pub fn without_worker() -> Self {
        let (jobs, _) = channel();
        let (_, done) = channel();
        Self {
            jobs,
            done,
            sent: Sent::default(),
            sent_at: None,
            evaluation: None,
            visitor: None,
            equilibrium: None,
            preview: None,
            revisions: 0,
            lit: None,
            lost: false,
            disruption: DisruptionHost::default(),
            supernova: SupernovaHost::default(),
            registries: None,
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

    fn lose(&mut self) {
        if !self.lost {
            log::error!("le fil d'évaluation du créateur ne répond plus");
        }
        self.lost = true;
        self.set_preview(None);
    }

    fn receive(&mut self) {
        loop {
            let done = match self.done.try_recv() {
                Ok(done) => done,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => return self.lose(),
            };
            self.equilibrium = done.equilibrium.or(self.equilibrium.take());
            self.lit = done.lit.or(self.lit);
            if let Some((answer, preview)) = done.visitor
                && self.sent.visitor.is_some()
            {
                self.visitor = Some(answer);
                self.set_preview(preview);
            }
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
        if let Some(registries) = &self.registries {
            let selected = input.selected_object();
            self.disruption
                .before_ui(ui, input.view.as_ref(), selected, registries, input.t_tdb_s);
            self.supernova
                .before_ui(ui, input.view.as_ref(), selected, registries, input.t_tdb_s);
        }
        ui.set_visitor_feed(self.visitor.clone(), self.lost);
        ui.set_feed(HostFeed {
            evaluation: self.evaluation.clone(),
            body: self.body(input),
            actual_warp_s_per_s: actual_warp,
            evaluator_lost: self.lost,
        });
    }

    /// Après l'interface : la saisie de cette image part à l'évaluation, si elle ou le monde a changé.
    pub fn after_ui(&mut self, ui: &Ui, input: &FrameInput<'_>) {
        let draft = ui.creator_draft();
        let visitor = ui.visitor_draft();
        // Un champ illisible garde le dernier aperçu ; la fermeture du formulaire le retire.
        if !ui.creator_open() {
            self.sent.revision = None;
            self.evaluation = None;
        }
        if !ui.visitor_form_open() {
            self.sent.visitor = None;
            self.visitor = None;
        }
        if !ui.creator_open() && !ui.visitor_form_open() {
            self.set_preview(None);
        }
        let Some(view) = &input.view else {
            return;
        };
        let selected = input
            .selected_object()
            .filter(|id| view.objects().get(*id).is_some());
        if draft.is_none() && visitor.is_none() && selected.is_none() {
            return;
        }
        let next = Sent {
            revision: draft.map(|d| d.revision),
            visitor: visitor.map(|d| d.revision),
            selected,
            view: Arc::downgrade(view),
            t_bits: input.t_tdb_s.to_bits(),
        };
        let asked = next.revision != self.sent.revision
            || next.visitor != self.sent.visitor
            || next.selected != self.sent.selected;
        let moved = !next.same(&self.sent) && self.sent_at.is_none_or(|at| at.elapsed() >= REFRESH);
        if !(asked || moved) {
            return;
        }
        let job = Job {
            view: Arc::clone(view),
            t_tdb_s: input.t_tdb_s,
            draft: draft.cloned(),
            visitor: visitor.cloned(),
            selected,
        };
        if self.jobs.send(job).is_ok() {
            self.sent = next;
            self.sent_at = Some(Instant::now());
        } else {
            self.lose();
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
            lit_by_two_stars: self.lit == Some((info.object, true)),
            equilibrium_temperature_k: equilibrium.map(|e| e.temperature_k),
            off_model_inputs: equilibrium.map_or_else(Vec::new, |e| e.off_model_inputs.clone()),
            ..info
        })
    }
}
