//! Bandeau des notices de l'hôte (lot U2e, ADR-0016 point 3, plan U2 § 2.1 et § 2.2 ; lot U3f, plan U3 § 2.6) : un
//! modèle pur (`rows`), puis un dessin egui fin (`show`). Les notices sont traduites ici ; tout argument `*_tdb_s` est
//! affiché en date UTC. La plus récente est en haut ; 64 au plus ; fermeture une à une ; confirmation D57 sur un saut
//! refusé.
//!
//! U3f : une notice de rapport porte « Voir le rapport » et, si le rapport a des avertissements, les liste ; elle reste
//! cachée tant que la date affichée n'a pas atteint son événement ; les rapports de marée d'une même paire sont
//! regroupés (D75) ; l'`EventApplied` d'un événement de la simulation n'a pas de notice.

use std::collections::BTreeMap;

use pandora_events::{EventEnvelope, EventOrigin};
use pandora_i18n::keys::{ui, world};
use pandora_i18n::{Arg, Catalog};
use pandora_model::{EventId, ObjectId};

use crate::command::UiCommand;
use crate::format::{shown_date, utc_text};
use crate::names::display_name;
use crate::panels::events::{self, journal};
use crate::ui::{HostNoticeView, NoticeSeverity, UiView};

/// Nombre maximal de notices affichées.
pub const MAX_VISIBLE: usize = 64;
/// Suffixe d'un argument de notice qui est un instant TDB (secondes).
const TDB_ARG_SUFFIX: &str = "_tdb_s";
/// Séparateur de la liste d'avertissements d'un rapport.
const WARNING_SEPARATOR: &str = " ; ";
/// Type d'événement des avertissements de marée (`content::events::tidal_warning::KIND`).
const KIND_TIDAL_WARNING: &str = "tidal-warning";

/// Paire (primaire, secondaire) d'un avertissement de marée.
type Pair = (u64, u64);

/// Bouton de confirmation d'un saut refusé (D57).
#[derive(Debug, Clone, PartialEq)]
pub struct ConfirmOffer {
    pub label: String,
    pub hint: String,
    pub command: UiCommand,
}

/// Bouton « Voir le rapport » d'une ligne (U3f).
#[derive(Debug, Clone, PartialEq)]
pub struct ReportOffer {
    pub label: String,
    /// Événement dont le rapport s'ouvre.
    pub event: EventId,
}

/// Une ligne du bandeau.
#[derive(Debug, Clone, PartialEq)]
pub struct NoticeRow {
    /// La notice de l'hôte (identité de la fermeture) ; pour un groupe de marées, la plus récente.
    pub notice: HostNoticeView,
    /// Toutes les notices que la fermeture de la ligne ferme (`notice` comprise).
    pub members: Vec<HostNoticeView>,
    /// Sévérité affichée : un rapport porteur d'avertissements et un groupe de marées sont des `Warning`.
    pub severity: NoticeSeverity,
    pub severity_label: String,
    /// Texte traduit, arguments `*_tdb_s` en UTC.
    pub text: String,
    pub confirm: Option<ConfirmOffer>,
    pub report: Option<ReportOffer>,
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

/// Refus D57 : la clé du saut qui perd des objets, en sévérité `Warning`. La notice `Info` de clé
/// `world-jump-changes-dropped` que l'hôte émet après un saut confirmé constate une perte déjà faite (clé propre,
/// A-25) : elle ne propose jamais de confirmer.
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

fn plain_row(notice: &HostNoticeView, view: &UiView<'_>, catalog: &Catalog) -> NoticeRow {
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
        members: vec![notice.clone()],
        severity: notice.severity.clone(),
        severity_label: severity_label(&notice.severity, catalog),
        text: catalog.tr(&notice.key.0, &args),
        confirm,
        report: None,
    }
}

fn event_number(id: EventId) -> i64 {
    i64::try_from(id.0).unwrap_or(i64::MAX)
}

/// Ligne d'une notice de rapport (EF-19) : les avertissements traduits en `Warning`, sinon le titre en `Info` ; dans
/// les deux cas, « Voir le rapport ».
fn report_row(
    notice: &HostNoticeView,
    event: EventId,
    view: &UiView<'_>,
    catalog: &Catalog,
) -> NoticeRow {
    let mut row = plain_row(notice, view, catalog);
    if let Some(report) = &notice.report
        && !report.warnings.is_empty()
    {
        let warnings: Vec<String> = report
            .warnings
            .iter()
            .map(|w| catalog.tr(&w.0, &[]))
            .collect();
        let list = warnings.join(WARNING_SEPARATOR);
        row.severity = NoticeSeverity::Warning;
        row.severity_label = severity_label(&row.severity, catalog);
        row.text = catalog.tr(
            ui::NOTICE_EVENT_WARNINGS,
            &[
                ("event", Arg::Int(event_number(event))),
                ("warnings", Arg::Str(&list)),
            ],
        );
    }
    row.report = Some(ReportOffer {
        label: catalog.tr(ui::NOTICE_VIEW_REPORT, &[]),
        event,
    });
    row
}

fn tidal_pair(envelope: &EventEnvelope) -> Option<Pair> {
    if envelope.kind.0 != KIND_TIDAL_WARNING {
        return None;
    }
    let field = |name: &str| {
        envelope
            .payload
            .get(name)
            .and_then(serde_json::Value::as_u64)
    };
    Some((field("primary")?, field("secondary")?))
}

/// Paire de marée d'une notice de rapport dont l'événement est au journal.
fn pair_of(notice: &HostNoticeView, view: &UiView<'_>) -> Option<Pair> {
    notice.report.as_ref()?;
    tidal_pair(view.event_log.get(notice.event?)?)
}

/// Entrées de marée par paire à la date affichée : nombre et date de la dernière (D75). Le journal est trié par
/// époque : la lecture s'arrête à la date affichée.
fn tidal_entries(view: &UiView<'_>) -> BTreeMap<Pair, (usize, f64)> {
    let mut entries: BTreeMap<Pair, (usize, f64)> = BTreeMap::new();
    for envelope in view.event_log.iter() {
        if envelope.epoch_tdb_s > view.t_tdb_s {
            break;
        }
        if let Some(pair) = tidal_pair(envelope) {
            let entry = entries.entry(pair).or_insert((0, envelope.epoch_tdb_s));
            *entry = (entry.0 + 1, envelope.epoch_tdb_s);
        }
    }
    entries
}

fn object_name(view: &UiView<'_>, catalog: &Catalog, id: u64) -> String {
    view.objects
        .get(ObjectId(id))
        .map_or_else(|| format!("#{id}"), |o| display_name(o, catalog))
}

/// Ligne groupée d'une paire de marée (Q1 option B, D75) : mêmes arguments que `ui-journal-tidal-group`.
fn group_row(
    pair: Pair,
    members: &[&HostNoticeView],
    counts: &BTreeMap<Pair, (usize, f64)>,
    view: &UiView<'_>,
    catalog: &Catalog,
) -> NoticeRow {
    let last = members.last().copied().unwrap_or_else(|| {
        unreachable!("un groupe est créé avec sa première notice");
    });
    let (count, last_epoch) = counts
        .get(&pair)
        .copied()
        .unwrap_or((members.len(), view.t_tdb_s));
    let date = journal::utc_text(view, last_epoch);
    let body = object_name(view, catalog, pair.1);
    let primary = object_name(view, catalog, pair.0);
    let count = i64::try_from(count).unwrap_or(i64::MAX);
    NoticeRow {
        notice: last.clone(),
        members: members.iter().map(|n| (*n).clone()).collect(),
        severity: NoticeSeverity::Warning,
        severity_label: severity_label(&NoticeSeverity::Warning, catalog),
        text: catalog.tr(
            ui::NOTICE_TIDAL_GROUP,
            &[
                ("body", Arg::Str(&body)),
                ("primary", Arg::Str(&primary)),
                ("count", Arg::Int(count)),
                ("date", Arg::Str(&date)),
            ],
        ),
        confirm: None,
        report: last.event.map(|event| ReportOffer {
            label: catalog.tr(ui::NOTICE_VIEW_REPORT, &[]),
            event,
        }),
    }
}

/// Vrai quand le bandeau ne doit pas encore ou plus montrer la notice (§ 2.6) : un rapport dont l'événement est
/// postérieur à la date affichée ou qu'un rapport plus récent remplace, ou l'`EventApplied` d'un événement de la
/// simulation (son rapport le remplace).
fn is_hidden(
    notice: &HostNoticeView,
    index: usize,
    last_report: &BTreeMap<EventId, usize>,
    view: &UiView<'_>,
) -> bool {
    let Some(event) = notice.event else {
        return false;
    };
    let envelope = view.event_log.get(event);
    if notice.report.is_some() {
        let waiting = envelope.is_some_and(|e| e.epoch_tdb_s > view.t_tdb_s);
        return waiting || last_report.get(&event).is_some_and(|last| *last != index);
    }
    notice.key.0 == ui::NOTICE_EVENT_APPLIED
        && envelope.is_some_and(|e| e.origin == EventOrigin::Simulation)
}

/// Lignes du bandeau, la plus récente en premier, `MAX_VISIBLE` au plus. `dismissed` : notices fermées.
pub fn rows(view: &UiView<'_>, dismissed: &[HostNoticeView], catalog: &Catalog) -> Vec<NoticeRow> {
    let mut last_report: BTreeMap<EventId, usize> = BTreeMap::new();
    for (index, notice) in view.notices.iter().enumerate() {
        if let (Some(_), Some(event)) = (&notice.report, notice.event) {
            last_report.insert(event, index);
        }
    }
    let shown: Vec<usize> = visible_indices(view.notices, dismissed)
        .into_iter()
        .filter(|&i| !is_hidden(&view.notices[i], i, &last_report, view))
        .collect();
    let mut last_of_pair: BTreeMap<Pair, usize> = BTreeMap::new();
    for &i in &shown {
        if let Some(pair) = pair_of(&view.notices[i], view) {
            last_of_pair.insert(pair, i);
        }
    }
    let counts = if last_of_pair.is_empty() {
        BTreeMap::new()
    } else {
        tidal_entries(view)
    };
    let mut members: BTreeMap<Pair, Vec<&HostNoticeView>> = BTreeMap::new();
    let mut out: Vec<NoticeRow> = Vec::new();
    for &i in &shown {
        let notice = &view.notices[i];
        match pair_of(notice, view) {
            Some(pair) => {
                let group = members.entry(pair).or_default();
                group.push(notice);
                if last_of_pair.get(&pair) == Some(&i) {
                    out.push(group_row(pair, group, &counts, view, catalog));
                }
            }
            None => match (&notice.report, notice.event) {
                (Some(_), Some(event)) => out.push(report_row(notice, event, view, catalog)),
                _ => out.push(plain_row(notice, view, catalog)),
            },
        }
    }
    out.into_iter().rev().take(MAX_VISIBLE).collect()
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

/// Dessine le bandeau. Confirmer un saut ferme aussi sa notice ; « Voir le rapport » dépose une demande lue par la
/// fenêtre du rapport.
pub fn show(ui: &mut egui::Ui, rows: &[NoticeRow], catalog: &Catalog) -> NoticeOutput {
    let mut out = NoticeOutput::default();
    for row in rows {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(severity_color(&row.severity), &row.severity_label);
            ui.label(&row.text);
            if let Some(offer) = &row.confirm
                && ui.button(&offer.label).on_hover_text(&offer.hint).clicked()
            {
                out.commands.push(offer.command.clone());
                out.dismissed.extend(row.members.iter().cloned());
            }
            if let Some(offer) = &row.report
                && ui.button(&offer.label).clicked()
            {
                events::request_report(ui.ctx(), offer.event);
            }
            if ui
                .small_button(catalog.tr(ui::NOTICE_DISMISS, &[]))
                .clicked()
            {
                out.dismissed.extend(row.members.iter().cloned());
            }
        });
    }
    out
}
