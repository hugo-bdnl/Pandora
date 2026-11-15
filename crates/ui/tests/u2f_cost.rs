//! U2f, protocole § 6.1 du plan U2 : coût par image de `Ui::frame` + `Context::tessellate`, sans fenêtre ni GPU,
//! en 1920 x 1080, sur la scène de référence (14 corps), Terre sélectionnée (panneau ouvert), 64 notices.
//! Cas : `panel` (rien d'autre), `search_closed` (recherche « sa » ouverte, crédits fermés), `credits_open`
//! (recherche « sa » ouverte et crédits ouverts avec le vrai `assets/LICENSES.md`). 2 000 images par cas après
//! une chauffe. `#[ignore]` : mesure à lancer en release, machine au repos. Écrit `measurements/u2/ui-cost.csv`
//! (données) ; `ui-cost.md` est rédigé à partir de cette sortie.
//! Critères : médiane <= 1,0 ms et p99 <= 1,5 ms par cas (budget `ui`, `docs/architecture/budget-performance.md`
//! § 2.1) ; crédits ouverts : consigné, non bloquant s'il reste <= 3 ms.
#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ce test chronomètre

mod kit;
#[allow(dead_code)]
mod support;

use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::Instant;

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pandora_i18n::keys::ui;
use pandora_model::MessageKey;
use pandora_ui::{HostNoticeView, NoticeSeverity, Ui, UiView};
use support::{Scene, workspace_root};

const FRAMES_PER_CASE: usize = 2_000;
const WARMUP_FRAMES: usize = 200;
const NOTICE_COUNT: usize = 64;
const MEDIAN_LIMIT_US: f64 = 1_000.0;
const P99_LIMIT_US: f64 = 1_500.0;
const CREDITS_LIMIT_US: f64 = 3_000.0;
const FRAME_DT_S: f64 = 1.0 / 60.0;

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

fn notices() -> Vec<HostNoticeView> {
    (0..NOTICE_COUNT)
        .map(|i| HostNoticeView {
            key: MessageKey(std::borrow::Cow::Borrowed(ui::NOTICE_EVENT_APPLIED)),
            args: vec![("event".to_owned(), i.to_string())],
            severity: match i % 3 {
                0 => NoticeSeverity::Info,
                1 => NoticeSeverity::Warning,
                _ => NoticeSeverity::Error,
            },
            report: None,
            event: None,
        })
        .collect()
}

/// Mesure `FRAMES_PER_CASE` images (`Ui::frame` puis `tessellate`) sur le contexte du harnais.
fn measure<'a>(
    case: &'static str,
    h: &mut Harness<'a, kit::App>,
    view: &UiView<'a>,
    clock_s: &mut f64,
) -> Stats {
    let ctx = h.ctx.clone();
    let mut samples_us = Vec::with_capacity(FRAMES_PER_CASE);
    for n in 0..WARMUP_FRAMES + FRAMES_PER_CASE {
        *clock_s += FRAME_DT_S;
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1920.0, 1080.0),
            )),
            time: Some(*clock_s),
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

fn write_csv(rows: &[Stats]) {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("measurements")
        .join("u2");
    std::fs::create_dir_all(&dir).expect("création de measurements/u2");
    let mut csv = String::from("case,n,median_us,p99_us,max_us,mean_us\n");
    for r in rows {
        writeln!(
            csv,
            "{},{},{:.3},{:.3},{:.3},{:.3}",
            r.case, r.n, r.median_us, r.p99_us, r.max_us, r.mean_us
        )
        .expect("écriture en mémoire");
    }
    std::fs::write(dir.join("ui-cost.csv"), csv).expect("écriture de ui-cost.csv");
}

#[test]
#[ignore = "mesure en release (plan U2 § 6.1)"]
fn u2f_cost_per_frame() {
    let scene = Scene::reference();
    let earth = scene.earth();
    let licenses = std::fs::read_to_string(workspace_root().join("assets").join("LICENSES.md"))
        .expect("assets/LICENSES.md");
    assert!(!licenses.trim().is_empty());
    let notices = notices();

    let tweak_notices = &notices;
    let tweak_licenses = &licenses;
    let mut h = kit::harness(&scene, Some(earth), move |v| {
        v.notices = tweak_notices;
        v.credits_markdown = tweak_licenses;
    });
    let view = {
        let mut v: UiView<'_> = scene.view(Some(earth), scene.states.get(&earth), true);
        v.notices = &notices;
        v.credits_markdown = &licenses;
        v
    };
    let mut clock_s = 1.0e3;
    let mut rows = Vec::new();

    rows.push(measure("panel", &mut h, &view, &mut clock_s));

    let search = h
        .get_all_by_role(Role::TextInput)
        .next()
        .expect("recherche");
    search.focus();
    search.type_text("sa");
    h.run();
    assert_eq!(h.state().ui.search_text(), "sa");
    rows.push(measure("search_closed", &mut h, &view, &mut clock_s));

    h.get_by_label("Credits").click();
    h.run();
    assert!(h.query_by_label("Credits and licenses").is_some());
    rows.push(measure("credits_open", &mut h, &view, &mut clock_s));

    write_csv(&rows);
    for r in &rows {
        eprintln!(
            "u2f {:>13} : médiane = {:8.3} us, p99 = {:8.3} us, max = {:9.3} us, moy = {:8.3} us (n = {})",
            r.case, r.median_us, r.p99_us, r.max_us, r.mean_us, r.n
        );
    }
    for r in rows.iter().filter(|r| r.case != "credits_open") {
        assert!(
            r.median_us <= MEDIAN_LIMIT_US,
            "{} : médiane {} us",
            r.case,
            r.median_us
        );
        assert!(r.p99_us <= P99_LIMIT_US, "{} : p99 {} us", r.case, r.p99_us);
    }
    let credits = rows.last().expect("ligne credits_open");
    assert!(
        credits.p99_us <= CREDITS_LIMIT_US,
        "credits_open : p99 {} us > {CREDITS_LIMIT_US} us",
        credits.p99_us
    );
}
