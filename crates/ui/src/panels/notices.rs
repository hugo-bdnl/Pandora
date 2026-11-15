//! Bandeau des notices de l'hôte (lot U2e, ADR-0016 point 3, plan U2 § 2.1 et § 2.2) : un modèle pur (`rows`), puis
//! un dessin egui fin (`show`). Les notices sont traduites ici ; tout argument `*_tdb_s` est affiché en date UTC.
//! La plus récente est en haut ; 64 au plus ; fermeture une à une ; confirmation D57 sur un saut refusé.

use pandora_i18n::keys::{ui, world};
use pandora_i18n::{Arg, Catalog};

use crate::command::UiCommand;
use crate::format::{shown_date, utc_text};
use crate::ui::{HostNoticeView, NoticeSeverity, UiView};

/// Nombre maximal de notices affichées.
pub const MAX_VISIBLE: usize = 64;
/// Suffixe d'un argument de notice qui est un instant TDB (secondes).
const TDB_ARG_SUFFIX: &str = "_tdb_s";

/// Bouton de confirmation d'un saut refusé (D57).
#[derive(Debug, Clone, PartialEq)]
pub struct ConfirmOffer {
    pub label: String,
    pub hint: String,
    pub command: UiCommand,
}

/// Une ligne du bandeau.
#[derive(Debug, Clone, PartialEq)]
pub struct NoticeRow {
    /// La notice de l'hôte (identité de la fermeture).
    pub notice: HostNoticeView,
    pub severity_label: String,
    /// Texte traduit, arguments `*_tdb_s` en UTC.
    pub text: String,
    pub confirm: Option<ConfirmOffer>,
}

/// Retire de `pool` la première entrée égale à `notice` ; vrai si elle existait.
fn take_equal(pool: &mut Vec<HostNoticeView>, notice: &HostNoticeView) -> bool {
    match pool.iter().position(|p| p == notice) {
        Some(at) => {
            pool.remove(at);
            true
        }
        None => false,
    }
}

/// Indices (ordre de l'hôte, du plus ancien au plus récent) des notices non fermées. Une fermeture masque une
/// occurrence : les plus anciennes d'abord, une notice identique arrivée ensuite reste donc visible.
pub fn visible_indices(notices: &[HostNoticeView], dismissed: &[HostNoticeView]) -> Vec<usize> {
    let mut pool = dismissed.to_vec();
    notices
        .iter()
        .enumerate()
        .filter(|(_, notice)| !take_equal(&mut pool, notice))
        .map(|(index, _)| index)
        .collect()
}

/// Refus D57 : la clé du saut qui perd des objets, en sévérité `Warning`. La notice `Info` de même clé que l'hôte
/// émet après un saut confirmé constate une perte déjà faite : elle ne propose jamais de confirmer.
fn is_refusal(notice: &HostNoticeView) -> bool {
    notice.key.0 == world::JUMP_DROPS_RUNTIME_OBJECTS && notice.severity == NoticeSeverity::Warning
}

/// Confirmations D57 en attente parmi `notices` : un autre saut ou retour arrière les rend obsolètes.
pub fn pending_confirmations(notices: &[HostNoticeView]) -> Vec<HostNoticeView> {
    notices.iter().filter(|n| is_refusal(n)).cloned().collect()
}

/// Notices de confirmation D57 visibles que `commands` rendent obsolètes (à ajouter aux fermées). Un saut, un retour
/// arrière, un chargement ou un changement du journal d'événements quitte l'état que la confirmation visait.
pub fn retired_by(
    commands: &[UiCommand],
    notices: &[HostNoticeView],
    dismissed: &[HostNoticeView],
) -> Vec<HostNoticeView> {
    let moves = commands.iter().any(|c| {
        matches!(
            c,
            UiCommand::JumpUtc(_)
                | UiCommand::JumpUtcConfirmed(_)
                | UiCommand::Rewind(_)
                | UiCommand::Load(_)
                | UiCommand::Submit { .. }
                | UiCommand::SubmitNow { .. }
                | UiCommand::Cancel(_)
        )
    });
    if !moves {
        return Vec::new();
    }
    let pending = pending_confirmations(notices);
    visible_indices(notices, dismissed)
        .into_iter()
        .map(|i| &notices[i])
        .filter(|n| pending.contains(n))
        .cloned()
        .collect()
}

/// Fermetures encore utiles : celles dont une notice de l'hôte existe toujours (les autres ont été évincées).
pub fn prune(dismissed: &[HostNoticeView], notices: &[HostNoticeView]) -> Vec<HostNoticeView> {
    let mut pool = notices.to_vec();
    dismissed
        .iter()
        .filter(|d| take_equal(&mut pool, d))
        .cloned()
        .collect()
}

/// Valeur affichée d'un argument : un instant `*_tdb_s` lisible devient une date UTC, le reste reste tel quel.
fn shown_arg(name: &str, value: &str, view: &UiView<'_>, catalog: &Catalog) -> String {
    if name.ends_with(TDB_ARG_SUFFIX)
        && let Ok(t) = value.trim().parse::<f64>()
        && t.is_finite()
    {
        let date = shown_date(t, view.utc_of, catalog);
        if date != crate::format::MISSING {
            return date;
        }
    }
    value.to_owned()
}

fn severity_label(severity: &NoticeSeverity, catalog: &Catalog) -> String {
    let key = match severity {
        NoticeSeverity::Info => ui::NOTICE_INFO,
        NoticeSeverity::Warning => ui::NOTICE_WARNING,
        NoticeSeverity::Error => ui::NOTICE_ERROR,
    };
    catalog.tr(key, &[])
}

/// Nom de l'argument qui porte la date visée par un saut refusé (D57).
const JUMP_TARGET_ARG: &str = "target_tdb_s";

/// Ordre de saut confirmé vers la date visée PAR CETTE notice (jamais vers un autre saut saisi depuis).
fn confirm_command(notice: &HostNoticeView, view: &UiView<'_>) -> Option<UiCommand> {
    if !is_refusal(notice) {
        return None;
    }
    let (_, value) = notice.args.iter().find(|(n, _)| n == JUMP_TARGET_ARG)?;
    let t = value.trim().parse::<f64>().ok().filter(|t| t.is_finite())?;
    utc_text(t, view.utc_of).map(UiCommand::JumpUtcConfirmed)
}

fn row(notice: &HostNoticeView, view: &UiView<'_>, catalog: &Catalog) -> NoticeRow {
    let shown: Vec<(String, String)> = notice
        .args
        .iter()
        .map(|(name, value)| (name.clone(), shown_arg(name, value, view, catalog)))
        .collect();
    let args: Vec<(&str, Arg<'_>)> = shown
        .iter()
        .map(|(name, value)| (name.as_str(), Arg::Str(value)))
        .collect();
    let confirm = confirm_command(notice, view).map(|command| ConfirmOffer {
        label: catalog.tr(ui::TIME_CONFIRM_JUMP, &[]),
        hint: catalog.tr(ui::TIME_CONFIRM_JUMP_HINT, &[]),
        command,
    });
    NoticeRow {
        notice: notice.clone(),
        severity_label: severity_label(&notice.severity, catalog),
        text: catalog.tr(&notice.key.0, &args),
        confirm,
    }
}

/// Lignes du bandeau, la plus récente en premier, `MAX_VISIBLE` au plus. `dismissed` : notices fermées.
pub fn rows(view: &UiView<'_>, dismissed: &[HostNoticeView], catalog: &Catalog) -> Vec<NoticeRow> {
    visible_indices(view.notices, dismissed)
        .into_iter()
        .rev()
        .take(MAX_VISIBLE)
        .map(|index| row(&view.notices[index], view, catalog))
        .collect()
}

fn severity_color(severity: &NoticeSeverity) -> egui::Color32 {
    match severity {
        NoticeSeverity::Info => egui::Color32::from_rgb(130, 180, 240),
        NoticeSeverity::Warning => egui::Color32::from_rgb(240, 190, 100),
        NoticeSeverity::Error => egui::Color32::from_rgb(240, 130, 120),
    }
}

/// Résultat du dessin : commandes de l'utilisateur et notice fermée pendant l'image.
#[derive(Debug, Default)]
pub struct NoticeOutput {
    pub commands: Vec<UiCommand>,
    pub dismissed: Vec<HostNoticeView>,
}

/// Dessine le bandeau. Confirmer un saut ferme aussi sa notice.
pub fn show(ui: &mut egui::Ui, rows: &[NoticeRow], catalog: &Catalog) -> NoticeOutput {
    let mut out = NoticeOutput::default();
    for row in rows {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(severity_color(&row.notice.severity), &row.severity_label);
            ui.label(&row.text);
            if let Some(offer) = &row.confirm
                && ui.button(&offer.label).on_hover_text(&offer.hint).clicked()
            {
                out.commands.push(offer.command.clone());
                out.dismissed.push(row.notice.clone());
            }
            if ui
                .small_button(catalog.tr(ui::NOTICE_DISMISS, &[]))
                .clicked()
            {
                out.dismissed.push(row.notice.clone());
            }
        });
    }
    out
}
