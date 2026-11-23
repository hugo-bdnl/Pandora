//! ENF-14 / CA-04 : chaque fichier sous `assets/` et `data/` a une entrée dans `assets/LICENSES.md`.
//!
//! Convention : une entrée est une ligne de tableau Markdown dont la PREMIERE cellule contient un chemin entre
//! accents graves, relatif à la racine du dépôt ; `*` remplace une suite de caractères dans un segment de chemin.
//! Les fichiers sont ceux du disque (pas de git) : les `.ktx2` et `.pandora-save` générés hors git sont livrés.
//! Exclus : `assets/LICENSES.md` et les `README.md`. Les motifs hors `assets/` et `data/` sont ignorés.
//! Un motif sous `assets/` ou `data/` qui ne correspond à rien est une erreur, sauf extensions générées.
//! `PANDORA_LICENSES_PATH` remplace le fichier de licences (contrôle manuel d'un brouillon uniquement).

use std::fs;
use std::path::{Path, PathBuf};

const ROOTS: [&str; 2] = ["assets", "data"];
/// Emplacements générés hors git (`.gitignore` : `/data/testmasses/full/`, `/assets/textures/*.ktx2`,
/// `/data/saves/*.pandora-save`) : absents d'un clone propre, donc un motif qui les vise n'est jamais périmé.
/// Triplets (préfixe, suffixe) ; un suffixe vide accepte tout le dossier.
const GENERATED_LOCATIONS: [(&str, &str); 3] = [
    ("data/testmasses/full/", ""),
    ("assets/textures/", ".ktx2"),
    ("data/saves/", ".pandora-save"),
];
const LICENSES_REL: &str = "assets/LICENSES.md";

/// Cellules d'une ligne de tableau (`None` si ce n'est pas une ligne de tableau). `\|` ne sépare pas.
fn split_row(line: &str) -> Option<Vec<String>> {
    let t = line.trim();
    if !t.starts_with('|') {
        return None;
    }
    let mut cells = vec![String::new()];
    let mut chars = t[1..].chars().peekable();
    while let Some(c) = chars.next() {
        let last = cells.last_mut()?;
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                chars.next();
                last.push('|');
            }
            '|' => cells.push(String::new()),
            _ => last.push(c),
        }
    }
    Some(cells)
}

/// Segments entre accents graves d'une cellule (segments de rang impair), sans espaces de bord, non vides.
/// Un accent grave non fermé n'ouvre pas de segment.
fn backticked(cell: &str) -> Vec<String> {
    let parts: Vec<&str> = cell.split('`').collect();
    let closed = if parts.len().is_multiple_of(2) {
        parts.len() - 1
    } else {
        parts.len()
    }; // longueur paire : accent final non fermé
    parts[..closed]
        .iter()
        .enumerate()
        .filter(|(i, _)| i % 2 == 1)
        .map(|(_, s)| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Motifs de chemin de la première colonne de tous les tableaux du texte.
fn parse_entries(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(split_row)
        .filter_map(|cells| cells.into_iter().next())
        .flat_map(|first| backticked(&first))
        .collect()
}

/// Correspondance d'un segment avec un motif où `*` remplace n'importe quelle suite (éventuellement vide).
fn segment_matches(pattern: &str, name: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return pattern == name;
    }
    let (first, last) = (parts[0], parts[parts.len() - 1]);
    if name.len() < first.len() + last.len() || !name.starts_with(first) || !name.ends_with(last) {
        return false;
    }
    let mut rest = &name[first.len()..name.len() - last.len()];
    for mid in &parts[1..parts.len() - 1] {
        match rest.find(mid) {
            Some(i) => rest = &rest[i + mid.len()..],
            None => return false,
        }
    }
    true
}

/// Correspondance d'un chemin complet : même nombre de segments, `*` ne franchit jamais un `/`.
fn path_matches(pattern: &str, path: &str) -> bool {
    let (p, f): (Vec<&str>, Vec<&str>) = (pattern.split('/').collect(), path.split('/').collect());
    p.len() == f.len() && p.iter().zip(&f).all(|(a, b)| segment_matches(a, b))
}

fn in_scope(pattern: &str) -> bool {
    ROOTS.iter().any(|r| pattern.starts_with(&format!("{r}/")))
}

fn is_generated(pattern: &str) -> bool {
    GENERATED_LOCATIONS
        .iter()
        .any(|(dir, ext)| pattern.starts_with(dir) && pattern.ends_with(ext))
}

/// Fichiers non couverts et motifs périmés.
fn audit(entries: &[String], files: &[String]) -> (Vec<String>, Vec<String>) {
    let scoped: Vec<&String> = entries.iter().filter(|e| in_scope(e)).collect();
    let uncovered = files
        .iter()
        .filter(|f| !scoped.iter().any(|p| path_matches(p, f)))
        .cloned()
        .collect();
    let stale = scoped
        .iter()
        .filter(|p| !is_generated(p) && !files.iter().any(|f| path_matches(p, f)))
        .map(|p| (*p).clone())
        .collect();
    (uncovered, stale)
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn collect(dir: &Path, rel: &str, out: &mut Vec<String>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("lecture de {} : {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("entrée de {} : {e}", dir.display()))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let rel_path = format!("{rel}/{name}");
        let kind = entry
            .file_type()
            .map_err(|e| format!("type de {rel_path} : {e}"))?;
        if kind.is_dir() {
            collect(&entry.path(), &rel_path, out)?;
        } else if kind.is_file() && name != "README.md" && rel_path != LICENSES_REL {
            out.push(rel_path);
        }
    }
    Ok(())
}

/// Fichiers réels sous `assets/` et `data/` (les dossiers absents sont ignorés), triés.
fn disk_files(root: &Path) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for r in ROOTS {
        if root.join(r).is_dir() {
            collect(&root.join(r), r, &mut out)?;
        }
    }
    out.sort();
    Ok(out)
}

/// Fichier de licences contrôlé : `PANDORA_LICENSES_PATH` s'il est posé, sinon `assets/LICENSES.md`.
fn licences_path(root: &Path) -> PathBuf {
    std::env::var_os("PANDORA_LICENSES_PATH").map_or_else(|| root.join(LICENSES_REL), PathBuf::from)
}

fn licences_text(root: &Path) -> Result<String, String> {
    let path = licences_path(root);
    fs::read_to_string(&path).map_err(|e| format!("lecture de {} : {e}", path.display()))
}

fn bullet_list(items: &[String]) -> String {
    items.iter().map(|i| format!("\n  - {i}")).collect()
}

#[test]
fn enf14_every_asset_and_data_file_is_licensed() {
    let root = root();
    let text = licences_text(&root).unwrap_or_else(|e| panic!("{e}"));
    let checked = licences_path(&root);
    println!(
        "ENF-14 : fichier de licences contrôlé : {}",
        checked.display()
    );
    let files = disk_files(&root).unwrap_or_else(|e| panic!("{e}"));
    let entries = parse_entries(&text);
    assert!(
        !entries.is_empty(),
        "aucune entrée de licence reconnue (première colonne, chemin entre accents graves)"
    );
    let (uncovered, stale) = audit(&entries, &files);
    let mut report = String::new();
    if !uncovered.is_empty() {
        report += &format!(
            "\n{} fichier(s) sans entrée de licence :{}",
            uncovered.len(),
            bullet_list(&uncovered)
        );
    }
    if !stale.is_empty() {
        report += &format!(
            "\n{} motif(s) périmé(s), sans fichier correspondant :{}",
            stale.len(),
            bullet_list(&stale)
        );
    }
    assert!(
        report.is_empty(),
        "ENF-14 / CA-04 ({}) :{report}",
        checked.display()
    );
}

#[cfg(test)]
mod parser {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn glob_star_stays_within_a_segment() {
        assert!(path_matches(
            "data/ephemeris/*.json",
            "data/ephemeris/1976.json"
        ));
        assert!(!path_matches(
            "data/ephemeris/*.json",
            "data/ephemeris/sub/1976.json"
        ));
        assert!(!path_matches("data/*.json", "data/ephemeris/1976.json"));
        assert!(!path_matches(
            "data/ephemeris/*.json",
            "data/ephemeris/1976.txt"
        ));
        assert!(path_matches("a/*", "a/x"));
        assert!(path_matches("a/*b*c", "a/xbyc"));
        assert!(!path_matches("a/*b*c", "a/xcyb"));
        assert!(path_matches("a/x*", "a/x"), "le joker peut être vide");
        assert!(
            !path_matches("a/ab*ba", "a/aba"),
            "préfixe et suffixe ne se chevauchent pas"
        );
    }

    #[test]
    fn exact_path_matches_only_itself() {
        assert!(path_matches(
            "assets/textures/earth.ktx2",
            "assets/textures/earth.ktx2"
        ));
        assert!(!path_matches(
            "assets/textures/earth.ktx2",
            "assets/textures/earth_night.ktx2"
        ));
        assert!(!path_matches(
            "textures/earth.ktx2",
            "assets/textures/earth.ktx2"
        ));
    }

    #[test]
    fn row_takes_first_cell_only() {
        let t = "| `assets/a.webp` | `assets/b.webp` | CC0 |";
        assert_eq!(parse_entries(t), s(&["assets/a.webp"]));
    }

    #[test]
    fn non_table_backticks_are_ignored() {
        let t = "Voir `assets/x.png` ici.\n- `data/y.json`\n`data/z.json` | autre";
        assert!(parse_entries(t).is_empty());
    }

    #[test]
    fn header_and_separator_rows_yield_nothing() {
        let t = "| File | Licence |\n|---|---|\n| `data/a.json` | MIT |";
        assert_eq!(parse_entries(t), s(&["data/a.json"]));
    }

    #[test]
    fn escaped_pipe_does_not_split_cell() {
        let t = r"| `data/a\|b.json` | CC0 |";
        assert_eq!(parse_entries(t), s(&["data/a|b.json"]));
        let t2 = r"| prose \| `data/c.json` | CC0 |";
        assert_eq!(parse_entries(t2), s(&["data/c.json"]));
    }

    #[test]
    fn several_backticked_paths_in_first_cell_all_count() {
        let t = "| `data/a.json`, `data/b.json` | CC0 |";
        assert_eq!(parse_entries(t), s(&["data/a.json", "data/b.json"]));
    }

    #[test]
    fn unbalanced_backtick_is_not_an_entry() {
        assert!(parse_entries("| `data/a.json | CC0 |").is_empty());
        assert_eq!(
            parse_entries("| `data/a.json` `oops | CC0 |"),
            s(&["data/a.json"])
        );
    }

    #[test]
    fn indented_row_and_empty_first_cell() {
        assert_eq!(
            parse_entries("  | `data/a.json` | x |"),
            s(&["data/a.json"])
        );
        assert!(parse_entries("| | `data/a.json` |").is_empty());
    }

    #[test]
    fn audit_reports_uncovered_and_stale() {
        let entries = s(&[
            "data/a/*.json",
            "data/gone.json",
            "assets/textures/*.ktx2",
            "proto/x.proto",
            "textures/o.webp",
        ]);
        let files = s(&["data/a/1.json", "data/b/2.json"]);
        let (uncovered, stale) = audit(&entries, &files);
        assert_eq!(uncovered, s(&["data/b/2.json"]));
        assert_eq!(
            stale,
            s(&["data/gone.json"]),
            "generated and out-of-scope patterns are never stale"
        );
    }

    #[test]
    fn pattern_under_generated_location_is_not_stale_when_dir_absent() {
        let entries = s(&[
            "data/testmasses/full/*.bin",
            "data/testmasses/full/index.json",
            "assets/textures/*.ktx2",
            "data/saves/*.pandora-save",
            "data/testmasses/index.json",
            "assets/textures/gone.webp",
            "data/saves/gone.json",
        ]);
        let (uncovered, stale) = audit(&entries, &[]);
        assert!(uncovered.is_empty());
        assert_eq!(
            stale,
            s(&[
                "data/testmasses/index.json",
                "assets/textures/gone.webp",
                "data/saves/gone.json"
            ])
        );
    }
}
