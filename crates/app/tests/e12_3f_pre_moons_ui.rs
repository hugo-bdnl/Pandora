//! Lot 3f d'E1.2 (EF-46 (1), CA-140) : un fichier d'E1.1 ouvert dans le produit est refusé avec le message « fichier antérieur
//! aux lunes » (FR) et son équivalent EN, l'état courant de l'hôte intact (hachage D7, date, horloge, journal).
//!
//! Chemin réel, sans fenêtre : la boîte de fichier est injectée (`FileFlow`), l'ordre part à un hôte réel, la notice
//! `Rejected` de l'hôte devient une notice du bandeau comme `product::notice_view` (privée) le fait, et le bandeau de
//! l'interface (`pandora_ui::panels::notices::rows`) la traduit dans chaque langue. Fichiers de
//! `crates/world/tests/fixtures/e11/`, produits par le binaire d'E1.1 (voir `e12_1g_pre_moons_files.rs`).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `an_e11_game_is_refused_with_the_message_in_both_languages` | partie d'E1.1 et ancienne partie de démo : `save-pre-moons`, texte FR et EN du bandeau, état intact |
//! | `an_e11_scenario_is_refused_with_the_message_in_both_languages` | scénarios d'E1.1 (CA-23 et ancienne démo) : `scenario-pre-moons`, mêmes contrôles |

mod support;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use pandora_app::file_dialog::{DialogKind, FileKind, PendingDialog};
use pandora_app::product_file::{FileFlow, replaces_world, scenario_config};
use pandora_i18n::{Catalog, Lang};
use pandora_scenario::save::SaveError;
use pandora_ui::panels::notices::rows;
use pandora_ui::{HostNoticeView, NoticeSeverity};
use pandora_world::{HostCommand, HostHandle, HostNotice};
use support::{Fixture, Scene};

const TIMEOUT: Duration = Duration::from_secs(120);

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../world/tests/fixtures/e11")
        .join(name)
}

fn start(fx: &Fixture) -> HostHandle {
    let host = fx.host(true);
    host.set_scenario_config(scenario_config());
    host.send(HostCommand::Pause(true)).expect("pause");
    let begun = Instant::now();
    let mut last = f64::NAN;
    loop {
        assert!(begun.elapsed() < TIMEOUT, "l'hôte ne se stabilise pas");
        std::thread::sleep(Duration::from_millis(30));
        let time = host.time_tdb_s();
        if host.clock().is_paused() && time == last {
            return host;
        }
        last = time;
    }
}

/// Ce qu'un refus ne doit pas changer.
fn observed(host: &HostHandle) -> ([u8; 32], u64, bool, u64, usize) {
    (
        host.state_hash(),
        host.time_tdb_s().to_bits(),
        host.clock().is_paused(),
        host.clock().warp_s_per_s().to_bits(),
        host.event_log().len(),
    )
}

/// Première notice de fin de l'hôte (hors avancement et bruit de publication).
fn outcome(host: &HostHandle) -> HostNotice {
    let begun = Instant::now();
    loop {
        assert!(begun.elapsed() < TIMEOUT, "aucune notice");
        for n in host.notices() {
            let noise =
                matches!(&n, HostNotice::Notice { key, .. } if key.0 == "world-publish-failed");
            if !matches!(n, HostNotice::Progress { .. }) && !noise {
                return n;
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Le bandeau de l'interface pour une notice de refus, dans `lang` : lignes `(texte, sévérité, détail)`.
fn banner(
    fx: &Fixture,
    host: &HostHandle,
    refused: &HostNotice,
    lang: Lang,
) -> Vec<(String, NoticeSeverity, Option<String>)> {
    let HostNotice::Rejected { key, args } = refused else {
        panic!("attendu un refus, reçu {refused:?}");
    };
    let notices = [HostNoticeView {
        key: key.clone(),
        args: args.clone(),
        severity: NoticeSeverity::Warning,
        report: None,
        event: None,
    }];
    let scene = Scene::new(fx, host.objects(), host.regions(), host.present_tdb_s().0);
    let view = pandora_ui::UiView {
        notices: &notices,
        ..scene.view(None)
    };
    let catalog = Catalog::new(lang).expect("catalogue");
    rows(&view, &[], &catalog)
        .into_iter()
        .map(|r| (r.text, r.severity, r.detail))
        .collect()
}

fn assert_refused(fx: &Fixture, host: &HostHandle, kind: FileKind, name: &str, key: &str) {
    let before = observed(host);
    let file = fixture(name);
    let root = std::env::temp_dir();
    let flow = FileFlow::Idle
        .begun(|| PendingDialog::answered(DialogKind::Open { kind }, Some(file.clone())));
    let order = flow
        .step(&root, |_, _| panic!("aucune confirmation attendue"))
        .order
        .expect("ordre à l'hôte");
    host.send(order.command(None)).expect("ordre");
    let refused = outcome(host);
    let HostNotice::Rejected { key: got, args } = &refused else {
        panic!("{name} : attendu un refus, reçu {refused:?}");
    };
    assert_eq!(got.0, key, "{name}");
    assert!(
        args.iter().any(|(k, v)| k == "version" && v == "1"),
        "{name} : version lue en argument : {args:?}"
    );
    assert!(!replaces_world(&refused), "{name}");
    assert!(
        FileFlow::Working {
            file: "x".to_owned()
        }
        .after(&refused)
        .is_idle(),
        "{name} : le flux revient au repos"
    );

    let expected = [
        (Lang::Fr, "antérieur aux lunes", "Relancez Pandora"),
        (Lang::En, "predates the moons", "Restart Pandora"),
    ];
    for (lang, cause, remedy) in expected {
        let lines = banner(fx, host, &refused, lang);
        let [(text, severity, detail)] = lines.as_slice() else {
            panic!("{name} {lang:?} : une ligne attendue, reçu {lines:?}");
        };
        assert!(!text.contains('⟦'), "{name} {lang:?} : {text}");
        assert!(text.contains(cause), "{name} {lang:?} : {text}");
        assert!(text.contains(remedy), "{name} {lang:?} : {text}");
        assert_eq!(*severity, NoticeSeverity::Warning);
        assert!(detail.is_none(), "{name} {lang:?} : aucun détail brut");
        println!("e12_3f {name} {lang:?} : {text}");
    }
    assert_eq!(observed(host), before, "{name} : état de l'hôte");
}

#[test]
fn an_e11_game_is_refused_with_the_message_in_both_languages() {
    let fx = Fixture::load();
    let host = start(&fx);
    for name in [
        "e11-demo-meteor-moon.pandora-save",
        "e11-game-ca23.pandora-save",
    ] {
        assert_refused(&fx, &host, FileKind::Game, name, "save-pre-moons");
    }
    host.stop().expect("arrêt");
}

#[test]
fn an_e11_scenario_is_refused_with_the_message_in_both_languages() {
    let fx = Fixture::load();
    let host = start(&fx);
    for name in [
        "e11-demo-meteor-moon.pandora.json",
        "e11-scenario-ca23.pandora.json",
    ] {
        assert_refused(&fx, &host, FileKind::Scenario, name, "scenario-pre-moons");
    }
    host.stop().expect("arrêt");
}

#[test]
fn a_pre_barycentre_gm_game_is_refused_with_the_message_in_both_languages() {
    let fx = Fixture::load();
    let host = start(&fx);
    let refused = HostNotice::Rejected {
        key: pandora_model::MessageKey(SaveError::PreBarycentreGm.message_key().into()),
        args: SaveError::PreBarycentreGm.message_args(),
    };
    for (lang, cause, remedy) in [
        (
            Lang::Fr,
            "correction des masses des systèmes de lunes",
            "recréer",
        ),
        (
            Lang::En,
            "correction of the masses of moon systems",
            "recreated",
        ),
    ] {
        let lines = banner(&fx, &host, &refused, lang);
        let [(text, _, detail)] = lines.as_slice() else {
            panic!("{lang:?} : une ligne attendue, reçu {lines:?}");
        };
        assert!(
            !text.contains('⟦') && text.contains(cause) && text.contains(remedy),
            "{lang:?} : {text}"
        );
        assert!(detail.is_none());
    }
    host.stop().expect("arrêt");
}
