//! Visiteurs interstellaires (EF-38, EF-39, lot A5b d'E2.2a) : ce que l'hôte fournit et demande, qui est visiteur, et
//! « Voir le passage » (P4). Aucune loi d'orbite ici : la saisie part à l'hôte, qui rend la charge utile de `spawn-body`.

use pandora_data::DataSet;
use pandora_data::visitors::{FIRST_VISITOR_OBJECT_ID, VISITOR_COUNT};
use pandora_events::is_real_visitor;
use pandora_model::{ObjectId, ObjectStore, Selection};
use serde_json::Value;

use crate::command::UiCommand;
use crate::demo::fresh_notices;
use crate::event_index::EventIndex;
use crate::events_view::DateInput;
use crate::format::utc_text;
use crate::panels::event_form::kinds;
use crate::panels::notices::{confirmation_target, visible_indices};
use crate::ui::{HostNoticeView, NoticeSeverity, UiView};

/// « Au jour du passage » : écart admis entre la date affichée et le passage, s.
pub const ARRIVAL_WINDOW_S: f64 = 86_400.0;
/// Deux écritures d'une même date (texte UTC à la microseconde, argument d'une notice), s.
const SAME_DATE_S: f64 = 1.0;

/// Un visiteur des données, connu même d'une partie qui ne le contient pas (TX-62).
#[derive(Debug, Clone, PartialEq)]
pub struct VisitorEntry {
    pub id: ObjectId,
    pub name: String,
    pub passage_tdb_s: f64,
}

/// Les visiteurs d'un jeu de données (aucun sans `DataSet::with_visitors`).
pub fn catalog(ds: &DataSet) -> Vec<VisitorEntry> {
    ds.visitors
        .iter()
        .flat_map(|set| &set.visitors)
        .fold(Vec::new(), |mut out, v| {
            out.push(VisitorEntry {
                id: v.id,
                name: crate::names::legible(&v.name),
                passage_tdb_s: v.passage_tdb_s,
            });
            out
        })
}

/// Identifiant réservé à un visiteur réel.
pub fn is_real_id(id: u64) -> bool {
    id.checked_sub(FIRST_VISITOR_OBJECT_ID)
        .is_some_and(|offset| offset < VISITOR_COUNT as u64)
}

/// La charge utile crée-t-elle un visiteur inventé ?
pub(crate) fn is_visitor_payload(payload: &Value) -> bool {
    payload.pointer("/trajectory/frame").and_then(Value::as_str) == Some("visitor")
}

/// `id` est-il un visiteur créé par l'utilisateur, d'après le journal ?
pub fn is_invented(view: &UiView<'_>, id: ObjectId) -> bool {
    view.event_log.iter().any(|e| {
        e.kind.0 == kinds::SPAWN_BODY
            && e.payload.get("object").and_then(Value::as_u64) == Some(id.0)
            && is_visitor_payload(&e.payload)
    })
}

/// Un visiteur réel est-il au monde ? Trois identifiants cherchés, quel que soit le nombre d'objets (CA-84).
pub(crate) fn any_real_present(objects: &ObjectStore) -> bool {
    (FIRST_VISITOR_OBJECT_ID..)
        .take(VISITOR_COUNT)
        .any(|id| objects.get(ObjectId(id)).is_some_and(is_real_visitor))
}

/// La partie a-t-elle été enregistrée avant l'ajout des visiteurs ? Aucun visiteur réel au monde, et le journal n'en
/// cite aucun (lu dans `events`, reconstruit seulement quand le journal change).
pub fn predates_visitors(view: &UiView<'_>, events: &EventIndex) -> bool {
    !any_real_present(view.objects) && !events.names_real_visitor()
}

/// Centre d'une trajectoire : une étoile ou un reste, ou une paire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisitorCentre {
    Body(ObjectId),
    Pair(ObjectId, ObjectId),
}

/// Saisie à évaluer par l'hôte, en unités SI.
#[derive(Debug, Clone, PartialEq)]
pub struct VisitorDraft {
    /// Change à chaque changement de la saisie, unique pour la session.
    pub revision: u64,
    pub name: String,
    pub region: u32,
    pub centre: VisitorCentre,
    pub v_inf_m_per_s: f64,
    pub source_longitude_rad: f64,
    pub source_latitude_rad: f64,
    pub periapsis_m: f64,
    pub passage_tdb_s: f64,
    pub side_rad: f64,
    pub diameter_m: f64,
    pub density_kg_per_m3: f64,
    /// Date de l'événement quand elle n'est pas la date affichée (« À la date »).
    pub event_tdb_s: Option<f64>,
}

/// Ce que le moteur dit de la saisie : la charge utile à envoyer et les avertissements.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VisitorAssessment {
    pub payload: Value,
    /// Évalué à la date affichée faute de l'état du centre à la date de l'événement : l'écran le dit.
    pub at_displayed_date: bool,
    /// TX-61 : centre que la distance minimale traverse.
    pub impact_with: Option<ObjectId>,
    /// Identifiant que prendrait le visiteur.
    pub body: Option<ObjectId>,
    /// Critère de stabilité enfreint (1 à 4) et astres en cause.
    pub unstable: Vec<(u8, Vec<ObjectId>)>,
    pub not_evaluated: bool,
    pub warns_slowdown: bool,
    pub years_per_s: f64,
    pub intruded_systems: Vec<ObjectId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisitorRefusal {
    TooSlow,
    OutOfBounds,
    Unavailable,
}

/// Réponse de l'hôte à la saisie de numéro `revision`.
#[derive(Debug, Clone, PartialEq)]
pub struct VisitorAnswer {
    pub revision: u64,
    pub result: Result<VisitorAssessment, VisitorRefusal>,
}

/// « Voir le passage » demandé, en attente de la date et du corps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flyby {
    pub id: ObjectId,
    pub passage_tdb_s: f64,
}

impl Flyby {
    /// Le visiteur est au monde et la date affichée est celle du passage.
    fn arrived(self, view: &UiView<'_>) -> bool {
        view.objects.get(self.id).is_some()
            && (view.t_tdb_s - self.passage_tdb_s).abs() <= ARRIVAL_WINDOW_S
    }

    fn follow(self) -> [UiCommand; 2] {
        [
            UiCommand::Select(Some(Selection::Object(self.id))),
            UiCommand::FrameVisitor(self.id),
        ]
    }

    /// La date de passage est-elle déjà dans l'historique ? « Aller à la date » y revient en arrière.
    pub fn in_history(self, view: &UiView<'_>) -> bool {
        view.earliest_tdb_s <= self.passage_tdb_s && self.passage_tdb_s <= view.t_tdb_s
    }

    /// La date UTC `text` est-elle celle du passage ?
    fn is_passage(self, view: &UiView<'_>, text: &str) -> bool {
        matches!((view.tdb_of_text)(text),
            DateInput::Tdb(t) if (t - self.passage_tdb_s).abs() <= SAME_DATE_S)
    }

    /// La confirmation D57 `notice` vise-t-elle ce passage ?
    fn is_offered_by(self, notice: &HostNoticeView) -> bool {
        confirmation_target(notice).is_some_and(|t| (t - self.passage_tdb_s).abs() <= SAME_DATE_S)
    }

    /// Premières commandes de la demande : « Aller à la date » (EF-07, avec D57 si l'hôte le juge), ou le suivi direct.
    /// `confirmed` : la perte de la partie vient d'être confirmée (partie sans visiteurs, retour arrière inutile).
    pub(crate) fn request(
        self,
        view: &UiView<'_>,
        confirmed: bool,
    ) -> (Option<PendingFlyby>, Vec<UiCommand>) {
        if self.arrived(view) {
            return (None, self.follow().to_vec());
        }
        let Some(date) = utc_text(self.passage_tdb_s, view.utc_of) else {
            return (None, Vec::new());
        };
        let jump = if confirmed {
            UiCommand::JumpUtcConfirmed(date)
        } else {
            UiCommand::JumpUtc(date)
        };
        let pending = PendingFlyby {
            flyby: self,
            over: view.selected,
            confirmed,
            offered: false,
            seen: view.notices.to_vec(),
        };
        (Some(pending), vec![jump])
    }
}

/// « Voir le passage » en attente de sa date. La demande est abandonnée dès que l'utilisateur fait autre chose : sans
/// cela, le temps atteignant le passage des mois plus tard prendrait la caméra.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PendingFlyby {
    flyby: Flyby,
    /// Sélection à la demande.
    over: Option<Selection>,
    /// La perte de la partie est acceptée.
    confirmed: bool,
    /// L'avertissement D57 de ce saut a été affiché.
    offered: bool,
    seen: Vec<HostNoticeView>,
}

impl PendingFlyby {
    /// Image suivante : suit le visiteur dès qu'il est là. Abandon si l'avertissement D57 est fermé, si le saut est
    /// refusé, ou sur une autre sélection, un vol ou une action sur le temps.
    pub(crate) fn step(
        self,
        view: &UiView<'_>,
        user: &[UiCommand],
        dismissed: &[HostNoticeView],
    ) -> (Option<Self>, Vec<UiCommand>) {
        let flyby = self.flyby;
        let own = Some(Selection::Object(flyby.id));
        let other = |selected: Option<Selection>| selected != self.over && selected != own;
        let mut confirmed = self.confirmed;
        let mut abandoned = other(view.selected);
        for command in user {
            match command {
                UiCommand::JumpUtcConfirmed(date) if flyby.is_passage(view, date) => {
                    confirmed = true;
                }
                UiCommand::Select(selected) => abandoned |= other(*selected),
                UiCommand::JumpUtcConfirmed(_)
                | UiCommand::JumpUtc(_)
                | UiCommand::Rewind(_)
                | UiCommand::Advance { .. }
                | UiCommand::ReturnTo(_)
                | UiCommand::Pause(_)
                | UiCommand::SetWarp(_)
                | UiCommand::FlyTo(_)
                | UiCommand::LoadGame
                | UiCommand::ImportScenario
                | UiCommand::PlayDemo => abandoned = true,
                _ => {}
            }
        }
        // Tout autre avertissement arrivé depuis la demande, sans événement ni rapport : le saut est refusé.
        abandoned |= fresh_notices(&self.seen, view.notices).iter().any(|n| {
            n.severity != NoticeSeverity::Info
                && n.event.is_none()
                && n.report.is_none()
                && !flyby.is_offered_by(n)
        });
        let offered = visible_indices(view.notices, dismissed)
            .into_iter()
            .any(|i| flyby.is_offered_by(&view.notices[i]));
        let closed = self.offered && !offered && !confirmed;
        if abandoned || closed {
            return (None, Vec::new());
        }
        if flyby.arrived(view) && (confirmed || !offered) {
            return (None, flyby.follow().to_vec());
        }
        let next = Self {
            confirmed,
            offered: self.offered || offered,
            seen: view.notices.to_vec(),
            ..self
        };
        (Some(next), Vec::new())
    }
}

fn request_id() -> egui::Id {
    egui::Id::new("pandora-ui-flyby-request")
}

/// Bouton « Voir le passage » d'une fiche : la demande est lue par `Ui::frame` dans la même image.
pub(crate) fn request_flyby(ctx: &egui::Context, flyby: Flyby, confirmed: bool) {
    ctx.data_mut(|data| data.insert_temp(request_id(), Some((flyby, confirmed))));
}

pub(crate) fn take_flyby_request(ctx: &egui::Context) -> Option<(Flyby, bool)> {
    ctx.data_mut(|data| {
        data.remove_temp::<Option<(Flyby, bool)>>(request_id())
            .flatten()
    })
}
