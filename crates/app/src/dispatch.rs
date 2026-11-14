//! Traitement de TOUTES les variantes de `ui::UiCommand` (lot R0 ; les lots U ne modifient pas `app`). Fonction pure :
//! l'état de commande précédent et une commande donnent le nouvel état, les ordres pour l'hôte de simulation et
//! l'action éventuelle sur la caméra (appliquée par `product.rs`, car `CameraRig` est immuable lui aussi).

use std::path::{Path, PathBuf};

use pandora_events::EventKind;
use pandora_i18n::Lang;
use pandora_model::{ObjectId, Selection};
use pandora_navigation::CameraModeRequest;
use pandora_ui::{ScaleMode, UiCommand};
use pandora_world::{HostCommand, SimClock, UtcDateTime, utc_to_tdb_s};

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
pub fn dispatch(state: &DispatchState, command: UiCommand, user_dir: &Path) -> Dispatched {
    let mut next = state.clone();
    let mut host = Vec::new();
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
        UiCommand::JumpUtc(text) => match parse_utc(&text).map(|utc| utc_to_tdb_s(&utc)) {
            Some(Ok(t)) => host.push(HostCommand::Jump(t)),
            Some(Err(e)) => log::warn!("JumpUtc `{text}` refusé : {e:?}"),
            None => log::warn!("JumpUtc `{text}` : format attendu AAAA-MM-JJ hh:mm:ss"),
        },
        // U2d : `HostCommand::JumpConfirmed` (A-4).
        UiCommand::JumpUtcConfirmed(text) => log::warn!("JumpUtcConfirmed `{text}` : non branché"),
        UiCommand::Rewind(t) if t.is_finite() => host.push(HostCommand::Rewind(t)),
        UiCommand::Rewind(t) => log::warn!("Rewind ignoré : {t} n'est pas fini"),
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pandora_model::EventId;

    fn run(state: &DispatchState, command: UiCommand) -> Dispatched {
        dispatch(state, command, Path::new("user"))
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
        let d = run(
            &s,
            UiCommand::Submit {
                kind: "impact".into(),
                epoch_tdb_s: 5.0,
                payload: payload.clone(),
            },
        );
        assert_eq!(
            d.host,
            vec![HostCommand::Submit {
                kind: EventKind("impact".into()),
                epoch_tdb_s: 5.0,
                payload
            }]
        );
        assert_eq!(
            run(&s, UiCommand::Cancel(EventId(2))).host,
            vec![HostCommand::Cancel(EventId(2))]
        );
        assert_eq!(
            run(&s, UiCommand::Rewind(9.0)).host,
            vec![HostCommand::Rewind(9.0)]
        );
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
