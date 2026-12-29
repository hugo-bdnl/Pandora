//! Lot A2b d'E2.2a : écran du rapport de système (EF-66, CA-228 à CA-230) et les deux défauts du bandeau vus en 0.2.0.

mod kit;
#[allow(dead_code)]
mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use egui_kittest::kittest::Queryable;
use pandora_events::{
    BodyRef, BodyReport, BodyValues, Elements, EventEnvelope, EventKind, EventLog, EventOrigin,
    Motion, Remnant, Report, SystemCause, SystemReport, Temperature, Verdict, VerdictNote,
};
use pandora_i18n::{Arg, Lang};
use pandora_model::{CategoryId, EventId, MessageKey, ObjectId, RegionId};
use pandora_ui::panels::impact_report::ReportsState;
use pandora_ui::panels::notices::{self, InfoClock};
use pandora_ui::panels::reports::ReportsPanelState;
use pandora_ui::panels::system_report::{SystemRow, SystemTable, model};
use pandora_ui::{
    AdvanceFeed, AdvanceProgress, EventIndex, HostNoticeView, NoticeSeverity, UiCommand,
};
use serde_json::{Value, json};
use support::{Scene, catalog, fake_utc};

const AU: f64 = 149_597_870_700.0;
const LANGS: [Lang; 2] = [Lang::Fr, Lang::En];

fn plain(text: &str) -> String {
    text.replace(['\u{2068}', '\u{2069}'], "")
}

fn body(id: u64, name: &str) -> BodyRef {
    BodyRef {
        id: ObjectId(id),
        name: name.to_owned(),
        horizons_id: None,
    }
}

fn bound(a_au: f64, e: f64) -> Motion {
    Motion::Bound(Elements {
        semi_major_axis_m: a_au * AU,
        eccentricity: e,
        inclination_rad: 0.5_f64.to_radians(),
        period_s: 400.0 * 86_400.0,
        periapsis_m: a_au * (1.0 - e) * AU,
        mu_m3_per_s2: 1.3e20,
    })
}

fn values(
    host: Vec<BodyRef>,
    distance_au: Option<f64>,
    motion: Motion,
    t: Temperature,
) -> BodyValues {
    BodyValues {
        host,
        distance_m: distance_au.map(|d| d * AU),
        motion,
        temperature: t,
    }
}

fn orbiting(a_au: f64, t_k: f64) -> BodyValues {
    values(
        vec![body(1, "Sun-X")],
        Some(a_au),
        bound(a_au, 0.1),
        Temperature::Equilibrium(t_k),
    )
}

fn row(id: u64, name: &str, verdict: Verdict) -> BodyReport {
    BodyReport {
        body: body(id, name),
        region: RegionId(0),
        category: CategoryId::new("planet"),
        verdict,
        also_released: false,
        note: None,
        remnant: None,
        before: Some(orbiting(1.0, 255.0)),
        after: Some(orbiting(1.5, 200.0)),
    }
}

fn report(cause: SystemCause, subjects: Vec<BodyRef>, bodies: Vec<BodyReport>) -> SystemReport {
    SystemReport {
        cause,
        subjects,
        from_tdb_s: 0.0,
        to_tdb_s: 86_400.0,
        bodies,
        counted: BTreeMap::new(),
    }
}

fn table(report: &SystemReport, lang: Lang) -> SystemTable {
    model(report, &catalog(lang), fake_utc)
}

fn line(table: &SystemTable, name: &str) -> SystemRow {
    table
        .rows
        .iter()
        .find(|r| r.name == name)
        .unwrap_or_else(|| panic!("ligne {name}"))
        .clone()
}

/// Chaque état, sa ligne : (nom, rapport) puis le texte attendu dans la colonne verdict, FR et EN.
#[test]
fn ef66_every_verdict_and_precision_is_said_in_both_languages() {
    let with = |mut r: BodyReport, note: Option<VerdictNote>| {
        r.note = note;
        r
    };
    let mut broken_free = row(12, "M", Verdict::Disrupted);
    broken_free.also_released = true;
    let cases: Vec<(BodyReport, &str, &str)> = vec![
        (row(2, "A", Verdict::Present), "présent", "present"),
        (row(3, "B", Verdict::Released), "libéré", "released"),
        (row(4, "C", Verdict::Disrupted), "rompu", "disrupted"),
        (row(5, "D", Verdict::Destroyed), "détruit", "destroyed"),
        (row(6, "E", Verdict::Absorbed), "absorbé", "absorbed"),
        (row(7, "F", Verdict::Removed), "supprimé", "removed"),
        (
            with(
                row(8, "G", Verdict::Released),
                Some(VerdictNote::ReleasedWithPlanet),
            ),
            "libéré avec sa planète",
            "released with its planet",
        ),
        (
            with(
                row(9, "H", Verdict::Present),
                Some(VerdictNote::NowOrbitsStar),
            ),
            "présent,\ntourne maintenant autour de l'étoile",
            "present,\nnow orbits the star",
        ),
        (
            with(
                row(10, "I", Verdict::Present),
                Some(VerdictNote::AlreadyUnbound),
            ),
            "présent,\ndéjà non lié",
            "present,\nalready unbound",
        ),
        (
            with(
                row(11, "J", Verdict::Present),
                Some(VerdictNote::NoCompanionLeft),
            ),
            "présent,\nsans compagne",
            "present,\nno companion left",
        ),
        (broken_free, "rompu et libéré", "disrupted and released"),
        (
            with(
                row(13, "N", Verdict::Disrupted),
                Some(VerdictNote::ReleasedWithPlanet),
            ),
            "rompu\navec sa planète",
            "disrupted\nwith its planet",
        ),
    ];
    let names: Vec<String> = cases.iter().map(|c| c.0.body.name.clone()).collect();
    let report = report(
        SystemCause::Supernova,
        Vec::new(),
        cases.iter().map(|c| c.0.clone()).collect(),
    );
    for lang in LANGS {
        let t = table(&report, lang);
        for (name, case) in names.iter().zip(&cases) {
            let want = if lang == Lang::Fr { case.1 } else { case.2 };
            assert_eq!(plain(&line(&t, name).verdict), want, "{name} {lang:?}");
        }
    }
}

#[test]
fn ef66_a_remnant_is_named_and_only_in_its_case() {
    let mut star = row(1, "Star", Verdict::Present);
    for (remnant, fr, en) in [
        (Remnant::NeutronStar, "étoile à neutrons", "neutron star"),
        (Remnant::BlackHole, "trou noir", "black hole"),
    ] {
        star.remnant = Some(remnant);
        let r = report(
            SystemCause::Supernova,
            Vec::new(),
            vec![star.clone(), row(2, "P", Verdict::Present)],
        );
        for (lang, want) in [(Lang::Fr, fr), (Lang::En, en)] {
            let t = table(&r, lang);
            assert!(line(&t, "Star").verdict.ends_with(want), "{t:?}");
            assert!(!line(&t, "P").verdict.contains(want));
        }
    }
}

#[test]
fn ef66_before_and_after_show_units_and_a_changed_host_gives_two_names_without_a_difference() {
    let mut moved = row(3, "Moved", Verdict::Present);
    moved.after = Some(values(
        vec![body(9, "Other")],
        Some(2.0),
        bound(2.0, 0.2),
        Temperature::Equilibrium(100.0),
    ));
    let r = report(
        SystemCause::StarAdded,
        Vec::new(),
        vec![row(2, "Kept", Verdict::Present), moved],
    );
    let t = table(&r, Lang::Fr);
    let kept = line(&t, "Kept");
    assert_eq!(kept.host, "Sun-X");
    assert_eq!(kept.distance, "1,00000 au → 1,50000 au");
    assert_eq!(kept.temperature, "255 K → 200 K");
    assert_eq!(
        plain(&kept.orbit),
        "a : 1,00000 au → 1,50000 au\ne : 0,1000 → 0,1000"
    );
    assert_eq!(
        plain(&kept.orbit_full),
        "a : 1,00000 au → 1,50000 au\ne : 0,1000 → 0,1000\ni : 0,5° → 0,5°\nP : 1,10 an → 1,10 an\n\
         q : 0,900000 au → 1,35000 au"
    );
    let moved = line(&t, "Moved");
    assert_eq!(moved.host, "Sun-X → Other");
    assert_eq!(
        plain(&moved.orbit),
        "avant : a 1,00000 au · e 0,1000\naprès : a 2,00000 au · e 0,2000"
    );
    let en = table(&r, Lang::En);
    assert!(plain(&line(&en, "Moved").orbit).starts_with("before: a 1.00000 au"));
}

#[test]
fn ef66_short_distances_and_periods_keep_a_readable_unit() {
    let mut moon = row(2, "Moon-X", Verdict::Present);
    let near = values(
        vec![body(3, "P")],
        Some(384_400_000.0 / AU),
        Motion::Bound(Elements {
            semi_major_axis_m: 384_400_000.0,
            eccentricity: 0.05,
            inclination_rad: 0.0,
            period_s: 27.3 * 86_400.0,
            periapsis_m: 363_300_000.0,
            mu_m3_per_s2: 4.0e14,
        }),
        Temperature::Equilibrium(270.0),
    );
    moon.before = Some(near.clone());
    moon.after = Some(near);
    let t = table(
        &report(SystemCause::StarAdded, Vec::new(), vec![moon]),
        Lang::En,
    );
    let row = line(&t, "Moon-X");
    assert_eq!(row.distance, "384,400.0 km → 384,400.0 km");
    assert!(
        plain(&row.orbit_full).contains("P: 27.3 d"),
        "{}",
        row.orbit_full
    );
}

#[test]
fn ef66_unbound_vanished_and_not_computed_orbits_are_told_apart() {
    let mut unbound = row(2, "Unbound", Verdict::Released);
    unbound.after = Some(values(
        vec![body(1, "Sun-X")],
        Some(3.0),
        Motion::Unbound {
            v_inf_m_per_s: 79_920.714,
        },
        Temperature::NoAlbedo,
    ));
    let mut vanished = row(3, "Orphan", Verdict::Released);
    vanished.after = Some(values(
        Vec::new(),
        None,
        Motion::VanishedStar {
            speed_m_per_s: 29_784.69,
            host: vec![body(1, "Sun-X")],
        },
        Temperature::NoLuminousStar,
    ));
    let mut wide = row(4, "Wide", Verdict::Present);
    wide.after = Some(values(
        vec![body(1, "Sun-X")],
        Some(9.0),
        Motion::NotComputed,
        Temperature::NoEmission,
    ));
    let mut gone = row(5, "Gone", Verdict::Removed);
    gone.after = None;
    let r = report(
        SystemCause::Supernova,
        Vec::new(),
        vec![unbound, vanished, wide, gone],
    );
    for (lang, v_inf, speed, not_computed, t_none, t_missing, t_dark) in [
        (
            Lang::Fr,
            "non lié, v∞ 79,921 km/s",
            "vitesse par rapport à l'étoile disparue : 29,785 km/s",
            "orbite non calculée",
            "non calculée",
            "non disponible",
            "aucune émission",
        ),
        (
            Lang::En,
            "unbound, v∞ 79.921 km/s",
            "speed relative to the vanished star: 29.785 km/s",
            "orbit not computed",
            "not computed",
            "not available",
            "no emission",
        ),
    ] {
        let t = table(&r, lang);
        let u = line(&t, "Unbound");
        assert!(plain(&u.orbit).contains(v_inf), "{u:?}");
        assert!(u.temperature.ends_with(t_missing), "{u:?}");
        let o = line(&t, "Orphan");
        assert!(plain(&o.orbit).contains(speed), "{o:?}");
        assert!(!o.orbit.contains('∞'), "jamais v∞ : {o:?}");
        assert!(o.distance.ends_with("→ —"), "{o:?}");
        assert!(o.temperature.ends_with(t_none), "{o:?}");
        let w = line(&t, "Wide");
        assert!(plain(&w.orbit).contains(not_computed), "{w:?}");
        assert!(w.temperature.ends_with(t_dark), "{w:?}");
        let g = line(&t, "Gone");
        assert!(
            g.temperature.ends_with("→ —") && g.distance.ends_with("→ —"),
            "{g:?}"
        );
        assert!(!u.orbit.contains(speed) && !w.orbit.contains('∞'));
    }
}

#[test]
fn ef66_changes_come_first_then_the_present_bodies() {
    let mut orbits = row(4, "NowStar", Verdict::Present);
    orbits.note = Some(VerdictNote::NowOrbitsStar);
    let r = report(
        SystemCause::Supernova,
        Vec::new(),
        vec![
            row(2, "Still", Verdict::Present),
            row(3, "Free", Verdict::Released),
            orbits,
        ],
    );
    let names: Vec<String> = table(&r, Lang::En)
        .rows
        .into_iter()
        .map(|r| r.name)
        .collect();
    assert_eq!(names, ["Free", "NowStar", "Still"]);
}

#[test]
fn ef66_small_bodies_are_counted_and_the_footer_and_the_temperature_note_fit_the_case() {
    let mut r = report(
        SystemCause::Supernova,
        Vec::new(),
        vec![row(2, "P", Verdict::Present)],
    );
    r.counted = BTreeMap::from([(Verdict::Released, 3), (Verdict::Present, 1_200)]);
    for lang in LANGS {
        let c = catalog(lang);
        let t = table(&r, lang);
        let counted = plain(t.counted.as_deref().expect("comptes"));
        let (want_present, want_released) = if lang == Lang::Fr {
            ("présent : 1\u{202f}200", "libéré : 3")
        } else {
            ("present: 1,200", "released: 3")
        };
        assert!(
            counted.contains(want_present) && counted.contains(want_released),
            "{counted}"
        );
        assert_eq!(t.footer, c.tr("ui-system-footer", &[]));
        assert_eq!(t.heading, None);
        // Aucun reste dans ce tableau : la mention d'estimation n'a pas lieu d'être.
        assert_eq!(t.notes, [c.tr("ui-system-temperature-note", &[])]);
        r.cause = SystemCause::OnDemand;
        let now = table(&r, lang);
        assert_eq!(now.footer, c.tr("ui-system-footer-now", &[]));
        assert_eq!(now.notes, [c.tr("ui-system-temperature-note", &[])]);
        let heading = plain(now.heading.as_deref().expect("période"));
        assert!(
            heading.contains("2000-01-01") && heading.contains("2000-01-02"),
            "{heading}"
        );
        r.cause = SystemCause::Supernova;
    }
    r.counted.clear();
    assert_eq!(table(&r, Lang::En).counted, None);
    assert_eq!(
        catalog(Lang::Fr).tr("ui-system-footer", &[]),
        "Bilan à l'instant de l'événement : un astre présent peut être éjecté plus tard."
    );
    assert_eq!(
        catalog(Lang::En).tr("ui-system-footer", &[]),
        "Status at the time of the event: a body still present may be ejected later."
    );
}

// ---- Bandeau ----

fn envelope(id: u64, epoch: f64, kind: &str, payload: Value) -> EventEnvelope {
    EventEnvelope {
        id: EventId(id),
        seq: id,
        epoch_tdb_s: epoch,
        kind: EventKind(kind.to_owned()),
        schema_version: 1,
        origin: EventOrigin::User,
        payload,
    }
}

fn notice(id: u64, title: &'static str, system: Option<SystemReport>) -> HostNoticeView {
    let title = MessageKey::from_static(title);
    HostNoticeView {
        key: title.clone(),
        args: Vec::new(),
        severity: NoticeSeverity::Info,
        report: Some(Report {
            title,
            items: Vec::new(),
            warnings: Vec::new(),
            system: system.map(Arc::new),
        }),
        event: Some(EventId(id)),
    }
}

fn scene_with(events: Vec<EventEnvelope>, t: f64) -> Scene {
    let mut scene = Scene::reference();
    scene.events.log = EventLog::from_envelopes(events).expect("journal");
    scene.t_tdb_s = t;
    scene
}

fn exploded(released: u32, broken: u32) -> SystemReport {
    let mut bodies = Vec::new();
    for i in 0..released {
        bodies.push(row(10 + u64::from(i), &format!("R{i}"), Verdict::Released));
    }
    for i in 0..broken {
        bodies.push(row(50 + u64::from(i), &format!("B{i}"), Verdict::Disrupted));
    }
    report(SystemCause::Supernova, vec![body(1, "Sun-X")], bodies)
}

fn banner(scene: &Scene, notices: &[HostNoticeView], lang: Lang) -> Vec<notices::NoticeRow> {
    let mut view = scene.view(None, None, true);
    view.notices = notices;
    notices::rows(&view, &[], &catalog(lang))
}

#[test]
fn tx38_names_the_event_the_body_and_the_counts_in_both_languages() {
    let scene = scene_with(vec![envelope(1, 10.0, "test-supernova", json!({}))], 50.0);
    let notices = [notice(1, "event-report-system", Some(exploded(3, 2)))];
    for (lang, want) in [
        (
            Lang::Fr,
            "Supernova : Sun-X. 3 astres libérés, 2 rompus ou détruits.",
        ),
        (
            Lang::En,
            "Supernova: Sun-X. 3 bodies released, 2 disrupted or destroyed.",
        ),
    ] {
        let rows = banner(&scene, &notices, lang);
        assert_eq!(rows.len(), 1);
        assert_eq!(plain(&rows[0].text), want);
        assert_eq!(rows[0].report.as_ref().map(|o| o.event), Some(EventId(1)));
    }
    let one = [notice(1, "event-report-system", Some(exploded(1, 0)))];
    assert_eq!(
        plain(&banner(&scene, &one, Lang::Fr)[0].text),
        "Supernova : Sun-X. 1 astre libéré, 0 rompu ou détruit."
    );
}

#[test]
fn tx38_each_cause_has_its_name_and_a_merge_is_never_said_removed() {
    let scene = scene_with(vec![envelope(1, 10.0, "test", json!({}))], 50.0);
    let merged = vec![row(2, "Lost", Verdict::Absorbed)];
    let cases = [
        (SystemCause::Disruption, Vec::new(), "Rupture", "Disruption"),
        (
            SystemCause::StarAdded,
            Vec::new(),
            "Étoile créée",
            "Star created",
        ),
        (
            SystemCause::StarRemoved,
            Vec::new(),
            "Étoile supprimée",
            "Star removed",
        ),
        (SystemCause::StarRemoved, merged, "Fusion", "Merger"),
    ];
    for (cause, bodies, fr, en) in cases {
        let r = report(cause, vec![body(1, "S"), body(3, "T")], bodies);
        let notices = [notice(1, "event-report-system", Some(r))];
        for (lang, head) in [
            (Lang::Fr, format!("{fr} : S et T.")),
            (Lang::En, format!("{en}: S and T.")),
        ] {
            let text = plain(&banner(&scene, &notices, lang)[0].text);
            assert!(text.starts_with(&head), "{text}");
        }
    }
}

#[test]
fn ca230_a_created_star_has_one_line_and_repeats_are_grouped_like_d75() {
    let events = vec![
        envelope(
            1,
            10.0,
            "create-body",
            json!({"body": "star", "object": 7, "name": "Nova"}),
        ),
        envelope(2, 20.0, "test", json!({})),
        envelope(3, 30.0, "test", json!({})),
    ];
    let scene = scene_with(events, 50.0);
    let created = report(SystemCause::StarAdded, vec![body(7, "Nova")], Vec::new());
    let notices = [
        notice(1, "event-report-spawn", Some(created)),
        notice(2, "event-report-system", Some(exploded(1, 0))),
        notice(3, "event-report-system", Some(exploded(2, 0))),
    ];
    for (lang, suffix) in [
        (Lang::Fr, "(entrées : 2, dernière le "),
        (Lang::En, "(entries: 2, last on "),
    ] {
        let rows = banner(&scene, &notices, lang);
        assert_eq!(rows.len(), 2, "{rows:?}");
        let grouped = plain(&rows[0].text);
        assert!(
            grouped.contains(suffix) && grouped.contains('2'),
            "{grouped}"
        );
        assert_eq!(rows[0].members.len(), 2);
        assert_eq!(rows[0].report.as_ref().map(|o| o.event), Some(EventId(3)));
        assert_eq!(rows[1].members.len(), 1);
        assert!(!rows[1].text.contains(suffix), "{}", rows[1].text);
    }
}

#[test]
fn ca230_the_line_stays_and_nothing_opens_until_view_report() {
    let scene = scene_with(vec![envelope(1, 10.0, "test", json!({}))], 50.0);
    let notices = [notice(1, "event-report-system", Some(exploded(1, 0)))];
    let rows = banner(&scene, &notices, Lang::En);
    let (clock, _) = InfoClock::default().advanced(&rows, 0.0);
    let (_, expired) = clock.advanced(&rows, 600.0);
    assert!(expired.is_empty());

    let c = catalog(Lang::En);
    let mut h = kit::harness(&scene, None, |view| view.notices = &notices);
    let footer = c.tr("ui-system-footer", &[]);
    assert!(h.query_by_label(&footer).is_none(), "ni fenêtre d'office");
    assert!(
        !h.state()
            .commands
            .iter()
            .any(|c| matches!(c, UiCommand::Pause(_))),
        "ni pause"
    );
    h.get_by_label(&c.tr("ui-notice-view-report", &[])).click();
    h.run();
    assert!(h.query_by_label(&footer).is_some());
    assert!(
        h.query_by_label(&c.tr("ui-system-col-temperature", &[]))
            .is_some()
    );
    assert!(h.query_by_label(&c.tr("ui-report-no-items", &[])).is_none());
}

#[test]
fn ef66_a_long_table_scrolls_inside_1920_by_1080_and_all_elements_are_on_demand() {
    let scene = scene_with(vec![envelope(1, 10.0, "test", json!({}))], 50.0);
    let notices = [notice(1, "event-report-system", Some(exploded(40, 0)))];
    for lang in LANGS {
        let c = catalog(lang);
        let mut h = kit::harness(&scene, None, |view| view.notices = &notices);
        if lang == Lang::Fr {
            h.get_by_label("FR").click();
            h.run();
        }
        h.get_by_label(&c.tr("ui-notice-view-report", &[])).click();
        h.run();
        h.run();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1920.0, 1080.0));
        for key in [
            "ui-system-footer",
            "ui-report-close",
            "ui-system-col-temperature",
        ] {
            let text = c.tr(key, &[]);
            for node in h.query_all_by_label(&text) {
                assert!(screen.contains_rect(node.rect()), "{key} {:?}", node.rect());
            }
            assert!(h.query_all_by_label(&text).next().is_some(), "{key}");
        }
        let label = c.tr("ui-system-all-elements", &[]);
        let periapsis = if lang == Lang::Fr { "q : 0" } else { "q: 0" };
        assert!(h.query_all_by_label_contains(periapsis).next().is_none());
        h.get_by_label(&label).click();
        h.run();
        assert!(
            h.query_all_by_label_contains(periapsis).next().is_some(),
            "{lang:?}"
        );
    }
}

#[test]
fn ef66_the_table_is_built_once_not_each_frame() {
    let scene = scene_with(vec![envelope(1, 10.0, "test", json!({}))], 50.0);
    let notices = [notice(1, "event-report-system", Some(exploded(2, 0)))];
    let c = catalog(Lang::En);
    let mut h = kit::harness(&scene, None, |view| view.notices = &notices);
    assert_eq!(h.state().ui.system_table_builds(), 0, "fermé : rien");
    h.get_by_label(&c.tr("ui-notice-view-report", &[])).click();
    for _ in 0..20 {
        h.step();
    }
    assert_eq!(h.state().ui.system_table_builds(), 1);
}

// ---- « Rapports » : à la demande, absents, éviction ----

#[test]
fn ef66_the_on_demand_report_has_its_own_entry_and_window() {
    let scene = scene_with(Vec::new(), 50.0);
    for lang in LANGS {
        let c = catalog(lang);
        let mut h = kit::harness(&scene, None, |_| {});
        if lang == Lang::Fr {
            h.get_by_label("FR").click();
            h.run();
        }
        let entry = c.tr("ui-system-button", &[]);
        assert!(h.query_by_label(&entry).is_none(), "panneau fermé");
        h.get_by_label(&c.tr("ui-reports-button", &[])).click();
        h.run();
        h.get_by_label(&entry).click();
        h.run();
        assert!(h.state().commands.contains(&UiCommand::SystemReport));
        let footer = c.tr("ui-system-footer-now", &[]);
        assert!(h.query_by_label(&footer).is_none(), "rien avant la réponse");
        let answer = report(
            SystemCause::OnDemand,
            Vec::new(),
            vec![row(2, "P", Verdict::Present)],
        );
        h.state_mut().ui.show_system_report(Arc::new(answer));
        h.run();
        assert!(h.query_by_label(&footer).is_some());
        assert!(h.query_by_label(&c.tr("ui-system-footer", &[])).is_none());
        h.state_mut().ui.clear_reports();
        h.run();
        assert!(h.query_by_label(&footer).is_none(), "monde remplacé");
    }
}

#[test]
fn ef66_the_on_demand_report_is_refused_during_an_advance_with_tx29() {
    let scene = scene_with(Vec::new(), 50.0);
    let c = catalog(Lang::En);
    let mut h = kit::harness(&scene, None, |_| {});
    h.state_mut().ui.set_advance_feed(AdvanceFeed {
        progress: Some(AdvanceProgress {
            reached_tdb_s: 60.0,
            remaining_s: None,
        }),
        ..AdvanceFeed::default()
    });
    h.run();
    h.get_by_label(&c.tr("ui-reports-button", &[])).click();
    h.run();
    let entry = c.tr("ui-system-button", &[]);
    h.get_by_label(&entry).click();
    h.run();
    assert!(!h.state().commands.contains(&UiCommand::SystemReport));
    h.get_by_label(&entry).hover();
    h.run_steps(8);
    let tx29 = c.tr("world-advance-in-progress", &[]);
    assert!(h.query_by_label(&tx29).is_some());
}

#[test]
fn ca230_an_expected_report_that_is_gone_is_said_unavailable() {
    let events = vec![
        envelope(1, 10.0, "remove-object", json!({"object": 0})),
        envelope(2, 20.0, "remove-object", json!({"object": 3})),
    ];
    let scene = scene_with(events, 50.0);
    let view = scene.view(None, None, true);
    let index = EventIndex::of(view.event_log);
    let mut held = ReportsState::default();
    let mut panel = ReportsPanelState::default();
    assert_eq!(panel.listing(&view, &index, &held).len(), 0);
    held.set_expected(Arc::new(BTreeSet::from([EventId(1)])));
    let listing = panel.listing(&view, &index, &held);
    assert_eq!(listing.len(), 1, "seul l'événement attendu");
    for lang in LANGS {
        let c = catalog(lang);
        let entry = panel.entry(&listing, 0, &view, &held, &c);
        assert!(!entry.available);
        assert_eq!(entry.title, c.tr("event-report-system", &[]));
        let mut h = kit::harness(&scene, None, |_| {});
        h.state_mut()
            .ui
            .set_expected_system_reports(Arc::new(BTreeSet::from([EventId(1)])));
        if lang == Lang::Fr {
            h.get_by_label("FR").click();
            h.run();
        }
        h.get_by_label(&c.tr("ui-reports-button", &[])).click();
        h.run();
        let said = c.tr(
            "ui-reports-unavailable",
            &[("bodies", Arg::Str(&entry.bodies))],
        );
        assert!(
            h.query_all_by_label_contains(&said).next().is_some(),
            "{said}"
        );
    }
}

#[test]
fn ca230_eviction_keeps_system_reports_after_everything_else() {
    const CATALOG: u64 = 1 << 20;
    let mut events = vec![envelope(1, 1.0, "test", json!({}))];
    let mut notices = vec![notice(1, "event-report-system", Some(exploded(1, 0)))];
    for i in 2..=300_u64 {
        let (title, payload) = if i <= 100 {
            (
                "event-report-impact",
                json!({"target": 0, "projectile": CATALOG + i}),
            )
        } else {
            ("event-report-impact", json!({"target": 0, "projectile": 3}))
        };
        events.push(envelope(i, i as f64, "impact", payload));
        notices.push(notice(i, title, None));
    }
    let scene = scene_with(events, 1.0e6);
    let mut view = scene.view(None, None, true);
    view.notices = &notices;
    let mut held = ReportsState::default();
    held.update(&view, &EventIndex::of(view.event_log));
    assert_eq!(held.held_count(), 256);
    assert!(held.is_held(EventId(1)), "le rapport de système reste");
    assert!(
        held.is_held(EventId(101)),
        "les impacts du catalogue partent avant"
    );
}

// ---- Défauts vus en 0.2.0 ----

#[test]
fn a_truncated_banner_message_has_a_single_tooltip() {
    let scene = Scene::reference();
    let long = "x".repeat(150);
    let notices = [HostNoticeView {
        key: MessageKey::from_static("ui-notice-detail"),
        args: vec![("detail".to_owned(), long.clone())],
        severity: NoticeSeverity::Warning,
        report: None,
        event: None,
    }];
    let mut h = kit::harness(&scene, None, |view| view.notices = &notices);
    let count =
        |h: &egui_kittest::Harness<'_, kit::App>| h.query_all_by_label_contains(&long).count();
    assert_eq!(count(&h), 1);
    h.get_by_label_contains(&long).hover();
    h.run_steps(8);
    assert_eq!(count(&h), 2, "le message et une seule infobulle");
}

#[test]
fn ca230_a_created_star_keeps_its_window_title_and_gains_the_table() {
    let events = vec![envelope(
        1,
        10.0,
        "create-body",
        json!({"body": "star", "object": 7, "name": "Nova"}),
    )];
    let scene = scene_with(events, 50.0);
    let created = report(
        SystemCause::StarAdded,
        vec![body(7, "Nova")],
        vec![row(2, "P", Verdict::Present)],
    );
    let notices = [notice(1, "event-report-spawn", Some(created))];
    for lang in LANGS {
        let c = catalog(lang);
        let mut h = kit::harness(&scene, None, |view| view.notices = &notices);
        if lang == Lang::Fr {
            h.get_by_label("FR").click();
            h.run();
        }
        h.get_by_label(&c.tr("ui-notice-view-report", &[])).click();
        h.run();
        let title = c.tr("ui-journal-creation-star", &[]);
        assert!(h.query_all_by_label(&title).next().is_some(), "{title}");
        let generic = c.tr("event-report-system", &[]);
        assert!(h.query_all_by_label(&generic).next().is_none());
        let column = c.tr("ui-system-col-host", &[]);
        assert!(h.query_by_label(&column).is_some());
    }
}

#[test]
fn the_symbols_of_the_table_have_a_glyph() {
    let scene = Scene::reference();
    let h = kit::harness(&scene, None, |_| {});
    let font = egui::FontId::default();
    for symbol in ["→", "∞", "·", "—", "°"] {
        assert!(h.ctx.fonts_mut(|f| f.has_glyphs(&font, symbol)), "{symbol}");
    }
}

// ---- Corrections après revue ----

fn unbound_from(name: &str) -> BodyValues {
    values(
        vec![body(1, name)],
        Some(3.0),
        Motion::Unbound {
            v_inf_m_per_s: 1_000.0,
        },
        Temperature::Equilibrium(50.0),
    )
}

#[test]
fn review1_an_unbound_body_orbits_nothing_and_its_reference_is_named_with_v_inf() {
    let mut left = row(2, "Left", Verdict::Released);
    left.after = Some(unbound_from("Sun-X"));
    let mut already = row(3, "Already", Verdict::Present);
    already.before = Some(unbound_from("Old"));
    already.after = Some(unbound_from("New"));
    let r = report(SystemCause::Supernova, Vec::new(), vec![left, already]);
    for (lang, by_sun, by_old, by_new) in [
        (
            Lang::Fr,
            "par rapport à Sun-X",
            "par rapport à Old",
            "par rapport à New",
        ),
        (
            Lang::En,
            "relative to Sun-X",
            "relative to Old",
            "relative to New",
        ),
    ] {
        let t = table(&r, lang);
        let l = line(&t, "Left");
        assert_eq!(l.host, "Sun-X → —");
        assert!(plain(&l.orbit).contains(by_sun), "{l:?}");
        let a = line(&t, "Already");
        assert_eq!(a.host, "—");
        let orbit = plain(&a.orbit);
        assert!(orbit.contains(by_old) && orbit.contains(by_new), "{orbit}");
    }
}

#[test]
fn review_a_body_without_a_before_shows_only_its_after() {
    let mut new = row(2, "New", Verdict::Present);
    new.before = None;
    let t = table(
        &report(SystemCause::StarAdded, Vec::new(), vec![new]),
        Lang::En,
    );
    let n = line(&t, "New");
    assert_eq!(n.host, "— → Sun-X");
    assert_eq!(n.distance, "— → 1.50000 au");
    assert_eq!(n.temperature, "— → 200 K");
    assert!(
        plain(&n.orbit).starts_with("before: —\nafter: a 1.50000 au"),
        "{n:?}"
    );
}

#[test]
fn review_the_open_window_follows_a_language_change() {
    let scene = scene_with(vec![envelope(1, 10.0, "test", json!({}))], 50.0);
    let notices = [notice(1, "event-report-system", Some(exploded(1, 0)))];
    let (en, fr) = (catalog(Lang::En), catalog(Lang::Fr));
    let mut h = kit::harness(&scene, None, |view| view.notices = &notices);
    h.get_by_label(&en.tr("ui-notice-view-report", &[])).click();
    h.run();
    assert!(h.query_by_label(&en.tr("ui-system-footer", &[])).is_some());
    h.get_by_label("FR").click();
    h.run();
    h.run();
    assert!(h.query_by_label(&fr.tr("ui-system-footer", &[])).is_some());
    assert!(h.query_by_label(&en.tr("ui-system-footer", &[])).is_none());
    assert_eq!(h.state().ui.system_table_builds(), 2);
}

#[test]
fn review2_a_cancelled_or_ignored_event_takes_its_line_and_window_away() {
    let both = vec![envelope(1, 10.0, "test", json!({}))];
    let scene = scene_with(both, 50.0);
    let empty = EventLog::default();
    let ignored = pandora_ui::EventStatusesView {
        skipped: BTreeMap::from([(
            EventId(1),
            pandora_ui::SkipView {
                key: MessageKey::from_static("world-event-not-found"),
                args: vec![("event".to_owned(), "1".to_owned())],
            },
        )]),
        ..scene.events.statuses.clone()
    };
    let notices = [notice(1, "event-report-system", Some(exploded(1, 0)))];
    let c = catalog(Lang::En);
    for how in [1_u8, 2] {
        let phase = std::cell::Cell::new(0_u8);
        let mut h = kit::harness(&scene, None, |view| {
            view.notices = &notices;
            match phase.get() {
                // Le rapport arrive avant la mise à jour du journal.
                0 => view.event_log = &empty,
                2 if how == 1 => view.event_log = &empty,
                2 => view.event_statuses = &ignored,
                _ => {}
            }
        });
        phase.set(1);
        h.run();
        let view_report = c.tr("ui-notice-view-report", &[]);
        h.get_by_label(&view_report).click();
        h.run();
        let footer = c.tr("ui-system-footer", &[]);
        assert!(h.query_by_label(&footer).is_some(), "fenêtre présente");
        assert!(h.query_by_label(&view_report).is_some(), "ligne présente");
        phase.set(2);
        h.run();
        h.run();
        assert!(h.query_by_label(&footer).is_none(), "cas {how} : fenêtre");
        assert!(
            h.query_by_label(&view_report).is_none(),
            "cas {how} : ligne"
        );
    }

    // « Rapports » : un événement ignoré n'y est pas dit disponible.
    let mut view = scene.view(None, None, true);
    view.notices = &notices;
    let index = EventIndex::of(view.event_log);
    let mut held = ReportsState::default();
    held.update(&view, &index);
    let mut panel = ReportsPanelState::default();
    assert_eq!(panel.listing(&view, &index, &held).len(), 1);
    view.event_statuses = &ignored;
    let listing = panel.listing(&view, &index, &held);
    assert!(
        (0..listing.len()).all(|i| !panel.entry(&listing, i, &view, &held, &c).available),
        "{listing:?}"
    );
}

#[test]
fn review4_the_remnant_mention_follows_the_table_not_the_cause() {
    let mut star = row(1, "Star", Verdict::Present);
    star.remnant = Some(Remnant::NeutronStar);
    let mention = |cause, rows: Vec<BodyReport>| {
        let c = catalog(Lang::En);
        table(&report(cause, Vec::new(), rows), Lang::En)
            .notes
            .contains(&c.tr("ui-system-temperature-supernova", &[]))
    };
    assert!(mention(SystemCause::OnDemand, vec![star]));
    assert!(!mention(
        SystemCause::Supernova,
        vec![row(2, "P", Verdict::Present)]
    ));
}

#[test]
fn review5_an_ellipse_never_reads_as_one_and_each_period_takes_its_own_unit() {
    let orbit = |e: f64, period_d: f64| {
        values(
            vec![body(1, "Sun-X")],
            Some(1.0),
            Motion::Bound(Elements {
                semi_major_axis_m: AU,
                eccentricity: e,
                inclination_rad: 0.0,
                period_s: period_d * 86_400.0,
                periapsis_m: AU * (1.0 - e),
                mu_m3_per_s2: 1.3e20,
            }),
            Temperature::Equilibrium(200.0),
        )
    };
    let full = |before: BodyValues, after: BodyValues, lang| {
        let mut r = row(2, "P", Verdict::Present);
        r.before = Some(before);
        r.after = Some(after);
        let t = table(&report(SystemCause::StarAdded, Vec::new(), vec![r]), lang);
        plain(&line(&t, "P").orbit_full)
    };
    let text = full(orbit(0.99996, 400.0), orbit(0.999_999_999, 100.0), Lang::Fr);
    assert!(text.contains("e : 0,99996 → 0,999999999"), "{text}");
    assert!(text.contains("P : 1,10 an → 100,0 j"), "{text}");
    let years = |a: f64, b: f64, lang| full(orbit(0.1, a * 365.25), orbit(0.1, b * 365.25), lang);
    let fr = years(1.99, 2.0, Lang::Fr);
    assert!(fr.contains("P : 1,99 an → 2,00 ans"), "{fr}");
    let en = years(1.99, 2.0, Lang::En);
    assert!(en.contains("P: 1.99 yr → 2.00 yr"), "{en}");
    let days = full(orbit(0.1, 10.0), orbit(0.1, 300.0), Lang::En);
    assert!(days.contains("P: 10.0 d → 300.0 d"), "{days}");
}

#[test]
fn review6_the_on_demand_window_closes_when_its_period_is_no_longer_true() {
    let scene = scene_with(vec![envelope(1, 10.0, "test", json!({}))], 50.0);
    let empty = EventLog::default();
    let c = catalog(Lang::En);
    let footer = c.tr("ui-system-footer-now", &[]);
    // (fin du rapport, date ensuite, événement annulé, fenêtre encore là)
    for (to, later, cancelled, open) in [
        (86_400.0, 50.0, false, true),
        (86_400.0, 60.0, false, true),
        (86_400.0, 40.0, false, false),
        (30.0, 40.0, false, true),
        (30.0, 20.0, false, false),
        (86_400.0, 50.0, true, false),
    ] {
        let t = std::cell::Cell::new(50.0_f64);
        let gone = std::cell::Cell::new(false);
        let mut h = kit::harness(&scene, None, |view| {
            view.t_tdb_s = t.get();
            if gone.get() {
                view.event_log = &empty;
            }
        });
        let mut answer = report(SystemCause::OnDemand, Vec::new(), Vec::new());
        answer.to_tdb_s = to;
        h.state_mut().ui.show_system_report(Arc::new(answer));
        h.run();
        h.run();
        assert!(h.query_by_label(&footer).is_some(), "ouverte, fin {to}");
        t.set(later);
        gone.set(cancelled);
        h.run();
        h.run();
        let shown = h.query_by_label(&footer).is_some();
        assert_eq!(shown, open, "fin {to}, date {later}, annulé {cancelled}");
    }
}

#[test]
fn review7_a_merge_names_both_stars() {
    let scene = scene_with(
        vec![envelope(
            1,
            10.0,
            "impact",
            json!({"target": 2, "projectile": 7}),
        )],
        50.0,
    );
    let merged = report(
        SystemCause::StarRemoved,
        vec![body(7, "Intruder")],
        vec![
            row(2, "Target", Verdict::Present),
            row(7, "Intruder", Verdict::Absorbed),
        ],
    );
    let notices = [notice(1, "event-report-impact", Some(merged))];
    for (lang, head) in [
        (Lang::Fr, "Fusion : Intruder et Target."),
        (Lang::En, "Merger: Intruder and Target."),
    ] {
        let text = plain(&banner(&scene, &notices, lang)[0].text);
        assert!(text.starts_with(head), "{text}");
    }
}

#[test]
fn review8_a_group_keeps_its_warning_and_counts_from_the_journal() {
    let events = (1..=3_u64)
        .map(|i| envelope(i, 10.0 * i as f64, "test-disruption", json!({"object": 7})))
        .collect();
    let scene = scene_with(events, 50.0);
    let mut warned = notice(2, "event-report-system", Some(exploded(1, 0)));
    let warning = "ui-system-legend";
    if let Some(r) = warned.report.as_mut() {
        r.warnings = vec![MessageKey::from_static(warning)];
    }
    // La notice du premier cas a été évincée : le journal le compte encore.
    let notices = [
        warned,
        notice(3, "event-report-system", Some(exploded(1, 0))),
    ];
    let rows = banner(&scene, &notices, Lang::En);
    assert_eq!(rows.len(), 1);
    let text = plain(&rows[0].text);
    assert!(text.contains("(entries: 3, last on "), "{text}");
    assert_eq!(rows[0].severity, NoticeSeverity::Warning);
    let said = plain(&catalog(Lang::En).tr(warning, &[]));
    assert_eq!(text.matches(&said).count(), 1, "{text}");
}

/// Textes peints en entier dans leur zone de découpe : un nœud d'accessibilité existe aussi pour un texte coupé.
fn painted_whole(h: &egui_kittest::Harness<'_, kit::App>) -> Vec<String> {
    fn collect(shape: &egui::Shape, clip: egui::Rect, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, clip, out)),
            egui::Shape::Text(text) => {
                let rect = text.galley.rect.translate(text.pos.to_vec2());
                if clip.expand(1.0).contains_rect(rect) {
                    out.push(text.galley.text().to_owned());
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &h.output().shapes {
        collect(&clipped.shape, clipped.clip_rect, &mut out);
    }
    out
}

#[test]
fn ef66_the_six_columns_are_painted_without_scrolling_sideways() {
    let scene = scene_with(vec![envelope(1, 10.0, "test", json!({}))], 50.0);
    let mut vanished = row(3, "Orphan", Verdict::Released);
    vanished.after = Some(values(
        Vec::new(),
        None,
        Motion::VanishedStar {
            speed_m_per_s: 29_784.69,
            host: vec![body(1, "Sun-X")],
        },
        Temperature::NoLuminousStar,
    ));
    let mut long = row(2, "Wanderer", Verdict::Present);
    long.note = Some(VerdictNote::NowOrbitsStar);
    let r = report(
        SystemCause::Supernova,
        vec![body(1, "Sun-X")],
        vec![long, vanished],
    );
    let notices = [notice(1, "event-report-system", Some(r))];
    for lang in LANGS {
        let c = catalog(lang);
        let mut h = kit::harness(&scene, None, |view| view.notices = &notices);
        if lang == Lang::Fr {
            h.get_by_label("FR").click();
            h.run();
        }
        h.get_by_label(&c.tr("ui-notice-view-report", &[])).click();
        for _ in 0..8 {
            h.step();
        }
        let painted = painted_whole(&h);
        for key in [
            "ui-system-col-body",
            "ui-system-col-orbit",
            "ui-system-col-temperature",
        ] {
            let header = c.tr(key, &[]);
            assert!(painted.contains(&header), "{key} {lang:?} : {painted:#?}");
        }
    }
}
