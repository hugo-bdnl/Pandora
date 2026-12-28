//! Temps (lot U2e, EF-05 à EF-08, plan U2 § 2.5) : un modèle pur (`model`), puis un dessin egui fin (`show`).
//! Pause, vitesse (sept crans et curseur logarithmique borné), champ « Aller à la date », retour arrière,
//! indicateur « simulation en retard », barre de progression du recalcul.

use pandora_i18n::keys::ui;
use pandora_i18n::{Arg, Catalog};

use crate::advance::{AdvanceProgress, tx29, wait_text};
use crate::command::UiCommand;
use crate::format::{plain_number, shown_date};
use crate::panels::event_form::{FormRequest, request_open};
use crate::ui::{UiView, UtcView};

/// Dernière année des éphémérides : au-delà, le calendrier est prolongé (TX-37, ADR-0033 § 6).
const LAST_REAL_SKY_YEAR: i32 = 2076;
/// Année julienne en secondes (`constantes.md`).
const YEAR_S: f64 = 31_557_600.0;
/// Crans de vitesse (Q3 = A, D73) : 1 s/s, 1 min/s, 1 h/s, 1 j/s, 1 sem/s, 30 j/s, 1 an/s.
pub const WARP_PRESETS_S_PER_S: [f64; 7] =
    [1.0, 60.0, 3_600.0, 86_400.0, 604_800.0, 2_592_000.0, YEAR_S];
/// Bornes du curseur : les extrêmes des crans.
pub const WARP_MIN_S_PER_S: f64 = 1.0;
pub const WARP_MAX_S_PER_S: f64 = YEAR_S;
/// Pas des boutons de retour arrière : 1 h, 1 j, 30 j.
pub const REWIND_STEPS_S: [f64; 3] = [3_600.0, 86_400.0, 2_592_000.0];
/// Un cran est actif quand `|ln(w / cran)|` est sous ce seuil.
const ACTIVE_LOG_TOLERANCE: f64 = 1e-6;
/// Historique minimal pour qu'un retour arrière ait un sens, s.
const MIN_HISTORY_S: f64 = 1.0;
/// Longueur maximale du texte de date saisi (validation à la frontière).
pub const MAX_DATE_CHARS: usize = 64;
const WEEK_S: f64 = 604_800.0;
const DAY_S: f64 = 86_400.0;
const HOUR_S: f64 = 3_600.0;
const MINUTE_S: f64 = 60.0;
const WARP_DECIMALS: usize = 1;
const PERCENT: f64 = 100.0;

/// Vitesse ramenée dans [`WARP_MIN_S_PER_S` ; `WARP_MAX_S_PER_S`] ; non finie : le minimum.
pub fn clamp_warp(s_per_s: f64) -> f64 {
    if s_per_s.is_finite() {
        s_per_s.clamp(WARP_MIN_S_PER_S, WARP_MAX_S_PER_S)
    } else {
        WARP_MIN_S_PER_S
    }
}

/// « 1 j/s », « 3,2 h/s » : la plus grande unité dont la valeur dépasse 1 (la semaine entre 1 sem. et 30 j).
pub fn warp_label(s_per_s: f64, catalog: &Catalog) -> String {
    let w = clamp_warp(s_per_s);
    let (key, unit_s) = if w >= YEAR_S {
        (ui::WARP_YEAR, YEAR_S)
    } else if w >= DAY_S * 30.0 {
        (ui::WARP_DAY, DAY_S)
    } else if w >= WEEK_S {
        (ui::WARP_WEEK, WEEK_S)
    } else if w >= DAY_S {
        (ui::WARP_DAY, DAY_S)
    } else if w >= HOUR_S {
        (ui::WARP_HOUR, HOUR_S)
    } else if w >= MINUTE_S {
        (ui::WARP_MIN, MINUTE_S)
    } else {
        (ui::WARP_S, 1.0)
    };
    let value = plain_number(w / unit_s, WARP_DECIMALS, catalog.lang());
    catalog.tr(key, &[("value", Arg::Str(&value))])
}

/// Un cran de vitesse.
#[derive(Debug, Clone, PartialEq)]
pub struct PresetButton {
    pub seconds: f64,
    pub label: String,
    pub active: bool,
    pub command: UiCommand,
}

/// Un bouton de retour arrière ; `command` est `None` quand il est désactivé.
#[derive(Debug, Clone, PartialEq)]
pub struct RewindButton {
    pub label: String,
    pub enabled: bool,
    pub command: Option<UiCommand>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProgressBar {
    /// Dans [0 ; 1].
    pub fraction: f32,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimeModel {
    /// Date UTC présentée, suffixée « UTC ».
    pub date: String,
    /// TX-37 : date présentée après 2076.
    pub extended: Option<String>,
    pub pause_label: String,
    /// Le plus long des deux libellés (« Pause », « Reprendre ») dans la langue courante : le bouton a toujours la
    /// largeur de celui-là, pour que la barre ne se réorganise pas quand il change.
    pub pause_widest_label: String,
    pub pause_command: UiCommand,
    /// Vitesse courante, ex. « 1 j/s ».
    pub warp_label: String,
    pub presets: Vec<PresetButton>,
    pub rewinds: Vec<RewindButton>,
    /// « simulation en retard » quand l'hôte borne l'instant présenté.
    pub clamped: Option<String>,
    /// TX-33, borne de simulation atteinte (CA-138) ; exclusif de `clamped`.
    pub range_end: Option<String>,
    pub progress: Option<ProgressBar>,
    /// TX-21 : vitesse réelle, seulement quand le calcul ne tient pas la vitesse demandée.
    pub actual_speed: Option<String>,
    /// Avance en cours : remplace la barre de recalcul, grise les commandes refusées.
    pub advance: Option<AdvanceRow>,
}

/// TX-28 et « Arrêter ici ».
#[derive(Debug, Clone, PartialEq)]
pub struct AdvanceRow {
    pub text: String,
    /// Dans [0 ; 1].
    pub fraction: f32,
    pub stop_label: String,
}

impl AdvanceRow {
    pub fn new(
        progress: AdvanceProgress,
        fraction: Option<f64>,
        utc_of: fn(f64) -> Option<UtcView>,
        catalog: &Catalog,
    ) -> Self {
        let date = shown_date(progress.reached_tdb_s, utc_of, catalog);
        let text = match progress.remaining_s {
            Some(s) => catalog.tr(
                ui::ADVANCE_RUNNING,
                &[
                    ("date", Arg::Str(&date)),
                    ("duration", Arg::Str(&wait_text(s, catalog))),
                ],
            ),
            None => catalog.tr(ui::ADVANCE_RUNNING_UNMEASURED, &[("date", Arg::Str(&date))]),
        };
        Self {
            text,
            fraction: fraction.map_or(0.0, |f| f.clamp(0.0, 1.0) as f32),
            stop_label: catalog.tr(ui::ADVANCE_STOP, &[]),
        }
    }
}

/// TX-21 apparaît sous cette part de la vitesse demandée (spec 005 § 6, D163).
const SHOWN_BELOW: f64 = 0.99;
/// Durée minimale d'affichage, et période de mise à jour du nombre, s : pas de clignotement.
const HOLD_S: f64 = 1.0;
const REFRESH_S: f64 = 0.5;

/// Vitesse réelle affichée et depuis quand. Valeur remplacée à chaque image.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ActualSpeed {
    /// Vitesse affichée, s simulées par seconde.
    pub shown_s_per_s: Option<f64>,
    updated_s: f64,
    below_s: f64,
}

impl ActualSpeed {
    /// `actual` : vitesse tenue, `None` en pause ; `requested` : vitesse demandée ; `now_s` : horloge de l'interface.
    #[must_use]
    pub fn advanced(self, actual: Option<f64>, requested: f64, now_s: f64) -> Self {
        let Some(actual) = actual.filter(|a| a.is_finite()) else {
            return Self::default();
        };
        let below = actual < SHOWN_BELOW * requested;
        let below_s = if below { now_s } else { self.below_s };
        match self.shown_s_per_s {
            None if below => Self {
                shown_s_per_s: Some(actual),
                updated_s: now_s,
                below_s,
            },
            None => Self::default(),
            Some(_) if !below && now_s - self.below_s >= HOLD_S => Self::default(),
            Some(_) if below && now_s - self.updated_s >= REFRESH_S => Self {
                shown_s_per_s: Some(actual),
                updated_s: now_s,
                below_s,
            },
            Some(_) => Self { below_s, ..self },
        }
    }
}

fn is_preset(warp: f64, preset: f64) -> bool {
    warp.is_finite() && warp > 0.0 && (warp / preset).ln().abs() < ACTIVE_LOG_TOLERANCE
}

fn presets(warp: f64, catalog: &Catalog) -> Vec<PresetButton> {
    WARP_PRESETS_S_PER_S
        .iter()
        .map(|&seconds| PresetButton {
            seconds,
            label: warp_label(seconds, catalog),
            active: is_preset(warp, seconds),
            command: UiCommand::SetWarp(seconds),
        })
        .collect()
}

fn rewinds(view: &UiView<'_>, catalog: &Catalog) -> Vec<RewindButton> {
    let present = view.t_tdb_s;
    let earliest = view.earliest_tdb_s;
    let enabled =
        present.is_finite() && earliest.is_finite() && present - earliest >= MIN_HISTORY_S;
    let keys = [
        ui::TIME_REWIND_HOUR,
        ui::TIME_REWIND_DAY,
        ui::TIME_REWIND_MONTH,
    ];
    keys.iter()
        .zip(REWIND_STEPS_S)
        .map(|(key, step)| RewindButton {
            label: catalog.tr(key, &[]),
            enabled,
            command: enabled.then(|| UiCommand::Rewind((present - step).max(earliest))),
        })
        .collect()
}

fn progress(fraction: Option<f64>, catalog: &Catalog) -> Option<ProgressBar> {
    let fraction = fraction?;
    let clean = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let percent = format!("{}", (clean * PERCENT).round() as u32);
    Some(ProgressBar {
        fraction: clean as f32,
        label: catalog.tr(ui::PROGRESS_REPLAY, &[("percent", Arg::Str(&percent))]),
    })
}

/// Le plus long (en caractères) des libellés « Pause » et « Reprendre » ; « Pause » à égalité.
fn widest_pause_label(catalog: &Catalog) -> String {
    let pause = catalog.tr(ui::TIME_PAUSE, &[]);
    let resume = catalog.tr(ui::TIME_RESUME, &[]);
    if resume.chars().count() > pause.chars().count() {
        resume
    } else {
        pause
    }
}

/// Bouton pause/reprise de largeur fixe : celle du plus long libellé, relevée avec la police du bouton.
fn pause_button(ui: &mut egui::Ui, model: &TimeModel) -> egui::Response {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let color = ui.visuals().text_color();
    let widest = ui
        .painter()
        .layout_no_wrap(model.pause_widest_label.clone(), font, color)
        .size()
        .x;
    let width = widest + 2.0 * ui.spacing().button_padding.x;
    ui.add_sized(
        [width, ui.spacing().interact_size.y],
        egui::Button::new(&model.pause_label),
    )
}

/// Modèle de la barre du temps.
pub fn model(view: &UiView<'_>, catalog: &Catalog) -> TimeModel {
    TimeModel {
        date: shown_date(view.t_tdb_s, view.utc_of, catalog),
        extended: (view.utc_of)(view.t_tdb_s)
            .filter(|u| u.year > LAST_REAL_SKY_YEAR)
            .map(|_| catalog.tr(ui::DATE_EXTENDED, &[])),
        pause_label: catalog.tr(
            if view.paused {
                ui::TIME_RESUME
            } else {
                ui::TIME_PAUSE
            },
            &[],
        ),
        pause_widest_label: widest_pause_label(catalog),
        pause_command: UiCommand::Pause(!view.paused),
        warp_label: warp_label(view.warp_s_per_s, catalog),
        presets: presets(view.warp_s_per_s, catalog),
        rewinds: rewinds(view, catalog),
        clamped: (view.clamped && !view.range_end).then(|| catalog.tr(ui::TIME_CLAMPED, &[])),
        range_end: view.range_end.then(|| catalog.tr(ui::SIM_LIMIT, &[])),
        progress: progress(view.replay_fraction, catalog),
        actual_speed: None,
        advance: None,
    }
}

/// Texte saisi borné à [`MAX_DATE_CHARS`] caractères.
pub fn clamp_date_text(text: &str) -> String {
    text.chars().take(MAX_DATE_CHARS).collect()
}

impl TimeModel {
    /// Vrai quand une indication passagère est à montrer.
    pub fn has_status(&self) -> bool {
        self.extended.is_some()
            || self.clamped.is_some()
            || self.actual_speed.is_some()
            || self.range_end.is_some()
    }
}

/// Indications passagères, dans leur propre cadre au-dessus de la barre : dans la barre, leur apparition déplacerait les
/// boutons et changerait leurs identifiants, donc un clic ou un glisser en cours serait perdu.
pub fn show_status(ui: &mut egui::Ui, model: &TimeModel, catalog: &Catalog) {
    let rows = [
        (&model.clamped, Some(ui::TIME_CLAMPED_HINT)),
        (&model.actual_speed, None),
        (&model.range_end, Some(ui::TIME_RANGE_END_HINT)),
    ];
    ui.horizontal(|ui| {
        if let Some(extended) = &model.extended {
            ui.label(extended);
        }
        for (label, hint) in rows {
            let Some(label) = label else { continue };
            let shown = ui.colored_label(egui::Color32::from_rgb(240, 190, 100), label);
            if let Some(hint) = hint {
                shown.on_hover_text(catalog.tr(hint, &[]));
            }
        }
    });
}

/// Ligne des vitesses : date présentée, pause, crans, curseur.
fn show_speed_row(
    ui: &mut egui::Ui,
    model: &TimeModel,
    warp_s_per_s: f64,
    catalog: &Catalog,
    out: &mut Vec<UiCommand>,
) {
    ui.horizontal_wrapped(|ui| {
        if model.advance.is_some() {
            ui.disable();
        }
        ui.label(egui::RichText::new(&model.date).strong().monospace());
        if tx29(pause_button(ui, model), catalog).clicked() {
            out.push(model.pause_command.clone());
        }
        ui.weak(catalog.tr(ui::TIME_SPEED, &[]))
            .on_hover_text(catalog.tr(ui::TIME_SPEED_HINT, &[]));
        for preset in &model.presets {
            if tx29(ui.selectable_label(preset.active, &preset.label), catalog).clicked() {
                out.push(preset.command.clone());
            }
        }
        let mut warp = clamp_warp(warp_s_per_s);
        let slider = egui::Slider::new(&mut warp, WARP_MIN_S_PER_S..=WARP_MAX_S_PER_S)
            .logarithmic(true)
            .clamping(egui::SliderClamping::Always)
            .custom_formatter(|v, _| warp_label(v, catalog))
            .show_value(true);
        if tx29(ui.add(slider), catalog).changed() {
            out.push(UiCommand::SetWarp(clamp_warp(warp)));
        }
    });
}

/// Ligne du bas : champ de date, retour arrière, progression.
fn show_date_row(
    ui: &mut egui::Ui,
    model: &TimeModel,
    date_text: &mut String,
    catalog: &Catalog,
    out: &mut Vec<UiCommand>,
) {
    ui.horizontal_wrapped(|ui| {
        if model.advance.is_some() {
            ui.disable();
        }
        let label = ui.weak(catalog.tr(ui::TIME_DATE_LABEL, &[]));
        let edit = egui::TextEdit::singleline(date_text)
            .hint_text(catalog.tr(ui::TIME_DATE_HINT, &[]))
            .char_limit(MAX_DATE_CHARS)
            .desired_width(180.0);
        let response = tx29(ui.add(edit.id_salt("ui-date-field")), catalog).labelled_by(label.id);
        let enter = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if tx29(ui.button(catalog.tr(ui::TIME_GO, &[])), catalog).clicked() || enter {
            out.push(UiCommand::JumpUtc(clamp_date_text(date_text)));
        }
        ui.separator();
        for rewind in &model.rewinds {
            let button = ui
                .add_enabled(rewind.enabled, egui::Button::new(&rewind.label))
                .on_hover_text(catalog.tr(ui::TIME_REWIND_HINT, &[]));
            if tx29(button, catalog).clicked()
                && let Some(command) = &rewind.command
            {
                out.push(command.clone());
            }
        }
        if let Some(bar) = model.progress.as_ref().filter(|_| model.advance.is_none()) {
            ui.add(
                egui::ProgressBar::new(bar.fraction)
                    .desired_width(160.0)
                    .text(&bar.label),
            );
        }
    });
}

/// Dessine la barre du temps ; rend les commandes de l'utilisateur. `date_text` est le champ « Aller à la date ».
pub fn show(
    ui: &mut egui::Ui,
    model: &TimeModel,
    warp_s_per_s: f64,
    date_text: &mut String,
    catalog: &Catalog,
) -> Vec<UiCommand> {
    let mut out = Vec::new();
    show_speed_row(ui, model, warp_s_per_s, catalog, &mut out);
    show_date_row(ui, model, date_text, catalog, &mut out);
    ui.weak(catalog.tr(ui::TIME_GO_HINT, &[]));
    // « Avancer… » sous « Aller à la date », chacun avec sa phrase (TX-22, TX-23).
    ui.horizontal_wrapped(|ui| {
        let button = egui::Button::new(catalog.tr(ui::ADVANCE_BUTTON, &[]));
        if tx29(ui.add_enabled(model.advance.is_none(), button), catalog).clicked() {
            request_open(ui.ctx(), FormRequest::Advance(None));
        }
        ui.weak(catalog.tr(ui::ADVANCE_HINT, &[]));
    });
    if let Some(advance) = &model.advance {
        show_advance_row(ui, advance, &mut out);
    }
    out
}

/// Dernière ligne de la barre : « Arrêter ici » en premier, à gauche, sous TX-28.
fn show_advance_row(ui: &mut egui::Ui, advance: &AdvanceRow, out: &mut Vec<UiCommand>) {
    ui.separator();
    ui.label(egui::RichText::new(&advance.text).strong());
    ui.horizontal(|ui| {
        if ui.button(&advance.stop_label).clicked() {
            out.push(UiCommand::StopAdvance);
        }
        ui.add(egui::ProgressBar::new(advance.fraction).desired_width(160.0));
    });
}
