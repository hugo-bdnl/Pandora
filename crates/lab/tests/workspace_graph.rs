//! L0 : le graphe de dépendances réel est comparé au tableau de `docs/architecture/workspace-e1.1.md` § 4.
//! « Toute arête absente est interdite » : une arête interne ou externe non listée fait échouer le test.
//! Une dépendance nouvelle passe par l'orchestrateur, qui met à jour ce tableau et le document.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

use serde_json::Value;

/// (crate, internes normaux, internes dev, externes toutes natures).
type Row = (
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
    &'static [&'static str],
);

const TABLE: &[Row] = &[
    ("pandora-coords", &[], &[], &["glam", "serde"]),
    ("pandora-sim", &[], &[], &["libm", "rayon", "sha2"]),
    ("pandora-procgen", &[], &[], &["sha2"]),
    ("pandora-model", &["pandora-coords"], &[], &["serde"]),
    (
        "pandora-events",
        &["pandora-model"],
        &[],
        &["serde", "serde_json"],
    ),
    (
        "pandora-content",
        &["pandora-model", "pandora-events", "pandora-sim"],
        &[],
        &["serde", "serde_json"],
    ),
    (
        "pandora-data",
        &["pandora-model", "pandora-coords"],
        &[],
        &["libm", "serde", "serde_json", "sha2"],
    ),
    (
        "pandora-scenario",
        &["pandora-model", "pandora-events", "pandora-coords"],
        &[],
        &["serde", "serde_json", "sha2"],
    ),
    (
        "pandora-world",
        &[
            "pandora-sim",
            "pandora-model",
            "pandora-events",
            "pandora-data",
            "pandora-scenario",
            "pandora-coords",
        ],
        &["pandora-procgen", "pandora-content"],
        &["glam", "rayon", "sha2", "serde_json"],
    ),
    (
        "pandora-sim-cli",
        &[
            "pandora-sim",
            "pandora-procgen",
            "pandora-world",
            "pandora-model",
            "pandora-content",
            "pandora-data",
            "pandora-scenario",
        ],
        &[],
        &["clap", "serde_json", "sha2"],
    ),
    (
        "pandora-render",
        &["pandora-coords"],
        &["pandora-data"],
        &[
            "wgpu",
            "winit",
            "glam",
            "bytemuck",
            "ash",
            "ktx2",
            "pollster",
            "log",
            "egui",
            "egui-wgpu",
            "tracy-client",
            "naga",
            "png",
        ],
    ),
    ("pandora-win-dialog", &[], &[], &["windows-sys"]),
    (
        "pandora-navigation",
        &["pandora-coords", "pandora-model"],
        &[],
        &["glam"],
    ),
    ("pandora-i18n", &[], &[], &["fluent-bundle", "unic-langid"]),
    (
        "pandora-ui",
        &[
            "pandora-model",
            "pandora-events",
            "pandora-data",
            "pandora-navigation",
            "pandora-i18n",
        ],
        &[],
        &["egui", "egui_commonmark", "egui_kittest", "serde_json"],
    ),
    (
        "pandora-app",
        &[
            "pandora-coords",
            "pandora-sim",
            "pandora-procgen",
            "pandora-model",
            "pandora-events",
            "pandora-content",
            "pandora-data",
            "pandora-scenario",
            "pandora-world",
            "pandora-render",
            "pandora-win-dialog",
            "pandora-navigation",
            "pandora-i18n",
            "pandora-ui",
        ],
        &[],
        &[
            "winit",
            "egui-winit",
            "clap",
            "log",
            "serde_json",
            "rfd",
            "tracy-client",
        ],
    ),
    (
        "pandora-lab",
        &[
            "pandora-app",
            "pandora-render",
            "pandora-coords",
            "pandora-sim",
        ],
        &[],
        &["clap", "serde_json", "glam"],
    ),
];

/// Dépendances externes de nature `dev` (le reste du tableau est `normal`).
const EXT_DEV: &[(&str, &str)] = &[
    ("pandora-render", "naga"),
    ("pandora-render", "png"),
    ("pandora-ui", "egui_kittest"),
];
/// Dépendances externes optionnelles (fonctionnalité `profiling`, ADR-0017).
const EXT_OPTIONAL: &[(&str, &str)] = &[
    ("pandora-render", "tracy-client"),
    ("pandora-app", "tracy-client"),
];

/// Crates du cœur sans GPU (principe 1) : aucun `wgpu`, `winit`, `egui` dans `cargo tree -e normal`.
const CORE: &[&str] = &[
    "pandora-coords",
    "pandora-sim",
    "pandora-procgen",
    "pandora-model",
    "pandora-events",
    "pandora-content",
    "pandora-data",
    "pandora-scenario",
    "pandora-world",
    "pandora-navigation",
    "pandora-i18n",
];
const GPU_NAMES: &[&str] = &["wgpu", "winit", "egui"];

fn metadata() -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let out = Command::new(cargo)
        .args([
            "metadata",
            "--format-version",
            "1",
            "--locked",
            "--filter-platform",
            "x86_64-pc-windows-msvc",
        ])
        .current_dir(&root)
        .output()
        .expect("cargo metadata introuvable");
    assert!(
        out.status.success(),
        "cargo metadata : {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).expect("JSON de cargo metadata")
}

fn str_of(v: &Value) -> &str {
    v.as_str().expect("chaîne")
}

#[test]
fn workspace_members_are_exactly_the_table() {
    let md = metadata();
    let members: BTreeSet<&str> = md["workspace_members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| {
            let id = str_of(id);
            md["packages"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["id"] == id)
                .map(|p| str_of(&p["name"]))
                .expect("paquet")
        })
        .collect();
    let table: BTreeSet<&str> = TABLE.iter().map(|r| r.0).collect();
    assert_eq!(
        members, table,
        "membres du workspace différents du tableau § 4"
    );
}

#[test]
fn declared_dependencies_match_the_table_exactly() {
    let md = metadata();
    let internal = |n: &str| n.starts_with("pandora-");
    for (name, normal, dev, external) in TABLE {
        let pkg = md["packages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == *name)
            .unwrap_or_else(|| panic!("{name} absent"));
        let (mut got_normal, mut got_dev) = (BTreeSet::new(), BTreeSet::new());
        let (mut ext_normal, mut ext_dev, mut ext_build, mut ext_optional) = (
            BTreeSet::new(),
            BTreeSet::new(),
            BTreeSet::new(),
            BTreeSet::new(),
        );
        for d in pkg["dependencies"].as_array().unwrap() {
            let dep = str_of(&d["name"]);
            let kind = d["kind"].as_str();
            if internal(dep) {
                match kind {
                    Some("dev") => got_dev.insert(dep),
                    _ => got_normal.insert(dep),
                };
            } else {
                match kind {
                    Some("dev") => ext_dev.insert(dep),
                    Some("build") => ext_build.insert(dep),
                    _ => ext_normal.insert(dep),
                };
                if d["optional"] == true {
                    ext_optional.insert(dep);
                }
            }
        }
        let want = |s: &[&'static str]| s.iter().copied().collect::<BTreeSet<&str>>();
        let of_crate = |t: &[(&'static str, &'static str)]| {
            t.iter()
                .filter(|(c, _)| c == name)
                .map(|(_, d)| *d)
                .collect::<BTreeSet<&str>>()
        };
        let want_dev = of_crate(EXT_DEV);
        let want_normal: BTreeSet<&str> = want(external).difference(&want_dev).copied().collect();
        assert_eq!(
            got_normal,
            want(normal),
            "{name} : arêtes internes (normal)"
        );
        assert_eq!(got_dev, want(dev), "{name} : arêtes internes (dev)");
        assert_eq!(
            ext_normal, want_normal,
            "{name} : dépendances externes (normal)"
        );
        assert_eq!(ext_dev, want_dev, "{name} : dépendances externes (dev)");
        assert!(
            ext_build.is_empty(),
            "{name} : dépendances externes (build) non prévues"
        );
        assert_eq!(
            ext_optional,
            of_crate(EXT_OPTIONAL),
            "{name} : dépendances optionnelles"
        );
    }
}

/// Fermeture transitive des dépendances normales (`cargo tree -e normal`) depuis `start`.
fn normal_closure(md: &Value, start: &str) -> BTreeSet<String> {
    let names: BTreeMap<&str, &str> = md["packages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (str_of(&p["id"]), str_of(&p["name"])))
        .collect();
    let nodes: BTreeMap<&str, &Value> = md["resolve"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| (str_of(&n["id"]), n))
        .collect();
    let start_id = names
        .iter()
        .find(|(_, n)| **n == start)
        .map(|(id, _)| *id)
        .expect("crate");
    let (mut seen, mut stack) = (BTreeSet::new(), vec![start_id]);
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        for dep in nodes[id]["deps"].as_array().unwrap() {
            let normal = dep["dep_kinds"]
                .as_array()
                .unwrap()
                .iter()
                .any(|k| k["kind"].is_null());
            if normal {
                stack.push(str_of(&dep["pkg"]));
            }
        }
    }
    seen.into_iter().map(|id| names[id].to_string()).collect()
}

#[test]
fn core_crates_have_no_gpu_dependency() {
    let md = metadata();
    for c in CORE {
        let closure = normal_closure(&md, c);
        for gpu in GPU_NAMES {
            assert!(
                !closure.contains(*gpu),
                "{c} dépend (transitivement) de {gpu} (principe 1)"
            );
        }
    }
}

#[test]
fn render_sees_only_coords_among_our_crates() {
    let md = metadata();
    let closure: BTreeSet<String> = normal_closure(&md, "pandora-render")
        .into_iter()
        .filter(|n| n.starts_with("pandora-"))
        .collect();
    let want: BTreeSet<String> = ["pandora-render", "pandora-coords"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(
        closure, want,
        "le rendu ne voit pas la physique (principe 2)"
    );
}

#[test]
fn sim_and_procgen_do_not_depend_on_glam() {
    // clippy.toml : glam appelle la std (CRT, FMA3 à l'exécution) par des méthodes que clippy ne voit pas.
    let md = metadata();
    for c in ["pandora-sim", "pandora-procgen"] {
        assert!(
            !normal_closure(&md, c).contains("glam"),
            "{c} ne doit pas dépendre de glam (D1, D3)"
        );
    }
}

#[test]
fn tracy_is_optional_and_never_enabled_by_a_manifest() {
    let md = metadata();
    for pkg in md["packages"].as_array().unwrap() {
        let name = str_of(&pkg["name"]);
        if !name.starts_with("pandora-") {
            continue;
        }
        for d in pkg["dependencies"].as_array().unwrap() {
            if d["name"] == "tracy-client" {
                assert_eq!(
                    d["optional"], true,
                    "{name} : tracy-client doit être optionnel (ADR-0017)"
                );
            }
        }
    }
    let in_resolve = md["resolve"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| str_of(&n["id"]).contains("#tracy-client@"));
    assert!(
        !in_resolve,
        "tracy-client est actif dans le build par défaut (ADR-0017)"
    );
}
