//! D138 : garde du découpage de la suite en deux niveaux (courant / lent), défini dans `.config/nextest.toml`.
//!
//! Le niveau lent (tests de plus de 60 s, tests qui doivent tourner seuls) est exclu du profil par défaut par son
//! `default-filter`. Sans garde, une édition du fichier pourrait vider la liste, retirer l'exclusion, ou laisser un nom de test
//! périmé (renommage) qui retomberait en silence dans le niveau courant. Ces tests lisent le fichier comme du texte : ils ne
//! lancent pas nextest (la couverture des deux niveaux est mesurée par `cargo nextest list`, voir `measurements/4a-bis/`).

use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Texte de `.config/nextest.toml`, fins de ligne normalisées en LF.
fn config() -> String {
    fs::read_to_string(root().join(".config/nextest.toml"))
        .expect("`.config/nextest.toml` lisible")
        .replace("\r\n", "\n")
}

/// Contenu de `default-filter = '''...'''` du profil par défaut (le seul de la config).
fn default_filter(cfg: &str) -> String {
    let assignments: Vec<&str> = cfg
        .lines()
        .filter(|l| l.trim_start().starts_with("default-filter"))
        .collect();
    assert_eq!(
        assignments,
        ["default-filter = '''"],
        "un seul `default-filter`, en chaîne multiligne : le niveau lent est défini en un seul endroit"
    );
    // Il doit appartenir au profil par défaut : la dernière section ouverte avant lui est `[profile.default]`.
    let at = cfg.find("default-filter = '''").expect("présent");
    let section = cfg[..at]
        .lines()
        .rfind(|l| l.starts_with('['))
        .expect("une section avant le filtre");
    assert_eq!(
        section, "[profile.default]",
        "le `default-filter` doit être celui du profil par défaut"
    );
    let body = &cfg[at + "default-filter = '''".len()..];
    let end = body.find("'''").expect("chaîne multiligne fermée");
    body[..end].to_string()
}

/// Une entrée exacte : `(binary_id(=binaire) & test(=nom))`.
type Entry = (String, String);

/// Entrées d'une expression `(binary_id(=X) & test(=N)) | (binary_id(=Y) & test(=M)) ...`. Tout autre motif (sous-chaîne
/// `test(x)` seul, par exemple) est refusé : un motif par sous-chaîne attrape aussi des tests `#[ignore]` (D138, revue 4a-bis).
fn entries(expr: &str) -> Vec<Entry> {
    expr.split(" | ")
        .filter(|part| !part.trim().is_empty())
        .map(|part| {
            let p = part.trim().trim_start_matches('|').trim();
            let inner = p
                .strip_prefix("(binary_id(=")
                .and_then(|r| r.strip_suffix("))"))
                .unwrap_or_else(|| {
                    panic!("entrée exacte `(binary_id(=...) & test(=...))` attendue, trouvé `{p}`")
                });
            let (binary, name) = inner
                .split_once(") & test(=")
                .unwrap_or_else(|| panic!("`) & test(=` attendu dans `{p}`"));
            assert!(
                !binary.is_empty() && !name.is_empty(),
                "binaire ou nom vide dans `{p}`"
            );
            (binary.to_string(), name.to_string())
        })
        .collect()
}

/// Lignes d'entrées du `default-filter` : la dernière est celle des tests qui tournent seuls, les autres sont les tests
/// de plus de 60 s (une entrée par ligne). Renvoie `(longs, seuls)`.
fn tiers(filter: &str) -> (Vec<Entry>, Vec<Entry>) {
    let mut lines: Vec<&str> = filter
        .lines()
        .filter(|l| l.contains("binary_id(="))
        .collect();
    let alone_line = lines.pop().expect("au moins la ligne des tests seuls");
    let long: Vec<Entry> = lines.iter().flat_map(|l| entries(l)).collect();
    // Hors de ces lignes, il ne doit rien rester que `not (` et `)` : pas de motif en sous-chaîne caché ailleurs.
    let others: Vec<&str> = filter
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.contains("binary_id(="))
        .collect();
    assert_eq!(
        others,
        ["not (", ")"],
        "le `default-filter` ne contient que `not (`, les entrées exactes et `)`"
    );
    (long, entries(alone_line))
}

/// Vrai si la parenthèse ouverte par `not (` est refermée par la toute dernière, sans rien après.
fn not_group_closes_at_the_end(filter: &str) -> bool {
    let t = filter.trim();
    let Some(rest) = t.strip_prefix("not (") else {
        return false;
    };
    let mut depth = 1_i32;
    for (i, c) in rest.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return i == rest.len() - 1;
                }
            }
            _ => {}
        }
    }
    false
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

/// Le test `(binary, name)` existe-t-il dans la bonne crate (`pandora-x` : `crates/x/`) ?
/// - `pandora-x::stem` : fonction dans `crates/x/tests/stem.rs` ;
/// - `pandora-x` : test de la lib, dans `crates/x/src/`, dont chaque segment de module du nom est un composant du chemin du
///   fichier ou un `mod segment` du fichier.
fn test_exists(binary: &str, name: &str) -> bool {
    let (krate, stem) = match binary.split_once("::") {
        Some((k, s)) => (k, Some(s)),
        None => (binary, None),
    };
    let dir = krate
        .strip_prefix("pandora-")
        .unwrap_or_else(|| panic!("binaire `{binary}` : préfixe `pandora-` attendu"));
    let crate_root = root().join("crates").join(dir);
    let mut files = Vec::new();
    rust_files(
        &crate_root.join(if stem.is_some() { "tests" } else { "src" }),
        &mut files,
    );
    let mut segments: Vec<&str> = name.split("::").collect();
    let leaf = segments.pop().expect("nom non vide");
    // Modules déclarés dans la crate (y compris par `#[path]` depuis un autre fichier, comme `chord_tests`).
    let declared: String = if stem.is_some() {
        String::new()
    } else {
        files
            .iter()
            .map(|f| fs::read_to_string(f).unwrap())
            .collect::<Vec<_>>()
            .join("\n")
    };
    files.iter().any(|f| {
        if stem.is_some_and(|s| f.file_stem().is_none_or(|x| x != s)) {
            return false;
        }
        if !fs::read_to_string(f)
            .unwrap()
            .contains(&format!("fn {leaf}("))
        {
            return false;
        }
        if stem.is_some() {
            return segments.is_empty();
        }
        let rel = f.strip_prefix(&crate_root).unwrap();
        segments.iter().all(|seg| {
            rel.components().any(|c| {
                Path::new(c.as_os_str())
                    .file_stem()
                    .is_some_and(|x| x == *seg)
            }) || declared.contains(&format!("mod {seg}"))
        })
    })
}

#[test]
fn the_default_profile_excludes_a_non_empty_slow_tier() {
    let cfg = config();
    let filter = default_filter(&cfg);
    let trimmed = filter.trim_start();
    assert!(
        trimmed.starts_with("not ("),
        "le profil par défaut doit EXCLURE le niveau lent (`not ( ... )`), trouvé : {}",
        trimmed.lines().next().unwrap_or("")
    );
    assert!(
        not_group_closes_at_the_end(&filter),
        "la dernière `)` doit fermer le `not (` d'ouverture, sans rien après : parenthèses déséquilibrées ou texte en trop"
    );
    let (long, alone) = tiers(&filter);
    assert!(
        !long.is_empty(),
        "la liste des tests de plus de 60 s est vide : le découpage D138 a disparu"
    );
    assert!(
        !alone.is_empty(),
        "la liste des tests qui tournent seuls est vide dans le niveau lent"
    );
    let mut all: Vec<&Entry> = long.iter().chain(alone.iter()).collect();
    all.sort();
    let before = all.len();
    all.dedup();
    assert_eq!(before, all.len(), "entrée en double dans la liste");
}

#[test]
fn every_slow_test_still_exists_under_the_name_of_the_list() {
    let cfg = config();
    let (long, alone) = tiers(&default_filter(&cfg));
    for (binary, name) in long.iter().chain(alone.iter()) {
        assert!(
            test_exists(binary, name),
            "test lent `{binary} {name}` introuvable dans sa crate (renommé, déplacé ou supprimé ?) : il retomberait dans le niveau courant"
        );
    }
}

#[test]
fn the_tests_that_must_run_alone_are_all_in_the_slow_tier() {
    let cfg = config();
    let (_, in_filter) = tiers(&default_filter(&cfg));
    let override_line = cfg
        .lines()
        .find(|l| l.starts_with("filter = '"))
        .expect("le filtre de l'override `threads-required`");
    let inner = override_line
        .strip_prefix("filter = '")
        .and_then(|l| l.strip_suffix('\''))
        .expect("filtre entre apostrophes");
    let in_override = entries(inner);
    assert!(!in_override.is_empty());
    assert_eq!(
        in_override, in_filter,
        "les tests qui tournent seuls (override `threads-required`) doivent être exactement ceux du niveau lent"
    );
    assert!(
        cfg.contains("threads-required = \"num-cpus\""),
        "l'override `threads-required = \"num-cpus\"` a disparu"
    );
}
