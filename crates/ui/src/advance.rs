//! Avance jusqu'à une date (lot A1.5 d'E2.2a) : ce que l'hôte fournit à l'interface et le texte d'une attente.

use pandora_i18n::keys::{ui, world};
use pandora_i18n::{Arg, Catalog};

use crate::format::plain_number;

const MINUTE_S: f64 = 60.0;
const HOUR_S: f64 = 3_600.0;
/// Clé de la mémoire d'egui : une avance est en cours.
const LOCKED_ID: &str = "ui-advance-locked";

/// Avance en cours (`HostHandle::advance_status`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdvanceProgress {
    pub reached_tdb_s: f64,
    /// `None` avant la première mesure du débit.
    pub remaining_s: Option<f64>,
}

/// Attente estimée d'une avance.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Wait {
    #[default]
    Pending,
    Known(f64),
    /// L'hôte n'a pas d'estimation.
    Unknown,
}

/// Attentes estimées jusqu'à `target_tdb_s`, lunes gardées ou suivies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estimates {
    pub target_tdb_s: f64,
    pub kept: Wait,
    pub followed: Wait,
}

/// Ce que l'hôte sait de l'avance, fourni avant chaque image.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AdvanceFeed {
    pub progress: Option<AdvanceProgress>,
    pub estimates: Option<Estimates>,
    /// Départ de la partie, lu quand le formulaire est ouvert.
    pub departure_tdb_s: Option<f64>,
}

/// « 19 s », « 3 min », « 1,1 h ».
pub fn wait_text(seconds: f64, catalog: &Catalog) -> String {
    let s = if seconds.is_finite() {
        seconds.max(1.0)
    } else {
        1.0
    };
    let (key, value, decimals) = if s.round() < MINUTE_S {
        (ui::DURATION_S, s, 0)
    } else if (s / MINUTE_S).round() < MINUTE_S {
        (ui::DURATION_MIN, s / MINUTE_S, 0)
    } else {
        (ui::DURATION_H, s / HOUR_S, 1)
    };
    let value = plain_number(value, decimals, catalog.lang());
    catalog.tr(key, &[("value", Arg::Str(&value))])
}

/// Publié par `Ui::frame` : les panneaux grisent ce que l'hôte refuserait (TX-29).
pub(crate) fn set_locked(ctx: &egui::Context, locked: bool) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(LOCKED_ID), locked));
}

/// TX-29 en infobulle d'une commande grisée par l'avance (les autres raisons de griser gardent la leur).
pub(crate) fn tx29(response: egui::Response, catalog: &Catalog) -> egui::Response {
    if locked(&response.ctx) {
        response.on_disabled_hover_text(catalog.tr(world::ADVANCE_IN_PROGRESS, &[]))
    } else {
        response
    }
}

pub(crate) fn locked(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(egui::Id::new(LOCKED_ID)))
        .unwrap_or(false)
}
