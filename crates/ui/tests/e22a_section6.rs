//! CA-253 (lot A6 d'E2.2a) : affichages du § 6 que les tests des lots ne vérifiaient pas, dans leur cas et hors de leur cas :
//! TX-28 et TX-29 (hors avance), TX-30 à TX-32 (bandeau), TX-36 (« non vérifiée », « approchés ») et TX-54.

mod kit;
#[allow(dead_code)]
mod support;

use egui_kittest::kittest::Queryable;
use pandora_events::{EventEnvelope, EventKind, EventLog, EventOrigin};
use pandora_i18n::Lang;
use pandora_i18n::keys::{supernova, ui, world};
use pandora_model::{EventId, MessageKey, ObjectId};
use pandora_ui::panels::supernova_report::energy_rows;
use pandora_ui::panels::{notices, precision};
use pandora_ui::{HostNoticeView, NoticeSeverity};
use serde_json::json;
use support::{Scene, catalog, fake_utc};

const YEAR_S: f64 = 31_557_600.0;
const LANGS: [Lang; 2] = [Lang::Fr, Lang::En];

fn plain(text: &str) -> String {
    text.replace(['\u{2068}', '\u{2069}'], "")
}

fn named(scene: &Scene, name: &str) -> ObjectId {
    let found = scene.objects.iter().find(|o| o.name == name);
    found.unwrap_or_else(|| panic!("{name}")).id
}

#[test]
fn tx28_tx29_say_nothing_without_an_advance() {
    let scene = Scene::reference();
    let h = kit::harness(&scene, Some(scene.earth()), |_| {});
    let c = catalog(Lang::En);
    let tx29 = c.tr(world::ADVANCE_IN_PROGRESS, &[]);
    assert!(h.query_by_label(&tx29).is_none(), "TX-29");
    assert!(h.query_by_label_contains("Advancing:").is_none(), "TX-28");
    assert!(h.query_by_label(&c.tr(ui::ADVANCE_STOP, &[])).is_none());
}

#[test]
fn tx30_tx31_tx32_are_banner_lines_in_both_languages() {
    let scene = Scene::reference();
    let t = 3.0e9;
    let date = {
        let u = fake_utc(t).expect("date");
        format!("{:04}-{:02}-{:02}", u.year, u.month, u.day)
    };
    let cases: [(&'static str, bool, [[&str; 2]; 2]); 3] = [
        (
            world::ADVANCE_STOPPED,
            true,
            [
                ["Avance arrêtée. La partie est au ", "."],
                ["Advance stopped. The game is at ", "."],
            ],
        ),
        (
            world::ADVANCE_INSIDE,
            false,
            [
                [
                    "Cette date est à l'intérieur d'une avance de plus de 100 ans : elle n'a pas été gardée.",
                    "ou refaire une avance plus courte ?",
                ],
                [
                    "This date is inside an advance of more than 100 years: it was not kept.",
                    "or run a shorter one?",
                ],
            ],
        ),
        (
            world::ADVANCE_ERASED,
            true,
            [
                [
                    "Avance jusqu'au ",
                    " effacée. Vos autres événements restent programmés.",
                ],
                [
                    "Advance to ",
                    " removed. Your other events remain scheduled.",
                ],
            ],
        ),
    ];
    for (key, dated, expected) in cases {
        let notice = [HostNoticeView {
            key: MessageKey::from_static(key),
            args: vec![("t_tdb_s".to_owned(), t.to_string())],
            severity: NoticeSeverity::Info,
            report: None,
            event: None,
        }];
        for (lang, [start, end]) in LANGS.into_iter().zip(expected) {
            let c = catalog(lang);
            let mut view = scene.view(None, None, true);
            let rows = notices::rows(&view, &[], &c);
            assert!(rows.is_empty(), "hors de son cas");
            view.notices = &notice;
            let rows = notices::rows(&view, &[], &c);
            let text = plain(&rows[0].text);
            assert!(
                text.starts_with(start) && text.ends_with(end),
                "{key} : {text}"
            );
            if dated {
                assert!(text.contains(&date), "{key} : {text}");
            }
        }
    }
}

#[test]
fn tx36_unverified_and_approximate_are_said_in_their_case_only() {
    let scene = Scene::reference();
    let object = |name| scene.objects.get(named(&scene, name)).expect("corps");
    for lang in LANGS {
        let c = catalog(lang);
        let (unverified, approximate) = match lang {
            Lang::Fr => ("Position : non vérifiée", "Axe et heure : approchés"),
            _ => (
                "Position: not verified",
                "Axis and time of day: approximate",
            ),
        };
        let lines = |name, years: f64| -> Vec<String> {
            let mut view = scene.view(None, None, true);
            view.t_tdb_s = scene.t_tdb_s + years * YEAR_S;
            precision::lines(&view, object(name), scene.t_tdb_s, &c)
                .iter()
                .map(|l| plain(l))
                .collect()
        };
        assert_eq!(lines("Ceres", 500.0), [unverified], "{lang:?}");
        assert!(!lines("Ceres", 200.0).contains(&unverified.to_owned()));
        assert!(
            lines("Mars", 500.0).contains(&approximate.to_owned()),
            "{:?}",
            lines("Mars", 500.0)
        );
        assert!(!lines("Earth", 500.0).contains(&approximate.to_owned()));
        assert!(lines("Mars", 10.0).is_empty(), "avant 2077");
    }
}

#[test]
fn tx54_is_said_for_a_planet_inside_the_maximum_radius_only() {
    let mut scene = Scene::reference();
    let row = |name: &str, inside: bool| {
        json!({ "object": named(&scene, name).0, "distance_m": 1.5e11, "ratio": 0.5,
            "destruction_possible": false, "inside_max_radius": inside })
    };
    let received = json!([row("Earth", true), row("Jupiter", false)]);
    let event = EventEnvelope {
        id: EventId(1),
        seq: 1,
        epoch_tdb_s: 10.0,
        kind: EventKind("supernova".to_owned()),
        schema_version: 1,
        origin: EventOrigin::User,
        payload: json!({ "object": 0, "seed": 1, "record": { "received": received } }),
    };
    scene.events.log = EventLog::from_envelopes(vec![event]).expect("journal");
    scene.t_tdb_s = 50.0;
    let earth = named(&scene, "Earth");
    for lang in LANGS {
        let c = catalog(lang);
        let view = scene.view(None, None, true);
        let rows = energy_rows(EventId(1), &view, &c);
        assert_eq!(rows.len(), 2);
        for r in rows {
            let want = if r.object == earth {
                c.tr(supernova::INSIDE_MAX_RADIUS, &[])
            } else {
                String::new()
            };
            assert_eq!(r.note, want, "{lang:?}");
        }
    }
}
