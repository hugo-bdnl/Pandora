//! U4e (plan U4 § 4, tests e5 et e6) : la démonstration EF-30 jouée sans intervention sur un hôte réel.
//!
//! Le test fait le travail de l'application, sans fenêtre : la partie de démonstration est chargée par l'hôte
//! (`LoadGame`), l'interface (`Ui::frame`, directeur compris) tourne à 60 Hz simulés, ses commandes sont routées par
//! `dispatch` comme `ProductSource::apply_commands`, les notices de l'hôte deviennent celles du bandeau et le journal
//! est relu par `EventsCache`. La caméra « arrive » 2 s après l'ordre de vol. Aucune commande n'est émise par le
//! test : tout vient du directeur et de la pause à l'impact de l'interface.
//!
//! Critère : `GameLoaded`, puis le tir, puis `EventApplied`, puis la pause au plus quelques images après l'impact, puis le
//! rapport (traduit), puis la masse de la Lune `Modified` ; en 60 s murales au plus.
//!
//! e5 génère la partie sur le jeu de masses-tests que l'hôte de test charge ; e6 (`#[ignore]`) joue le fichier livré
//! (`data/saves/demo-meteor-moon.pandora-save`, produit par `pandora-sim-cli game demo`).
//!
//! Ce test mesure du temps réel : isolé dans `.config/nextest.toml` (profil par défaut, seul).

mod support;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui_winit::egui;
use pandora_app::dispatch::{DispatchState, TimeContext, dispatch};
use pandora_app::product_events::{EventsCache, tdb_of_text};
use pandora_app::product_file::{
    DEMO_GAME_PATH, file_notice_views, replaces_world, scenario_config,
};
use pandora_app::product_ui::utc_of;
use pandora_events::Report;
use pandora_i18n::keys::{events, impact, ui as ui_keys};
use pandora_i18n::{Catalog, Lang};
use pandora_model::{EventId, MessageKey, Provenance, Selection};
use pandora_navigation::CameraModeRequest;
use pandora_scenario::Settings;
use pandora_sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2;
use pandora_ui::panels::impact_report::model;
use pandora_ui::{HostNoticeView, NoticeSeverity, ScaleMode, Ui, UiCommand, UiView};
use pandora_world::{GameMeta, HostCommand, HostHandle, HostNotice};
use support::{Fixture, MOON, T0_TDB_S};

const WALL_BUDGET: Duration = Duration::from_secs(60);
const LOAD_TIMEOUT: Duration = Duration::from_secs(120);
const DAY_S: f64 = 86_400.0;
/// `DEMO_DATE` : l'impact du scénario de démonstration (T0 + 20 j) moins 6 h.
const DEMO_DATE_TDB_S: f64 = T0_TDB_S + 20.0 * DAY_S - 6.0 * 3_600.0;
const FRAME_S: f64 = 1.0 / 60.0;
const ARRIVAL_AFTER_FRAMES: usize = 120;
/// Images de présentation entre l'impact et la pause admises : l'ordre part à l'image suivante, l'hôte le prend au
/// suivant, et une image murale peut durer plus que 1/60 s.
const PAUSE_SLACK_S: f64 = 6.0;

const REGIMES: [&str; 7] = [
    impact::IMPACT_REGIME_PERFECT_MERGE,
    impact::IMPACT_REGIME_PARTIAL_ACCRETION,
    impact::IMPACT_REGIME_CRATERING,
    impact::IMPACT_REGIME_HIT_AND_RUN,
    impact::IMPACT_REGIME_EROSION,
    impact::IMPACT_REGIME_SUPER_CATASTROPHIC,
    impact::IMPACT_REGIME_GASEOUS_OUT_OF_DOMAIN,
];

/// Partie de démonstration sur le jeu de masses-tests que l'hôte de test charge, dans un dossier temporaire.
fn generate_game(fx: &Fixture) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pandora-u4e-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dossier");
    let mut world = fx.world(true);
    world
        .advance_to(DEMO_DATE_TDB_S)
        .expect("avance à DEMO_DATE");
    let meta = GameMeta {
        app_version: "test".to_owned(),
        build_id: String::new(),
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 3_600.0,
            paused: true,
        },
        view: None,
    };
    let file = world.to_game(&meta).expect("partie");
    let path = dir.join("demo-meteor-moon.pandora-save");
    pandora_scenario::save::write_save(&path, &file).expect("écriture");
    path
}

/// Conversion d'une notice de l'hôte en notice du bandeau, comme `product::notice_view` (privée).
fn notice_view(notice: &HostNotice) -> Option<HostNoticeView> {
    let (key, args, severity, report, event) = match notice.clone() {
        HostNotice::Rejected { key, args } => (key, args, NoticeSeverity::Warning, None, None),
        HostNotice::EventSkipped { event, key, args } => {
            (key, args, NoticeSeverity::Warning, None, Some(event))
        }
        HostNotice::Fatal { key, args } => (key, args, NoticeSeverity::Error, None, None),
        HostNotice::Notice { key, args } => (key, args, NoticeSeverity::Info, None, None),
        HostNotice::Report(id, report) => (
            report.title.clone(),
            Vec::new(),
            NoticeSeverity::Info,
            Some(report),
            Some(id),
        ),
        HostNotice::EventApplied(id) => (
            MessageKey::from_static(ui_keys::NOTICE_EVENT_APPLIED),
            vec![("event".to_owned(), id.0.to_string())],
            NoticeSeverity::Info,
            None,
            Some(id),
        ),
        _ => return None,
    };
    Some(HostNoticeView {
        key,
        args,
        severity,
        report,
        event,
    })
}

fn wait_until(what: &str, mut condition: impl FnMut() -> bool) {
    let begun = Instant::now();
    while begun.elapsed() < LOAD_TIMEOUT {
        if condition() {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("condition jamais atteinte : {what}");
}

/// Ce que le test relève de la démonstration.
struct Played {
    /// Commandes émises par `Ui::frame`, avec l'image.
    commands: Vec<(usize, UiCommand)>,
    /// Notices de l'hôte, dans l'ordre, avec l'image.
    notices: Vec<(usize, HostNotice)>,
    /// Date présentée quand le temps s'est arrêté après l'impact, et date d'impact du tir.
    paused_at_tdb_s: f64,
    impact_tdb_s: f64,
    wall: Duration,
}

fn frame_of<T>(items: &[(usize, T)], pick: impl Fn(&T) -> bool) -> usize {
    items
        .iter()
        .find(|(_, item)| pick(item))
        .map(|(frame, _)| *frame)
        .expect("étape manquante de la démonstration")
}

/// Joue la démonstration de `game` jusqu'à la fin du directeur.
fn play(fx: &Fixture, host: &HostHandle, game: &Path) -> Played {
    host.set_scenario_config(scenario_config());
    host.send(HostCommand::Pause(true)).expect("pause");
    let catalog = Catalog::new(Lang::Fr).expect("catalogue");
    let mut interface = Ui::new(catalog.clone());
    let ctx = egui::Context::default();
    let mut events_cache = EventsCache::ready(&fx.data);
    let mut notices: Vec<HostNoticeView> = Vec::new();
    let mut played = Played {
        commands: Vec::new(),
        notices: Vec::new(),
        paused_at_tdb_s: f64::NAN,
        impact_tdb_s: f64::NAN,
        wall: Duration::ZERO,
    };
    let mut selected: Option<Selection> = None;
    let mut flew_at: Option<usize> = None;
    let started = Instant::now();

    // Le clic sur « Démo » : l'interface démarre le directeur, `app` charge la partie. Comme dans le produit, le
    // directeur voit une image avant le chargement (il y retient les notices déjà présentes) : l'ordre de chargement
    // part à la fin de l'image 0. Un chargement lancé avant l'image 0 pouvait finir avant elle (clone propre,
    // disque chaud) et sa notice `GameLoaded` être prise pour une notice antérieure : le directeur restait en attente.
    interface.play_demo();

    for frame in 0.. {
        assert!(
            started.elapsed() < WALL_BUDGET,
            "démonstration trop longue (image {frame}, {:?})",
            played.commands
        );
        std::thread::sleep(Duration::from_secs_f64(FRAME_S));
        // Notices de l'hôte et journal.
        let incoming = host.notices();
        events_cache = events_cache.refreshed(host, &fx.data, &incoming);
        for notice in incoming {
            let files = file_notice_views(&notice, Some("demo-meteor-moon.pandora-save"));
            if replaces_world(&notice) {
                interface.clear_impact_watches();
                selected = None;
            }
            notices.extend(files.into_iter().chain(notice_view(&notice)));
            let excess = notices.len().saturating_sub(64);
            notices.drain(..excess);
            played.notices.push((frame, notice));
        }
        // Vue, comme `ProductSource::run_ui`.
        let objects = host.objects();
        let regions = host.regions();
        let clock = host.clock();
        let (t_tdb_s, clamped) = host.present_tdb_s();
        let moon_reached = flew_at
            .is_some_and(|at| frame == at + ARRIVAL_AFTER_FRAMES)
            .then_some(MOON);
        let mut commands = Vec::new();
        let raw = egui::RawInput {
            time: Some(frame as f64 * FRAME_S),
            predicted_dt: FRAME_S as f32,
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1920.0, 1080.0),
            )),
            ..egui::RawInput::default()
        };
        let mut output = ctx.run_ui(raw, |ui| {
            let view = UiView {
                objects: &objects,
                regions: &regions,
                sources: &fx.data.sources,
                categories: &fx.registries.categories,
                t_tdb_s,
                warp_s_per_s: clock.warp_s_per_s(),
                paused: clock.is_paused(),
                scale_mode: ScaleMode::Real,
                camera_mode: CameraModeRequest::Orbit,
                selected,
                selected_state: None,
                selected_star: None,
                notices: &notices,
                credits_markdown: "",
                earliest_tdb_s: host.earliest_tdb_s(),
                clamped,
                range_end: false,
                replay_fraction: None,
                selected_state_exact: true,
                utc_of,
                g_m3_per_kg_s2: GRAVITATIONAL_CONSTANT_M3_PER_KG_S2,
                planet_masses: &fx.planet_masses,
                moon_names: &fx.moon_names,
                body_names: &fx.body_names,
                event_log: &events_cache.log,
                event_statuses: &events_cache.statuses,
                event_limits: &events_cache.limits,
                spawn_presets: &events_cache.presets,
                tdb_of_text,
                file: pandora_ui::FileView::default(),
                camera_arrived: moon_reached,
                marker_anchors: &[],
                map_coverages: &fx.map_coverages,
                unmapped_anchors: &[],
            };
            commands = interface.frame(ui.ctx(), &view);
        });
        output.textures_delta.clear();
        // Routage, comme `ProductSource::apply_commands`.
        let time = TimeContext {
            present_tdb_s: t_tdb_s,
            earliest_tdb_s: host.earliest_tdb_s(),
        };
        for command in commands {
            match &command {
                UiCommand::Select(s) => selected = *s,
                UiCommand::FlyTo(_) => flew_at = Some(frame),
                UiCommand::SubmitNow { payload, .. } => {
                    played.impact_tdb_s = payload["trajectory"]["impact_epoch_tdb_s"]
                        .as_f64()
                        .expect("date d'impact du tir");
                }
                _ => {}
            }
            let done = dispatch(
                &DispatchState::default(),
                command.clone(),
                Path::new("user"),
                &time,
            );
            assert!(done.notices.is_empty(), "refus local : {:?}", done.notices);
            for order in done.host {
                host.send(order).expect("ordre à l'hôte");
            }
            played.commands.push((frame, command));
        }
        if frame == 0 {
            host.send(HostCommand::LoadGame(game.to_path_buf()))
                .expect("chargement");
        }
        if !interface.demo_running() {
            // L'arrêt de l'horloge à l'impact est celui de l'hôte : relu après les dernières commandes.
            wait_until("horloge en pause", || host.clock().is_paused());
            played.paused_at_tdb_s = host.present_tdb_s().0;
            break;
        }
    }
    played.wall = started.elapsed();
    played
}

fn assert_rendered(report: &Report, fx: &Fixture, host: &HostHandle, event: EventId, lang: Lang) {
    let catalog = Catalog::new(lang).expect("catalogue").with_lang(lang);
    let scene = support::Scene::new(fx, host.objects(), host.regions(), host.present_tdb_s().0);
    let view = scene.view(None);
    let modelled = model(event, report, &view, &catalog);
    let what = format!("{lang:?}");
    assert_eq!(modelled.rows.len(), report.items.len(), "{what}");
    let has_row = |key: &str| {
        let label = catalog.tr(key, &[]);
        modelled.rows.iter().any(|r| r.label == label)
    };
    assert!(has_row(impact::IMPACT_ENERGY), "{what} : énergie");
    assert!(has_row(impact::IMPACT_ENERGY_TNT), "{what} : TNT");
    assert!(has_row(impact::CRATER_FINAL_DIAMETER), "{what} : cratère");
    let has_warning = |key: &str| modelled.warnings.contains(&catalog.tr(key, &[]));
    assert!(REGIMES.iter().any(|k| has_warning(k)), "{what} : régime");
    assert!(
        has_warning(impact::IMPACT_REGIME_ESTIMATED_NOT_SIMULATED),
        "{what} : « estimé, non simulé »"
    );
    let mut texts = vec![modelled.title.clone(), modelled.heading.clone()];
    texts.extend(modelled.warnings.iter().cloned());
    for row in &modelled.rows {
        texts.extend([row.label.clone(), row.value.clone(), row.badge.clone()]);
    }
    for text in texts {
        assert!(!text.contains('⟦') && !text.is_empty(), "{what} : {text:?}");
    }
}

fn check(fx: &Fixture, host: &HostHandle, played: &Played) {
    // Rien d'autre que les commandes du directeur, la pause à l'impact et la sélection périmée de l'interface.
    let mut kinds: Vec<&UiCommand> = played.commands.iter().map(|(_, c)| c).collect();
    // `Select(None)` de la sélection périmée : émis seulement si l'hôte a déjà publié la disparition du météore à
    // l'image de la pause (course entre le fil de simulation et l'image, selon la machine). Facultatif ; la Lune est
    // sélectionnée juste après dans les deux cas.
    if let Some(pause) = kinds
        .iter()
        .position(|c| matches!(c, UiCommand::Pause(true)))
        && pause > 0
        && matches!(kinds[pause - 1], UiCommand::Select(None))
    {
        kinds.remove(pause - 1);
    }
    let [
        UiCommand::Select(None),
        UiCommand::FlyTo(fly),
        UiCommand::SubmitNow { kind, .. },
        UiCommand::SetWarp(cruise),
        UiCommand::Pause(false),
        UiCommand::Select(Some(Selection::Object(created))),
        UiCommand::SetWarp(last),
        // À l'impact, l'interface met le temps en pause (et retire la sélection du météore disparu : retirée plus haut).
        UiCommand::Pause(true),
        UiCommand::Select(Some(Selection::Object(end))),
    ] = kinds.as_slice()
    else {
        panic!(
            "suite de commandes inattendue : {:?}",
            played
                .commands
                .iter()
                .map(|(f, c)| format!(
                    "{f}:{}",
                    format!("{c:?}").chars().take(40).collect::<String>()
                ))
                .collect::<Vec<_>>()
        );
    };
    assert_eq!((*fly, *end), (MOON, MOON));
    assert_ne!(*created, MOON, "le corps créé est sélectionné, pas la Lune");
    assert_eq!(kind, "spawn-body");
    assert_eq!((*cruise, *last), (3_600.0, 60.0));

    // Chronologie : chargée, vol, tir, appliqué, rapport.
    let loaded = frame_of(&played.notices, |n| matches!(n, HostNotice::GameLoaded(_)));
    let flew = frame_of(&played.commands, |c| matches!(c, UiCommand::FlyTo(_)));
    let shot = frame_of(&played.commands, |c| {
        matches!(c, UiCommand::SubmitNow { .. })
    });
    let applied = frame_of(&played.notices, |n| {
        matches!(n, HostNotice::EventApplied(_))
    });
    let (report_frame, event, report) = played
        .notices
        .iter()
        .find_map(|(frame, n)| match n {
            HostNotice::Report(id, r) if r.title.0 == events::REPORT_IMPACT => {
                Some((*frame, *id, r.clone()))
            }
            _ => None,
        })
        .expect("rapport d'impact");
    assert!(loaded <= flew, "chargée avant le vol");
    assert!(
        flew + ARRIVAL_AFTER_FRAMES <= shot,
        "le tir attend l'arrivée"
    );
    assert!(shot < applied, "appliqué après l'envoi");
    assert!(applied <= report_frame);
    assert!(
        !played
            .notices
            .iter()
            .any(|(_, n)| matches!(n, HostNotice::Rejected { .. } | HostNotice::Fatal { .. })),
        "refus de l'hôte : {:?}",
        played.notices
    );

    // Pause à l'impact : au plus quelques images après lui, jamais avant.
    let overshoot = played.paused_at_tdb_s - played.impact_tdb_s;
    assert!(
        (0.0..=PAUSE_SLACK_S).contains(&overshoot),
        "pause {overshoot} s après l'impact"
    );
    println!(
        "u4e : {:.1} s murales, pause {overshoot:.2} s après l'impact, tir à l'image {shot}",
        played.wall.as_secs_f64()
    );

    // Rapport traduit, puis la masse de la Lune « modifiée ».
    for lang in [Lang::Fr, Lang::En] {
        assert_rendered(&report, fx, host, event, lang);
    }
    wait_until("masse de la Lune modifiée", || {
        host.objects().get(MOON).is_some_and(|moon| {
            moon.properties
                .values()
                .any(|q| matches!(q.provenance, Provenance::Modified { .. }))
        })
    });
}

#[test]
fn u4_demo_plays_without_intervention() {
    let fx = Fixture::load();
    let game = generate_game(&fx);
    let host = fx.host(true);
    let played = play(&fx, &host, &game);
    check(&fx, &host, &played);
    host.stop().expect("arrêt");
    let _ = std::fs::remove_dir_all(game.parent().expect("dossier"));
}

#[test]
#[ignore = "partie de démonstration livrée (data/saves), générée par pandora-sim-cli game demo ; lancé en U4g"]
fn u4_demo_plays_on_the_full_set() {
    let fx = Fixture::load();
    let game = fx.root.dir().join(DEMO_GAME_PATH);
    assert!(
        game.is_file(),
        "partie de démonstration absente : {}",
        game.display()
    );
    let host = fx.host(true);
    let played = play(&fx, &host, &game);
    check(&fx, &host, &played);
    host.stop().expect("arrêt");
}
