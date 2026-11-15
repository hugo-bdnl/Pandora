//! CA-74, EF-34 : crédits atteignables en deux clics, contenu de `assets/LICENSES.md` inchangé (lot U2e, e8, e9).

mod kit;
#[allow(dead_code)]
mod support;

use egui_kittest::kittest::Queryable;
use pandora_i18n::Lang;
use pandora_i18n::keys::ui;
use pandora_ui::panels::credits::{self, CreditsBody};
use support::{Scene, catalog, workspace_root};

#[test]
fn ca74_credits_are_reachable_in_at_most_two_clicks() {
    let scene = Scene::reference();
    let mut h = kit::harness(&scene, None, |v| {
        v.credits_markdown = "# Licenses\n\nSome text.";
    });
    assert!(h.query_by_label("Credits and licenses").is_none());
    h.get_by_label("Credits").click();
    h.run();
    assert!(h.query_by_label("Credits and licenses").is_some());
}

#[test]
fn ca74_credits_show_licenses_md_unchanged() {
    let path = workspace_root().join("assets").join("LICENSES.md");
    let content = std::fs::read_to_string(&path).expect("assets/LICENSES.md");
    assert!(!content.trim().is_empty());
    match credits::body(&content, &catalog(Lang::En)) {
        CreditsBody::Markdown(shown) => {
            assert_eq!(shown, content);
            assert!(std::ptr::eq(shown, content.as_str()), "chaîne transformée");
        }
        CreditsBody::Missing(m) => panic!("contenu attendu, message {m}"),
    }
    for empty in ["", "  \n\t"] {
        for lang in [Lang::En, Lang::Fr] {
            let c = catalog(lang);
            match credits::body(empty, &c) {
                CreditsBody::Missing(m) => assert_eq!(m, c.tr(ui::CREDITS_MISSING, &[])),
                CreditsBody::Markdown(_) => panic!("vide attendu"),
            }
        }
    }
}

#[test]
fn the_real_licenses_file_renders_without_panic() {
    let content = std::fs::read_to_string(workspace_root().join("assets").join("LICENSES.md"))
        .expect("assets/LICENSES.md");
    let scene = Scene::reference();
    let mut h = kit::harness(&scene, None, |v| v.credits_markdown = &content);
    h.get_by_label("Credits").click();
    h.run();
    assert!(h.query_by_label("Credits and licenses").is_some());
}
