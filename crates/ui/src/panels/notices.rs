//! Bandeau des notices de l'hôte (lot U2e, ADR-0016 point 3, plan U2 § 2.1 et § 2.2 ; lot U3f, plan U3 § 2.6) : un
//! modèle pur (`rows`), puis un dessin egui fin (`show`). Les notices sont traduites ici ; tout argument `*_tdb_s` est
//! affiché en date UTC. La plus récente est en haut ; 64 au plus ; fermeture une à une ; confirmation D57 sur un saut
//! refusé.
//!
//! U3f : une notice de rapport porte « Voir le rapport » et, si le rapport a des avertissements, les liste ; elle reste
//! cachée tant que la date affichée n'a pas atteint son événement ; les rapports de marée d'une même paire sont
//! regroupés (D75) ; l'`EventApplied` d'un événement de la simulation n'a pas de notice.
//!
//! Lot 3b (EF-45) : les lunes non liées et les collisions de lune sont tirées du journal, une ligne par lune et par type
//! (nombre de cas et date du dernier cas jusqu'à la date affichée). Elles viennent APRÈS les notices de l'hôte (une erreur
//! récente reste en haut), la plus récente d'abord ; `MOON_RESERVE` places leur sont gardées sous le plafond.

use std::collections::BTreeMap;

use pandora_events::EventOrigin;
use pandora_i18n::keys::{disruption, ui, world};
use pandora_i18n::{Arg, Catalog};
use pandora_model::{EventId, ObjectId, Selection};

use crate::advance::tx29;
use crate::command::UiCommand;
use crate::disruption::is_body_limit;
use crate::event_index::{EventIndex, MoonEvent, MoonEventKind, Pair};
use crate::format::{shown_date, translate_if_known, utc_text};
use crate::names::{moon_until, shown_name};
use crate::panels::absorbed::{self, Absorbed};
use crate::panels::event_form::{FormRequest, kinds, request_open};
use crate::panels::events::{self, journal};
use crate::panels::impact_report;
use crate::panels::system_report::banner;
use crate::ui::{HostNoticeView, NoticeSeverity, UiView};

/// Nombre maximal de notices affichées.
pub const MAX_VISIBLE: usize = 64;
/// Places gardées aux lignes de lunes quand les notices de l'hôte remplissent le bandeau (13 lunes, 2 types).
const MOON_RESERVE: usize = 26;
/// Suffixe d'un argument de notice qui est un instant TDB (secondes).
const TDB_ARG_SUFFIX: &str = "_tdb_s";
/// Longueur maximale, en caractères, d'un argument brut affiché et de la ligne de détail d'un refus (A-36).
pub const DETAIL_MAX_CHARS: usize = 200;
/// Nom de l'argument qui porte le détail brut d'une erreur d'entrée-sortie ou de syntaxe.
const DETAIL_ARG: &str = "detail";
/// Nom de l'argument qui désigne la partie incohérente d'un fichier ; traduit par `ui-what-<valeur>`.
const WHAT_ARG: &str = "what";
/// Séparateur de la liste d'avertissements d'un rapport.
const WARNING_SEPARATOR: &str = " ; ";
/// Durée d'affichage d'une notice `Info`, secondes réelles : au-delà, elle se ferme seule. Les avertissements et les
/// erreurs restent jusqu'à fermeture par l'utilisateur (rien n'est écrit au plan U2 ni U3 : valeur de l'orchestrateur).
pub const INFO_LIFETIME_S: f64 = 8.0;

/// Instant (horloge de l'interface, s) où chaque notice `Info` est apparue dans le bandeau. Valeur remplacée à chaque
/// image, jamais mutée : `advanced` rend le nouvel état et les notices échues.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InfoClock {
    first_shown: Vec<(HostNoticeView, f64)>,
}

/// Rapport d'impact ou de système : sa ligne reste jusqu'à fermeture, plus rien d'autre n'annonce l'événement (D172).
fn stays(notice: &HostNoticeView) -> bool {
    notice.report.as_ref().is_some_and(|r| {
        r.system.is_some() || r.title.0 == pandora_i18n::keys::events::REPORT_IMPACT
    })
}

impl InfoClock {
    /// État à l'instant `now_s` pour les lignes affichées `rows` : une notice `Info` nouvellement affichée est datée,
    /// une notice qui n'est plus affichée est oubliée, une notice affichée depuis `INFO_LIFETIME_S` ou plus est rendue
    /// (à fermer). Une notice retenue (rapport en attente de son impact) n'est pas dans `rows` : son délai ne court pas.
    pub fn advanced(&self, rows: &[NoticeRow], now_s: f64) -> (Self, Vec<HostNoticeView>) {
        let mut previous = self.first_shown.clone();
        let mut kept = Vec::new();
        let mut expired = Vec::new();
        let ages = |row: &&NoticeRow| row.severity == NoticeSeverity::Info && !stays(&row.notice);
        for row in rows.iter().filter(ages) {
            for member in &row.members {
                let since = match previous.iter().position(|(n, _)| n == member) {
                    Some(at) => previous.remove(at).1,
                    None => now_s,
                };
                if now_s - since >= INFO_LIFETIME_S {
                    expired.push(member.clone());
                } else {
                    kept.push((member.clone(), since));
                }
            }
        }
        (Self { first_shown: kept }, expired)
    }

    /// Délai avant la prochaine échéance, s ; `None` s'il n'y a aucune notice `Info` à surveiller.
    pub fn next_expiry_in_s(&self, now_s: f64) -> Option<f64> {
        self.first_shown
            .iter()
            .map(|(_, since)| (since + INFO_LIFETIME_S - now_s).max(0.0))
            .min_by(f64::total_cmp)
    }
}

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

/// Bouton « Aller à l'astre » d'une notice de création (CA-208).
#[derive(Debug, Clone, PartialEq)]
pub struct GotoOffer {
    pub label: String,
    pub object: ObjectId,
}

impl GotoOffer {
    /// Le vol puis la sélection, comme un choix de la recherche.
    pub fn commands(&self) -> [UiCommand; 2] {
        [
            UiCommand::FlyTo(self.object),
            UiCommand::Select(Some(Selection::Object(self.object))),
        ]
    }
}

/// Bouton d'une ligne liée à l'avance (TX-24, TX-31) : des commandes, puis le formulaire « Avancer… ».
#[derive(Debug, Clone, PartialEq)]
pub struct AdvanceOffer {
    pub label: String,
    pub commands: Vec<UiCommand>,
    /// `Some(t)` : ouvre le formulaire prérempli sur `t`.
    pub open: Option<f64>,
}

/// Date demandée portée par TX-24.
const ADVANCE_ARG: &str = "advance_tdb_s";
/// Arguments ajoutés par `app` à `world-advance-inside` : départ de l'avance et date refusée.
pub const INSIDE_START_ARG: &str = "inside_start_tdb_s";
pub const INSIDE_TARGET_ARG: &str = "inside_target_tdb_s";

fn advance_offers(notice: &HostNoticeView, catalog: &Catalog) -> Vec<AdvanceOffer> {
    let instant = |name: &str| {
        let (_, value) = notice.args.iter().find(|(n, _)| n == name)?;
        value.parse::<f64>().ok().filter(|t| t.is_finite())
    };
    let offer = |key: &str, commands, open| AdvanceOffer {
        label: catalog.tr(key, &[]),
        commands,
        open,
    };
    if notice.key.0 == ui::DATE_ADVANCE {
        let open = instant(ADVANCE_ARG);
        return open
            .map(|t| offer(ui::ADVANCE_BUTTON, Vec::new(), Some(t)))
            .into_iter()
            .collect();
    }
    match (instant(INSIDE_START_ARG), instant(INSIDE_TARGET_ARG)) {
        (Some(start), Some(target)) if notice.key.0 == world::ADVANCE_INSIDE => vec![
            offer(ui::ADVANCE_RETURN, vec![UiCommand::ReturnTo(start)], None),
            offer(
                ui::ADVANCE_SHORTER,
                vec![UiCommand::ReturnTo(start)],
                Some(target),
            ),
        ],
        _ => Vec::new(),
    }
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
    /// Détail brut d'un refus de fichier, sur une seconde ligne (A-36) ; `None` s'il n'y en a pas ou si la phrase le
    /// contient déjà.
    pub detail: Option<String>,
    pub confirm: Option<ConfirmOffer>,
    pub report: Option<ReportOffer>,
    /// Accès direct à l'astre créé, tant qu'il existe.
    pub goto: Option<GotoOffer>,
    /// Boutons de l'avance : la ligne montre alors son texte en entier, les boutons dessous.
    pub advance: Vec<AdvanceOffer>,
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

/// Notice qui porte des boutons d'avance (TX-24, TX-31) : périmée dès que la partie change de date ou de monde.
pub fn is_advance_offer(notice: &HostNoticeView) -> bool {
    notice.key.0 == ui::DATE_ADVANCE || notice.key.0 == world::ADVANCE_INSIDE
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
                | UiCommand::Advance { .. }
                | UiCommand::ReturnTo(_)
                | UiCommand::LoadGame
                | UiCommand::ImportScenario
                | UiCommand::PlayDemo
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
        .filter(|n| pending.contains(n) || is_advance_offer(n))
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

/// Texte d'un fichier tiers rendu inoffensif pour l'affichage : caractères de contrôle remplacés par une espace,
/// `DETAIL_MAX_CHARS` caractères au plus (le dernier est « … » si le texte est coupé).
fn cleaned(value: &str) -> String {
    let mut text: String = value
        .chars()
        .take(DETAIL_MAX_CHARS + 1)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    if text.chars().count() > DETAIL_MAX_CHARS {
        text = text.chars().take(DETAIL_MAX_CHARS - 1).collect();
        text.push('…');
    }
    text
}

/// A-36 : `what` d'un refus de fichier, traduit par `ui-what-<valeur>` quand la valeur est connue.
fn translated_what(value: &str, catalog: &Catalog) -> Option<String> {
    ui::WHAT_VALUES
        .contains(&value)
        .then(|| translate_if_known(catalog, &format!("ui-what-{value}")))
        .flatten()
}

/// Valeur affichée d'un argument : un instant `*_tdb_s` lisible devient une date UTC, `what` est traduit, le reste
/// reste tel quel, nettoyé et borné.
fn shown_arg(name: &str, value: &str, view: &UiView<'_>, catalog: &Catalog) -> String {
    if name == WHAT_ARG
        && let Some(text) = translated_what(value, catalog)
    {
        return text;
    }
    if name.ends_with(TDB_ARG_SUFFIX)
        && let Ok(t) = value.trim().parse::<f64>()
        && t.is_finite()
    {
        let date = shown_date(t, view.utc_of, catalog);
        if date != crate::format::MISSING {
            return date;
        }
    }
    cleaned(value)
}

pub(crate) fn severity_label(severity: &NoticeSeverity, catalog: &Catalog) -> String {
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

/// Nom de l'argument qui porte l'identifiant brut d'un événement.
const EVENT_ARG: &str = "event";

/// Numéro d'affichage d'un événement : son rang au journal (celui du journal et du rapport), à défaut l'identifiant.
fn shown_event_number(id: EventId, index: &EventIndex) -> i64 {
    index.rank_of(id).map_or_else(
        || event_number(id),
        |r| i64::try_from(r).unwrap_or(i64::MAX),
    )
}

/// Nom de l'argument qui compte les systèmes isolés perdus par un saut.
const CREATED_REGIONS_ARG: &str = "created_regions";

/// Un compte de systèmes isolés passe en nombre : le message tait le cas zéro.
fn typed_arg<'a>(name: &str, value: &'a str) -> Arg<'a> {
    match value.parse::<i64>() {
        Ok(count) if name == CREATED_REGIONS_ARG => Arg::Int(count),
        _ => Arg::Str(value),
    }
}

fn plain_row(
    notice: &HostNoticeView,
    index: &EventIndex,
    view: &UiView<'_>,
    catalog: &Catalog,
) -> NoticeRow {
    let shown: Vec<(String, String)> = notice
        .args
        .iter()
        .map(|(name, value)| match (name.as_str(), notice.event) {
            (EVENT_ARG, Some(id)) => (name.clone(), shown_event_number(id, index).to_string()),
            _ => (name.clone(), shown_arg(name, value, view, catalog)),
        })
        .collect();
    let args: Vec<(&str, Arg<'_>)> = shown
        .iter()
        .map(|(name, value)| (name.as_str(), typed_arg(name, value)))
        .collect();
    let confirm = confirm_command(notice, view).map(|command| ConfirmOffer {
        label: catalog.tr(ui::TIME_CONFIRM_JUMP, &[]),
        hint: catalog.tr(ui::TIME_CONFIRM_JUMP_HINT, &[]),
        command,
    });
    let full = notice
        .event
        .and_then(|id| index.get(id))
        .is_some_and(|e| e.kind == kinds::DISRUPTION)
        && is_body_limit(&notice.key.0, &notice.args);
    let (text, detail) = if full {
        (catalog.tr(disruption::TOO_MANY_BODIES, &[]), None)
    } else {
        let text = catalog.tr(&notice.key.0, &args);
        let detail = detail_line(&shown, &text, catalog);
        (text, detail)
    };
    NoticeRow {
        notice: notice.clone(),
        members: vec![notice.clone()],
        severity: notice.severity.clone(),
        severity_label: severity_label(&notice.severity, catalog),
        text,
        detail,
        confirm,
        report: None,
        goto: None,
        advance: advance_offers(notice, catalog),
    }
}

/// Ligne secondaire `ui-notice-detail` du détail brut ; rien si la phrase l'affiche déjà ou s'il est vide.
fn detail_line(shown: &[(String, String)], text: &str, catalog: &Catalog) -> Option<String> {
    let (_, detail) = shown.iter().find(|(name, _)| name == DETAIL_ARG)?;
    let detail = detail.trim();
    (!detail.is_empty() && !text.contains(detail))
        .then(|| catalog.tr(ui::NOTICE_DETAIL, &[("detail", Arg::Str(detail))]))
}

fn event_number(id: EventId) -> i64 {
    i64::try_from(id.0).unwrap_or(i64::MAX)
}

/// Ligne d'une notice de rapport (EF-19) : les avertissements traduits en `Warning`, sinon le titre en `Info` ; dans
/// les deux cas, « Voir le rapport ».
fn report_row(
    notice: &HostNoticeView,
    event: EventId,
    index: &EventIndex,
    view: &UiView<'_>,
    catalog: &Catalog,
) -> NoticeRow {
    let mut row = plain_row(notice, index, view, catalog);
    let envelope = index
        .rank_of(event)
        .and_then(|rank| view.event_log.iter().nth(rank - 1));
    // Un impact nomme les deux astres : c'est la ligne qui mène à son rapport.
    let struck = envelope.and_then(|e| impact_report::parties(e, view, catalog));
    if let Some(env) = envelope
        && let Some(key) = journal::creation_key(env)
    {
        row.text = catalog.tr(key, &[]);
        row.goto = env
            .payload
            .get("object")
            .and_then(serde_json::Value::as_u64)
            .map(ObjectId)
            .filter(|id| view.objects.get(*id).is_some())
            .map(|object| GotoOffer {
                label: catalog.tr(ui::NOTICE_GOTO, &[]),
                object,
            });
    }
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
                ("event", Arg::Int(shown_event_number(event, index))),
                ("warnings", Arg::Str(&list)),
            ],
        );
    }
    row.report = Some(ReportOffer {
        label: catalog.tr(ui::NOTICE_VIEW_REPORT, &[]),
        event,
    });
    // TX-38 : un rapport à tableau dit l'événement et ses comptes, suivis de ses avertissements.
    if let Some(report) = &notice.report
        && let Some(system) = &report.system
    {
        let mut text = banner::text(system, envelope, view, catalog);
        for warning in &report.warnings {
            text = format!("{text} {}", catalog.tr(&warning.0, &[]));
        }
        row.text = text;
        return row;
    }
    if let Some(parties) = struck {
        row.text = catalog.tr(
            ui::NOTICE_IMPACT,
            &[
                ("parties", Arg::Str(&parties)),
                ("text", Arg::Str(&row.text)),
            ],
        );
    }
    row
}

/// Paire de marée d'une notice de rapport dont l'événement est au journal.
fn pair_of(notice: &HostNoticeView, index: &EventIndex) -> Option<Pair> {
    notice.report.as_ref()?;
    index.pair_of(notice.event?)
}

fn object_name(view: &UiView<'_>, catalog: &Catalog, id: u64) -> String {
    shown_name(view, catalog, id)
}

/// Ligne groupée d'une paire de marée (Q1 option B, D75) : mêmes arguments que `ui-journal-tidal-group`.
fn group_row(
    pair: Pair,
    members: &[&HostNoticeView],
    index: &EventIndex,
    view: &UiView<'_>,
    catalog: &Catalog,
) -> NoticeRow {
    let last = members.last().copied().unwrap_or_else(|| {
        unreachable!("un groupe est créé avec sa première notice");
    });
    let (count, last_epoch) = index
        .tidal_until(pair, view.t_tdb_s)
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
            if journal::is_star(view, pair.1) {
                ui::NOTICE_TIDAL_STAR_GROUP
            } else {
                ui::NOTICE_TIDAL_GROUP
            },
            &[
                ("body", Arg::Str(&body)),
                ("primary", Arg::Str(&primary)),
                ("count", Arg::Int(count)),
                ("date", Arg::Str(&date)),
            ],
        ),
        detail: None,
        confirm: None,
        report: last.event.map(|event| ReportOffer {
            label: catalog.tr(ui::NOTICE_VIEW_REPORT, &[]),
            event,
        }),
        goto: None,
        advance: Vec::new(),
    }
}

/// Une ligne par lune et par type (D75) : nombre de cas et dernier cas jusqu'à la date affichée.
struct MoonGroup {
    kind: MoonEventKind,
    moon: u64,
    count: usize,
    last: MoonEvent,
}

impl MoonGroup {
    /// Identité de la ligne pour la fermeture : une nouvelle occurrence (nombre, dernier cas) la fait revenir.
    fn notice(&self) -> HostNoticeView {
        let key = match self.kind {
            MoonEventKind::Unbound => ui::NOTICE_MOON_UNBOUND,
            MoonEventKind::Collision => ui::NOTICE_MOON_COLLISION,
        };
        HostNoticeView {
            key: pandora_model::MessageKey::from_static(key),
            args: vec![
                ("moon".to_owned(), self.moon.to_string()),
                ("count".to_owned(), self.count.to_string()),
                ("last_tdb_s".to_owned(), self.last.epoch_tdb_s.to_string()),
            ],
            severity: NoticeSeverity::Warning,
            report: None,
            // Ni identifiant d'événement : un rejeu redétecte le même cas sous un autre, la fermeture doit tenir.
            event: None,
        }
    }
}

/// Lunes annoncées à la date affichée (EF-45) : seuls les événements d'époque `<=` la date affichée comptent (un retour
/// arrière ou une annulation retire donc ce qui n'a plus lieu), sans ceux que l'hôte a ignorés. Les groupes sont triés
/// du plus ancien au plus récent dernier cas.
fn moon_groups(view: &UiView<'_>, index: &EventIndex) -> Vec<MoonGroup> {
    let mut groups = Vec::new();
    for kind in [MoonEventKind::Unbound, MoonEventKind::Collision] {
        for moon in index.moons_with(kind) {
            // Une dissolution nomme sa lune ; un impact nomme deux corps, dont il faut reconnaître la lune, telle qu'elle
            // était alors : rompue ensuite, sa collision passée reste annoncée.
            let was_moon_until = match kind {
                MoonEventKind::Collision => moon_until(view, moon),
                _ => Some(f64::INFINITY),
            };
            let Some(was_moon_until) = was_moon_until else {
                continue;
            };
            let events = index.moon_events(kind, moon);
            let until = events.partition_point(|e| e.epoch_tdb_s <= view.t_tdb_s);
            let mut kept = events[..until]
                .iter()
                .filter(|e| e.epoch_tdb_s <= was_moon_until)
                .filter(|e| !view.event_statuses.skipped.contains_key(&e.id));
            let count = kept.clone().count();
            if let Some(last) = kept.next_back().copied() {
                groups.push(MoonGroup {
                    kind,
                    moon,
                    count,
                    last,
                });
            }
        }
    }
    groups.sort_by(|a, b| a.last.epoch_tdb_s.total_cmp(&b.last.epoch_tdb_s));
    groups
}

/// Notices que le bandeau tire du journal (lunes annoncées) : à joindre à celles de l'hôte pour savoir quelles
/// fermetures sont encore utiles (`prune`).
pub fn derived_notices(view: &UiView<'_>, event_index: &EventIndex) -> Vec<HostNoticeView> {
    moon_groups(view, event_index)
        .iter()
        .map(MoonGroup::notice)
        .chain(
            absorbed::groups(view, event_index)
                .iter()
                .map(Absorbed::notice),
        )
        .collect()
}

fn moon_row(group: &MoonGroup, view: &UiView<'_>, catalog: &Catalog) -> NoticeRow {
    let notice = group.notice();
    let moon = object_name(view, catalog, group.moon);
    let date = journal::utc_text(view, group.last.epoch_tdb_s);
    let count = i64::try_from(group.count).unwrap_or(i64::MAX);
    let text = match group.kind {
        MoonEventKind::Unbound => {
            let planet = group
                .last
                .planet
                .map_or_else(|| "—".to_owned(), |p| object_name(view, catalog, p));
            catalog.tr(
                ui::NOTICE_MOON_UNBOUND,
                &[
                    ("moon", Arg::Str(&moon)),
                    ("planet", Arg::Str(&planet)),
                    ("count", Arg::Int(count)),
                    ("date", Arg::Str(&date)),
                ],
            )
        }
        MoonEventKind::Collision => catalog.tr(
            ui::NOTICE_MOON_COLLISION,
            &[
                ("moon", Arg::Str(&moon)),
                ("count", Arg::Int(count)),
                ("date", Arg::Str(&date)),
            ],
        ),
    };
    NoticeRow {
        members: vec![notice.clone()],
        notice,
        severity: NoticeSeverity::Warning,
        severity_label: severity_label(&NoticeSeverity::Warning, catalog),
        text,
        detail: None,
        confirm: None,
        report: None,
        goto: None,
        advance: Vec::new(),
    }
}

/// Vrai quand le bandeau ne doit pas encore ou plus montrer la notice (§ 2.6) : un rapport dont l'événement est
/// postérieur à la date affichée ou qu'un rapport plus récent remplace, ou l'`EventApplied` d'un événement de la
/// simulation (son rapport le remplace).
fn is_hidden(
    notice: &HostNoticeView,
    index: usize,
    last_report: &BTreeMap<EventId, usize>,
    event_index: &EventIndex,
    view: &UiView<'_>,
) -> bool {
    let Some(event) = notice.event else {
        return false;
    };
    let facts = event_index.get(event);
    if notice.report.is_some() && view.event_statuses.skipped.contains_key(&event) {
        return true;
    }
    // Impact d'un corps du catalogue : porté par la ligne de l'astre touché (`absorbed`).
    if notice.report.is_some() && facts.is_some_and(|e| e.catalog_projectile) {
        return true;
    }
    if notice.report.is_some() {
        let waiting = facts.is_some_and(|e| e.epoch_tdb_s > view.t_tdb_s);
        return waiting || last_report.get(&event).is_some_and(|last| *last != index);
    }
    notice.key.0 == ui::NOTICE_EVENT_APPLIED
        && facts.is_some_and(|e| e.origin == EventOrigin::Simulation)
}

/// Lignes du bandeau, la plus récente en premier, `MAX_VISIBLE` au plus. `dismissed` : notices fermées. Construit un
/// index du journal pour l'appel ; `Ui::frame` passe l'index partagé à `rows_indexed`.
pub fn rows(view: &UiView<'_>, dismissed: &[HostNoticeView], catalog: &Catalog) -> Vec<NoticeRow> {
    rows_indexed(view, &EventIndex::of(view.event_log), dismissed, catalog)
}

/// Comme `rows`, avec l'index partagé du journal : aucun parcours du journal (revue U3, M1).
pub fn rows_indexed(
    view: &UiView<'_>,
    event_index: &EventIndex,
    dismissed: &[HostNoticeView],
    catalog: &Catalog,
) -> Vec<NoticeRow> {
    let mut last_report: BTreeMap<EventId, usize> = BTreeMap::new();
    for (index, notice) in view.notices.iter().enumerate() {
        if let (Some(_), Some(event)) = (&notice.report, notice.event) {
            last_report.insert(event, index);
        }
    }
    let shown: Vec<usize> = visible_indices(view.notices, dismissed)
        .into_iter()
        .filter(|&i| !is_hidden(&view.notices[i], i, &last_report, event_index, view))
        .collect();
    let mut last_of_pair: BTreeMap<Pair, usize> = BTreeMap::new();
    for &i in &shown {
        if let Some(pair) = pair_of(&view.notices[i], event_index) {
            last_of_pair.insert(pair, i);
        }
    }
    let mut repeats = banner::Repeats::of(view.notices, &shown);
    let mut members: BTreeMap<Pair, Vec<&HostNoticeView>> = BTreeMap::new();
    let mut out: Vec<NoticeRow> = Vec::new();
    for &i in &shown {
        let notice = &view.notices[i];
        if let Some((event, cases)) = repeats.take(i, notice) {
            // La ligne n'est faite qu'au dernier cas du groupe.
            if let Some(cases) = cases {
                let row = report_row(notice, event, event_index, view, catalog);
                out.push(banner::repeated_row(
                    &cases,
                    row,
                    event_index,
                    view,
                    catalog,
                ));
            }
            continue;
        }
        match pair_of(notice, event_index) {
            Some(pair) => {
                let group = members.entry(pair).or_default();
                group.push(notice);
                if last_of_pair.get(&pair) == Some(&i) {
                    out.push(group_row(pair, group, event_index, view, catalog));
                }
            }
            None => match (&notice.report, notice.event) {
                (Some(_), Some(event)) => {
                    out.push(report_row(notice, event, event_index, view, catalog))
                }
                _ => out.push(plain_row(notice, event_index, view, catalog)),
            },
        }
    }
    // Lunes (EF-45) et corps du catalogue absorbés : lignes tirées du journal, sous les notices de l'hôte (une erreur
    // récente reste en haut). Le plafond ne les masque pas : une réserve leur est gardée.
    let mut closed = dismissed.to_vec();
    let mut derived: Vec<(f64, NoticeRow)> = moon_groups(view, event_index)
        .into_iter()
        .filter(|g| !take_equal(&mut closed, &g.notice()))
        .map(|g| (g.last.epoch_tdb_s, moon_row(&g, view, catalog)))
        .collect();
    derived.extend(
        absorbed::groups(view, event_index)
            .into_iter()
            .filter(|g| !take_equal(&mut closed, &g.notice()))
            .map(|g| (g.last_epoch_tdb_s, g.row(view, catalog))),
    );
    // La plus récente d'abord.
    derived.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut moons: Vec<NoticeRow> = derived.into_iter().map(|(_, row)| row).collect();
    moons.truncate(MAX_VISIBLE);
    let reserved = moons.len().min(MOON_RESERVE);
    let mut shown: Vec<NoticeRow> = out.into_iter().rev().take(MAX_VISIBLE - reserved).collect();
    moons.truncate(MAX_VISIBLE - shown.len());
    shown.extend(moons);
    shown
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
        ui.vertical(|ui| show_row(ui, row, catalog, &mut out));
    }
    out
}

fn show_row(ui: &mut egui::Ui, row: &NoticeRow, catalog: &Catalog, out: &mut NoticeOutput) {
    if !row.advance.is_empty() {
        show_advance_row(ui, row, catalog, out);
        return;
    }
    // TX-38 : les comptes sont en fin de phrase, la couper les perdrait.
    if row
        .notice
        .report
        .as_ref()
        .is_some_and(|r| r.system.is_some())
    {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(severity_color(&row.severity), &row.severity_label);
            ui.label(&row.text);
        });
        ui.horizontal_wrapped(|ui| row_buttons(ui, row, catalog, out));
        return;
    }
    // Texte à gauche, tronqué par « … » si trop long (texte complet au survol) ; boutons à droite, toujours entiers.
    egui::Sides::new().shrink_left().show(
        ui,
        |ui| {
            ui.colored_label(severity_color(&row.severity), &row.severity_label);
            // Coupé, le texte entier est montré au survol par egui lui-même : une seule infobulle.
            ui.add(egui::Label::new(&row.text).truncate());
        },
        |ui| row_buttons(ui, row, catalog, out),
    );
    if let Some(detail) = &row.detail {
        ui.add(egui::Label::new(egui::RichText::new(detail).weak().small()).truncate());
    }
}

/// Boutons d'une ligne : fermer, voir le rapport, aller à, confirmer.
fn row_buttons(ui: &mut egui::Ui, row: &NoticeRow, catalog: &Catalog, out: &mut NoticeOutput) {
    if ui
        .small_button(catalog.tr(ui::NOTICE_DISMISS, &[]))
        .clicked()
    {
        out.dismissed.extend(row.members.iter().cloned());
    }
    if let Some(offer) = &row.report
        && ui.button(&offer.label).clicked()
    {
        events::request_report(ui.ctx(), offer.event);
    }
    if let Some(offer) = &row.goto
        && ui.button(&offer.label).clicked()
    {
        out.commands.extend(offer.commands());
    }
    if let Some(offer) = &row.confirm
        && tx29(
            ui.add_enabled(
                !crate::advance::locked(ui.ctx()),
                egui::Button::new(&offer.label),
            )
            .on_hover_text(&offer.hint),
            catalog,
        )
        .clicked()
    {
        out.commands.push(offer.command.clone());
        out.dismissed.extend(row.members.iter().cloned());
    }
}

/// TX-24 et TX-31 sont des questions : texte entier, boutons dessous, grisés pendant une avance.
fn show_advance_row(ui: &mut egui::Ui, row: &NoticeRow, catalog: &Catalog, out: &mut NoticeOutput) {
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(severity_color(&row.severity), &row.severity_label);
        ui.label(&row.text);
    });
    ui.horizontal_wrapped(|ui| {
        let locked = crate::advance::locked(ui.ctx());
        for offer in &row.advance {
            let button = ui.add_enabled(!locked, egui::Button::new(&offer.label));
            if tx29(button, catalog).clicked() {
                out.commands.extend(offer.commands.clone());
                if let Some(t) = offer.open {
                    request_open(ui.ctx(), FormRequest::Advance(Some(t)));
                }
                out.dismissed.extend(row.members.iter().cloned());
            }
        }
        if ui
            .small_button(catalog.tr(ui::NOTICE_DISMISS, &[]))
            .clicked()
        {
            out.dismissed.extend(row.members.iter().cloned());
        }
    });
}

#[cfg(test)]
mod clock_tests {
    use super::*;
    use pandora_model::MessageKey;

    fn row(severity: NoticeSeverity, id: u64) -> NoticeRow {
        let notice = HostNoticeView {
            key: MessageKey::from_static(ui::NOTICE_EVENT_APPLIED),
            args: vec![("event".to_owned(), id.to_string())],
            severity: severity.clone(),
            report: None,
            event: None,
        };
        NoticeRow {
            notice: notice.clone(),
            members: vec![notice],
            severity,
            severity_label: String::new(),
            text: String::new(),
            detail: None,
            confirm: None,
            report: None,
            goto: None,
            advance: Vec::new(),
        }
    }

    #[test]
    fn an_info_notice_expires_after_eight_seconds_and_a_warning_never() {
        let rows = [
            row(NoticeSeverity::Info, 1),
            row(NoticeSeverity::Warning, 2),
        ];
        let (clock, expired) = InfoClock::default().advanced(&rows, 100.0);
        assert!(expired.is_empty());
        let (clock, expired) = clock.advanced(&rows, 100.0 + INFO_LIFETIME_S - 0.1);
        assert!(expired.is_empty(), "pas encore échue");
        let (clock, expired) = clock.advanced(&rows, 100.0 + INFO_LIFETIME_S);
        assert_eq!(expired, rows[0].members, "seule l'Info échoit");
        // Même une minute plus tard, l'avertissement n'est jamais rendu.
        let (_, expired) = clock.advanced(&rows[1..], 160.0);
        assert!(expired.is_empty());
    }

    #[test]
    fn an_impact_line_stays_until_the_user_closes_it() {
        let mut impact = row(NoticeSeverity::Info, 1);
        impact.notice.report = Some(pandora_events::Report {
            title: pandora_model::MessageKey::from_static(
                pandora_i18n::keys::events::REPORT_IMPACT,
            ),
            items: Vec::new(),
            warnings: Vec::new(),
            system: None,
        });
        impact.members = vec![impact.notice.clone()];
        let rows = [impact];
        let (clock, _) = InfoClock::default().advanced(&rows, 0.0);
        let (_, expired) = clock.advanced(&rows, 600.0);
        assert!(expired.is_empty());
    }

    #[test]
    fn a_held_notice_does_not_age_and_a_gone_notice_is_forgotten() {
        let info = row(NoticeSeverity::Info, 1);
        let (clock, _) = InfoClock::default().advanced(std::slice::from_ref(&info), 0.0);
        // Retenue (absente des lignes) pendant 60 s : son délai ne court pas.
        let (clock, _) = clock.advanced(&[], 60.0);
        assert_eq!(clock.next_expiry_in_s(60.0), None);
        let (_, expired) = clock.advanced(std::slice::from_ref(&info), 61.0);
        assert!(expired.is_empty(), "le délai repart à l'affichage");
    }
}
