//! Formulaires d'événement (lot U3c, plan U3 § 2.4) : modifier un corps, créer un objet, supprimer un corps, régler la
//! fidélité (section « Avancé », décision Q2). Chaque formulaire a un modèle pur (`model`) et une charge utile pure
//! (`submission`, `commands`) ; `show` dessine la fenêtre et rend les commandes, que l'hôte route (le formulaire
//! n'applique rien lui-même).
//!
//! Le temps se met en pause pendant la saisie (D76) : `open` émet `Pause(true)` si le temps défilait, `submit` et
//! `close` émettent `Pause(false)` si c'est ce formulaire qui avait mis la pause.

pub mod advance;
pub mod creator;
pub mod disrupt;
pub mod draw;
mod draw_body;
pub mod fidelity;
pub mod input;
pub mod modify;
pub mod number;
pub mod refusal;
pub mod remove;
pub mod spawn;
mod spawn_aid;
mod spawn_input;
pub mod supernova;
pub mod visitor;
mod watch;
pub mod when;

use std::collections::BTreeSet;

use pandora_i18n::Catalog;
use pandora_model::{EventId, ObjectId, Selection};

use crate::advance::{Estimates, tx29};
use crate::command::UiCommand;
use crate::creator::{BodyInfo, CoreRefusal, CreatorKind, Draft, HostFeed};
use crate::demo::fresh_notices;
use crate::disruption::DisruptionFeed;
use crate::event_index::EventIndex;
use crate::names::is_cluster;
use crate::supernova::{Request as SupernovaRequest, SupernovaFeed};
use crate::ui::{HostNoticeView, NoticeSeverity, UiView};
use crate::visitor::{VisitorAnswer, VisitorDraft};

pub use number::parse_number;
pub use refusal::{Field, FormRefusal, Reason};
pub use watch::ImpactWatch;

use self::draw::Action;
use self::when::{NOW_POLICY, NowPolicy, PauseInfo, Submission};

/// Types d'événement que les formulaires produisent : égaux aux `KIND` de `content` (test d2 du lot U3d).
pub mod kinds {
    pub const MODIFY_BODY: &str = "modify-body";
    pub const SPAWN_BODY: &str = "spawn-body";
    pub const REMOVE_BODY: &str = "remove-body";
    pub const SET_FIDELITY: &str = "set-fidelity";
    pub const DISRUPTION: &str = "disruption";
    pub const CREATE_BODY: &str = "create-body";
    pub const CREATE_SYSTEM: &str = "create-system";
    pub const SUPERNOVA: &str = "supernova";
}

/// Formulaire à ouvrir.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FormRequest {
    /// « Avancer… », prérempli sur la date donnée (TX-24, TX-31) ou sur 100 ans.
    Advance(Option<f64>),
    /// Modifier l'objet (EF-16 à EF-19).
    Modify(ObjectId),
    /// Créer un astéroïde ou un météore (EF-21 à EF-23).
    Spawn(spawn::SmallBody),
    /// Créer un projectile visé sur l'objet (EF-23).
    Aim(ObjectId),
    /// Supprimer l'objet (EF-20).
    Remove(ObjectId),
    /// Fidélité de la région (décision Q2).
    Fidelity,
    /// Forcer la rupture de l'astre (EF-65).
    Disrupt(ObjectId),
    /// Forcer une supernova (EF-56).
    Supernova(ObjectId),
    /// « Détruire » un astre cité par une supernova (EF-56 (7), PO-9).
    Destroy(ObjectId),
    /// Créer une étoile ou une planète de la liste de D154 (spec 005 P1, P2).
    Create(CreatorKind),
    /// Créer un visiteur interstellaire (EF-39).
    Visitor,
}

fn request_id() -> egui::Id {
    egui::Id::new("pandora-ui-form-request")
}

/// Demande l'ouverture d'un formulaire depuis un autre panneau (inspecteur, onglet « Créer ») : la demande est lue par
/// `show` dans la même image ou la suivante.
pub fn request_open(ctx: &egui::Context, request: FormRequest) {
    ctx.data_mut(|data| data.insert_temp(request_id(), Some(request)));
}

/// Formulaire ouvert.
#[derive(Debug, Clone, PartialEq)]
pub enum Form {
    Modify(modify::ModifyState),
    Spawn(spawn::SpawnState),
    Remove(remove::RemoveState),
    Fidelity(fidelity::FidelityState),
    Creator(Box<creator::CreatorState>),
    Advance(advance::AdvanceState),
    Disrupt(disrupt::DisruptState),
    Supernova(supernova::SupernovaState),
    Visitor(Box<visitor::VisitorState>),
}

/// Pause du temps mise par le formulaire (D76) et ce qui l'annule.
#[derive(Debug, Default, Clone, PartialEq)]
struct PauseTracking {
    paused_by_form: bool,
    /// L'hôte a appliqué la pause (la commande joue à l'image suivante).
    seen_paused: bool,
    /// Vitesse demandée notée quand la pause est apparue ; un changement est une action de l'utilisateur. L'instant
    /// publié n'est pas lu : il bouge pendant un rejeu en pause sans que l'utilisateur ait agi (revue U3, M3).
    baseline_warp: Option<f64>,
}

/// Formulaire ouvert et ses champs ; fermé par défaut.
#[derive(Debug, Default, PartialEq)]
pub struct FormState {
    form: Option<Form>,
    pause: PauseTracking,
    watches: Vec<ImpactWatch>,
    refusal: Option<FormRefusal>,
    /// Saisie jugée par `refusal` (formulaires d'astre et de visiteur) : une autre saisie l'efface.
    refused_input: Option<String>,
    /// Notices de l'image précédente : sert à reconnaître un `Rejected` arrivé depuis (A-37).
    seen_notices: Vec<HostNoticeView>,
    /// Ce que l'hôte sait du corps sélectionné et répond à la saisie du créateur.
    feed: HostFeed,
    /// Dernier numéro de saisie donné : unique pour la session.
    revisions: u64,
    /// Attentes estimées pour le formulaire « Avancer… ».
    estimates: Option<Estimates>,
    /// Départ de la partie, pour le même formulaire.
    departure_tdb_s: Option<f64>,
    /// Rupture : astre qui l'offre et prévision de l'hôte.
    disruption: DisruptionFeed,
    /// Supernova : étoile qui l'offre.
    supernova_offered: Option<ObjectId>,
    out_of_reach: Option<ObjectId>,
}

fn build(
    request: FormRequest,
    view: &UiView<'_>,
    catalog: &Catalog,
    body: Option<&BodyInfo>,
) -> Option<Form> {
    let selected = match view.selected {
        Some(Selection::Object(id)) => Some(id),
        _ => None,
    };
    let exists = |id: ObjectId| view.objects.get(id).is_some().then_some(id);
    Some(match request {
        // Un amas n'est plus un astre du créateur : seuls les champs d'un corps restent.
        FormRequest::Modify(id) => match body.filter(|b| {
            b.object == id && b.creator && view.objects.get(id).is_some_and(|o| !is_cluster(o))
        }) {
            Some(info) => Form::Creator(Box::new(creator::CreatorState::modify(
                view, catalog, info,
            )?)),
            None => Form::Modify(modify::ModifyState::new(view, id)?.localized(catalog.lang())),
        },
        FormRequest::Create(kind) => {
            Form::Creator(Box::new(creator::CreatorState::create(view, catalog, kind)))
        }
        FormRequest::Spawn(body) => {
            Form::Spawn(spawn::SpawnState::small(view, selected, body).with_default_name(catalog))
        }
        FormRequest::Aim(id) => {
            Form::Spawn(spawn::SpawnState::aimed_at(view, exists(id)?).with_default_name(catalog))
        }
        FormRequest::Remove(id) => Form::Remove(remove::RemoveState::new(exists(id)?)),
        FormRequest::Fidelity => Form::Fidelity(fidelity::FidelityState::new(view)?),
        FormRequest::Disrupt(id) => Form::Disrupt(disrupt::DisruptState::new(exists(id)?)),
        FormRequest::Destroy(id) => Form::Disrupt(disrupt::DisruptState::destroy(exists(id)?)),
        FormRequest::Supernova(id) => Form::Supernova(supernova::SupernovaState::new(exists(id)?)),
        FormRequest::Visitor => Form::Visitor(Box::new(visitor::VisitorState::new(view, catalog))),
        FormRequest::Advance(target) => Form::Advance(advance::AdvanceState::new(view, target)),
    })
}

impl FormState {
    /// Formulaire ouvert, s'il y en a un.
    pub fn form(&self) -> Option<&Form> {
        self.form.as_ref()
    }

    pub fn form_mut(&mut self) -> Option<&mut Form> {
        self.form.as_mut()
    }

    /// Corps créés avec la case « Mettre en pause à l'impact » cochée (Q4), dans l'ordre de création.
    pub fn impact_watches(&self) -> &[ImpactWatch] {
        &self.watches
    }

    /// Retire toutes les surveillances d'impact : l'hôte vient de remplacer le monde (partie chargée, scénario importé),
    /// leurs événements n'existent plus (A-37).
    pub fn clear_watches(&mut self) {
        self.watches.clear();
    }

    /// Ajoute une surveillance d'impact construite hors du formulaire (tir du directeur de démonstration, A-37).
    pub(crate) fn add_watch(&mut self, watch: ImpactWatch) {
        self.watches.push(watch);
    }

    /// Dernier refus local, affiché dans la fenêtre.
    pub fn refusal(&self) -> Option<&FormRefusal> {
        self.refusal.as_ref()
    }

    /// Ouvre (ou remplace) le formulaire de `request`. Rend `Pause(true)` quand le temps défile et que la politique
    /// est « pause pendant la saisie » (D76). Un objet disparu ouvre rien.
    pub fn open(
        &mut self,
        request: FormRequest,
        view: &UiView<'_>,
        catalog: &Catalog,
    ) -> Vec<UiCommand> {
        let Some(form) = build(request, view, catalog, self.feed.body.as_ref()) else {
            return Vec::new();
        };
        let was_open = self.form.is_some();
        self.form = Some(form);
        self.refusal = None;
        if was_open || NOW_POLICY != NowPolicy::PauseWhileEditing || view.paused {
            return Vec::new();
        }
        self.pause = PauseTracking {
            paused_by_form: true,
            ..PauseTracking::default()
        };
        vec![UiCommand::Pause(true)]
    }

    /// Ce que l'hôte fournit avant l'image : réponse à la saisie et corps sélectionné.
    pub fn set_feed(&mut self, feed: HostFeed) {
        self.feed = feed;
    }

    pub fn feed(&self) -> &HostFeed {
        &self.feed
    }

    /// Ce que l'hôte sait de la rupture, avant l'image.
    pub fn set_disruption_feed(&mut self, feed: DisruptionFeed) {
        self.disruption = feed;
        if let (Some(Form::Disrupt(state)), Some(forecast)) = (&mut self.form, feed.forecast)
            && forecast.object == state.object
        {
            state.forecast = Some(forecast);
        }
    }

    /// Astre qui offre « Forcer la rupture ».
    pub fn disruption_offered(&self) -> Option<ObjectId> {
        self.disruption.offered
    }

    /// Astre dont le formulaire ouvert attend la prévision.
    pub fn disruption_target(&self) -> Option<ObjectId> {
        match &self.form {
            Some(Form::Disrupt(state)) => Some(state.object),
            _ => None,
        }
    }

    /// Le formulaire ouvert est-il « Détruire » ?
    pub fn disruption_destroys(&self) -> bool {
        matches!(&self.form, Some(Form::Disrupt(state)) if state.destroy)
    }

    /// Ce que l'hôte sait de la supernova, avant l'image.
    pub fn set_supernova_feed(&mut self, feed: SupernovaFeed) {
        self.supernova_offered = feed.offered;
        self.out_of_reach = feed.out_of_reach;
        if let (Some(Form::Supernova(state)), Some(forecast)) = (&mut self.form, &feed.forecast) {
            state.accept(forecast);
        }
    }

    /// Astre sélectionné hors de la zone visitable.
    pub fn out_of_reach(&self) -> Option<ObjectId> {
        self.out_of_reach
    }

    /// Étoile qui offre « Forcer une supernova ».
    pub fn supernova_offered(&self) -> Option<ObjectId> {
        self.supernova_offered
    }

    /// Ce que le formulaire ouvert demande au moteur ; `None` sans formulaire ou sur une saisie refusée.
    pub fn supernova_request(&self, speed_max_m_per_s: f64) -> Option<SupernovaRequest> {
        match &self.form {
            Some(Form::Supernova(state)) => state.request(speed_max_m_per_s),
            _ => None,
        }
    }

    /// Attentes estimées, fournies avant l'image.
    pub fn set_advance_info(&mut self, estimates: Option<Estimates>, departure_tdb_s: Option<f64>) {
        (self.estimates, self.departure_tdb_s) = (estimates, departure_tdb_s);
    }

    /// Date d'arrivée valide du formulaire « Avancer… », à estimer par l'hôte.
    pub fn advance_target(&self, view: &UiView<'_>) -> Option<f64> {
        match &self.form {
            Some(Form::Advance(state)) => advance::target_of(state, view).ok(),
            _ => None,
        }
    }

    /// Saisie du créateur à évaluer par l'hôte.
    pub fn creator_draft(&self) -> Option<&Draft> {
        match &self.form {
            Some(Form::Creator(state)) => state.draft(),
            _ => None,
        }
    }

    /// Saisie d'un visiteur à évaluer par l'hôte.
    pub fn visitor_draft(&self) -> Option<&VisitorDraft> {
        match &self.form {
            Some(Form::Visitor(state)) => state.draft(),
            _ => None,
        }
    }

    /// Réponse de l'hôte à la saisie d'un visiteur, avant l'image.
    pub fn set_visitor_feed(&mut self, answer: Option<VisitorAnswer>, evaluator_lost: bool) {
        if let Some(Form::Visitor(state)) = &mut self.form {
            state.answer = answer;
            state.evaluator_lost = evaluator_lost;
        }
    }

    fn refresh_visitor(&mut self, view: &UiView<'_>) {
        let Some(Form::Visitor(state)) = &mut self.form else {
            return;
        };
        let before = state.draft().map(|d| d.revision);
        state.refresh(view, &mut self.revisions);
        let new_input = before != state.draft().map(|d| d.revision);
        if new_input && self.refusal.as_ref().map(|r| &r.reason) == Some(&Reason::NewWarning) {
            self.refusal = None;
        }
    }

    /// Un refus affiché ne survit pas à la saisie qu'il jugeait.
    fn drop_outdated_refusal(&mut self) {
        let judged = self.refused_input.is_some() && self.refusal.is_some();
        if judged && self.form.as_ref().and_then(typed_input) != self.refused_input {
            self.refusal = None;
            self.refused_input = None;
        }
    }

    /// Range la réponse de l'hôte dans le formulaire du créateur et recalcule sa saisie.
    pub fn refresh_creator(&mut self, view: &UiView<'_>) {
        self.drop_outdated_refusal();
        self.refresh_visitor(view);
        let Some(Form::Creator(state)) = &mut self.form else {
            return;
        };
        if let Some(evaluation) = &self.feed.evaluation
            && state
                .draft()
                .is_some_and(|d| d.revision == evaluation.revision)
        {
            state.assessment = Some(evaluation.clone());
            if let Some(current) = &evaluation.current_orbit {
                state.apply_current_orbit(current);
            }
            match &evaluation.result {
                Ok(assessed) => {
                    if let Some(placed) = assessed.isolated {
                        state.isolated = state.isolated.following(&placed);
                    }
                }
                Err(CoreRefusal::Distance { min_m, max_m, .. }) => {
                    state.isolated = state.isolated.proposing_distance(min_m.min(*max_m));
                }
                Err(_) => {}
            }
        }
        state.evaluator_lost = self.feed.evaluator_lost;
        state.sync_distance_unit(view);
        let before = state.draft().map(|d| d.revision);
        state.refresh(view, &mut self.revisions);
        let new_input = before != state.draft().map(|d| d.revision);
        if new_input && self.refusal.as_ref().map(|r| &r.reason) == Some(&Reason::NewWarning) {
            self.refusal = None;
        }
    }

    /// Une demande de validation attend-elle la réponse, désormais arrivée ? Une saisie ou une date différente de
    /// celle de l'appui l'annule.
    fn pending_submit_ready(&mut self) -> bool {
        if let Some(Form::Visitor(state)) = &mut self.form {
            let Some((revision, when)) = &state.pending else {
                return false;
            };
            if state.draft().map(|d| d.revision) != Some(*revision) || *when != state.when {
                state.pending = None;
                return false;
            }
            return state.evaluator_lost || state.current_answer().is_some();
        }
        let Some(Form::Creator(state)) = &mut self.form else {
            return false;
        };
        let Some((revision, when)) = &state.pending else {
            return false;
        };
        if state.draft().map(|d| d.revision) != Some(*revision) || *when != state.when {
            state.pending = None;
            return false;
        }
        state.evaluator_lost || state.current_assessment().is_some()
    }

    /// Début d'image : les avertissements dessinés jusqu'ici sont ceux que l'utilisateur a pu lire.
    fn note_seen(&mut self) {
        if let Some(Form::Visitor(state)) = &mut self.form {
            state.seen.clone_from(&state.shown);
        }
        if let Some(Form::Creator(state)) = &mut self.form {
            state.seen.clone_from(&state.shown);
        }
    }

    /// La validation apporterait-elle un avertissement jamais affiché ?
    fn unseen_warning(&self, view: &UiView<'_>, catalog: Option<&Catalog>) -> bool {
        if let (Some(Form::Visitor(s)), Some(catalog)) = (&self.form, catalog)
            && let Some(Ok(a)) = s.current_answer().map(|a| &a.result)
        {
            return visitor::draw::warnings(s, a, view, catalog)
                .iter()
                .any(|w| !s.seen.contains(w));
        }
        matches!(&self.form, Some(Form::Creator(s))
            if creator::model::alerts(s).iter().any(|a| !s.seen.contains(a)))
    }

    /// Lit la demande déposée par `request_open` et ouvre le formulaire.
    pub fn take_request(
        &mut self,
        ctx: &egui::Context,
        view: &UiView<'_>,
        catalog: &Catalog,
    ) -> Vec<UiCommand> {
        match ctx.data_mut(|data| {
            data.remove_temp::<Option<FormRequest>>(request_id())
                .flatten()
        }) {
            Some(request) => self.open(request, view, catalog),
            None => Vec::new(),
        }
    }

    /// Ferme sans créer. Rend `Pause(false)` si c'est ce formulaire qui avait mis la pause.
    pub fn close(&mut self) -> Vec<UiCommand> {
        if self.form.take().is_none() {
            return Vec::new();
        }
        self.refusal = None;
        let resume = std::mem::take(&mut self.pause).paused_by_form;
        if resume {
            vec![UiCommand::Pause(false)]
        } else {
            Vec::new()
        }
    }

    /// Suit le temps pendant la saisie : une action de l'utilisateur (reprise, vitesse) retire la reprise automatique
    /// (D76). Compare l'état de pause et la vitesse demandés, jamais l'instant publié (un rejeu en pause le fait
    /// bouger). À la première pause observée, un formulaire « Modifier » intact est prérempli de nouveau : à
    /// l'ouverture, le temps défilait encore (revue U3, M4).
    pub fn observe(&mut self, view: &UiView<'_>) {
        if !self.pause.paused_by_form {
            return;
        }
        if view.paused {
            let first = !self.pause.seen_paused;
            self.pause.seen_paused = true;
            if first && let Some(Form::Modify(state)) = &self.form {
                self.form = Some(Form::Modify(state.reprefilled(view)));
            }
            let warp = *self.pause.baseline_warp.get_or_insert(view.warp_s_per_s);
            if warp != view.warp_s_per_s {
                self.pause.paused_by_form = false;
            }
        } else if self.pause.seen_paused {
            self.pause.paused_by_form = false;
        }
    }

    /// Commandes de temps de l'utilisateur émises avant le formulaire dans cette image (pause, vitesse, saut, retour
    /// arrière) : elles retirent la reprise automatique (D76). Les commandes du formulaire lui-même n'y figurent pas.
    pub fn note_time_commands(&mut self, commands: &[UiCommand]) {
        let user_moved_time = commands.iter().any(|c| {
            matches!(
                c,
                UiCommand::Pause(_)
                    | UiCommand::SetWarp(_)
                    | UiCommand::JumpUtc(_)
                    | UiCommand::JumpUtcConfirmed(_)
                    | UiCommand::Rewind(_)
                    | UiCommand::Advance { .. }
                    | UiCommand::ReturnTo(_)
            )
        });
        if user_moved_time {
            self.pause.paused_by_form = false;
        }
    }

    /// Relie chaque surveillance d'impact à son événement `spawn-body` et purge celles que l'hôte a refusées, ignorées
    /// ou perdues (annulation, saut confirmé). À appeler une fois par image (revue U3, M2).
    pub fn track_watches(&mut self, view: &UiView<'_>, index: &EventIndex) {
        // A-37 : un refus de l'hôte arrivé depuis l'image précédente retire les surveillances encore en attente.
        let rejected = fresh_notices(&self.seen_notices, view.notices)
            .iter()
            .any(is_rejection);
        self.seen_notices = view.notices.to_vec();
        if rejected {
            self.watches.retain(|w| w.event.is_some());
        }
        let mut claimed: BTreeSet<EventId> = self.watches.iter().filter_map(|w| w.event).collect();
        let watches = std::mem::take(&mut self.watches);
        self.watches = watches
            .into_iter()
            .filter_map(|w| w.tracked(view, index, &mut claimed))
            .collect();
    }

    /// Un objet visé qui n'existe plus ferme le formulaire.
    fn drop_if_target_gone(&mut self, view: &UiView<'_>) -> Vec<UiCommand> {
        let gone = match &self.form {
            Some(Form::Modify(s)) => view.objects.get(s.object).is_none(),
            Some(Form::Remove(s)) => view.objects.get(s.object).is_none(),
            Some(Form::Creator(s)) => s.modify.is_some_and(|id| view.objects.get(id).is_none()),
            // Rompu entre-temps (marée) : plus rien à forcer.
            Some(Form::Disrupt(s)) => view.objects.get(s.object).is_none_or(is_cluster),
            // Explosée entre-temps : un reste n'explose pas (PO-2).
            Some(Form::Supernova(s)) => view
                .objects
                .get(s.object)
                .is_none_or(crate::remnant::is_remnant),
            _ => false,
        };
        if gone { self.close() } else { Vec::new() }
    }

    fn submission(&self, view: &UiView<'_>) -> Result<Submission, FormRefusal> {
        match &self.form {
            Some(Form::Modify(s)) => modify::submission(s, view),
            Some(Form::Spawn(s)) => spawn::submission(s, view),
            Some(Form::Remove(s)) => remove::submission(s, view),
            Some(Form::Fidelity(s)) => fidelity::submission(s, view),
            Some(Form::Creator(s)) => creator::payload::submission(s, view),
            Some(Form::Disrupt(s)) => disrupt::submission(s, view),
            Some(Form::Supernova(s)) => supernova::submission(s, view),
            Some(Form::Visitor(s)) => visitor::submission(s, view),
            Some(Form::Advance(_)) | None => {
                Err(FormRefusal::new(Field::Form, Reason::NothingChanged))
            }
        }
    }

    /// Valide le formulaire. Refus : message gardé pour la fenêtre, aucune commande, le formulaire reste ouvert.
    /// Succès : commandes du § 2.4 (reprise du temps comprise), formulaire fermé.
    pub fn submit(&mut self, view: &UiView<'_>) -> Result<Vec<UiCommand>, FormRefusal> {
        self.submit_in(view, None)
    }

    /// [`Self::submit`] avec la langue affichée : les avertissements d'un visiteur jamais lus redemandent un appui.
    fn submit_in(
        &mut self,
        view: &UiView<'_>,
        catalog: Option<&Catalog>,
    ) -> Result<Vec<UiCommand>, FormRefusal> {
        // Une avance n'est pas un événement : pas de reprise du temps, l'hôte la refuserait pendant l'avance.
        if let Some(Form::Advance(state)) = &self.form {
            let done = advance::command(state, view);
            self.refusal = done.as_ref().err().cloned();
            let command = done?;
            self.form = None;
            self.pause = PauseTracking::default();
            return Ok(vec![command]);
        }
        self.refresh_creator(view);
        let submission = match self.submission(view).and_then(|s| {
            if self.unseen_warning(view, catalog) {
                Err(FormRefusal::new(Field::Form, Reason::NewWarning))
            } else {
                Ok(s)
            }
        }) {
            Ok(submission) => submission,
            Err(refusal) => {
                let pending = refusal.reason == Reason::Pending;
                if let Some(Form::Visitor(state)) = &mut self.form {
                    state.pending = state
                        .draft()
                        .filter(|_| pending)
                        .map(|d| (d.revision, state.when.clone()));
                }
                if let Some(Form::Creator(state)) = &mut self.form {
                    state.pending = state
                        .draft()
                        .filter(|_| pending)
                        .map(|d| (d.revision, state.when.clone()));
                }
                // En attente de l'hôte : rien à dire, la commande partira avec sa réponse.
                self.refusal = (!pending).then(|| refusal.clone());
                self.refused_input = self.form.as_ref().and_then(typed_input);
                return Err(refusal);
            }
        };
        let pause = PauseInfo {
            running: !view.paused,
            paused_by_form: self.pause.paused_by_form,
        };
        if let Some(Form::Spawn(state)) = &self.form
            && let Some(watch) = watch_of(state, &submission, view)
        {
            self.watches.push(watch);
        }
        let commands = submission.into_commands(NOW_POLICY, pause);
        self.form = None;
        self.refusal = None;
        self.pause = PauseTracking::default();
        Ok(commands)
    }
}

/// Ce que l'utilisateur a saisi dans le formulaire d'astre ou de visiteur, pour reconnaître un changement.
fn typed_input(form: &Form) -> Option<String> {
    match form {
        Form::Visitor(s) => Some(format!(
            "{:?}{:?}",
            (&s.name, &s.v_inf, &s.longitude, &s.latitude, &s.periapsis),
            (
                &s.passage,
                &s.side,
                &s.diameter,
                &s.density,
                s.centre,
                s.pair,
                &s.when
            ),
        )),
        Form::Creator(s) => Some(format!(
            "{:?}{:?}",
            (
                &s.kind,
                &s.name,
                &s.mass,
                &s.ice,
                &s.gas,
                &s.linked,
                &s.placement,
                s.centre,
                s.pair
            ),
            (
                &s.plane,
                &s.orbit,
                s.reference,
                &s.frame,
                &s.position,
                &s.velocity,
                &s.isolated,
                &s.when
            ),
        )),
        _ => None,
    }
}

/// Surveillance d'impact d'un tir visé dont la case « Mettre en pause à l'impact » est cochée.
fn watch_of(
    state: &spawn::SpawnState,
    submission: &Submission,
    view: &UiView<'_>,
) -> Option<ImpactWatch> {
    if state.trajectory != spawn::TrajectoryChoice::Aimed || !state.pause_at_impact {
        return None;
    }
    let name = state.name.trim();
    let existing = view
        .event_log
        .iter()
        .filter(|e| e.kind.0 == kinds::SPAWN_BODY)
        .filter(|e| e.payload.get("name").and_then(|n| n.as_str()) == Some(name))
        .map(|e| e.id)
        .collect();
    Some(
        ImpactWatch::new(
            name,
            when::departure_tdb_s(submission.timing, view),
            submission.payload["trajectory"]["impact_epoch_tdb_s"].as_f64(),
        )
        .excluding(existing),
    )
}

/// Notice de refus de l'hôte (`HostNotice::Rejected`) : avertissement sans événement ni rapport.
fn is_rejection(notice: &HostNoticeView) -> bool {
    notice.severity == NoticeSeverity::Warning && notice.event.is_none() && notice.report.is_none()
}

/// Le tir du bouton « Tirer » (A-37) : formulaire de tir visé sur `target`, préréglage météore, nom par défaut dans la
/// langue de `catalog`, impact dans `impact_days` jours, même validation et mêmes commandes que `FormState::submit`.
/// Rend la commande et la surveillance d'impact que le formulaire enregistrerait. Le temps doit être en pause.
pub fn aimed_shot(
    view: &UiView<'_>,
    catalog: &Catalog,
    target: ObjectId,
    impact_days: f64,
) -> Result<(UiCommand, ImpactWatch), FormRefusal> {
    let state = spawn::SpawnState {
        impact_days: format!("{impact_days}"),
        // La démonstration met en scène l'impact : pause et bilan (EF-30).
        pause_at_impact: true,
        ..spawn::SpawnState::aimed_at(view, target).with_default_name(catalog)
    };
    let submission = spawn::submission(&state, view)?;
    let watch = watch_of(&state, &submission, view)
        .ok_or_else(|| FormRefusal::new(Field::Form, Reason::NothingChanged))?;
    let pause = PauseInfo {
        running: !view.paused,
        paused_by_form: false,
    };
    let [command] = <[UiCommand; 1]>::try_from(submission.into_commands(NOW_POLICY, pause))
        .map_err(|_| FormRefusal::new(Field::Form, Reason::PauseForState))?;
    Ok((command, watch))
}

/// Fenêtre du formulaire ouvert (U3c) : ouvre une demande en attente, dessine, rend les commandes.
pub fn show(
    ctx: &egui::Context,
    state: &mut FormState,
    view: &UiView<'_>,
    catalog: &Catalog,
) -> Vec<UiCommand> {
    let mut commands = state.take_request(ctx, view, catalog);
    // `observe` d'abord : un objet disparu ferme le formulaire, et la reprise ne doit se faire que si l'utilisateur
    // n'a pas déjà relancé le temps dans cette image (revue U3, mineur 4).
    state.note_seen();
    state.observe(view);
    commands.extend(state.drop_if_target_gone(view));
    state.refresh_creator(view);
    if state.pending_submit_ready() {
        commands.extend(state.submit_in(view, Some(catalog)).unwrap_or_default());
    }
    // Le temps est en pause : le refus « pause requise » est levé.
    if view.paused && state.refusal.as_ref().map(|r| &r.reason) == Some(&Reason::PauseForState) {
        state.refusal = None;
    }
    let refusal = state.refusal.as_ref().map(|r| r.message(catalog));
    let offer_pause = state.refusal.as_ref().map(|r| &r.reason) == Some(&Reason::PauseForState);
    let Some(form) = state.form.as_mut() else {
        return commands;
    };
    if let Form::Advance(advance) = form {
        advance.estimates = state.estimates;
        advance.departure_tdb_s = state.departure_tdb_s;
    }
    match draw::window(ctx, form, view, catalog, refusal.as_deref(), offer_pause) {
        Action::None => {}
        Action::Pause => {
            state.refusal = None;
            commands.push(UiCommand::Pause(true));
        }
        Action::Cancel => commands.extend(state.close()),
        Action::Submit => commands.extend(state.submit_in(view, Some(catalog)).unwrap_or_default()),
    }
    // Les champs tapés dans cette image : la saisie à évaluer est à jour quand l'hôte la lit.
    state.refresh_creator(view);
    commands
}

/// Choix de ce qui se crée (onglet « Créer ») : étoile, planète, astéroïde, météore ; et, dans la section
/// « Avancé » (décision Q2), « Fidélité de la région ». Un clic dépose une demande d'ouverture.
pub fn chooser(ui: &mut egui::Ui, catalog: &Catalog) {
    use pandora_i18n::keys::{creator as tx, ui as keys};
    for (label, kind) in [
        (tx::CREATE_STAR, CreatorKind::Star),
        (tx::CREATE_PLANET, CreatorKind::Planet),
    ] {
        if tx29(ui.button(catalog.tr(label, &[])), catalog).clicked() {
            request_open(ui.ctx(), FormRequest::Create(kind));
        }
    }
    for (label, body) in [
        (keys::FORM_TITLE_SPAWN_ASTEROID, spawn::SmallBody::Asteroid),
        (keys::FORM_TITLE_SPAWN_METEOR, spawn::SmallBody::Meteor),
    ] {
        if tx29(ui.button(catalog.tr(label, &[])), catalog).clicked() {
            request_open(ui.ctx(), FormRequest::Spawn(body));
        }
    }
    let visitor = catalog.tr(pandora_i18n::keys::visitor::CREATE, &[]);
    if tx29(ui.button(visitor), catalog).clicked() {
        request_open(ui.ctx(), FormRequest::Visitor);
    }
    let advanced = egui::CollapsingHeader::new(catalog.tr(keys::FORM_FIDELITY_ADVANCED, &[]))
        .id_salt("ui-form-advanced")
        .show(ui, |ui| {
            if ui
                .button(catalog.tr(keys::FORM_TITLE_FIDELITY, &[]))
                .clicked()
            {
                request_open(ui.ctx(), FormRequest::Fidelity);
            }
        });
    tx29(advanced.header_response, catalog);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_seam_state_starts_closed() {
        assert_eq!(FormState::default(), FormState::default());
        assert!(FormState::default().form().is_none());
    }

    #[test]
    fn the_form_kinds_are_the_event_kinds() {
        assert_eq!(kinds::SPAWN_BODY, "spawn-body");
    }
}
