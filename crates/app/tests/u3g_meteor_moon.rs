//! U3g (plan U3 § 4, « U3g. Mesures et clôture ») : `u3g_meteor_on_the_moon_from_the_form_to_the_report`. C'est le
//! chemin d'EF-30, à l'action de lancement près, sur un hôte réel (14 corps et l'échantillon de masses-tests) :
//! 1. le formulaire de tir visé sur la Lune, avec les défauts d'EF-30, est soumis en pause (D76 : un tir visé « maintenant »
//!    est refusé quand le temps défile) ;
//! 2. le temps passe à 30 j/s ;
//! 3. le test attend la notice de rapport de l'impact, puis met le rapport en modèle par `ui`, en anglais et en français.
//!
//! Critère : énergie, cratère, régime et mentions « estimé, non simulé » présents, aucune clé sans texte.
//!
//! Ce test mesure du temps réel : isolé dans `.config/nextest.toml` (profil par défaut, seul).

mod support;

use std::path::Path;
use std::time::{Duration, Instant};

use pandora_app::dispatch::{DispatchState, TimeContext, dispatch};
use pandora_events::Report;
use pandora_i18n::keys::{events, impact};
use pandora_i18n::{Catalog, Lang};
use pandora_model::{EventId, ModelId, Provenance};
use pandora_ui::format::badge;
use pandora_ui::panels::event_form::spawn::{self, SpawnState};
use pandora_ui::panels::event_form::when::PauseInfo;
use pandora_ui::panels::impact_report::model;
use pandora_ui::{UiCommand, UiView};
use pandora_world::{HostHandle, HostNotice};
use support::{Fixture, MOON, Scene};

const TIMEOUT: Duration = Duration::from_secs(120);
const WARP_30_DAYS_PER_S: f64 = 30.0 * 86_400.0;

const REGIMES: [&str; 7] = [
    impact::IMPACT_REGIME_PERFECT_MERGE,
    impact::IMPACT_REGIME_PARTIAL_ACCRETION,
    impact::IMPACT_REGIME_CRATERING,
    impact::IMPACT_REGIME_HIT_AND_RUN,
    impact::IMPACT_REGIME_EROSION,
    impact::IMPACT_REGIME_SUPER_CATASTROPHIC,
    impact::IMPACT_REGIME_GASEOUS_OUT_OF_DOMAIN,
];

fn until(what: &str, mut condition: impl FnMut() -> bool) {
    let begun = Instant::now();
    while begun.elapsed() < TIMEOUT {
        if condition() {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("condition jamais atteinte : {what}");
}

/// Route une commande d'interface comme `ProductSource::apply_commands`.
fn route(host: &HostHandle, command: UiCommand) {
    let time = TimeContext {
        present_tdb_s: host.present_tdb_s().0,
        earliest_tdb_s: host.earliest_tdb_s(),
    };
    let done = dispatch(&DispatchState::default(), command, Path::new("user"), &time);
    assert!(done.notices.is_empty(), "refus local : {:?}", done.notices);
    for order in done.host {
        host.send(order).expect("ordre à l'hôte");
    }
}

/// Pause comme l'utilisateur la met en cours de route (voir `u3_host_events.rs`).
fn pause(host: &HostHandle) {
    until("le monde calcule en avance", || {
        host.time_tdb_s() > host.present_tdb_s().0 + 0.05
    });
    route(host, UiCommand::Pause(true));
    until("horloge en pause", || host.clock().is_paused());
}

fn assert_rendered(report: &Report, scene: &Scene<'_>, event: EventId, lang: Lang) {
    let catalog = Catalog::new(lang).expect("catalogue").with_lang(lang);
    let view: UiView<'_> = scene.view(None);
    let modelled = model(event, report, &view, &catalog);
    let what = format!("{lang:?}");
    assert_eq!(modelled.rows.len(), report.items.len(), "{what}");
    assert_eq!(modelled.warnings.len(), report.warnings.len(), "{what}");
    let has_row = |key: &str| {
        let label = catalog.tr(key, &[]);
        modelled.rows.iter().any(|r| r.label == label)
    };
    let has_warning = |key: &str| {
        let text = catalog.tr(key, &[]);
        modelled.warnings.contains(&text)
    };
    assert!(has_row(impact::IMPACT_ENERGY), "{what} : énergie");
    assert!(
        has_row(impact::IMPACT_ENERGY_TNT),
        "{what} : équivalent TNT"
    );
    assert!(has_row(impact::CRATER_FINAL_DIAMETER), "{what} : cratère");
    assert!(
        REGIMES.iter().any(|key| has_warning(key)),
        "{what} : régime ; avertissements {:?}",
        modelled.warnings
    );
    assert!(
        has_warning(impact::IMPACT_REGIME_ESTIMATED_NOT_SIMULATED),
        "{what} : « estimé, non simulé »"
    );
    assert!(has_warning(impact::IMPACT_ESTIMATE), "{what} : estimation");
    let estimated = catalog.tr(
        badge(&Provenance::Estimated {
            model: ModelId("any".to_owned()),
        }),
        &[],
    );
    assert!(
        modelled.rows.iter().any(|r| r.badge == estimated),
        "{what} : au moins une ligne « estimation »"
    );
    let mut texts = vec![modelled.title.clone(), modelled.heading.clone()];
    texts.extend(modelled.warnings.iter().cloned());
    for row in &modelled.rows {
        assert!(!row.badge.is_empty(), "{what} : ligne sans badge {row:?}");
        texts.extend([
            row.label.clone(),
            row.value.clone(),
            row.badge.clone(),
            row.detail.clone(),
        ]);
    }
    for text in texts {
        assert!(!text.contains('⟦'), "{what} : clé sans texte dans {text:?}");
        assert!(!text.is_empty(), "{what} : texte vide");
    }
}

#[test]
fn u3g_meteor_on_the_moon_from_the_form_to_the_report() {
    let fx = Fixture::load();
    let host = fx.host(true);
    pause(&host);
    let catalog = Catalog::new(Lang::En).expect("catalogue");

    // 1. Le formulaire de tir visé, défauts d'EF-30, soumis en pause.
    let (t, _) = host.present_tdb_s();
    let mut scene = Scene::new(&fx, host.objects(), host.regions(), t);
    scene.paused = host.clock().is_paused();
    let view = scene.view(Some(MOON));
    let state = SpawnState::aimed_at(&view, MOON).with_default_name(&catalog);
    let not_running = PauseInfo {
        running: false,
        paused_by_form: false,
    };
    let commands = spawn::commands(&state, &view, not_running).expect("tir visé accepté en pause");
    assert!(
        matches!(commands.as_slice(), [UiCommand::SubmitNow { .. }]),
        "{commands:?}"
    );
    host.notices();
    for command in commands {
        route(&host, command);
    }
    let mut seen = Vec::new();
    until("événement appliqué", || {
        for notice in host.notices() {
            match notice {
                HostNotice::EventApplied(_) => return true,
                other => seen.push(other),
            }
        }
        false
    });
    assert!(
        seen.iter().all(|n| !matches!(
            n,
            HostNotice::Rejected { .. } | HostNotice::EventSkipped { .. }
        )),
        "refus de l'hôte : {seen:?}"
    );

    // 2. Le temps passe à 30 j/s.
    route(&host, UiCommand::SetWarp(WARP_30_DAYS_PER_S));
    route(&host, UiCommand::Pause(false));

    // 3. Le rapport de l'impact.
    let mut found: Option<(EventId, Report)> = None;
    until("notice du rapport d'impact", || {
        for notice in host.notices() {
            match notice {
                HostNotice::Report(id, report) if report.title.0 == events::REPORT_IMPACT => {
                    found = Some((id, report));
                }
                HostNotice::Rejected { .. } | HostNotice::Fatal { .. } => {
                    panic!("notice d'échec : {notice:?}")
                }
                _ => {}
            }
        }
        found.is_some()
    });
    let (event, report) = found.expect("rapport d'impact");
    route(&host, UiCommand::Pause(true));
    until("horloge en pause", || host.clock().is_paused());
    let (t, _) = host.present_tdb_s();
    let scene = Scene::new(&fx, host.objects(), host.regions(), t);
    for lang in [Lang::En, Lang::Fr] {
        assert_rendered(&report, &scene, event, lang);
    }
    host.stop().expect("arrêt");
}
