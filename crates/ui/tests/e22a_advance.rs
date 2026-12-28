//! CA-223 (formulaire « Avancer… », avance en cours) et CA-224 (précision annoncée après 2076).

mod kit;
#[allow(dead_code)]
mod support;

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use pandora_events::{EventEnvelope, EventKind, EventLog, EventOrigin};
use pandora_i18n::keys::{ui, world};
use pandora_i18n::{Arg, Lang};
use pandora_model::{EventId, MessageKey};
use pandora_ui::panels::event_form::advance::{self, AdvanceState, LONG_ADVANCE_S, date_after};
use pandora_ui::panels::precision::{self, ErrorRow, TIERS_YEARS};
use pandora_ui::{
    AdvanceFeed, AdvanceProgress, DateInput, Estimates, HostNoticeView, NoticeSeverity, UiCommand,
    UiView, Wait, advance::wait_text,
};
use support::{Scene, catalog, fake_utc};

const YEAR_S: f64 = 31_557_600.0;

/// Inverse de `fake_utc`, à la seconde.
fn parse_date(text: &str) -> DateInput {
    let parts: Vec<f64> = text
        .split(['-', ' ', ':'])
        .filter_map(|p| p.parse().ok())
        .collect();
    let [y, m, d, h, min, s] = parts[..] else {
        return DateInput::Format;
    };
    let (mut low, mut high) = (-1.0e10_f64, 4.0e11_f64);
    let wanted = (y as i64, m as u8, d as u8, h as u8, min as u8, s as u8);
    while high - low > 0.5 {
        let mid = ((low + high) * 0.5).floor();
        let u = fake_utc(mid).expect("date");
        let got = (
            i64::from(u.year),
            u.month,
            u.day,
            u.hour,
            u.minute,
            u.second as u8,
        );
        if got == wanted {
            return DateInput::Tdb(mid);
        }
        if got < wanted {
            low = mid;
        } else {
            high = mid;
        }
    }
    DateInput::Format
}

fn view(scene: &Scene) -> UiView<'_> {
    let mut view = scene.view(None, None, true);
    view.tdb_of_text = parse_date;
    view.paused = true;
    view
}

fn state_at(view: &UiView<'_>, years: f64, follow_moons: bool) -> AdvanceState {
    AdvanceState {
        text: date_after(view, years).expect("date"),
        follow_moons,
        estimates: None,
        departure_tdb_s: Some(view.t_tdb_s),
    }
}

#[test]
fn ca223_the_groups_equal_the_adr_table_and_the_moons_box_exists_only_beyond_100_years() {
    let scene = Scene::reference();
    let view = view(&scene);
    for lang in [Lang::Fr, Lang::En] {
        let c = catalog(lang);
        let group = |name, what| (c.tr(name, &[]), c.tr(what, &[]));
        let table = |moons, asteroids| {
            vec![
                group(ui::ADVANCE_GROUP_COMPUTED, ui::ADVANCE_TRACKED),
                group(ui::ADVANCE_GROUP_CREATED, ui::ADVANCE_TRACKED),
                group(ui::ADVANCE_GROUP_MOONS, moons),
                group(ui::ADVANCE_GROUP_ASTEROIDS, asteroids),
            ]
        };
        let short = advance::model(&state_at(&view, 100.0, true), &view, &c);
        assert_eq!(
            short.groups,
            table(ui::ADVANCE_TRACKED, ui::ADVANCE_TRACKED)
        );
        assert!(short.follow_label.is_none() && short.moon_note.is_none());
        let long = advance::model(&state_at(&view, 101.0, false), &view, &c);
        assert_eq!(
            long.groups,
            table(ui::ADVANCE_KEPT, ui::ADVANCE_NOT_TRACKED)
        );
        assert!(long.follow_label.is_some() && long.moon_note.is_none());
        let followed = advance::model(&state_at(&view, 10_000.0, true), &view, &c);
        assert_eq!(
            followed.groups,
            table(ui::ADVANCE_UNMEASURED, ui::ADVANCE_NOT_TRACKED)
        );
        assert_eq!(
            followed.moon_note,
            Some(c.tr(ui::ADVANCE_MOON_UNPREDICTED, &[]))
        );
    }
}

#[test]
fn ca223_the_wait_follows_the_moons_box_and_a_stale_or_absent_estimate_is_not_invented() {
    let scene = Scene::reference();
    let view = view(&scene);
    let c = catalog(Lang::En);
    let kept = state_at(&view, 1_000.0, false);
    let target = advance::target_of(&kept, &view).expect("date");
    let estimates = Some(Estimates {
        target_tdb_s: target,
        kept: Wait::Known(19.0),
        followed: Wait::Known(360.0),
    });
    let wait = |text: &str| c.tr(ui::ADVANCE_WAIT, &[("duration", Arg::Str(text))]);
    let kept = AdvanceState { estimates, ..kept };
    let model = advance::model(&kept, &view, &c);
    assert_eq!(model.wait, Some(wait("19 s")));
    assert!(model.follow_label.expect("case").contains("6 min"));
    let followed = AdvanceState {
        follow_moons: true,
        ..kept.clone()
    };
    let model = advance::model(&followed, &view, &c);
    assert_eq!(model.wait, Some(wait("6 min")));
    // Autre date : l'estimation reçue n'est pas montrée.
    let other = AdvanceState {
        estimates,
        ..state_at(&view, 10_000.0, false)
    };
    let other = advance::model(&other, &view, &c);
    assert_eq!(other.wait, Some(c.tr(ui::ADVANCE_WAIT_PENDING, &[])));
    let none = Some(Estimates {
        target_tdb_s: target,
        kept: Wait::Unknown,
        followed: Wait::Unknown,
    });
    let kept = AdvanceState {
        estimates: none,
        ..kept
    };
    let model = advance::model(&kept, &view, &c);
    assert_eq!(model.wait, Some(c.tr(ui::ADVANCE_WAIT_UNKNOWN, &[])));
    assert_eq!(
        model.follow_label,
        Some(c.tr(ui::ADVANCE_FOLLOW_MOONS_UNKNOWN, &[]))
    );
}

#[test]
fn ca223_waits_read_in_seconds_minutes_and_hours() {
    let c = catalog(Lang::En);
    for (s, text) in [
        (0.2, "1 s"),
        (19.0, "19 s"),
        (59.6, "1 min"),
        (190.0, "3 min"),
        (3_599.0, "1 h"),
        (3_960.0, "1.1 h"),
    ] {
        assert_eq!(wait_text(s, &c), text, "{s}");
    }
}

#[test]
fn ca223_bad_dates_are_refused_and_the_box_is_not_sent_for_a_short_advance() {
    let scene = Scene::reference();
    let view = view(&scene);
    for text in ["", "demain", "1999-01-01 00:00:00"] {
        let state = AdvanceState {
            text: text.to_owned(),
            follow_moons: false,
            estimates: None,
            departure_tdb_s: None,
        };
        assert!(advance::command(&state, &view).is_err(), "{text}");
    }
    let short = advance::command(&state_at(&view, 100.0, true), &view).expect("commande");
    let UiCommand::Advance {
        t_tdb_s,
        follow_moons,
    } = short
    else {
        panic!("{short:?}");
    };
    assert!(!follow_moons && t_tdb_s - view.t_tdb_s <= LONG_ADVANCE_S);
}

#[test]
fn ca223_an_advance_is_launched_with_the_mouse_alone() {
    let scene = Scene::reference();
    let c = catalog(Lang::En);
    let mut h = kit::harness(&scene, None, |v| v.tdb_of_text = parse_date);
    let button = c.tr(ui::ADVANCE_BUTTON, &[]);
    // TX-22 et TX-23 avant tout clic.
    for key in [ui::TIME_GO_HINT, ui::ADVANCE_HINT] {
        assert!(h.query_by_label(&c.tr(key, &[])).is_some(), "{key}");
    }
    h.get_by_role_and_label(Role::Button, &button).click();
    h.run();
    assert!(h.state().commands.contains(&UiCommand::Pause(true)));
    h.get_by_label(&c.tr(ui::ADVANCE_SPAN_1000, &[])).click();
    h.run();
    for key in [ui::ADVANCE_KEPT, ui::ADVANCE_NOT_TRACKED] {
        assert!(h.query_by_label(&c.tr(key, &[])).is_some(), "{key}");
    }
    let target = h.state().ui.advance_target().expect("date à estimer");
    h.get_by_role(Role::CheckBox).click();
    h.run();
    h.state_mut().commands.clear();
    h.get_by_role_and_label(Role::Button, &c.tr(ui::ADVANCE_SUBMIT, &[]))
        .click();
    h.run();
    // Pas de reprise du temps : l'hôte la refuserait pendant l'avance.
    assert_eq!(
        h.state().commands,
        vec![UiCommand::Advance {
            t_tdb_s: target,
            follow_moons: true
        }]
    );
}

#[test]
fn ca223_during_an_advance_refused_commands_are_greyed_and_stop_is_offered() {
    let scene = Scene::reference();
    let c = catalog(Lang::En);
    let mut h = kit::harness(&scene, None, |v| v.replay_fraction = Some(0.25));
    h.state_mut().ui.set_advance_feed(AdvanceFeed {
        progress: Some(AdvanceProgress {
            reached_tdb_s: scene.t_tdb_s,
            remaining_s: Some(190.0),
        }),
        ..AdvanceFeed::default()
    });
    h.run_steps(3);
    for key in [ui::TIME_PAUSE, ui::ADVANCE_BUTTON, ui::TIME_GO] {
        let label = c.tr(key, &[]);
        let node = h.get_by_role_and_label(Role::Button, &label);
        assert!(node.accesskit_node().is_disabled(), "{key}");
    }
    assert!(h.query_by_label_contains("3 min").is_some(), "TX-28");
    h.get_by_label(&c.tr(ui::ADVANCE_STOP, &[])).click();
    h.run();
    assert_eq!(h.state().commands, vec![UiCommand::StopAdvance]);
}

fn notice(key: &'static str, args: &[(&str, f64)]) -> HostNoticeView {
    HostNoticeView {
        key: MessageKey::from_static(key),
        args: args
            .iter()
            .map(|(n, v)| ((*n).to_owned(), v.to_string()))
            .collect(),
        severity: NoticeSeverity::Warning,
        report: None,
        event: None,
    }
}

#[test]
fn ca223_the_date_notice_opens_the_form_on_the_asked_date() {
    let scene = Scene::reference();
    let c = catalog(Lang::En);
    let asked = 3.0e9_f64;
    let notices = [notice(ui::DATE_ADVANCE, &[("advance_tdb_s", asked)])];
    let mut h = kit::harness(&scene, None, move |v| {
        v.tdb_of_text = parse_date;
        v.notices = notices.to_vec().leak();
    });
    // Le bouton de la notice, pas celui de la barre du temps : le premier dessiné.
    let button = c.tr(ui::ADVANCE_BUTTON, &[]);
    h.get_all_by_label(&button)
        .next()
        .expect("bouton de la notice")
        .click();
    h.run();
    h.run();
    assert_eq!(h.state().ui.advance_target(), Some(asked));
}

#[test]
fn ca223_tx31_offers_to_return_or_to_run_a_shorter_advance() {
    let scene = Scene::reference();
    let c = catalog(Lang::En);
    let inside = [notice(
        world::ADVANCE_INSIDE,
        &[("inside_start_tdb_s", 10.0), ("inside_target_tdb_s", 20.0)],
    )];
    let mut h = kit::harness(&scene, None, move |v| v.notices = inside.to_vec().leak());
    for key in [ui::ADVANCE_RETURN, ui::ADVANCE_SHORTER] {
        assert!(h.query_by_label(&c.tr(key, &[])).is_some(), "{key}");
    }
    h.get_by_label(&c.tr(ui::ADVANCE_RETURN, &[])).click();
    h.run();
    assert_eq!(h.state().commands, vec![UiCommand::ReturnTo(10.0)]);
}

#[test]
fn ca224_the_values_equal_eva_51_on_both_sides_of_each_tier_and_never_decrease() {
    use ErrorRow::{Dwarf, Earth, Giant, Inner, Moon, Neptune, Pluto};
    let table: [(ErrorRow, [u32; 5]); 5] = [
        (Earth, [50, 200, 500, 2_000, 10_000]),
        (Inner, [100, 250, 1_000, 5_000, 30_000]),
        (Giant, [200, 500, 2_500, 5_000, 20_000]),
        (Neptune, [1_500, 5_000, 20_000, 40_000, 50_000]),
        (Pluto, [1_000, 8_000, 25_000, 200_000, 1_000_000]),
    ];
    let moon = [Some(500), Some(2_000), Some(10_000), Some(50_000), None];
    let dwarf = [Some(1_000), Some(10_000), None, None, None];
    let rows = table
        .iter()
        .map(|(r, v)| (*r, v.map(Some)))
        .chain([(Moon, moon), (Dwarf, dwarf)]);
    for (row, values) in rows {
        for (i, tier) in TIERS_YEARS.iter().enumerate() {
            assert_eq!(row.error_km(*tier), values[i], "{row:?} {tier}");
            let beyond = values[(i + 1).min(4)];
            assert_eq!(row.error_km(tier + 0.001), beyond, "{row:?} > {tier}");
        }
        assert_eq!(row.error_km(12_000.0), values[4]);
        let mut last = 0;
        for years in 0..12_000_u32 {
            let value = row.error_km(f64::from(years)).unwrap_or(u32::MAX);
            assert!(value >= last, "{row:?} {years}");
            last = value;
        }
    }
    assert_eq!(ErrorRow::of("399"), Some(Earth));
    assert_eq!(ErrorRow::of("301"), Some(Moon));
    assert_eq!(ErrorRow::of("10"), None);
}

fn envelope(id: u64, epoch_tdb_s: f64, kind: &str, payload: serde_json::Value) -> EventEnvelope {
    EventEnvelope {
        id: EventId(id),
        seq: id,
        epoch_tdb_s,
        kind: EventKind(kind.to_owned()),
        schema_version: 1,
        origin: EventOrigin::User,
        payload,
    }
}

/// Lignes de la fiche de `name`, partie commencée à `scene.t_tdb_s`, `years` plus tard.
fn sheet(scene: &Scene, name: &str, years: f64, lang: Lang) -> Vec<String> {
    let object = scene
        .objects
        .iter()
        .find(|o| o.name == name)
        .expect("corps");
    let mut view = view(scene);
    view.t_tdb_s = scene.t_tdb_s + years * YEAR_S;
    precision::lines(&view, object, scene.t_tdb_s, &catalog(lang))
}

#[test]
fn ca224_earth_and_moon_sheets_say_the_tables_and_nothing_before_2077() {
    let scene = Scene::reference();
    let c = catalog(Lang::En);
    let km = |d: &str| c.tr(ui::PRECISION_ERROR, &[("km", Arg::Str(d))]);
    let t = |key| c.tr(key, &[]);
    assert!(sheet(&scene, "Earth", 50.0, Lang::En).is_empty(), "2050");
    assert!(sheet(&scene, "Moon", 50.0, Lang::En).is_empty());
    assert_eq!(
        sheet(&scene, "Earth", 100.0, Lang::En),
        [
            km("50"),
            t(ui::PRECISION_FACE_ESTIMATED),
            t(ui::PRECISION_EARTH_AXIS)
        ]
    );
    assert_eq!(
        sheet(&scene, "Earth", 10_000.0, Lang::En),
        [
            km("10,000"),
            t(ui::PRECISION_FACE_UNPREDICTED),
            t(ui::PRECISION_EARTH_AXIS)
        ]
    );
    assert_eq!(sheet(&scene, "Moon", 300.0, Lang::En), [km("2,000")]);
    assert_eq!(
        sheet(&scene, "Moon", 301.0, Lang::En),
        [km("10,000"), t(ui::PRECISION_ESTIMATED)]
    );
    assert_eq!(
        sheet(&scene, "Moon", 3_001.0, Lang::En),
        [t(ui::PRECISION_UNPREDICTED)]
    );
}

#[test]
fn ca224_a_modified_system_says_tx35_and_a_long_advance_alone_does_not() {
    let mut scene = Scene::reference();
    let c = catalog(Lang::En);
    let tx35 = c.tr(ui::PRECISION_MODIFIED, &[]);
    let long = envelope(
        1,
        scene.t_tdb_s,
        "long-advance",
        serde_json::json!({"until_tdb_s": 4.0e10, "follow_moons": false}),
    );
    scene.events.log = EventLog::from_envelopes(vec![long.clone()]).expect("journal");
    assert!(!sheet(&scene, "Earth", 500.0, Lang::En).contains(&tx35));
    assert_eq!(
        sheet(&scene, "Europa", 500.0, Lang::En),
        [c.tr(ui::ADVANCE_KEPT, &[])]
    );
    // Une avance suivante avec les lunes ne recalcule pas la place perdue à la première.
    let again = envelope(
        3,
        scene.t_tdb_s + 200.0 * YEAR_S,
        "long-advance",
        serde_json::json!({"until_tdb_s": 4.0e10, "follow_moons": true}),
    );
    scene.events.log = EventLog::from_envelopes(vec![long.clone(), again]).expect("journal");
    assert_eq!(
        sheet(&scene, "Europa", 500.0, Lang::En),
        [c.tr(ui::ADVANCE_KEPT, &[])]
    );
    let change = envelope(2, scene.t_tdb_s, "modify-body", serde_json::json!({}));
    scene.events.log = EventLog::from_envelopes(vec![long, change]).expect("journal");
    assert!(sheet(&scene, "Earth", 500.0, Lang::En).contains(&tx35));
}

#[test]
fn ca224_kept_moons_and_untracked_asteroids_are_said_even_before_2077() {
    let mut scene = Scene::reference();
    let c = catalog(Lang::En);
    let stopped = envelope(
        1,
        scene.t_tdb_s,
        "long-advance",
        serde_json::json!({"until_tdb_s": scene.t_tdb_s + YEAR_S, "follow_moons": false}),
    );
    scene.events.log = EventLog::from_envelopes(vec![stopped]).expect("journal");
    assert_eq!(
        sheet(&scene, "Europa", 1.0, Lang::En),
        [c.tr(ui::ADVANCE_KEPT, &[])]
    );
    // Les paliers et les axes, eux, restent ceux d'E2.1.
    assert!(sheet(&scene, "Earth", 1.0, Lang::En).is_empty());
}

#[test]
fn ca223_the_spans_add_civil_years() {
    let scene = Scene::reference();
    let DateInput::Tdb(t) = parse_date("2025-12-31 23:59:29") else {
        panic!("date")
    };
    let mut view = view(&scene);
    view.t_tdb_s = t;
    for (years, date) in [
        (100.0, "2125-12-31 23:59:29"),
        (1_000.0, "3025-12-31 23:59:29"),
        (10_000.0, "12025-12-31 23:59:29"),
    ] {
        assert_eq!(date_after(&view, years).expect("date"), date);
    }
    // 29 février absent à l'arrivée : 28 février.
    let DateInput::Tdb(leap) = parse_date("2000-02-29 12:00:00") else {
        panic!("date")
    };
    view.t_tdb_s = leap;
    assert_eq!(
        date_after(&view, 100.0).expect("date"),
        "2100-02-28 12:00:00"
    );
}

/// Temps factice avec 20 secondes intercalaires ajoutées en 2050.
const LEAP_AT_S: f64 = 1_600_000_000.0;
const LEAP_S: f64 = 20.0;

fn leap_utc(t: f64) -> Option<pandora_ui::UtcView> {
    fake_utc(if t >= LEAP_AT_S { t - LEAP_S } else { t })
}

fn leap_date(text: &str) -> DateInput {
    match parse_date(text) {
        DateInput::Tdb(t) if t >= LEAP_AT_S => DateInput::Tdb(t + LEAP_S),
        other => other,
    }
}

#[test]
fn ca223_a_hundred_civil_years_stay_a_short_advance() {
    // 1996 à 2096 : 25 années bissextiles, soit 100 années juliennes, plus les secondes intercalaires.
    let scene = Scene::reference();
    let DateInput::Tdb(t) = parse_date("1996-01-01 00:00:00") else {
        panic!("date")
    };
    let mut view = view(&scene);
    (view.t_tdb_s, view.utc_of, view.tdb_of_text) = (t, leap_utc, leap_date);
    let state = state_at(&view, 100.0, false);
    let target = advance::target_of(&state, &view).expect("date");
    assert!(target - t <= LONG_ADVANCE_S, "{}", target - t);
    assert!(state.text.starts_with("2095-12-31 23:59"), "{}", state.text);
}

#[test]
fn ca224_an_event_outside_the_solar_system_does_not_say_tx35() {
    let mut scene = Scene::reference();
    let c = catalog(Lang::En);
    let tx35 = c.tr(ui::PRECISION_MODIFIED, &[]);
    let events = vec![
        envelope(1, scene.t_tdb_s, "create-system", serde_json::json!({})),
        envelope(
            2,
            scene.t_tdb_s,
            "create-body",
            serde_json::json!({"region": 1}),
        ),
    ];
    scene.events.log = EventLog::from_envelopes(events).expect("journal");
    assert!(!sheet(&scene, "Earth", 500.0, Lang::En).contains(&tx35));
}

/// Infobulle sans délai, puis survol : le texte affiché contient-il TX-29 ?
fn tx29_on_hover(h: &mut egui_kittest::Harness<'_, kit::App>, label: &str) -> bool {
    let tip = catalog(Lang::En).tr(world::ADVANCE_IN_PROGRESS, &[]);
    h.ctx.global_style_mut(|s| {
        s.interaction.tooltip_delay = 0.0;
        s.interaction.tooltip_grace_time = 0.0;
        s.interaction.show_tooltips_only_when_still = false;
    });
    h.get_by_role_and_label(Role::Button, label).hover();
    h.run();
    h.run();
    let shown = h.query_all_by_label(&tip).next().is_some();
    h.hover_at(egui::pos2(960.0, 500.0));
    h.run();
    h.run();
    shown
}

fn disabled(h: &egui_kittest::Harness<'_, kit::App>, label: &str) -> bool {
    h.get_by_role_and_label(Role::Button, label)
        .accesskit_node()
        .is_disabled()
}

fn lock(h: &mut egui_kittest::Harness<'_, kit::App>, t_tdb_s: f64) {
    h.state_mut().ui.set_advance_feed(AdvanceFeed {
        progress: Some(AdvanceProgress {
            reached_tdb_s: t_tdb_s,
            remaining_s: Some(190.0),
        }),
        ..AdvanceFeed::default()
    });
    // La barre du temps grandit : deux images pour que son ancrage en bas soit à jour.
    h.run_steps(3);
}

#[test]
fn ca223_greyed_controls_say_tx29_and_the_rest_stays_usable() {
    let mut scene = Scene::reference();
    let earth = scene.earth();
    let c = catalog(Lang::En);
    let change = envelope(
        1,
        scene.t_tdb_s,
        "modify-body",
        serde_json::json!({"object": earth.0}),
    );
    scene.events.log = EventLog::from_envelopes(vec![change]).expect("journal");
    let mut h = kit::harness(&scene, Some(earth), |v| v.earliest_tdb_s -= 1.0e7);
    let t = |key| c.tr(key, &[]);
    h.get_by_label(&t(ui::EVENTS_BUTTON)).click();
    h.run();
    lock(&mut h, scene.t_tdb_s);
    let day = t(ui::TIME_REWIND_DAY);
    for label in [
        t(ui::TIME_GO),
        day,
        t(ui::FILE_MENU),
        t(ui::INSPECTOR_MODIFY),
        t(ui::INSPECTOR_REMOVE),
        t(ui::INSPECTOR_AIM),
        t(pandora_i18n::keys::creator::CREATE_STAR),
    ] {
        assert!(disabled(&h, &label), "{label}");
        assert!(tx29_on_hover(&mut h, &label), "TX-29 {label}");
    }
    // Onglets, journal, caméra et fiche restent actifs.
    for label in [
        t(ui::EVENTS_TAB_JOURNAL),
        t(ui::INSPECTOR_CLOSE),
        t(ui::VIEW_CAMERA_FOLLOW),
        t(ui::REPORTS_BUTTON),
    ] {
        // « Fermer » existe deux fois (panneau Événements et fiche).
        let mut shown = h.query_all_by_label(&label).peekable();
        assert!(shown.peek().is_some(), "{label}");
        assert!(shown.all(|n| !n.accesskit_node().is_disabled()), "{label}");
    }
    h.get_by_label(&t(ui::EVENTS_TAB_JOURNAL)).click();
    h.run();
    assert!(disabled(&h, &t(ui::JOURNAL_CANCEL)));
    assert!(tx29_on_hover(&mut h, &t(ui::JOURNAL_CANCEL)));
    assert!(!disabled(&h, &t(ui::JOURNAL_GOTO)));
}

#[test]
fn ca223_the_moon_note_counts_from_the_departure_of_the_moon_sheet() {
    let scene = Scene::reference();
    let view = view(&scene);
    let c = catalog(Lang::En);
    // Ancre récente (partie chargée), départ 2 500 ans plus tôt : 600 ans de plus dépassent 3 000 ans.
    let state = AdvanceState {
        departure_tdb_s: Some(view.t_tdb_s - 2_500.0 * YEAR_S),
        ..state_at(&view, 600.0, false)
    };
    assert_eq!(
        advance::model(&state, &view, &c).moon_note,
        Some(c.tr(ui::ADVANCE_MOON_UNPREDICTED, &[]))
    );
}

#[test]
fn ca223_tx24_and_tx31_are_withdrawn_by_any_move_in_time() {
    use pandora_ui::panels::notices::retired_by;
    let notices = [
        notice(ui::DATE_ADVANCE, &[("advance_tdb_s", 5.0)]),
        notice(world::ADVANCE_INSIDE, &[]),
    ];
    for command in [
        UiCommand::Rewind(1.0),
        UiCommand::ReturnTo(1.0),
        UiCommand::JumpUtc(String::new()),
        UiCommand::LoadGame,
        UiCommand::Advance {
            t_tdb_s: 1.0,
            follow_moons: false,
        },
    ] {
        assert_eq!(
            retired_by(std::slice::from_ref(&command), &notices, &[]),
            notices,
            "{command:?}"
        );
    }
    assert!(retired_by(&[UiCommand::Pause(true)], &notices, &[]).is_empty());
}

#[test]
fn ca223_during_an_advance_no_panel_covers_the_time_bar() {
    let mut scene = Scene::reference();
    let earth = scene.earth();
    let events = (1..=40)
        .map(|i| {
            envelope(
                i,
                scene.t_tdb_s,
                "create-body",
                serde_json::json!({"object": 9_000 + i}),
            )
        })
        .collect();
    scene.events.log = EventLog::from_envelopes(events).expect("journal");
    let far = scene.t_tdb_s + 1_000.0 * YEAR_S;
    for size in [egui::vec2(1536.0, 864.0), egui::vec2(1920.0, 1080.0)] {
        for panel in [ui::EVENTS_BUTTON, ui::REPORTS_BUTTON] {
            let c = catalog(Lang::Fr);
            let mut h = kit::harness(&scene, Some(earth), move |v| v.t_tdb_s = far);
            h.set_size(size);
            h.state_mut().ui = pandora_ui::Ui::new(catalog(Lang::Fr));
            h.run_steps(3);
            h.get_by_label(&c.tr(panel, &[])).click();
            h.run();
            if panel == ui::EVENTS_BUTTON {
                h.get_by_label(&c.tr(ui::EVENTS_TAB_JOURNAL, &[])).click();
                h.run();
            }
            lock(&mut h, far);
            let rect = |id: &str| h.ctx.memory(|m| m.area_rect(egui::Id::new(id.to_owned())));
            let bar = rect("ui-time").expect("barre");
            let status = rect("ui-time-status");
            let id = if panel == ui::EVENTS_BUTTON {
                "ui-events"
            } else {
                "ui-reports"
            };
            // Sinon le test passerait à vide : la liste des rapports prend toute sa hauteur.
            if panel == ui::REPORTS_BUTTON {
                assert!(rect(id).expect("panneau").height() > size.y / 2.0);
            }
            for name in [id, "ui-inspector"] {
                let shown = rect(name).expect("panneau");
                println!("{size:?} {name} {shown:?} barre {bar:?}");
                assert!(!shown.intersects(bar), "{size:?} {name} {shown:?} {bar:?}");
                assert!(
                    status.is_none_or(|s| !shown.intersects(s)),
                    "{size:?} {name} {shown:?} {status:?}"
                );
            }
        }
    }
}

#[test]
fn ca223_during_an_advance_notices_and_speeds_are_greyed_and_search_still_selects() {
    let scene = Scene::reference();
    let c = catalog(Lang::En);
    let t = |key| c.tr(key, &[]);
    let notices = [
        notice(ui::DATE_ADVANCE, &[("advance_tdb_s", 3.0e9)]),
        notice(
            world::JUMP_DROPS_RUNTIME_OBJECTS,
            &[("target_tdb_s", 1.0e8), ("objects", 1.0), ("events", 1.0)],
        ),
    ];
    let mut h = kit::harness(&scene, None, move |v| v.notices = notices.to_vec().leak());
    lock(&mut h, scene.t_tdb_s);
    // « Avancer… » : celui de la notice et celui de la barre du temps.
    let advance_label = t(ui::ADVANCE_BUTTON);
    let offers: Vec<_> = h.query_all_by_label(&advance_label).collect();
    assert_eq!(offers.len(), 2);
    assert!(offers.iter().all(|n| n.accesskit_node().is_disabled()));
    drop(offers);
    let week = pandora_ui::panels::time::warp_label(604_800.0, &c);
    for label in [t(ui::TIME_CONFIRM_JUMP), week] {
        assert!(disabled(&h, &label), "{label}");
        assert!(tx29_on_hover(&mut h, &label), "TX-29 {label}");
    }
    let mut fields: Vec<_> = h.get_all_by_role(Role::TextInput).collect();
    fields.sort_by(|a, b| a.rect().top().total_cmp(&b.rect().top()));
    assert!(!fields[0].accesskit_node().is_disabled(), "recherche");
    assert!(fields[1].accesskit_node().is_disabled(), "date");
    fields[0].focus();
    fields[0].type_text("Earth");
    drop(fields);
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "Earth").click();
    h.run_steps(3);
    assert!(h.state().commands.contains(&UiCommand::Select(Some(
        pandora_model::Selection::Object(scene.earth())
    ))));
}
