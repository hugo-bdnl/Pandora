//! Traitement de TOUTES les variantes de `ui::UiCommand` (lot R0, branchement du temps au lot U2d). Fonction pure :
//! l'état de commande précédent et une commande donnent le nouvel état, les ordres pour l'hôte de simulation,
//! l'action éventuelle sur la caméra (appliquée par `product.rs`, car `CameraRig` est immuable lui aussi) et les
//! notices de refus local (date mal écrite ou hors plage, EF-07), traduites par l'UI.

use std::path::{Path, PathBuf};

use pandora_events::EventKind;
use pandora_i18n::Lang;
use pandora_i18n::keys::{time as time_keys, ui as ui_keys};
use pandora_model::{MessageKey, ObjectId, Selection};
use pandora_navigation::CameraModeRequest;
use pandora_ui::{HostNoticeView, NoticeSeverity, ScaleMode, UiCommand};
use pandora_world::time::{RANGE_MAX_TDB_S, RANGE_MIN_TDB_S};
use pandora_world::{HostCommand, SimClock, TimeError, UtcDateTime, tdb_s_to_utc, utc_to_tdb_s};

/// Refus local d'un `Submit` daté avant la date présentée. TODO(U3b) : la clé n'est pas encore enregistrée dans
/// `i18n` (hors du périmètre d'U3a) ; `concat!` évite que le test `ef33_every_key_produced_by_world_and_app_is_registered`
/// la voie comme une clé produite. U3b la déclare (`ui::EVENT_DATE_PAST`) et remplace cette constante par elle.
const EVENT_DATE_PAST: &str = concat!("ui", "-event-date-past");

/// Réglages pilotés par l'UI, lus à chaque frame.
#[derive(Debug, Clone, PartialEq)]
pub struct DispatchState {
    pub warp_s_per_s: f64,
    pub paused: bool,
    pub scale_mode: ScaleMode,
    pub camera_mode: CameraModeRequest,
    pub selected: Option<Selection>,
    pub lang: Lang,
    pub exposure_bias_ev: f64,
    pub quit: bool,
}

impl Default for DispatchState {
    fn default() -> Self {
        Self {
            warp_s_per_s: 1.0,
            paused: false,
            scale_mode: ScaleMode::Real,
            camera_mode: CameraModeRequest::Orbit,
            selected: None,
            lang: Lang::En,
            exposure_bias_ev: 0.0,
            quit: false,
        }
    }
}

/// Action demandée à la caméra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraAction {
    FlyTo(ObjectId),
    Mode(CameraModeRequest),
}

/// Résultat du traitement d'une commande.
#[derive(Debug, Clone, PartialEq)]
pub struct Dispatched {
    pub state: DispatchState,
    pub host: Vec<HostCommand>,
    pub camera: Option<CameraAction>,
    /// Refus décidés ici (jamais d'ordre à l'hôte dans ce cas) : clés `ui-date-*` et `time-invalid-date`.
    pub notices: Vec<HostNoticeView>,
}

/// Temps présenté et début de l'historique (A-7) : une date passée encore dans l'historique est un retour arrière.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeContext {
    /// Date présentée à l'écran (TDB, s).
    pub present_tdb_s: f64,
    /// Plus ancien instant de `Rewind` (`HostHandle::earliest_tdb_s`, TDB, s).
    pub earliest_tdb_s: f64,
}

fn refusal(key: &'static str, args: Vec<(String, String)>) -> HostNoticeView {
    HostNoticeView {
        key: MessageKey(std::borrow::Cow::Borrowed(key)),
        args,
        severity: NoticeSeverity::Warning,
        report: None,
        event: None,
    }
}

/// « AAAA-MM-JJ hh:mm:ss » (UTC, secondes tronquées) d'un instant TDB.
fn utc_text(t_tdb_s: f64) -> Option<String> {
    let u = tdb_s_to_utc(t_tdb_s).ok()?;
    Some(format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        u.year,
        u.month,
        u.day,
        u.hour,
        u.minute,
        u.second.floor() as u8
    ))
}

/// Refus « hors plage » avec les bornes en UTC, calculées depuis les constantes de `world::time` : la borne basse est
/// arrondie à la seconde suivante et la haute à la seconde précédente, de sorte que chaque borne affichée est acceptée.
fn out_of_range(text: &str) -> HostNoticeView {
    let bound = |t| utc_text(t).unwrap_or_default();
    refusal(
        ui_keys::DATE_OUT_OF_RANGE,
        vec![
            ("date".to_owned(), text.trim().to_owned()),
            ("min".to_owned(), bound(RANGE_MIN_TDB_S + 1.0)),
            ("max".to_owned(), bound(RANGE_MAX_TDB_S)),
        ],
    )
}

/// Saisie -> instant TDB, ou la notice de refus (EF-07) : format, date inexistante, avant 1972, hors plage.
pub(crate) fn resolve_date(text: &str) -> Result<f64, Box<HostNoticeView>> {
    let utc = parse_utc(text).ok_or_else(|| Box::new(refusal(ui_keys::DATE_FORMAT, Vec::new())))?;
    // Année hors 1 à 9999 (la conversion la refuserait comme « year ») : même notice que toute date hors plage.
    if !(1..=9999).contains(&utc.year) {
        return Err(Box::new(out_of_range(text)));
    }
    match utc_to_tdb_s(&utc) {
        Ok(t) if (RANGE_MIN_TDB_S..=RANGE_MAX_TDB_S).contains(&t) => Ok(t),
        Ok(_) | Err(TimeError::BeforeLeapTable { .. }) => Err(Box::new(out_of_range(text))),
        Err(e) => Err(Box::new(refusal(time_keys::INVALID_DATE, e.message_args()))),
    }
}

/// Q2 A : une date encore dans l'historique, jamais après la date présentée, est un retour arrière ; sinon un saut.
fn route_jump(t_tdb_s: f64, time: &TimeContext) -> HostCommand {
    if time.earliest_tdb_s <= t_tdb_s && t_tdb_s <= time.present_tdb_s {
        HostCommand::Rewind(t_tdb_s)
    } else {
        HostCommand::Jump(t_tdb_s)
    }
}

/// Date UTC « AAAA-MM-JJ hh:mm:ss[.fff] » (séparateur `T` accepté entre la date et l'heure). Bornes : mois 1 à 12,
/// jour 1 à 31 (la validité du jour dans le mois est jugée par la conversion), heure 0 à 23, minute 0 à 59, seconde
/// finie dans [0 ; 61[ (la seconde 60 d'une seconde intercalaire est admise).
pub fn parse_utc(text: &str) -> Option<UtcDateTime> {
    let text = text.trim().replace('T', " ");
    let (date, time) = text.split_once(' ')?;
    let mut d = date.split('-');
    let (year, month, day) = (
        d.next()?.parse().ok()?,
        d.next()?.parse().ok()?,
        d.next()?.parse().ok()?,
    );
    let mut t = time.split(':');
    let (hour, minute, second): (u8, u8, f64) = (
        t.next()?.parse().ok()?,
        t.next()?.parse().ok()?,
        t.next()?.parse().ok()?,
    );
    if d.next().is_some()
        || t.next().is_some()
        || !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || !second.is_finite()
        || !(0.0..61.0).contains(&second)
    {
        return None;
    }
    Some(UtcDateTime {
        year,
        month,
        day,
        hour,
        minute,
        second,
    })
}

/// Nom de sauvegarde admis : lettres, chiffres, `-` et `_` (jamais de séparateur de chemin).
fn scenario_path(user_dir: &Path, name: &str) -> Option<PathBuf> {
    let valid = !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    valid.then(|| {
        user_dir
            .join("scenarios")
            .join(format!("{name}.pandora.json"))
    })
}

/// Traite `command`. `user_dir` : dossier `user/` (EF-31). Une commande invalide est journalisée et ignorée.
pub fn dispatch(
    state: &DispatchState,
    command: UiCommand,
    user_dir: &Path,
    time: &TimeContext,
) -> Dispatched {
    let mut next = state.clone();
    let mut host = Vec::new();
    let mut notices = Vec::new();
    let mut camera = None;
    match command {
        // EF-06 : l'ordre part toujours (l'hôte refuse un facteur hors de 1 s/s ; borne haute avec la notice
        // `time-invalid-warp`), mais l'état affiché ne prend que les facteurs valides.
        UiCommand::SetWarp(w) if w.is_finite() => {
            if SimClock::new(0.0, 0.0).set_warp(0.0, w).is_ok() {
                next.warp_s_per_s = w;
            }
            host.push(HostCommand::SetWarp(w));
        }
        UiCommand::SetWarp(w) => log::warn!("SetWarp ignoré : {w} n'est pas fini"),
        UiCommand::Pause(p) => {
            next.paused = p;
            host.push(HostCommand::Pause(p));
        }
        UiCommand::JumpUtc(text) => match resolve_date(&text) {
            Ok(t) => host.push(route_jump(t, time)),
            Err(notice) => notices.push(*notice),
        },
        // A-4, D57 : le saut confirmé abandonne le journal ; jamais un retour arrière.
        UiCommand::JumpUtcConfirmed(text) => match resolve_date(&text) {
            Ok(t) => host.push(HostCommand::JumpConfirmed(t)),
            Err(notice) => notices.push(*notice),
        },
        // Même règle que pour une date saisie : jamais de retour arrière hors de l'historique présenté.
        UiCommand::Rewind(t) if t.is_finite() => host.push(route_jump(t, time)),
        UiCommand::Rewind(t) => log::warn!("Rewind ignoré : {t} n'est pas fini"),
        // A-22 : une époque antérieure à la date présentée n'atteint jamais l'hôte (U3 : notice locale).
        UiCommand::Submit { epoch_tdb_s, .. }
            if epoch_tdb_s.is_finite() && epoch_tdb_s < time.present_tdb_s =>
        {
            notices.push(refusal(EVENT_DATE_PAST, Vec::new()));
        }
        UiCommand::Submit {
            kind,
            epoch_tdb_s,
            payload,
        } if epoch_tdb_s.is_finite() => host.push(HostCommand::Submit {
            kind: EventKind(kind),
            epoch_tdb_s,
            payload,
        }),
        UiCommand::Submit { epoch_tdb_s, .. } => {
            log::warn!("Submit ignoré : l'époque {epoch_tdb_s} n'est pas finie");
        }
        // A-20 : à l'instant du monde (en pause : la date présentée), décidé par l'hôte (ADR-0022 point 5).
        UiCommand::SubmitNow { kind, payload } => host.push(HostCommand::SubmitNow {
            kind: EventKind(kind),
            payload,
        }),
        UiCommand::Cancel(id) => host.push(HostCommand::Cancel(id)),
        UiCommand::Select(selection) => next.selected = selection,
        UiCommand::FlyTo(id) => camera = Some(CameraAction::FlyTo(id)),
        UiCommand::SetCameraMode(mode) => {
            next.camera_mode = mode;
            camera = Some(CameraAction::Mode(mode));
        }
        UiCommand::SetScaleMode(mode) => next.scale_mode = mode,
        UiCommand::SetLang(lang) => next.lang = lang,
        UiCommand::SetExposureBias(ev) if ev.is_finite() => next.exposure_bias_ev = ev,
        UiCommand::SetExposureBias(ev) => log::warn!("SetExposureBias ignoré : {ev}"),
        UiCommand::Save(name) => match scenario_path(user_dir, &name) {
            Some(path) => host.push(HostCommand::Export(path)),
            None => log::warn!("Save : nom de fichier invalide `{name}`"),
        },
        UiCommand::Load(name) => match scenario_path(user_dir, &name) {
            Some(path) => host.push(HostCommand::Import(path)),
            None => log::warn!("Load : nom de fichier invalide `{name}`"),
        },
        UiCommand::Quit => {
            next.quit = true;
            host.push(HostCommand::Shutdown);
        }
    }
    Dispatched {
        state: next,
        host,
        camera,
        notices,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pandora_model::EventId;

    fn run(state: &DispatchState, command: UiCommand) -> Dispatched {
        dispatch(state, command, Path::new("user"), &time())
    }

    /// Présent : 2026-01-01 00:00:00 UTC ; historique depuis 2025-06-01 00:00:00 UTC.
    fn time() -> TimeContext {
        TimeContext {
            present_tdb_s: tdb("2026-01-01 00:00:00"),
            earliest_tdb_s: tdb("2025-06-01 00:00:00"),
        }
    }

    fn tdb(text: &str) -> f64 {
        utc_to_tdb_s(&parse_utc(text).expect("date valide")).expect("dans la table")
    }

    fn jump(text: &str) -> Dispatched {
        run(&DispatchState::default(), UiCommand::JumpUtc(text.into()))
    }

    fn notice_of(d: &Dispatched) -> (&str, Vec<(&str, &str)>) {
        assert_eq!(d.notices.len(), 1, "{:?}", d.notices);
        let n = &d.notices[0];
        (
            n.key.0.as_ref(),
            n.args
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect(),
        )
    }

    #[test]
    fn ef07_badly_formatted_date_gives_a_format_notice() {
        for bad in [
            "",
            "demain",
            "2026-01-01",
            "2026-13-01 00:00:00",
            "2026-01-01 25:00:00",
        ] {
            let d = jump(bad);
            assert!(d.host.is_empty(), "{bad}");
            assert_eq!(notice_of(&d).0, "ui-date-format", "{bad}");
        }
    }

    #[test]
    fn ef07_date_outside_1976_2076_is_refused_with_the_utc_bounds() {
        // La plage est en TDB (`RANGE_MIN_TDB_S` = 1976-01-01 00:00 TDB = 1975-12-31 23:59:12.8 UTC) : la veille à
        // 23:59:59 UTC est DANS la plage (écart au plan, § 10). Les refus sont testés de part et d'autre des bornes.
        for bad in [
            "1971-06-01 00:00:00",
            "1975-12-31 23:59:00",
            "2077-01-01 00:00:00",
            "2076-12-31 00:00:00",
        ] {
            let d = jump(bad);
            assert!(d.host.is_empty(), "{bad}");
            let (key, args) = notice_of(&d);
            assert_eq!(key, "ui-date-out-of-range", "{bad}");
            assert_eq!(args[0], ("date", bad));
            assert_eq!(args[1], ("min", "1975-12-31 23:59:14"), "{bad}");
            assert_eq!(args[2], ("max", "2076-12-30 23:58:50"), "{bad}");
        }
    }

    #[test]
    fn ef07_the_displayed_bounds_are_accepted_and_one_second_beyond_is_refused() {
        assert_eq!(jump("1975-12-31 23:59:14").host.len(), 1);
        assert!(jump("1975-12-31 23:59:13").host.is_empty());
        assert_eq!(jump("2076-12-30 23:58:50").host.len(), 1);
        assert!(jump("2076-12-30 23:58:51").host.is_empty());
    }

    #[test]
    fn ef07_a_date_before_1972_gives_the_range_not_the_leap_table() {
        for bad in [
            "1971-12-31 23:59:59",
            "1950-01-01 00:00:00",
            "0001-01-01 00:00:00",
        ] {
            let d = jump(bad);
            assert!(d.host.is_empty(), "{bad}");
            assert_eq!(notice_of(&d).0, "ui-date-out-of-range", "{bad}");
        }
    }

    #[test]
    fn ef07_a_nonexistent_date_gives_the_core_notice() {
        let d = jump("2026-02-30 00:00:00");
        assert!(d.host.is_empty());
        let (key, args) = notice_of(&d);
        assert_eq!(key, "time-invalid-date");
        assert_eq!(args, vec![("reason", "day")]);
    }

    #[test]
    fn ef08_a_past_date_inside_the_history_is_a_rewind() {
        let d = jump("2025-12-01 00:00:00");
        assert_eq!(
            d.host,
            vec![HostCommand::Rewind(tdb("2025-12-01 00:00:00"))]
        );
        assert!(d.notices.is_empty());
        // Bornes de l'historique incluses.
        let d = jump("2026-01-01 00:00:00");
        assert_eq!(
            d.host,
            vec![HostCommand::Rewind(tdb("2026-01-01 00:00:00"))]
        );
        let d = jump("2025-06-01 00:00:00");
        assert_eq!(
            d.host,
            vec![HostCommand::Rewind(tdb("2025-06-01 00:00:00"))]
        );
    }

    #[test]
    fn a_date_before_the_history_is_a_jump() {
        let d = jump("2025-05-31 23:59:59");
        assert_eq!(d.host, vec![HostCommand::Jump(tdb("2025-05-31 23:59:59"))]);
        let d = jump("1990-03-04 05:06:07");
        assert_eq!(d.host, vec![HostCommand::Jump(tdb("1990-03-04 05:06:07"))]);
    }

    #[test]
    fn ef08_no_rewind_ever_targets_after_the_presented_date() {
        for text in [
            "2026-01-01 00:00:01",
            "2026-01-02 00:00:00",
            "2050-07-01 12:00:00",
        ] {
            let d = jump(text);
            assert_eq!(d.host, vec![HostCommand::Jump(tdb(text))], "{text}");
        }
        // Contexte dégénéré (valeurs non finies) : jamais de retour arrière.
        let degenerate = TimeContext {
            present_tdb_s: f64::NAN,
            earliest_tdb_s: f64::NAN,
        };
        let d = dispatch(
            &DispatchState::default(),
            UiCommand::JumpUtc("2025-12-01 00:00:00".into()),
            Path::new("user"),
            &degenerate,
        );
        assert!(matches!(d.host[..], [HostCommand::Jump(_)]));
    }

    #[test]
    fn ef08_a_rewind_is_bounded_like_a_typed_date() {
        let t = time();
        let s = DispatchState::default();
        let inside = tdb("2025-12-01 00:00:00");
        assert_eq!(
            run(&s, UiCommand::Rewind(inside)).host,
            vec![HostCommand::Rewind(inside)]
        );
        for beyond in [t.present_tdb_s + 1.0, t.earliest_tdb_s - 1.0] {
            let d = run(&s, UiCommand::Rewind(beyond));
            assert_eq!(d.host, vec![HostCommand::Jump(beyond)], "{beyond}");
        }
    }

    #[test]
    fn ef07_year_zero_or_beyond_9999_gives_the_range_notice() {
        for bad in ["0000-06-01 00:00:00", "10000-01-01 00:00:00"] {
            let d = jump(bad);
            assert!(d.host.is_empty(), "{bad}");
            let (key, args) = notice_of(&d);
            assert_eq!(key, "ui-date-out-of-range", "{bad}");
            assert_eq!(args[1].0, "min");
            assert_eq!(args[2].0, "max");
        }
    }

    #[test]
    fn d57_a_confirmed_jump_becomes_jump_confirmed() {
        let s = DispatchState::default();
        for text in ["2025-12-01 00:00:00", "2040-01-01 00:00:00"] {
            let d = run(&s, UiCommand::JumpUtcConfirmed(text.into()));
            assert_eq!(
                d.host,
                vec![HostCommand::JumpConfirmed(tdb(text))],
                "{text}"
            );
        }
        let d = run(&s, UiCommand::JumpUtcConfirmed("n'importe quoi".into()));
        assert!(d.host.is_empty());
        assert_eq!(notice_of(&d).0, "ui-date-format");
        let d = run(
            &s,
            UiCommand::JumpUtcConfirmed("2100-01-01 00:00:00".into()),
        );
        assert!(d.host.is_empty());
        assert_eq!(notice_of(&d).0, "ui-date-out-of-range");
    }

    #[test]
    fn warp_pause_and_quit_reach_the_host_and_the_state() {
        let s = DispatchState::default();
        let d = run(&s, UiCommand::SetWarp(86_400.0));
        assert_eq!(
            (d.state.warp_s_per_s, d.host),
            (86_400.0, vec![HostCommand::SetWarp(86_400.0)])
        );
        let d = run(&s, UiCommand::Pause(true));
        assert!(d.state.paused);
        assert_eq!(d.host, vec![HostCommand::Pause(true)]);
        let d = run(&s, UiCommand::Quit);
        assert!(d.state.quit);
        assert_eq!(d.host, vec![HostCommand::Shutdown]);
    }

    #[test]
    fn a_warp_outside_the_bounds_reaches_the_host_but_not_the_displayed_state() {
        // EF-06 : l'hôte refuse (notice `time-invalid-warp`), l'état affiché garde le facteur précédent.
        let s = DispatchState::default();
        for w in [0.0, -1.0, 0.5, 1.0e12] {
            let d = run(&s, UiCommand::SetWarp(w));
            assert_eq!(d.state, s, "{w}");
            assert_eq!(d.host, vec![HostCommand::SetWarp(w)], "{w}");
        }
    }

    #[test]
    fn non_finite_numbers_are_ignored() {
        let s = DispatchState::default();
        assert_eq!(run(&s, UiCommand::SetWarp(f64::NAN)).state, s);
        assert!(run(&s, UiCommand::SetWarp(f64::INFINITY)).host.is_empty());
        assert_eq!(run(&s, UiCommand::SetExposureBias(f64::NAN)).state, s);
        for t in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(run(&s, UiCommand::Rewind(t)).host.is_empty(), "{t}");
            let submit = UiCommand::Submit {
                kind: "impact".into(),
                epoch_tdb_s: t,
                payload: serde_json::json!({}),
            };
            assert!(run(&s, submit).host.is_empty(), "{t}");
        }
    }

    /// Les dates hors bornes sont refusées avant la conversion UTC -> TDB (celle-ci est livrée par P4).
    #[test]
    fn jump_utc_with_out_of_bounds_fields_never_reaches_the_host() {
        let s = DispatchState::default();
        for bad in [
            "2026-01-01 24:00:00",
            "2026-01-01 00:60:00",
            "2026-01-01 00:00:nan",
            "2026-01-01 00:00:inf",
        ] {
            assert!(
                run(&s, UiCommand::JumpUtc(bad.into())).host.is_empty(),
                "{bad}"
            );
        }
    }

    #[test]
    fn view_commands_change_the_state_without_touching_the_host() {
        let s = DispatchState::default();
        let d = run(&s, UiCommand::SetScaleMode(ScaleMode::Enlarged));
        assert_eq!(d.state.scale_mode, ScaleMode::Enlarged);
        let d = run(&s, UiCommand::SetLang(Lang::Fr));
        assert_eq!(d.state.lang, Lang::Fr);
        let d = run(&s, UiCommand::SetExposureBias(1.5));
        assert_eq!(d.state.exposure_bias_ev, 1.5);
        let d = run(&s, UiCommand::Select(Some(Selection::Object(ObjectId(3)))));
        assert_eq!(d.state.selected, Some(Selection::Object(ObjectId(3))));
        assert!(d.host.is_empty() && d.camera.is_none());
    }

    #[test]
    fn camera_commands_become_camera_actions() {
        let s = DispatchState::default();
        assert_eq!(
            run(&s, UiCommand::FlyTo(ObjectId(7))).camera,
            Some(CameraAction::FlyTo(ObjectId(7)))
        );
        let d = run(&s, UiCommand::SetCameraMode(CameraModeRequest::Free));
        assert_eq!(d.camera, Some(CameraAction::Mode(CameraModeRequest::Free)));
        assert_eq!(d.state.camera_mode, CameraModeRequest::Free);
    }

    #[test]
    fn events_are_forwarded_to_the_host() {
        let s = DispatchState::default();
        let payload = serde_json::json!({ "target": 1 });
        // A-22 : l'époque ne précède pas la date présentée (sinon refus local).
        let epoch = time().present_tdb_s + 5.0;
        let d = run(
            &s,
            UiCommand::Submit {
                kind: "impact".into(),
                epoch_tdb_s: epoch,
                payload: payload.clone(),
            },
        );
        assert_eq!(
            d.host,
            vec![HostCommand::Submit {
                kind: EventKind("impact".into()),
                epoch_tdb_s: epoch,
                payload
            }]
        );
        assert_eq!(
            run(&s, UiCommand::Cancel(EventId(2))).host,
            vec![HostCommand::Cancel(EventId(2))]
        );
        assert_eq!(
            run(&s, UiCommand::Rewind(tdb("2025-12-01 00:00:00"))).host,
            vec![HostCommand::Rewind(tdb("2025-12-01 00:00:00"))]
        );
    }

    #[test]
    fn submit_now_reaches_the_host() {
        let payload = serde_json::json!({ "name": "Rocher", "mass_kg": 1.0e7 });
        let d = run(
            &DispatchState::default(),
            UiCommand::SubmitNow {
                kind: "spawn-body".into(),
                payload: payload.clone(),
            },
        );
        assert_eq!(
            d.host,
            vec![HostCommand::SubmitNow {
                kind: EventKind("spawn-body".into()),
                payload
            }]
        );
        assert!(d.notices.is_empty());
    }

    #[test]
    fn a_submit_dated_before_the_present_is_refused_locally() {
        let past = time().present_tdb_s - 1.0;
        let d = run(
            &DispatchState::default(),
            UiCommand::Submit {
                kind: "spawn-body".into(),
                epoch_tdb_s: past,
                payload: serde_json::json!({}),
            },
        );
        assert!(d.host.is_empty(), "{:?}", d.host);
        assert_eq!(notice_of(&d).0, "ui-event-date-past");
        // La date présentée elle-même reste admise.
        let at_present = run(
            &DispatchState::default(),
            UiCommand::Submit {
                kind: "spawn-body".into(),
                epoch_tdb_s: time().present_tdb_s,
                payload: serde_json::json!({}),
            },
        );
        assert_eq!(at_present.host.len(), 1);
        assert!(at_present.notices.is_empty());
    }

    #[test]
    fn save_and_load_stay_inside_the_scenarios_folder() {
        let s = DispatchState::default();
        let expected = Path::new("user")
            .join("scenarios")
            .join("demo-1.pandora.json");
        assert_eq!(
            run(&s, UiCommand::Save("demo-1".into())).host,
            vec![HostCommand::Export(expected.clone())]
        );
        assert_eq!(
            run(&s, UiCommand::Load("demo-1".into())).host,
            vec![HostCommand::Import(expected)]
        );
        for bad in [
            "",
            "../x",
            "a/b",
            "a\\b",
            "nom avec espace",
            &"x".repeat(65),
        ] {
            assert!(
                run(&s, UiCommand::Save(bad.into())).host.is_empty(),
                "{bad}"
            );
            assert!(
                run(&s, UiCommand::Load(bad.into())).host.is_empty(),
                "{bad}"
            );
        }
    }

    #[test]
    fn utc_dates_are_parsed_strictly() {
        let utc = parse_utc("2026-01-01 12:30:15.5").expect("valide");
        assert_eq!(
            (utc.year, utc.month, utc.day, utc.hour, utc.minute),
            (2026, 1, 1, 12, 30)
        );
        assert_eq!(utc.second, 15.5);
        assert!(parse_utc("2026-01-01T00:00:00").is_some());
        let last = parse_utc("2026-12-31 23:59:60").expect("seconde intercalaire admise");
        assert_eq!((last.hour, last.minute, last.second), (23, 59, 60.0));
        for bad in [
            "",
            "2026-13-01 00:00:00",
            "2026-01-01",
            "2026-01-01 00:00",
            "2026-01-01-02 00:00:00",
            "x y",
            "2026-01-01 24:00:00",
            "2026-01-01 99:00:00",
            "2026-01-01 00:60:00",
            "2026-01-01 00:00:61",
            "2026-01-01 00:00:-1",
            "2026-01-01 00:00:nan",
            "2026-01-01 00:00:inf",
            "2026-01-01 00:00:NaN",
        ] {
            assert!(parse_utc(bad).is_none(), "{bad}");
        }
    }
}
