//! U3g, protocole § 6.1 du plan U3 : coût par image de `Ui::frame` + `Context::tessellate`, sans fenêtre ni GPU, en
//! 1920 x 1080 sur la scène de référence (14 corps), même cadre qu'`u2f_cost`. Cinq cas, 2 000 images chacun après
//! une chauffe :
//! - `create_aim` : panneau « Événements » ouvert (onglet « Créer ») et formulaire de tir visé sur la Lune ;
//! - `journal_10k` : journal ouvert avec 10 000 événements, dont 9 000 avertissements de Roche sur 3 paires ;
//! - `report_40` : fenêtre de rapport d'impact ouverte (40 lignes) ;
//! - `notices_64` : 64 notices avec rapports ;
//! - `file_menu_open` : menu « Fichier » déroulé (U4, plan U4 § 2.10).
//!
//! `#[ignore]` : mesure à lancer en release, machine au repos. Écrit `measurements/u3/ui-cost.csv` et `ui-cost.md`.
//! Critère : médiane <= 1,0 ms et p99 <= 1,5 ms par cas (budget `ui`, `docs/architecture/budget-performance.md` § 2.1).
//! Sans `PANDORA_MACHINE`, le résumé est marqué « mesure non officielle ».
#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ce test chronomètre

mod kit;
#[allow(dead_code)]
mod support;

use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::Command;
use std::time::Instant;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pandora_events::{EventEnvelope, EventKind, EventLog, EventOrigin, Report};
use pandora_i18n::keys::{events, impact};
use pandora_model::{EventId, MessageKey, ModelId, ObjectId, Provenance, Quantity, Unit};
use pandora_ui::panels::event_form::{FormRequest, request_open};
use pandora_ui::{HostNoticeView, NoticeSeverity, Ui, UiView};
use serde_json::json;
use support::Scene;

const FRAMES_PER_CASE: usize = 2_000;
const WARMUP_FRAMES: usize = 200;
const MEDIAN_LIMIT_US: f64 = 1_000.0;
const P99_LIMIT_US: f64 = 1_500.0;
const FRAME_DT_S: f64 = 1.0 / 60.0;
const LOG_EVENTS: u64 = 10_000;
const TIDAL_EVENTS: u64 = 9_000;
const REPORT_ROWS: usize = 40;
const NOTICE_COUNT: u64 = 64;
const NOTICE_REPORT_ROWS: usize = 8;
const IMPACT_ID: u64 = 3;
const IMPACT_EPOCH_S: f64 = 100.0;

struct Stats {
    case: &'static str,
    n: usize,
    median_us: f64,
    p99_us: f64,
    max_us: f64,
    mean_us: f64,
}

fn stats(case: &'static str, mut samples_us: Vec<f64>) -> Stats {
    samples_us.sort_by(f64::total_cmp);
    let n = samples_us.len();
    Stats {
        case,
        n,
        median_us: samples_us[n / 2],
        p99_us: samples_us[(n * 99).div_ceil(100) - 1],
        max_us: samples_us[n - 1],
        mean_us: samples_us.iter().sum::<f64>() / n as f64,
    }
}

fn envelope(
    id: u64,
    epoch: f64,
    origin: EventOrigin,
    kind: &str,
    payload: serde_json::Value,
) -> EventEnvelope {
    EventEnvelope {
        id: EventId(id),
        seq: id,
        epoch_tdb_s: epoch,
        kind: EventKind(kind.to_owned()),
        schema_version: 1,
        origin,
        payload,
    }
}

/// 10 000 événements : 9 000 avertissements de Roche sur 3 paires (primaire, secondaire), 1 000 modifications.
fn big_log() -> EventLog {
    let pairs = [(3_u64, 4_u64), (5, 6), (7, 8)];
    let envelopes = (0..LOG_EVENTS)
        .map(|i| {
            if i < TIDAL_EVENTS {
                let (primary, secondary) = pairs[(i % 3) as usize];
                envelope(
                    i,
                    i as f64,
                    EventOrigin::Simulation,
                    "tidal-warning",
                    json!({"primary": primary, "secondary": secondary}),
                )
            } else {
                envelope(
                    i,
                    i as f64,
                    EventOrigin::User,
                    "modify-body",
                    json!({"object": 3, "properties": []}),
                )
            }
        })
        .collect();
    EventLog::from_envelopes(envelopes).expect("journal de 10 000 événements")
}

fn quantity(i: usize) -> Quantity {
    let (value_si, unit) = match i % 4 {
        0 => (1.0e15, Unit::J),
        1 => (20_000.0, Unit::MPerS),
        2 => (1_500.0, Unit::M),
        _ => (0.5, Unit::Rad),
    };
    let provenance = if i.is_multiple_of(5) {
        Provenance::Estimated {
            model: ModelId("impact-scaling".to_owned()),
        }
    } else {
        Provenance::Derived {
            model: ModelId("impact-geometry".to_owned()),
            inputs: Vec::new(),
        }
    };
    Quantity {
        value_si,
        unit,
        provenance,
    }
}

fn report(rows: usize) -> Report {
    const KEYS: [&str; 6] = [
        impact::IMPACT_ENERGY,
        impact::IMPACT_SPEED,
        impact::CRATER_FINAL_DIAMETER,
        impact::IMPACT_ANGLE,
        impact::IMPACT_ENERGY_TNT,
        impact::CRATER_TRANSIENT_DEPTH,
    ];
    Report {
        title: MessageKey::from_static(events::REPORT_IMPACT),
        items: (0..rows)
            .map(|i| (MessageKey::from_static(KEYS[i % KEYS.len()]), quantity(i)))
            .collect(),
        warnings: vec![
            MessageKey::from_static(impact::IMPACT_ESTIMATE),
            MessageKey::from_static(impact::IMPACT_ATMOSPHERE_NOT_MODELLED),
        ],
        system: None,
    }
}

fn report_notice(id: u64, report: Report) -> HostNoticeView {
    HostNoticeView {
        key: report.title.clone(),
        args: Vec::new(),
        severity: NoticeSeverity::Info,
        report: Some(report),
        event: Some(EventId(id)),
    }
}

/// Mesure `FRAMES_PER_CASE` images (`Ui::frame` puis `tessellate`) sur le contexte du harnais.
fn measure<'a>(case: &'static str, h: &mut Harness<'a, kit::App>, view: &UiView<'a>) -> Stats {
    let ctx = h.ctx.clone();
    let mut clock_s = 1.0e3;
    let mut samples_us = Vec::with_capacity(FRAMES_PER_CASE);
    for n in 0..WARMUP_FRAMES + FRAMES_PER_CASE {
        clock_s += FRAME_DT_S;
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1920.0, 1080.0),
            )),
            time: Some(clock_s),
            ..Default::default()
        };
        let ui_state: &mut Ui = &mut h.state_mut().ui;
        let began = Instant::now();
        let output = ctx.run_ui(raw, |root| {
            std::hint::black_box(ui_state.frame(&root.ctx().clone(), view));
        });
        let meshes = ctx.tessellate(output.shapes, output.pixels_per_point);
        let elapsed_us = began.elapsed().as_secs_f64() * 1.0e6;
        std::hint::black_box(&meshes);
        if n >= WARMUP_FRAMES {
            samples_us.push(elapsed_us);
        }
    }
    stats(case, samples_us)
}

fn moon(scene: &Scene) -> ObjectId {
    scene
        .objects
        .iter()
        .find(|o| o.name == "Moon")
        .expect("Lune")
        .id
}

fn case_create_aim() -> Stats {
    let scene = Scene::reference();
    let target = moon(&scene);
    let mut h = kit::harness(&scene, Some(target), |v| v.paused = true);
    h.get_by_label("Events").click();
    h.run();
    request_open(&h.ctx, FormRequest::Aim(target));
    h.run();
    assert!(
        h.query_by_label("Pause at impact").is_some(),
        "le formulaire de tir visé est ouvert"
    );
    let mut view = scene.view(Some(target), scene.states.get(&target), true);
    view.paused = true;
    measure("create_aim", &mut h, &view)
}

fn case_journal() -> Stats {
    let mut scene = Scene::reference();
    scene.events.log = big_log();
    scene.t_tdb_s = LOG_EVENTS as f64;
    let mut h = kit::harness(&scene, None, |_| {});
    h.get_by_label("Events").click();
    h.run();
    h.get_by_label("Log").click();
    h.run();
    assert!(
        h.query_by_label("No event yet.").is_none(),
        "le journal affiche des lignes"
    );
    let view = scene.view(None, None, true);
    measure("journal_10k", &mut h, &view)
}

fn case_report() -> Stats {
    let mut scene = Scene::reference();
    scene.events.log = EventLog::from_envelopes(vec![envelope(
        IMPACT_ID,
        IMPACT_EPOCH_S,
        EventOrigin::Simulation,
        "impact",
        json!({"target": 4, "projectile": 14}),
    )])
    .expect("journal");
    scene.t_tdb_s = IMPACT_EPOCH_S + 10.0;
    let notices = vec![report_notice(IMPACT_ID, report(REPORT_ROWS))];
    let tweak_notices = &notices;
    let mut h = kit::harness(&scene, None, move |v| v.notices = tweak_notices);
    h.run();
    assert!(
        h.query_all_by_label("Dissipated energy").next().is_some(),
        "la fenêtre du rapport s'est ouverte seule"
    );
    let mut view = scene.view(None, None, true);
    view.notices = &notices;
    measure("report_40", &mut h, &view)
}

fn case_notices() -> Stats {
    let scene = Scene::reference();
    let notices: Vec<HostNoticeView> = (0..NOTICE_COUNT)
        .map(|i| report_notice(i, report(NOTICE_REPORT_ROWS)))
        .collect();
    let tweak_notices = &notices;
    let mut h = kit::harness(&scene, None, move |v| v.notices = tweak_notices);
    let mut view = scene.view(None, None, true);
    view.notices = &notices;
    measure("notices_64", &mut h, &view)
}

fn case_file_menu_open() -> Stats {
    let scene = Scene::reference();
    let mut h = kit::harness(&scene, None, |_| {});
    h.get_by_label("File").click();
    h.run();
    assert!(
        h.query_by_label("Demonstration").is_some(),
        "le menu « Fichier » est déroulé"
    );
    let view = scene.view(None, None, true);
    measure("file_menu_open", &mut h, &view)
}

fn git(args: &[&str]) -> String {
    Command::new("git")
        .args(args)
        .current_dir(root())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default()
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

fn verdict(r: &Stats) -> &'static str {
    if r.median_us <= MEDIAN_LIMIT_US && r.p99_us <= P99_LIMIT_US {
        "TENU"
    } else {
        "NON TENU"
    }
}

fn write_outputs(rows: &[Stats]) {
    let dir = root().join("measurements").join("u3");
    std::fs::create_dir_all(&dir).expect("création de measurements/u3");
    let mut csv = String::from("case,n,median_us,p99_us,max_us,mean_us\n");
    for r in rows {
        let _ = writeln!(
            csv,
            "{},{},{:.3},{:.3},{:.3},{:.3}",
            r.case, r.n, r.median_us, r.p99_us, r.max_us, r.mean_us
        );
    }
    std::fs::write(dir.join("ui-cost.csv"), csv).expect("écriture de ui-cost.csv");

    let machine = std::env::var("PANDORA_MACHINE").ok();
    let note = std::env::var("PANDORA_NOTE").unwrap_or_else(|_| "non renseigné".to_owned());
    let mut md = String::from("# U3g : coût de l'interface (`Ui::frame` + `tessellate`)\n\n");
    match &machine {
        Some(m) => {
            let _ = writeln!(md, "- Machine : {m}.");
        }
        None => {
            md.push_str("- **Mesure non officielle** : `PANDORA_MACHINE` n'est pas renseignée.\n")
        }
    }
    let _ = writeln!(
        md,
        "- État de la machine : {note}.\n- Commit : `{}` ({} fichier(s) modifié(s) ou non suivi(s)).\n- Commande : `cargo nextest run -p pandora-ui --release --locked --run-ignored ignored-only -E 'test(u3g_cost)' --no-capture`.\n- 1920 x 1080, {FRAMES_PER_CASE} images par cas après {WARMUP_FRAMES} de chauffe.\n- Critère : médiane <= {:.1} ms et p99 <= {:.1} ms par cas.\n",
        git(&["rev-parse", "HEAD"]),
        git(&["status", "--porcelain"]).lines().count(),
        MEDIAN_LIMIT_US / 1e3,
        P99_LIMIT_US / 1e3,
    );
    md.push_str("| Cas | Médiane (µs) | p99 (µs) | Max (µs) | Moyenne (µs) | Verdict |\n|---|---|---|---|---|---|\n");
    for r in rows {
        let _ = writeln!(
            md,
            "| {} | {:.1} | {:.1} | {:.1} | {:.1} | {} |",
            r.case,
            r.median_us,
            r.p99_us,
            r.max_us,
            r.mean_us,
            verdict(r)
        );
    }
    std::fs::write(dir.join("ui-cost.md"), md).expect("écriture de ui-cost.md");
}

#[test]
#[ignore = "mesure en release (plan U3 § 6.1)"]
fn u3g_cost_per_frame() {
    let rows = vec![
        case_create_aim(),
        case_journal(),
        case_report(),
        case_notices(),
        case_file_menu_open(),
    ];
    write_outputs(&rows);
    for r in &rows {
        eprintln!(
            "u3g {:>12} : médiane = {:8.3} us, p99 = {:8.3} us, max = {:9.3} us, moy = {:8.3} us (n = {})",
            r.case, r.median_us, r.p99_us, r.max_us, r.mean_us, r.n
        );
    }
    for r in &rows {
        assert!(
            r.median_us <= MEDIAN_LIMIT_US,
            "{} : médiane {} us",
            r.case,
            r.median_us
        );
        assert!(r.p99_us <= P99_LIMIT_US, "{} : p99 {} us", r.case, r.p99_us);
    }
}
