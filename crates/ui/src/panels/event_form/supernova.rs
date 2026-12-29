//! Formulaire « Forcer une supernova » (EF-56, P2) : ce que le modèle prévoit, le reste attendu, l'impulsion tirée au
//! sort (modifiable), la date. La charge utile est `{ "object", "seed", "chosen_speed_m_per_s"?, "chosen_direction"? }` :
//! les valeurs `chosen_*` ne partent que si l'utilisateur les a modifiées.

use pandora_i18n::keys::{disruption as dtx, events as ev, supernova as tx, world};
use pandora_i18n::{Arg, Catalog, Lang};
use pandora_model::ObjectId;
use serde_json::json;

use crate::format::{fixed, radius_text};
use crate::names::display_name;
use crate::supernova::{Forecast, ForecastError, ForecastView, RemnantNature, Request};
use crate::ui::UiView;

use super::draw::{Pane, field_row, hint, number_edit, when_section};
use super::kinds;
use super::number::parse_number;
use super::refusal::{Field, FormRefusal, Reason};
use super::when::{self, Submission, WhenMode, WhenState};

const M_PER_KM: f64 = 1000.0;
/// Décimales des valeurs tirées, préremplies.
const SPEED_DECIMALS: usize = 1;
const DIRECTION_DECIMALS: usize = 3;
const MASS_DECIMALS: usize = 2;
const AXES: [&str; 3] = ["x", "y", "z"];
/// Couleur de « avancée par vous », distincte de celle de « hors modèle ».
pub(crate) const ADVANCED_COLOR: egui::Color32 = egui::Color32::from_rgb(130, 180, 240);
pub(crate) const OFF_MODEL_COLOR: egui::Color32 = egui::Color32::from_rgb(240, 190, 100);

#[derive(Debug, Clone, PartialEq)]
pub struct SupernovaState {
    pub object: ObjectId,
    pub when: WhenState,
    /// Graine du tirage ; `None` : pas encore reçue de l'hôte.
    pub seed: Option<u64>,
    /// Texte saisi, km/s ; `None` : la valeur du tirage.
    pub speed: Option<String>,
    /// Trois composantes saisies ; `None` : celles du tirage.
    pub direction: Option<[String; 3]>,
    pub forecast: Option<Forecast>,
    /// Le tirage lui-même : une prévision faite avec une valeur saisie porte cette valeur, pas celle du tirage.
    drawn: Drawn,
}

/// Vitesse et direction du tirage courant, chacune reçue d'une prévision où elle n'était pas saisie.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Drawn {
    speed_m_per_s: Option<f64>,
    direction: Option<[f64; 3]>,
}

/// Vitesse saisie, ou le refus.
type Parsed<T> = Result<Option<T>, Reason>;

impl SupernovaState {
    pub fn new(object: ObjectId) -> Self {
        Self {
            object,
            when: WhenState::default(),
            seed: None,
            speed: None,
            direction: None,
            forecast: None,
            drawn: Drawn::default(),
        }
    }

    fn view(&self) -> Option<&ForecastView> {
        self.forecast.as_ref().and_then(|f| f.outcome.as_ref().ok())
    }

    /// Les textes du tirage, tels qu'ils préremplissent les champs : virgule décimale en français.
    fn drawn_texts(&self, lang: Lang) -> (String, [String; 3]) {
        let text = |value: Option<f64>, decimals| {
            let plain = value.map_or_else(String::new, |v| {
                fixed(v, decimals, Lang::En).replace(',', "")
            });
            match lang {
                Lang::Fr => plain.replace('.', ","),
                Lang::En => plain,
            }
        };
        let speed = self.drawn.speed_m_per_s.map(|v| v / M_PER_KM);
        let direction = self.drawn.direction;
        (
            text(speed, SPEED_DECIMALS),
            std::array::from_fn(|i| text(direction.map(|d| d[i]), DIRECTION_DECIMALS)),
        )
    }

    /// Vitesse modifiée, m/s ; `None` : laissée au tirage.
    pub fn chosen_speed(&self, max_m_per_s: f64) -> Parsed<f64> {
        let Some(text) = &self.speed else {
            return Ok(None);
        };
        match parse_number(text).map(|v| v * M_PER_KM) {
            Some(v) if v >= 0.0 && v < max_m_per_s => Ok(Some(v)),
            _ => Err(Reason::SupernovaSpeed),
        }
    }

    /// Direction modifiée ; `None` : laissée au tirage.
    pub fn chosen_direction(&self) -> Parsed<[f64; 3]> {
        let Some(texts) = &self.direction else {
            return Ok(None);
        };
        let mut v = [0.0; 3];
        for (out, text) in v.iter_mut().zip(texts) {
            *out = parse_number(text).ok_or(Reason::SupernovaDirection)?;
        }
        let length = super::number::norm(v);
        if length.is_finite() && length > 0.0 {
            // Normée : une direction minuscule ou énorme reste lisible par le moteur.
            Ok(Some(v.map(|c| c / length)))
        } else {
            Err(Reason::SupernovaDirection)
        }
    }

    /// Sans reste, l'impulsion est ignorée : rien de saisi ne part.
    fn has_kick(&self) -> bool {
        self.view().is_none_or(|v| v.kick.is_some())
    }

    /// Les champs de l'impulsion se montrent-ils ? Aussi quand le moteur refuse la vitesse ou une valeur saisie : c'est
    /// là qu'on la corrige.
    fn shows_kick(&self) -> bool {
        match self.forecast.as_ref().map(|f| &f.outcome) {
            None => false,
            Some(Ok(view)) => view.kick.is_some(),
            Some(Err(error)) => {
                *error == ForecastError::SpeedOutOfRange
                    || self.speed.is_some()
                    || self.direction.is_some()
            }
        }
    }

    /// La demande à l'hôte ; `None` tant qu'une saisie est refusée.
    pub fn request(&self, max_m_per_s: f64) -> Option<Request> {
        let (speed, direction) = if self.has_kick() {
            (
                self.chosen_speed(max_m_per_s).ok()?,
                self.chosen_direction().ok()?,
            )
        } else {
            (None, None)
        };
        Some(Request {
            object: self.object,
            seed: self.seed,
            speed_m_per_s: speed,
            direction,
        })
    }

    /// Range la réponse de l'hôte ; la graine proposée est alors gardée.
    pub fn accept(&mut self, forecast: &Forecast) {
        if forecast.request.object != self.object {
            return;
        }
        self.seed = Some(self.seed.unwrap_or(forecast.seed));
        if let Ok(ForecastView {
            kick: Some(kick), ..
        }) = &forecast.outcome
        {
            if forecast.request.speed_m_per_s.is_none() {
                self.drawn.speed_m_per_s = Some(kick.speed_m_per_s);
            }
            if forecast.request.direction.is_none() {
                self.drawn.direction = Some(kick.direction);
            }
        }
        self.forecast = Some(forecast.clone());
    }

    /// Revient aux valeurs du tirage.
    pub fn reset_kick(&mut self) {
        (self.speed, self.direction) = (None, None);
    }

    /// Un autre tirage.
    pub fn redraw(&mut self) {
        self.seed = self.seed.map(|s| s.wrapping_add(1));
        self.reset_kick();
    }

    /// La réponse affichée est-elle bien celle de ce qui partirait ?
    fn is_current(&self, request: &Request) -> bool {
        self.forecast.as_ref().is_some_and(|f| {
            Some(f.seed) == self.seed
                && f.request.speed_m_per_s == request.speed_m_per_s
                && f.request.direction == request.direction
        })
    }
}

/// Une ligne de ce que le modèle prévoit, avec sa mise en évidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Plain,
    OffModel,
    Advanced,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SupernovaModel {
    pub title: String,
    pub lines: Vec<(String, Tone)>,
    /// Reste attendu ; vide tant que la prévision manque.
    pub remnant: Vec<String>,
    pub kick: bool,
    pub submit_label: String,
}

fn name_of(state: &SupernovaState, view: &UiView<'_>, catalog: &Catalog) -> String {
    view.objects.get(state.object).map_or_else(
        || format!("#{}", state.object.0),
        |o| display_name(o, catalog),
    )
}

fn refusal_text(error: ForecastError, name: &str, catalog: &Catalog) -> String {
    match error {
        ForecastError::RequiresNBody => {
            catalog.tr(ev::REQUIRES_N_BODY, &[("object", Arg::Str(name))])
        }
        ForecastError::LastMassive => catalog.tr(
            world::EVENT_REMOVES_LAST_MASSIVE,
            &[("object", Arg::Str(name))],
        ),
        ForecastError::SpeedOutOfRange => catalog.tr(tx::SPEED_OUT_OF_RANGE, &[]),
        ForecastError::Unavailable => catalog.tr(tx::UNAVAILABLE, &[]),
    }
}

fn tone_of(mention: &str) -> Tone {
    match mention {
        tx::OFF_MODEL => Tone::OffModel,
        tx::ADVANCED => Tone::Advanced,
        _ => Tone::Plain,
    }
}

fn remnant_lines(forecast: &ForecastView, catalog: &Catalog) -> Vec<String> {
    let Some(remnant) = forecast.remnant else {
        return vec![catalog.tr(tx::REMNANT_NONE, &[])];
    };
    let nature = match remnant.nature {
        RemnantNature::NeutronStar => tx::REMNANT_NEUTRON_STAR,
        RemnantNature::BlackHole => tx::REMNANT_BLACK_HOLE,
    };
    let lang = catalog.lang();
    let mass = fixed(remnant.mass_solar, MASS_DECIMALS, lang);
    let radius = radius_text(remnant.radius_m, lang);
    vec![
        catalog.tr(nature, &[]),
        catalog.tr(tx::EXPECTED_MASS, &[("value", Arg::Str(&mass))]),
        catalog.tr(tx::EXPECTED_RADIUS, &[("value", Arg::Str(&radius))]),
    ]
}

pub fn model(state: &SupernovaState, view: &UiView<'_>, catalog: &Catalog) -> SupernovaModel {
    let name = name_of(state, view, catalog);
    let mut lines = Vec::new();
    let mut remnant = Vec::new();
    match state.forecast.as_ref().map(|f| &f.outcome) {
        None => lines.push((catalog.tr(tx::PENDING, &[]), Tone::Plain)),
        Some(Err(error)) => lines.push((refusal_text(*error, &name, catalog), Tone::OffModel)),
        Some(Ok(forecast)) => {
            lines.extend(
                forecast
                    .mentions
                    .iter()
                    .map(|m| (catalog.tr(m, &[]), tone_of(m))),
            );
            remnant = remnant_lines(forecast, catalog);
        }
    }
    if state.when.mode == WhenMode::Date {
        lines.push((catalog.tr(dtx::AT_SHOWN_DATE, &[]), Tone::Plain));
    }
    SupernovaModel {
        title: catalog.tr(tx::TITLE, &[("name", Arg::Str(&name))]),
        lines,
        remnant,
        kick: state.shows_kick(),
        submit_label: catalog.tr(tx::SUBMIT, &[]),
    }
}

/// Charge utile de `supernova`, ou refus : étoile disparue, saisie refusée, prévision absente ou refusée.
pub fn submission(state: &SupernovaState, view: &UiView<'_>) -> Result<Submission, FormRefusal> {
    let refuse = |field, reason| Err(FormRefusal::new(field, reason));
    if view.objects.get(state.object).is_none() {
        return refuse(Field::Target, Reason::NoTarget);
    }
    let max = view.event_limits.speed_max_m_per_s;
    if state.has_kick() {
        if let Err(reason) = state.chosen_speed(max) {
            return refuse(Field::Form, reason);
        }
        if let Err(reason) = state.chosen_direction() {
            return refuse(Field::Form, reason);
        }
    }
    let request = state.request(max);
    let Some(request) = request.filter(|r| state.view().is_some() && state.is_current(r)) else {
        // La fenêtre dit déjà pourquoi, ou la réponse arrive : rien ne part.
        return refuse(Field::Form, Reason::Pending);
    };
    let mut payload = json!({ "object": state.object.0, "seed": state.seed });
    if let Some(speed) = request.speed_m_per_s {
        payload["chosen_speed_m_per_s"] = json!(speed);
    }
    if let Some(direction) = request.direction {
        payload["chosen_direction"] = json!(direction);
    }
    Ok(Submission {
        kind: kinds::SUPERNOVA,
        payload,
        timing: when::resolve(&state.when, view)?,
    })
}

fn line(ui: &mut egui::Ui, text: &str, tone: Tone) {
    match tone {
        Tone::Plain => hint(ui, text, false),
        Tone::OffModel => {
            ui.label(egui::RichText::new(text).color(OFF_MODEL_COLOR).strong());
        }
        Tone::Advanced => {
            ui.label(egui::RichText::new(text).color(ADVANCED_COLOR).strong());
        }
    }
}

fn speed_row(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    state: &mut SupernovaState,
    drawn: &str,
    catalog: &Catalog,
) {
    let label = catalog.tr(tx::KICK_SPEED_FIELD, &[]);
    let mut text = state.speed.clone().unwrap_or_else(|| drawn.to_owned());
    field_row(ui, &label, |ui, _| {
        let response = number_edit(
            ui,
            pane,
            "form-supernova-speed",
            &mut text,
            super::draw::NUMBER_WIDTH,
            true,
            &label,
        );
        if response.changed() {
            state.speed = (text != drawn).then(|| text.clone());
        }
        ui.weak("km/s");
    });
}

fn direction_row(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    state: &mut SupernovaState,
    drawn: &[String; 3],
    catalog: &Catalog,
) {
    let label = catalog.tr(tx::KICK_DIRECTION_FIELD, &[]);
    let mut texts = state.direction.clone().unwrap_or_else(|| drawn.clone());
    let mut changed = false;
    field_row(ui, &label, |ui, _| {
        for (i, text) in texts.iter_mut().enumerate() {
            let name = catalog.tr(tx::KICK_AXIS, &[("axis", Arg::Str(AXES[i]))]);
            changed |= number_edit(
                ui,
                pane,
                ("form-supernova-direction", i),
                text,
                super::draw::COMPONENT_WIDTH * 0.8,
                true,
                &name,
            )
            .changed();
        }
    });
    if changed {
        state.direction = (&texts != drawn).then_some(texts);
    }
}

fn kick_section(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    state: &mut SupernovaState,
    view: &UiView<'_>,
    catalog: &Catalog,
) {
    let (speed, direction) = state.drawn_texts(catalog.lang());
    ui.strong(catalog.tr(tx::KICK_HEADING, &[]));
    ui.weak(catalog.tr(tx::KICK_HINT, &[]));
    speed_row(ui, pane, state, &speed, catalog);
    direction_row(ui, pane, state, &direction, catalog);
    let max = view.event_limits.speed_max_m_per_s;
    for reason in [
        state.chosen_speed(max).err(),
        state.chosen_direction().err(),
    ]
    .into_iter()
    .flatten()
    {
        let message = FormRefusal::new(Field::Form, reason).message(catalog);
        ui.colored_label(ui.visuals().error_fg_color, message);
    }
    ui.horizontal(|ui| {
        let edited = state.speed.is_some() || state.direction.is_some();
        let reset = egui::Button::new(catalog.tr(tx::KICK_RESET, &[]));
        if ui.add_enabled(edited, reset).clicked() {
            state.reset_kick();
        }
        if ui.button(catalog.tr(tx::KICK_REDRAW, &[])).clicked() {
            state.redraw();
        }
    });
}

pub(super) fn draw(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    state: &mut SupernovaState,
    view: &UiView<'_>,
    catalog: &Catalog,
) {
    let shown = model(state, view, catalog);
    for (text, tone) in &shown.lines {
        line(ui, text, *tone);
    }
    if !shown.remnant.is_empty() {
        ui.add_space(ui.spacing().item_spacing.y);
        ui.strong(catalog.tr(tx::REMNANT_HEADING, &[]));
        for text in &shown.remnant {
            ui.label(text);
        }
    }
    if shown.kick {
        ui.add_space(ui.spacing().item_spacing.y);
        kick_section(ui, pane, state, view, catalog);
    }
    ui.add_space(ui.spacing().item_spacing.y);
    when_section(ui, pane, &mut state.when, view, catalog);
}
