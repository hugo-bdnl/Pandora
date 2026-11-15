//! L0, CA-03 et CA-05 : contrôles statiques du code source.
//! - `unsafe` confiné (ADR-0010 règle 5, D33) ;
//! - déterminisme D1 à D5 (ADR-0010 règle 4) : pas de rustflags, transcendantes interdites par clippy, pas de table
//!   de hachage ni d'horloge dans les crates du chemin déterministe ;
//! - hygiène des lints : l'attribut de squelette est limité aux fichiers qui contiennent des stubs.
//!
//! La garde FMA et la sonde FTZ / DAZ (D1, D2, D6) sont dans `crates/sim/tests/fma_guard.rs`.
//! Les fichiers sont lus avec les fins de ligne normalisées : le test est indépendant de CRLF / LF.

use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Texte d'un fichier, fins de ligne normalisées en LF.
fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap().replace("\r\n", "\n")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Fichiers `.rs` de `crates/<krate>/src`.
fn sources_of(krate: &str) -> Vec<PathBuf> {
    let mut v = Vec::new();
    rust_files(&root().join("crates").join(krate).join("src"), &mut v);
    v.sort();
    v
}

/// Tous les fichiers `.rs` sous `crates/` : `src`, `tests`, `build.rs`, etc. (m2).
fn all_rust_files() -> Vec<PathBuf> {
    let mut v = Vec::new();
    rust_files(&root().join("crates"), &mut v);
    v.sort();
    v
}

fn crate_dirs() -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(root().join("crates"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

/// Lignes de configuration TOML : sans les commentaires `#`.
fn toml_lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines().filter(|l| !l.trim_start().starts_with('#'))
}

/// Lignes de code : sans les lignes de commentaire `//` (dont `//!` et `///`).
fn code_lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines().filter(|l| !l.trim_start().starts_with("//"))
}

fn has_token(line: &str, token: &str) -> bool {
    line.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .any(|t| t == token)
}

fn rel(p: &Path) -> String {
    p.strip_prefix(root())
        .unwrap_or(p)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Mot-clé construit pour que ce fichier ne contienne pas le jeton qu'il cherche.
fn unsafe_keyword() -> String {
    ["uns", "afe"].concat()
}

#[test]
fn unsafe_is_confined_to_the_hal_trap_and_the_ffi_wrapper() {
    let keyword = unsafe_keyword();
    for file in all_rust_files() {
        let r = rel(&file);
        let allowed =
            r == "crates/render/src/hal_trap.rs" || r.starts_with("crates/win-dialog/src/");
        if !allowed {
            let text = read(&file);
            assert!(
                !code_lines(&text).any(|l| has_token(l, &keyword)),
                "{r} : `{keyword}` hors de la trappe et de l'enveloppe FFI (CA-03)"
            );
        }
    }
}

#[test]
fn every_crate_root_forbids_or_denies_unsafe_code() {
    for krate in crate_dirs() {
        let want = if krate == "render" || krate == "win-dialog" {
            "#![deny(unsafe_code)]"
        } else {
            "#![forbid(unsafe_code)]"
        };
        for root_file in ["lib.rs", "main.rs"] {
            let path = root()
                .join("crates")
                .join(&krate)
                .join("src")
                .join(root_file);
            if path.is_file() {
                let text = read(&path);
                assert!(
                    code_lines(&text).any(|l| l.contains(want)),
                    "{} : `{want}` absent",
                    rel(&path)
                );
            }
        }
    }
}

#[test]
fn the_hal_trap_module_is_the_only_unsafe_allow_in_render() {
    let lib = read(&root().join("crates/render/src/lib.rs"));
    assert!(
        lib.contains("#[allow(unsafe_code)]\npub mod hal_trap;"),
        "render/src/lib.rs : `#[allow(unsafe_code)]` doit viser le seul module hal_trap"
    );
    assert_eq!(
        code_lines(&lib)
            .filter(|l| l.contains("allow(unsafe_code)"))
            .count(),
        1
    );
}

#[test]
fn d1_d2_no_rustflags_target_cpu_or_fast_math() {
    let config = read(&root().join(".cargo/config.toml"));
    let manifests = [
        read(&root().join("Cargo.toml")),
        read(&root().join("rust-toolchain.toml")),
    ];
    for forbidden in [
        "rustflags",
        "target-cpu",
        "target-feature",
        "fast-math",
        "fp-contract",
    ] {
        assert!(
            !toml_lines(&config).any(|l| l.contains(forbidden)),
            ".cargo/config.toml : `{forbidden}` (D1, D2)"
        );
        for m in &manifests {
            assert!(
                !toml_lines(m).any(|l| l.contains(forbidden)),
                "manifeste racine : `{forbidden}` (D1, D2)"
            );
        }
    }
    for krate in crate_dirs() {
        assert!(
            !root().join("crates").join(&krate).join(".cargo").exists(),
            "crates/{krate}/.cargo : configuration locale interdite (D1, D2)"
        );
    }
}

const TRANSCENDENTALS: &[&str] = &[
    "powf", "powi", "exp", "exp2", "exp_m1", "ln", "ln_1p", "log", "log2", "log10", "sin", "cos",
    "tan", "sin_cos", "asin", "acos", "atan", "atan2", "sinh", "cosh", "tanh", "asinh", "acosh",
    "atanh", "cbrt", "hypot", "mul_add",
];

#[test]
fn d3_clippy_disallows_transcendentals_mul_add_and_libm_fma() {
    let clippy = read(&root().join("clippy.toml"));
    for ty in ["f64", "f32"] {
        for f in TRANSCENDENTALS {
            let entry = format!("path = \"{ty}::{f}\"");
            assert!(
                clippy.contains(&entry),
                "clippy.toml : {ty}::{f} non interdit (D3)"
            );
        }
    }
    for f in ["libm::fma", "libm::fmaf"] {
        let entry = format!("path = \"{f}\"");
        assert!(
            clippy.contains(&entry),
            "clippy.toml : {f} non interdit (D1)"
        );
    }
}

#[test]
fn glam_uses_libm_not_the_platform_math() {
    let manifest = read(&root().join("Cargo.toml"));
    let glam = toml_lines(&manifest)
        .find(|l| l.starts_with("glam ="))
        .unwrap();
    assert!(
        glam.contains("\"libm\""),
        "glam sans la fonctionnalité `libm` (D3)"
    );
}

/// Crates qui lèvent l'interdiction : hors chemin déterministe (clippy.toml).
const LIFTED: &[&str] = &[
    "render",
    "navigation",
    "i18n",
    "ui",
    "win-dialog",
    "app",
    "lab",
];

/// Contenu des attributs `allow(...)` / `expect(...)` / `warn(...)` d'un fichier, commentaires exclus.
fn lint_attributes(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in code_lines(text) {
        for kind in ["allow(", "expect(", "warn("] {
            let mut rest = line;
            while let Some(i) = rest.find(kind) {
                if rest[..i].contains("#[") || rest[..i].contains("#![") {
                    let args = &rest[i + kind.len()..];
                    out.push(args.split(')').next().unwrap_or("").to_string());
                }
                rest = &rest[i + kind.len()..];
            }
        }
    }
    out
}

#[test]
fn d3_only_non_deterministic_crates_lift_the_disallowed_methods_lint() {
    // Clippy est lancé avec `-F clippy::disallowed_methods` sur les crates déterministes (CLAUDE.md) ; ce test
    // refuse en plus toute levée par `allow` ou `expect`, et les groupes `clippy::style` / `clippy::all`.
    for krate in crate_dirs() {
        for file in sources_of(&krate) {
            for attr in lint_attributes(&read(&file)) {
                for lint in attr.split(',').map(str::trim) {
                    assert!(
                        lint != "clippy::style" && lint != "clippy::all",
                        "{} : `{lint}` dans un attribut allow / expect (cache `disallowed_methods`)",
                        rel(&file)
                    );
                    if lint == "clippy::disallowed_methods" {
                        assert!(
                            LIFTED.contains(&krate.as_str()),
                            "{} : `clippy::disallowed_methods` levé hors de LIFTED (D3)",
                            rel(&file)
                        );
                    }
                }
            }
        }
    }
}

/// Crates du chemin déterministe : ni table de hachage (ordre d'itération, D5) ni horloge (D5).
const DETERMINISTIC: &[&str] = &[
    "sim", "procgen", "sim-cli", "coords", "model", "events", "content", "data", "scenario",
    "world",
];
const NON_DETERMINISTIC_TOKENS: &[&str] = &[
    "HashMap",
    "HashSet",
    "RandomState",
    "Instant",
    "SystemTime",
    "thread_rng",
];
/// D4 : dans un fichier qui utilise `par_*` (rayon), une réduction `sum` / `reduce` a un ordre variable.
const PARALLEL_REDUCTIONS: &[&str] = &["sum", "reduce"];

/// Horloges : seules levées par l'exemption de `bench`.
const CLOCK_TOKENS: &[&str] = &["Instant", "SystemTime"];
/// Fichier qui chronomètre lui-même chaque configuration (CA-23, `wallS` et accélération) : mesure de performance d'un
/// outil CLI, hors du calcul des états (les hachages D7 n'en dépendent pas). L'exemption ne lève QUE l'horloge : tables de
/// hachage, `thread_rng` et la règle `par_` (D4) restent appliquées à ce fichier.
const CLOCK_EXEMPT: &str = "crates/sim-cli/src/bench_cmd.rs";

/// Jetons interdits dans le fichier `rel_path` d'un crate déterministe.
fn tokens_forbidden_in(rel_path: &str) -> Vec<&'static str> {
    NON_DETERMINISTIC_TOKENS
        .iter()
        .copied()
        .filter(|t| rel_path != CLOCK_EXEMPT || !CLOCK_TOKENS.contains(t))
        .collect()
}

#[test]
fn the_bench_exemption_lifts_the_clock_only() {
    let bench = tokens_forbidden_in(CLOCK_EXEMPT);
    for kept in ["HashMap", "HashSet", "RandomState", "thread_rng"] {
        assert!(
            bench.contains(&kept),
            "{kept} doit rester interdit dans bench_cmd.rs"
        );
    }
    for lifted in CLOCK_TOKENS {
        assert!(
            !bench.contains(lifted),
            "{lifted} est exempté pour bench_cmd.rs"
        );
    }
    assert_eq!(
        tokens_forbidden_in("crates/sim/src/lib.rs").len(),
        NON_DETERMINISTIC_TOKENS.len()
    );
    // Un fichier synthétique qui utilise une table de hachage est refusé même sous l'exemption.
    let synthetic = "let m: HashMap<u8, u8> = HashMap::new();
let t = Instant::now();";
    let hits: Vec<_> = bench
        .iter()
        .filter(|t| code_lines(synthetic).any(|l| has_token(l, t)))
        .collect();
    assert_eq!(hits, [&"HashMap"]);
}

#[test]
fn d4_d5_no_hash_table_clock_or_parallel_reduction_in_deterministic_crates() {
    for krate in DETERMINISTIC {
        for file in sources_of(krate) {
            let r = rel(&file);
            // Le fil de simulation (hôte) mesure du temps réel ; ses sorties passent par `SimClock` (P4). Le module
            // est découpé depuis P5d : `host.rs` et ses sous-modules `host/` (commandes d'événement), rien d'autre.
            if r == "crates/world/src/host.rs" || r.starts_with("crates/world/src/host/") {
                continue;
            }
            let text = read(&file);
            for token in tokens_forbidden_in(&r) {
                assert!(
                    !code_lines(&text).any(|l| has_token(l, token)),
                    "{r} : `{token}` interdit sur le chemin déterministe (D5)"
                );
            }
            if code_lines(&text).any(|l| l.contains("par_")) {
                for token in PARALLEL_REDUCTIONS {
                    assert!(
                        !code_lines(&text).any(|l| has_token(l, token)),
                        "{r} : `{token}` dans un fichier parallèle (D4 : somme en ordre d'indice)"
                    );
                }
            }
        }
    }
}

/// Attribut de squelette : permis dans un fichier de module qui contient des stubs, nulle part ailleurs (M2).
const SKELETON_LINT: &str = "unused_variables";

fn has_skeleton_attribute(text: &str) -> bool {
    code_lines(text).any(|l| {
        let l = l.trim_start();
        l.starts_with("#![expect(") && l.contains(SKELETON_LINT)
    })
}

#[test]
fn skeleton_attribute_is_never_in_a_crate_root() {
    for krate in crate_dirs() {
        for root_file in ["lib.rs", "main.rs"] {
            let path = root()
                .join("crates")
                .join(&krate)
                .join("src")
                .join(root_file);
            if path.is_file() {
                assert!(
                    !has_skeleton_attribute(&read(&path)),
                    "{} : attribut de squelette dans un lib.rs / main.rs",
                    rel(&path)
                );
            }
        }
    }
}

#[test]
fn skeleton_attribute_only_in_files_with_stubs() {
    for file in all_rust_files() {
        let text = read(&file);
        if has_skeleton_attribute(&text) {
            let has_stub =
                code_lines(&text).any(|l| l.contains("unimplemented!(") || l.contains("todo!("));
            assert!(
                has_stub,
                "{} : attribut de squelette sans unimplemented!( ni todo!(",
                rel(&file)
            );
        }
    }
}

/// T-E3 (CA-13) : aucune attente GPU sans borne dans `render`, `app` et `lab`. Le prototype attendait la fin du device sans
/// délai à la fin du run (`wait_indefinitely`) : un pilote bloqué y suspendait le processus jusqu'au chien de garde.
/// Toute attente de `Device::poll` doit porter un délai (`GPU_WAIT_TIMEOUT`), de sorte qu'un blocage soit rendu à
/// l'appelant puis diagnostiqué par le journal de phase.
#[test]
fn t_e3_gpu_waits_are_bounded() {
    for krate in ["render", "app", "lab"] {
        for path in sources_of(krate) {
            let text = read(&path);
            for (n, line) in code_lines(&text).enumerate() {
                // Un alias ou un import de `PollType::Wait` contournerait la vérification ci-dessous.
                assert!(
                    !(line.contains("PollType as")
                        || (line.trim_start().starts_with("use ") && line.contains("PollType::"))),
                    "{}:{} : alias ou import de `PollType` interdit (attente GPU non vérifiable)",
                    rel(&path),
                    n + 1
                );
                assert!(
                    !has_token(line, "wait_indefinitely"),
                    "{}:{} : attente GPU sans borne (wait_indefinitely)",
                    rel(&path),
                    n + 1
                );
            }
            // Un `PollType::Wait { ... }` doit contenir `timeout: Some(...)` avant son accolade fermante.
            let code: String = code_lines(&text).collect::<Vec<_>>().join("\n");
            for (at, _) in code.match_indices("PollType::Wait") {
                let rest = &code[at..];
                let block = &rest[..rest.find('}').unwrap_or(rest.len())];
                assert!(
                    block.contains("timeout: Some("),
                    "{} : `PollType::Wait` sans délai : {block}",
                    rel(&path)
                );
            }
        }
    }
}
