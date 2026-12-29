//! Lot 3b d'E1.2 (EF-45, CA-134 et CA-135, volet interface) : notifications regroupées d'une lune non liée et d'une
//! collision de lune, construites sur des événements de simulation. Le volet hôte réel (CA-134 (a), délai) est dans
//! `crates/app/tests/e12_3b_moon_host.rs`.
//!
//! | Test | Contrôle |
//! |---|---|
//! | `an_unbound_moon_is_announced_once_the_date_reaches_it` | rien avant la date, une ligne FR et EN après |
//! | `the_three_other_motifs_give_no_notice_but_a_translated_journal_line` | `intrusion`, `planet-removed`, `last-moon-removed` |
//! | `a_hill_exit_is_announced_like_an_unbound_moon` | `hill-exit` : même ligne que `unbound` (`lunes-et-aplatissement.md` § 6, lot 3h) |
//! | `a_moon_notice_has_its_own_journal_kind` | dissolution `notice` (lot 3h) : « Lune libérée », pas « Système de lunes replié » |
//! | `a_collision_is_announced_for_the_moon_with_or_without_a_dissolution` | cible, projectile, avec et sans dissolution |
//! | `repeated_cases_make_one_line_per_moon_and_type` | une ligne, compteur et date du dernier cas ; types non mélangés |
//! | `a_rewind_a_cancellation_or_a_skip_removes_what_no_longer_happens` | date reculée, journal sans l'événement, impact ignoré |
//! | `a_closed_line_stays_closed_until_a_new_case` | fermeture, nouvelle occurrence, élagage |

#[allow(dead_code)]
mod support;

use pandora_events::{EventEnvelope, EventKind, EventLog, EventOrigin};
use pandora_i18n::Lang;
use pandora_model::{EventId, MessageKey, ObjectId};
use pandora_ui::EventIndex;
use pandora_ui::panels::events::journal::{Entry, JournalIndex, row_text};
use pandora_ui::panels::notices::{derived_notices, prune, rows};
use pandora_ui::{NoticeSeverity, SkipView};
use serde_json::json;
use support::{Scene, catalog};

const T_FIRST: f64 = 1_000.0;
const T_SECOND: f64 = 5_000.0;

fn id_of(scene: &Scene, name: &str) -> u64 {
    scene
        .objects
        .iter()
        .find(|o| o.name == name)
        .unwrap_or_else(|| panic!("{name}"))
        .id
        .0
}

fn envelope(id: u64, epoch: f64, kind: &str, payload: serde_json::Value) -> EventEnvelope {
    EventEnvelope {
        id: EventId(id),
        seq: id,
        epoch_tdb_s: epoch,
        kind: EventKind(kind.to_owned()),
        schema_version: 1,
        origin: EventOrigin::Simulation,
        payload,
    }
}

fn dissolve(id: u64, epoch: f64, planet: u64, motif: &str, member: Option<u64>) -> EventEnvelope {
    envelope(
        id,
        epoch,
        "dissolve-subsystem",
        json!({"system": planet, "motif": motif, "member": member}),
    )
}

fn impact(id: u64, epoch: f64, target: u64, projectile: u64) -> EventEnvelope {
    envelope(
        id,
        epoch,
        "impact",
        json!({"target": target, "projectile": projectile}),
    )
}

fn scene_with(envelopes: Vec<EventEnvelope>, t_tdb_s: f64) -> Scene {
    let mut scene = Scene::reference();
    scene.events.log = EventLog::from_envelopes(envelopes).expect("journal");
    scene.t_tdb_s = t_tdb_s;
    scene
}

fn texts(scene: &Scene, lang: Lang) -> Vec<String> {
    let view = scene.view(None, None, true);
    rows(&view, &[], &catalog(lang))
        .into_iter()
        .map(|r| r.text)
        .collect()
}

#[test]
fn an_unbound_moon_is_announced_once_the_date_reaches_it() {
    let mut scene = Scene::reference();
    let (europa, jupiter) = (id_of(&scene, "Europa"), id_of(&scene, "Jupiter"));
    scene.events.log =
        EventLog::from_envelopes(vec![dissolve(1, T_FIRST, jupiter, "unbound", Some(europa))])
            .expect("journal");
    scene.t_tdb_s = T_FIRST - 1.0;
    assert!(texts(&scene, Lang::En).is_empty(), "rien avant la date");
    scene.t_tdb_s = T_FIRST;
    let en = texts(&scene, Lang::En);
    let fr = texts(&scene, Lang::Fr);
    println!("EN : {en:?}\nFR : {fr:?}");
    assert_eq!(
        en,
        [
            "Unbound moon: Europa is no longer held by Jupiter (count: 1, last on 2000-01-01 12:16:40 UTC)"
        ]
    );
    assert_eq!(
        fr,
        [
            "Lune non liée : Europe n'est plus retenue par Jupiter (nombre : 1, dernière le 2000-01-01 12:16:40 UTC)"
        ]
    );
    let view = scene.view(None, None, true);
    let row = &rows(&view, &[], &catalog(Lang::En))[0];
    assert_eq!(
        row.severity,
        NoticeSeverity::Warning,
        "reste jusqu'à fermeture"
    );
}

#[test]
fn the_three_other_motifs_give_no_notice_but_a_translated_journal_line() {
    let mut scene = Scene::reference();
    let (europa, jupiter) = (id_of(&scene, "Europa"), id_of(&scene, "Jupiter"));
    let cases = [
        (
            "intrusion",
            None,
            "massive body too close to the moon system",
        ),
        ("planet-removed", None, "planet removed"),
        ("last-moon-removed", Some(europa), "last moon removed"),
    ];
    let log: Vec<_> = cases
        .iter()
        .zip(1..)
        .map(|((motif, member, _), n)| dissolve(n, T_FIRST + n as f64, jupiter, motif, *member))
        .collect();
    scene.events.log = EventLog::from_envelopes(log).expect("journal");
    scene.t_tdb_s = T_SECOND;
    assert!(texts(&scene, Lang::En).is_empty());
    assert!(texts(&scene, Lang::Fr).is_empty());

    let view = scene.view(None, None, true);
    for lang in [Lang::En, Lang::Fr] {
        let c = catalog(lang);
        let index = JournalIndex::default().refreshed(&view, &c);
        let lines: Vec<_> = index
            .entries()
            .iter()
            .map(|e| match e {
                Entry::Single(row) => row_text(row, &view, &c),
                Entry::Group(_) => panic!("pas de groupe"),
            })
            .collect();
        assert_eq!(lines.len(), 3);
        for (line, (motif, _, en_part)) in lines.iter().zip(&cases) {
            assert!(!line.kind.contains("dissolve-subsystem"), "{}", line.kind);
            assert!(!line.object.contains(motif), "motif brut : {}", line.object);
            assert!(!line.object.contains('⟦') && !line.kind.contains('⟦'));
            if lang == Lang::En {
                assert!(line.object.contains(en_part), "{}", line.object);
                assert!(line.object.starts_with("Jupiter"), "{}", line.object);
            }
        }
        println!(
            "{lang:?} : {:?}",
            lines
                .iter()
                .map(|l| (&l.kind, &l.object))
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn a_hill_exit_is_announced_like_an_unbound_moon() {
    let scene = Scene::reference();
    let (europa, jupiter) = (id_of(&scene, "Europa"), id_of(&scene, "Jupiter"));
    let scene = scene_with(
        vec![dissolve(1, T_FIRST, jupiter, "hill-exit", Some(europa))],
        T_FIRST,
    );
    assert_eq!(
        texts(&scene, Lang::En),
        [
            "Unbound moon: Europa is no longer held by Jupiter (count: 1, last on 2000-01-01 12:16:40 UTC)"
        ]
    );
}

#[test]
fn a_moon_notice_has_its_own_journal_kind() {
    let scene = Scene::reference();
    let (moon, earth) = (id_of(&scene, "Moon"), id_of(&scene, "Earth"));
    let notice = envelope(
        1,
        T_FIRST,
        "dissolve-subsystem",
        json!({"system": earth, "motif": "unbound", "member": moon, "notice": true}),
    );
    let folded = dissolve(2, T_FIRST + 1.0, earth, "unbound", Some(moon));
    let scene = scene_with(vec![notice, folded], T_SECOND);
    let view = scene.view(None, None, true);
    for (lang, expected) in [
        (Lang::En, ["Moon set free", "Moon system folded"]),
        (Lang::Fr, ["Lune libérée", "Système de lunes replié"]),
    ] {
        let c = catalog(lang);
        let index = JournalIndex::default().refreshed(&view, &c);
        let kinds: Vec<_> = index
            .entries()
            .iter()
            .map(|e| match e {
                Entry::Single(row) => row_text(row, &view, &c).kind,
                Entry::Group(_) => panic!("pas de groupe"),
            })
            .collect();
        assert_eq!(kinds, expected, "{lang:?}");
    }
}

#[test]
fn a_collision_is_announced_for_the_moon_with_or_without_a_dissolution() {
    let scene = Scene::reference();
    let (moon, earth) = (id_of(&scene, "Moon"), id_of(&scene, "Earth"));
    let (europa, jupiter) = (id_of(&scene, "Europa"), id_of(&scene, "Jupiter"));
    let (mars, meteor) = (id_of(&scene, "Mars"), id_of(&scene, "Ceres"));
    let envelopes = vec![
        // Lune percutée par un corps (la Lune terrestre est la cible).
        impact(1, T_FIRST, moon, meteor),
        // Lune tirée sur sa planète : Europe est le projectile, absorbée par Jupiter ; la dissolution suit.
        impact(2, T_FIRST + 10.0, jupiter, europa),
        dissolve(3, T_FIRST + 10.0, jupiter, "unbound", Some(europa)),
        // Corps sans lune : aucune notification.
        impact(4, T_FIRST + 20.0, mars, meteor),
        impact(5, T_FIRST + 30.0, earth, meteor),
    ];
    let mut scene = scene_with(envelopes, T_SECOND);
    // Comme le monde : le projectile absorbé (Europe) est retiré de la table, la Lune percutée puis retirée aussi.
    for gone in [europa, moon] {
        scene.objects = scene.objects.without(ObjectId(gone)).expect("retrait");
    }
    let en = texts(&scene, Lang::En);
    let fr = texts(&scene, Lang::Fr);
    println!("EN : {en:?}\nFR : {fr:?}");
    assert_eq!(en.len(), 3, "{en:?}");
    assert!(
        en.iter()
            .any(|t| t == "Moon collision: Moon (count: 1, last on 2000-01-01 12:16:40 UTC)")
    );
    assert!(
        en.iter()
            .any(|t| t == "Moon collision: Europa (count: 1, last on 2000-01-01 12:16:50 UTC)")
    );
    assert!(en.iter().any(|t| t.starts_with("Unbound moon: Europa")));
    assert!(
        fr.iter().any(|t| t
            == "Collision d'une lune : Lune (nombre : 1, dernière le 2000-01-01 12:16:40 UTC)")
    );
    assert!(
        fr.iter().any(|t| t
            == "Collision d'une lune : Europe (nombre : 1, dernière le 2000-01-01 12:16:50 UTC)")
    );
    assert!(!en.iter().any(|t| t.contains('#')), "nom brut : {en:?}");
    // Sans dissolution : l'impact de la Lune seul.
    scene.events.log =
        EventLog::from_envelopes(vec![impact(1, T_FIRST, moon, meteor)]).expect("journal");
    assert_eq!(texts(&scene, Lang::En).len(), 1);
}

#[test]
fn repeated_cases_make_one_line_per_moon_and_type() {
    let scene = Scene::reference();
    let (moon, europa, jupiter) = (
        id_of(&scene, "Moon"),
        id_of(&scene, "Europa"),
        id_of(&scene, "Jupiter"),
    );
    let ceres = id_of(&scene, "Ceres");
    // La physique dissout le système au premier franchissement : ces répétitions sont des événements construits.
    let envelopes = vec![
        dissolve(1, 1_000.0, jupiter, "unbound", Some(europa)),
        impact(2, 1_500.0, moon, ceres),
        dissolve(3, 2_000.0, jupiter, "unbound", Some(europa)),
        impact(4, 2_500.0, ceres, moon),
        dissolve(5, 3_000.0, jupiter, "unbound", Some(europa)),
        impact(6, 9_000.0, moon, ceres),
    ];
    let mut scene = scene_with(envelopes, 3_500.0);
    let en = texts(&scene, Lang::En);
    println!("EN : {en:?}");
    assert_eq!(en.len(), 2, "une ligne par lune et par type : {en:?}");
    assert!(en.contains(
        &"Unbound moon: Europa is no longer held by Jupiter (count: 3, last on 2000-01-01 12:50:00 UTC)".to_owned()
    ));
    assert!(
        en.contains(&"Moon collision: Moon (count: 2, last on 2000-01-01 12:41:40 UTC)".to_owned())
    );
    let fr = texts(&scene, Lang::Fr);
    assert!(fr.contains(
        &"Lune non liée : Europe n'est plus retenue par Jupiter (nombre : 3, dernière le 2000-01-01 12:50:00 UTC)".to_owned()
    ));
    assert!(fr.contains(
        &"Collision d'une lune : Lune (nombre : 2, dernière le 2000-01-01 12:41:40 UTC)".to_owned()
    ));
    // Le troisième impact (date future) attend la date affichée.
    scene.t_tdb_s = 9_000.0;
    assert!(
        texts(&scene, Lang::En)
            .iter()
            .any(|t| t.contains("count: 3, last on 2000-01-01 14:30:00"))
    );
}

#[test]
fn a_rewind_a_cancellation_or_a_skip_removes_what_no_longer_happens() {
    let scene = Scene::reference();
    let (moon, europa, jupiter, ceres) = (
        id_of(&scene, "Moon"),
        id_of(&scene, "Europa"),
        id_of(&scene, "Jupiter"),
        id_of(&scene, "Ceres"),
    );
    let log = vec![
        dissolve(1, 1_000.0, jupiter, "unbound", Some(europa)),
        impact(2, 2_000.0, moon, ceres),
    ];
    let mut scene = scene_with(log.clone(), 2_500.0);
    assert_eq!(texts(&scene, Lang::En).len(), 2);
    // Retour arrière entre les deux événements.
    scene.t_tdb_s = 1_500.0;
    assert_eq!(texts(&scene, Lang::En).len(), 1);
    // Annulation de la cause : la simulation retire ses conséquences du journal.
    scene.t_tdb_s = 2_500.0;
    scene.events.log = EventLog::from_envelopes(Vec::new()).expect("journal vide");
    assert!(texts(&scene, Lang::En).is_empty());
    // Impact ignoré par l'hôte : pas une collision qui a eu lieu.
    scene.events.log = EventLog::from_envelopes(log).expect("journal");
    scene.events.statuses.skipped.insert(
        EventId(2),
        SkipView {
            key: pandora_model::MessageKey::from_static("world-event-skipped"),
            args: Vec::new(),
        },
    );
    assert_eq!(texts(&scene, Lang::En).len(), 1);
    // Un événement de l'utilisateur de même forme n'est pas une conséquence de la simulation.
    let mut by_user = impact(7, 1_000.0, moon, ceres);
    by_user.origin = EventOrigin::User;
    scene.events.statuses.skipped.clear();
    scene.events.log = EventLog::from_envelopes(vec![by_user]).expect("journal");
    assert!(texts(&scene, Lang::En).is_empty());
}

#[test]
fn a_closed_line_stays_closed_until_a_new_case() {
    let scene = Scene::reference();
    let (europa, jupiter) = (id_of(&scene, "Europa"), id_of(&scene, "Jupiter"));
    let mut scene = scene_with(
        vec![dissolve(1, 1_000.0, jupiter, "unbound", Some(europa))],
        2_000.0,
    );
    let c = catalog(Lang::En);
    let view = scene.view(None, None, true);
    let first = rows(&view, &[], &c);
    assert_eq!(first.len(), 1);
    let closed = first[0].members.clone();
    assert!(rows(&view, &closed, &c).is_empty(), "fermée");
    // L'élagage garde la fermeture tant que la ligne existe.
    let index = EventIndex::of(view.event_log);
    let known = derived_notices(&view, &index);
    assert_eq!(prune(&closed, &known), closed);
    // Un second cas : la ligne revient (nombre 2) ; l'ancienne fermeture est élaguée.
    scene.events.log = EventLog::from_envelopes(vec![
        dissolve(1, 1_000.0, jupiter, "unbound", Some(europa)),
        dissolve(2, 1_500.0, jupiter, "unbound", Some(europa)),
    ])
    .expect("journal");
    let view = scene.view(None, None, true);
    let again = rows(&view, &closed, &c);
    assert_eq!(again.len(), 1);
    assert!(again[0].text.contains("count: 2"), "{}", again[0].text);
    let known = derived_notices(&view, &EventIndex::of(view.event_log));
    assert!(prune(&closed, &known).is_empty());
}

#[test]
fn the_same_case_under_another_event_id_stays_closed() {
    let scene = Scene::reference();
    let (europa, jupiter) = (id_of(&scene, "Europa"), id_of(&scene, "Jupiter"));
    let mut scene = scene_with(
        vec![dissolve(1, 1_000.0, jupiter, "unbound", Some(europa))],
        2_000.0,
    );
    let c = catalog(Lang::En);
    let closed = rows(&scene.view(None, None, true), &[], &c)[0]
        .members
        .clone();
    // Un rejeu redétecte le même cas sous un autre identifiant.
    scene.events.log =
        EventLog::from_envelopes(vec![dissolve(9, 1_000.0, jupiter, "unbound", Some(europa))])
            .expect("journal");
    let view = scene.view(None, None, true);
    assert!(rows(&view, &closed, &c).is_empty(), "toujours fermée");
    let known = derived_notices(&view, &EventIndex::of(view.event_log));
    assert_eq!(prune(&closed, &known), closed);
}

fn host_warning(n: usize) -> pandora_ui::HostNoticeView {
    pandora_ui::HostNoticeView {
        key: MessageKey::from_static("world-event-rejected"),
        args: vec![("n".to_owned(), n.to_string())],
        severity: NoticeSeverity::Error,
        report: None,
        event: None,
    }
}

#[test]
fn moon_lines_sit_below_the_host_notices_and_survive_the_cap() {
    let scene = Scene::reference();
    let (europa, jupiter, moon, ceres) = (
        id_of(&scene, "Europa"),
        id_of(&scene, "Jupiter"),
        id_of(&scene, "Moon"),
        id_of(&scene, "Ceres"),
    );
    let scene = scene_with(
        vec![
            dissolve(1, 1_000.0, jupiter, "unbound", Some(europa)),
            impact(2, 2_000.0, moon, ceres),
        ],
        3_000.0,
    );
    let c = catalog(Lang::En);
    let notices = [host_warning(1)];
    let mut view = scene.view(None, None, true);
    view.notices = &notices;
    let out = rows(&view, &[], &c);
    assert_eq!(out.len(), 3);
    assert_eq!(
        out[0].notice, notices[0],
        "l'erreur de l'hôte reste en haut"
    );
    assert!(
        out[1].text.starts_with("Moon collision"),
        "plus récente d'abord : {}",
        out[1].text
    );
    assert!(out[2].text.starts_with("Unbound moon"));
    // Le plafond ne masque pas les lunes : 64 notices de l'hôte, deux lignes de lunes.
    let many: Vec<_> = (0..64).map(host_warning).collect();
    view.notices = &many;
    let out = rows(&view, &[], &c);
    assert_eq!(out.len(), 64);
    assert!(out.iter().any(|r| r.text.starts_with("Moon collision")));
    assert!(out.iter().any(|r| r.text.starts_with("Unbound moon")));
}
