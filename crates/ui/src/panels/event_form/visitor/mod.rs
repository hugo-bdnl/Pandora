//! Formulaire « Visiteur interstellaire » (EF-39, P5) : préréglages, dessin et phrase comme en E2.1, puis la trajectoire.
//! L'état garde les textes saisis ; [`parse`] en tire la saisie en SI que l'hôte évalue (la fonction de la pose) ; la
//! commande envoie la charge utile que l'hôte rend, celle de l'aperçu.

mod aid;
pub mod draw;

use pandora_i18n::keys::visitor as tx;
use pandora_i18n::{Catalog, Lang};
use pandora_model::{ObjectId, Selection};

use crate::creator::aid::visitor::VisitorPreset;
use crate::creator::units::{AU_M, DEG_RAD, KM_M};
use crate::format::utc_text;
use crate::names::display_name;
use crate::remnant::is_star_or_remnant;
use crate::ui::UiView;
use crate::visitor::{VisitorAnswer, VisitorCentre, VisitorDraft, VisitorRefusal};

use super::kinds;
use super::number::parse_number;
use super::refusal::{Field, FormRefusal, Reason};
use super::when::{self, Submission, Timing, WhenState};

/// Valeurs d'une saisie libre à l'ouverture : des conventions de formulaire, qu'aucune loi ne prédit.
const DEFAULT_V_INF_KM_S: &str = "30";
const DEFAULT_PERIAPSIS_AU: &str = "1";
const DEFAULT_DIAMETER_M: &str = "100";
const DEFAULT_DENSITY_KG_M3: &str = "1000";
/// Passage proposé : un an (année julienne) après la date affichée.
const DEFAULT_PASSAGE_AFTER_S: f64 = 365.25 * 86_400.0;
/// Vitesse d'arrivée minimale (EVA § 3.2, TX-59) ; le moteur refuse de même.
const MIN_V_INF_M_PER_S: f64 = 1_000.0;
const LATITUDE_LIMIT_DEG: f64 = 90.0;
const ANGLE_LIMIT_DEG: f64 = 360.0;

#[derive(Debug, Clone, PartialEq)]
pub struct VisitorState {
    pub aid: crate::creator::aid::Cache,
    pub name: String,
    /// km/s.
    pub v_inf: String,
    /// Degrés, écliptique J2000.
    pub longitude: String,
    pub latitude: String,
    /// au.
    pub periapsis: String,
    /// Date UTC.
    pub passage: String,
    /// Degrés.
    pub side: String,
    /// m.
    pub diameter: String,
    /// kg/m³.
    pub density: String,
    pub centre: Option<ObjectId>,
    pub pair: Option<ObjectId>,
    pub when: WhenState,
    pub(crate) draft: Option<VisitorDraft>,
    pub(crate) answer: Option<VisitorAnswer>,
    /// « Créer » demandé avant la réponse : la saisie et la date d'alors. Toute autre saisie l'annule.
    pub(crate) pending: Option<(u64, WhenState)>,
    /// Avertissements dessinés par la dernière image, et par celle d'avant (ceux que l'utilisateur a pu lire).
    pub(crate) shown: Vec<String>,
    pub(crate) seen: Vec<String>,
    pub(crate) evaluator_lost: bool,
}

/// L'étoile ou le reste proposé comme centre : celui sélectionné, sinon le primaire du système solaire.
fn default_centre(view: &UiView<'_>) -> Option<ObjectId> {
    let star = |id: &ObjectId| view.objects.get(*id).is_some_and(is_star_or_remnant);
    let selected = match view.selected {
        Some(Selection::Object(id)) => Some(id),
        _ => None,
    };
    selected
        .filter(star)
        .or_else(|| {
            view.regions
                .iter()
                .find(|r| r.id.0 == 0)
                .and_then(|r| r.primary)
                .filter(star)
        })
        .or_else(|| centres(view).first().copied())
}

/// Les centres admis : étoiles et restes.
fn centres(view: &UiView<'_>) -> Vec<ObjectId> {
    view.objects
        .iter()
        .filter(|o| is_star_or_remnant(o))
        .map(|o| o.id)
        .collect()
}

/// Étoiles et restes, avec leurs noms ; `besides` : le premier centre, pour le second.
pub(crate) fn centre_names(
    view: &UiView<'_>,
    catalog: &Catalog,
    besides: Option<ObjectId>,
) -> Vec<(ObjectId, String)> {
    let region = besides
        .and_then(|id| view.objects.get(id))
        .map(|o| o.region);
    view.objects
        .iter()
        .filter(|o| is_star_or_remnant(o) && Some(o.id) != besides)
        .filter(|o| region.is_none_or(|r| r == o.region))
        .map(|o| (o.id, display_name(o, catalog)))
        .collect()
}

/// Texte d'une valeur écrite par le formulaire, avec la virgule en français.
pub(crate) fn written(value: f64, lang: Lang) -> String {
    let text = format!("{value}");
    if lang == Lang::Fr {
        text.replace('.', ",")
    } else {
        text
    }
}

impl VisitorState {
    pub fn new(view: &UiView<'_>, catalog: &Catalog) -> Self {
        let zero = || "0".to_owned();
        Self {
            aid: Default::default(),
            name: catalog.tr(tx::DEFAULT_NAME, &[]),
            v_inf: DEFAULT_V_INF_KM_S.to_owned(),
            longitude: zero(),
            latitude: zero(),
            periapsis: DEFAULT_PERIAPSIS_AU.to_owned(),
            // À la seconde : la fraction d'une date proposée ne dit rien à qui la lit.
            passage: utc_text(view.t_tdb_s + DEFAULT_PASSAGE_AFTER_S, view.utc_of)
                .map(|text| text.split('.').next().unwrap_or_default().to_owned())
                .unwrap_or_default(),
            side: zero(),
            diameter: DEFAULT_DIAMETER_M.to_owned(),
            density: DEFAULT_DENSITY_KG_M3.to_owned(),
            centre: default_centre(view),
            pair: None,
            when: WhenState::default(),
            draft: None,
            answer: None,
            pending: None,
            shown: Vec::new(),
            seen: Vec::new(),
            evaluator_lost: false,
        }
    }

    /// Écrit les valeurs d'un préréglage, côté du passage compris ; ni le nom ni la date.
    pub fn apply_preset(&mut self, preset: &VisitorPreset, lang: Lang) {
        self.v_inf = written(preset.v_inf_km_s, lang);
        self.longitude = written(preset.longitude_deg, lang);
        self.latitude = written(preset.latitude_deg, lang);
        self.periapsis = written(preset.periapsis_au, lang);
        self.side = written(preset.side_deg, lang);
        self.diameter = written(preset.diameter_m, lang);
        self.density = written(preset.density_kg_m3, lang);
    }

    /// Saisie courante à évaluer par l'hôte.
    pub fn draft(&self) -> Option<&VisitorDraft> {
        self.draft.as_ref()
    }

    /// Réponse à la saisie courante, et non à une précédente.
    pub(crate) fn current_answer(&self) -> Option<&VisitorAnswer> {
        let revision = self.draft.as_ref()?.revision;
        self.answer.as_ref().filter(|a| a.revision == revision)
    }

    /// Recalcule la saisie ; un numéro neuf seulement si elle a changé.
    pub(crate) fn refresh(&mut self, view: &UiView<'_>, revisions: &mut u64) {
        let next = parse(self, view).ok().map(|d| {
            let same = self.draft.as_ref().filter(|held| {
                VisitorDraft {
                    revision: 0,
                    ..(*held).clone()
                } == d
            });
            same.cloned().unwrap_or_else(|| {
                *revisions += 1;
                VisitorDraft {
                    revision: *revisions,
                    ..d
                }
            })
        });
        self.draft = next;
    }
}

fn refuse(reason: Reason) -> FormRefusal {
    FormRefusal::new(Field::Form, reason)
}

fn number(text: &str, field: &'static str) -> Result<f64, FormRefusal> {
    parse_number(text).ok_or_else(|| refuse(Reason::VisitorNumber { field }))
}

fn positive(text: &str, field: &'static str) -> Result<f64, FormRefusal> {
    let value = number(text, field)?;
    if value > 0.0 {
        Ok(value)
    } else {
        Err(refuse(Reason::VisitorPositive { field }))
    }
}

fn angle(text: &str, field: &'static str, limit_deg: f64) -> Result<f64, FormRefusal> {
    let value = number(text, field)?;
    if value.abs() <= limit_deg {
        Ok(value * DEG_RAD)
    } else {
        Err(refuse(Reason::VisitorAngle {
            field,
            limit: limit_deg,
        }))
    }
}

/// La date du passage, mêmes règles que toute date saisie ; elle peut être passée.
fn passage_of(state: &VisitorState, view: &UiView<'_>) -> Result<f64, FormRefusal> {
    use crate::events_view::DateInput;
    let text = state.passage.trim();
    match (view.tdb_of_text)(text) {
        DateInput::Tdb(t) if t.is_finite() => Ok(t),
        DateInput::Tdb(_) | DateInput::Format | DateInput::Invalid => {
            Err(refuse(Reason::DateFormat))
        }
        DateInput::BeyondLimit => Err(refuse(Reason::BeyondLimit)),
        DateInput::OutOfRange { min, max } => Err(refuse(Reason::DateOutOfRange {
            date: text.to_owned(),
            min,
            max,
        })),
    }
}

/// Valide la saisie et la rend en unités SI (`revision` à 0).
pub fn parse(state: &VisitorState, view: &UiView<'_>) -> Result<VisitorDraft, FormRefusal> {
    let name = state.name.trim();
    if name.is_empty() {
        return Err(refuse(Reason::NameEmpty));
    }
    let max = view.event_limits.name_max_chars;
    if name.chars().count() > max {
        return Err(refuse(Reason::NameTooLong { max }));
    }
    let centre = state
        .centre
        .and_then(|id| view.objects.get(id))
        .ok_or_else(|| refuse(Reason::NoCentre))?;
    let pair = state.pair.filter(|p| *p != centre.id);
    let v_inf = positive(&state.v_inf, tx::ARRIVAL_SPEED)? * KM_M;
    if v_inf < MIN_V_INF_M_PER_S {
        return Err(refuse(Reason::VisitorTooSlow));
    }
    let max = view.event_limits.speed_max_m_per_s;
    if v_inf >= max {
        return Err(refuse(Reason::SpeedMax { max: max / KM_M }));
    }
    let periapsis_m = positive(&state.periapsis, tx::DISTANCE_SUN)? * AU_M;
    let max = view.event_limits.position_max_m;
    if periapsis_m > max {
        return Err(refuse(Reason::PositionMax { max }));
    }
    Ok(VisitorDraft {
        revision: 0,
        name: name.to_owned(),
        region: centre.region.0,
        centre: pair.map_or(VisitorCentre::Body(centre.id), |p| {
            VisitorCentre::Pair(centre.id, p)
        }),
        v_inf_m_per_s: v_inf,
        source_longitude_rad: angle(&state.longitude, tx::LONGITUDE, ANGLE_LIMIT_DEG)?,
        source_latitude_rad: angle(&state.latitude, tx::LATITUDE, LATITUDE_LIMIT_DEG)?,
        periapsis_m,
        passage_tdb_s: passage_of(state, view)?,
        side_rad: angle(&state.side, tx::SIDE, ANGLE_LIMIT_DEG)?,
        diameter_m: positive(&state.diameter, tx::DIAMETER)?,
        density_kg_per_m3: positive(&state.density, tx::DENSITY)?,
        // Une date refusée l'est à la validation : l'évaluation reste alors à la date affichée.
        event_tdb_s: match when::resolve(&state.when, view) {
            Ok(Timing::At(t)) if t != view.t_tdb_s => Some(t),
            _ => None,
        },
    })
}

/// Le refus que l'hôte oppose à la saisie, dans les mots du formulaire.
pub(crate) fn engine_reason(refusal: VisitorRefusal) -> Reason {
    match refusal {
        VisitorRefusal::TooSlow => Reason::VisitorTooSlow,
        VisitorRefusal::OutOfBounds => Reason::VisitorBounds,
        VisitorRefusal::Unavailable => Reason::VisitorUnavailable,
    }
}

/// Commande à partir : la charge utile de l'hôte, celle de l'aperçu.
pub fn submission(state: &VisitorState, view: &UiView<'_>) -> Result<Submission, FormRefusal> {
    parse(state, view)?;
    let Some(answer) = state.current_answer() else {
        return Err(refuse(if state.evaluator_lost {
            Reason::EvaluatorLost
        } else {
            Reason::Pending
        }));
    };
    let assessment = answer
        .result
        .as_ref()
        .map_err(|r| refuse(engine_reason(*r)))?;
    Ok(Submission {
        kind: kinds::SPAWN_BODY,
        payload: assessment.payload.clone(),
        timing: when::resolve(&state.when, view)?,
    })
}
