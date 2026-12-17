//! Lot 1b d'E1.2, CA-114 (c) : tableau des géocroiseurs du jeu de masses-tests, écart de position avec et sans J2 terrestre
//! (D113) et contre Horizons, à + 1 an et + 10 ans. Mesure, pas un seuil : le tableau est présenté à l'owner (lot 4e).
//!
//! Protocole :
//! - jeu : `data/testmasses/full/` (10 000 objets) ; géocroiseurs = populations `neo` et `pha` de l'index, astéroïdes ;
//! - départ : état Horizons stocké à 2026-07-02 00:00 TDB (les époques annuelles des astéroïdes sont au 2 juillet, règle de
//!   l'index) ; arrivées : états Horizons stockés à 2027-07-02 (+ 1 an) et 2036-07-02 (+ 10 ans) : **la référence est
//!   Horizons**, jamais le simulateur ;
//! - modèle : chemin de production de la scène à 26 corps (massif intégré en un bloc, 1PN solaire, `ProductModel`), en trois
//!   variantes : `sans` (aucun terme zonal), `J2T` (J2 de la Terre seule, D113), `prod` (les 8 corps aplatis de la scène,
//!   ce que le produit applique) ;
//! - sortie : `ca114c-geocroiseurs.csv` (une ligne par objet) et `ca114c-geocroiseurs.md` (distribution et pires objets), écrits
//!   **hors des fichiers suivis** : dans le dossier de la variable d'environnement `PANDORA_CA114C_OUT_DIR` si elle est posée,
//!   sinon dans `target/ca114c/` (non versionné). Les fichiers suivis `measurements/e12-1b/ca114c-geocroiseurs.{csv,md}` sont
//!   la référence archivée (avec la lecture écrite à la main) : le test ne les touche jamais (D5 de la recette 4a). Pour mettre
//!   la référence à jour, copier la sortie à la main et refaire la « Lecture ».
//!
//! Lancement (jeu complet requis, voir `docs` du lot) :
//! `cargo nextest run -p pandora-world --locked --release --run-ignored only -E 'test(ca114c)'`.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use pandora_data::testmasses::{TestMassKind, TestMassSet, load_index_of, load_year};
use pandora_data::{DataRoot, DataSet, calendar, initial_conditions, load, locate_root};
use pandora_model::StateVector;
use pandora_sim::constants::GM_SUN_M3_PER_S2;
use pandora_sim::{State, ZonalField, kepler};
use pandora_world::WorldError;
use pandora_world::region::testmass_start::{MassiveExtension, propagate_test_masses_with};

type Series = (&'static str, usize, Box<dyn Fn(&Row) -> f64>);

fn real() -> (DataRoot, DataSet) {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = locate_root(Some(&dir), Path::new(".")).expect("racine des données");
    let ds = load(&root).expect("chargement");
    (root, ds)
}

/// Modèle de massif de la scène à 26 corps avec un champ zonal imposé (`None` : celui de la scène, c'est le produit).
struct Variant {
    zonal: Option<Arc<ZonalField>>,
}

impl MassiveExtension for Variant {
    fn extend(&self, _node_tdb_s: f64, _massive: &mut State) -> Result<(), WorldError> {
        Ok(())
    }
    fn zonal(&self) -> Option<Arc<ZonalField>> {
        self.zonal.clone()
    }
}

fn gap(a: [f64; 3], b: [f64; 3]) -> f64 {
    {
        let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
    }
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let rank = (p * (sorted.len() - 1) as f64).round() as usize;
    sorted[rank.min(sorted.len() - 1)]
}

struct Row {
    designation: String,
    population: String,
    q_au: f64,
    /// `[sans, J2T, prod]` contre Horizons ; `j2` : |J2T - sans| ; `prod_j2` : |prod - sans| ; pour + 1 an puis + 10 ans.
    vs_horizons: [[f64; 3]; 2],
    j2_effect: [f64; 2],
    prod_effect: [f64; 2],
}

#[test]
#[ignore = "jeu complet data/testmasses/full/ : voir l'en-tête du fichier"]
fn ca114c_near_earth_objects_with_and_without_the_earth_j2() {
    // Validé d'abord : une variable d'environnement invalide doit échouer avant les 30 s de calcul.
    let out_dir = output_dir();
    let (root, ds) = real();
    let index = load_index_of(&root, &ds.sources, TestMassSet::Full).expect("index de full/");
    assert_eq!(
        index.set,
        TestMassSet::Full,
        "jeu complet exigé, pas de repli"
    );
    // Époque annuelle des astéroïdes : le 2 juillet 00:00 TDB (`epochs.asteroid_rule` de l'index).
    let july_2 = |y: i32| {
        let leap = if calendar::days_in_year(y) == 366 {
            1.0
        } else {
            0.0
        };
        calendar::jan_1_tdb_s(y) + (182.0 + leap) * pandora_sim::constants::DAY_S
    };
    let t0 = july_2(2026);
    let ends = [july_2(2027), july_2(2036)];
    let years = [2026, 2027, 2036].map(|y| load_year(&root, y, &index).expect("fichier annuel"));
    let epoch_state = |year: usize, id, t: f64| -> Option<StateVector> {
        years[year].objects[&id]
            .iter()
            .find(|e| e.t_tdb_s == t)
            .map(|e| e.state)
    };
    // Soleil à T0 (états barycentriques) pour les éléments héliocentriques ; les 26 corps à l'ancre (nœud du jour).
    let init = initial_conditions(&root, &ds, t0).expect("conditions");
    let sun = init.objects[0].1;
    let mut selected = Vec::new();
    let mut skipped = 0;
    for (k, e) in index.entries.iter().enumerate() {
        if !matches!(e.population.as_str(), "neo" | "pha") || e.kind != TestMassKind::Asteroid {
            continue;
        }
        let (Some(s0), Some(h1), Some(h10)) = (
            epoch_state(0, e.id, t0),
            epoch_state(1, e.id, ends[0]),
            epoch_state(2, e.id, ends[1]),
        ) else {
            skipped += 1;
            continue;
        };
        let rel = |s: &StateVector| {
            (
                [0, 1, 2].map(|c| s.position_m[c] - sun.position_m[c]),
                [0, 1, 2].map(|c| s.velocity_m_per_s[c] - sun.velocity_m_per_s[c]),
            )
        };
        let (r, v) = rel(&s0);
        let q_au = kepler::elements_from_state(r, v, GM_SUN_M3_PER_S2, t0).map_or(f64::NAN, |el| {
            el.a_m * (1.0 - el.e) / pandora_sim::constants::AU_M
        });
        selected.push((k, s0, [h1, h10], q_au));
    }
    println!(
        "géocroiseurs : {} objets retenus, {skipped} sans les trois époques annuelles",
        selected.len()
    );
    assert!(
        selected.len() > 500,
        "trop peu de géocroiseurs : {}",
        selected.len()
    );
    // Champ de la Terre seule sur les corps de la scène à 26 corps ; champ vide = « sans ».
    let ids: Vec<_> = init.objects.iter().map(|(o, _)| o.id).collect();
    let earth: Vec<_> = init
        .oblate
        .iter()
        .filter(|b| b.horizons_id == "399")
        .cloned()
        .collect();
    let earth_only = pandora_world::zonal::zonal_field_for_ids(&ids, &earth)
        .expect("champ")
        .expect("la Terre est aplatie");
    let variants = [
        Variant {
            zonal: Some(Arc::new(ZonalField::default())),
        },
        Variant {
            zonal: Some(earth_only),
        },
        Variant { zonal: None },
    ];
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let starts: Vec<StateVector> = selected.iter().map(|s| s.1).collect();
    // sortie[variante][horizon][objet]
    let mut out = vec![vec![Vec::new(); 2]; 3];
    for (vi, variant) in variants.iter().enumerate() {
        for (hi, end) in ends.iter().enumerate() {
            let t = std::time::Instant::now();
            out[vi][hi] =
                propagate_test_masses_with(&root, &ds, t0, &starts, *end, threads, variant)
                    .unwrap_or_else(|e| {
                        panic!("propagation (variante {vi}, horizon {hi}) : {e:?}")
                    });
            println!(
                "variante {vi}, horizon {hi} : {} objets en {:.1} s",
                starts.len(),
                t.elapsed().as_secs_f64()
            );
        }
    }
    let rows: Vec<Row> = selected
        .iter()
        .enumerate()
        .map(|(i, (k, _, horizons, q_au))| {
            let e = &index.entries[*k];
            let mut vs = [[0.0; 3]; 2];
            let (mut j2, mut prod) = ([0.0; 2], [0.0; 2]);
            for hi in 0..2 {
                for vi in 0..3 {
                    vs[hi][vi] = gap(out[vi][hi][i].position_m, horizons[hi].position_m);
                }
                j2[hi] = gap(out[1][hi][i].position_m, out[0][hi][i].position_m);
                prod[hi] = gap(out[2][hi][i].position_m, out[0][hi][i].position_m);
            }
            Row {
                designation: e.designation.clone(),
                population: e.population.clone(),
                q_au: *q_au,
                vs_horizons: vs,
                j2_effect: j2,
                prod_effect: prod,
            }
        })
        .collect();
    write_outputs(&out_dir, &rows, selected.len(), skipped);
}

/// Racine du dépôt, sans `..` (`crates/world` moins deux niveaux).
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("racine du dépôt")
        .to_path_buf()
}

fn normalized(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/").to_lowercase()
}

/// Valide `PANDORA_CA114C_OUT_DIR` : non vide, absolu, sans `..`, et s'il est dans le dépôt, sous `target/`. Un dossier suivi
/// (`measurements/`, `crates/`...) est refusé : D5 de la recette 4a.
fn checked_out_dir(value: &std::ffi::OsStr, root: &Path) -> Result<PathBuf, String> {
    if value.is_empty() {
        return Err(
            "PANDORA_CA114C_OUT_DIR est vide : poser un chemin absolu ou retirer la variable"
                .into(),
        );
    }
    let dir = PathBuf::from(value);
    if !dir.is_absolute() {
        return Err(format!(
            "PANDORA_CA114C_OUT_DIR doit être absolu : {}",
            dir.display()
        ));
    }
    if dir
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(format!(
            "PANDORA_CA114C_OUT_DIR ne doit pas contenir `..` : {}",
            dir.display()
        ));
    }
    let (d, r) = (normalized(&dir), normalized(root));
    let inside_repo = d == r || d.starts_with(&format!("{r}/"));
    let under_target = d == format!("{r}/target") || d.starts_with(&format!("{r}/target/"));
    if inside_repo && !under_target {
        return Err(format!(
            "PANDORA_CA114C_OUT_DIR est dans le dépôt hors de `target/` (fichiers suivis) : {}",
            dir.display()
        ));
    }
    Ok(dir)
}

/// Dossier de sortie : `PANDORA_CA114C_OUT_DIR` (validé), sinon `target/ca114c/` de la racine du dépôt. Jamais un dossier suivi.
fn output_dir() -> PathBuf {
    match std::env::var_os("PANDORA_CA114C_OUT_DIR") {
        Some(v) => checked_out_dir(&v, &repo_root()).unwrap_or_else(|e| panic!("{e}")),
        None => repo_root().join("target/ca114c"),
    }
}

fn write_outputs(dir: &Path, rows: &[Row], n: usize, skipped: usize) {
    let dir = dir.to_path_buf();
    std::fs::create_dir_all(&dir).expect("dossier de mesure");
    println!("sortie : {}", dir.display());
    let mut csv = String::from(
        "designation,population,q_au,j2_effect_1y_m,j2_effect_10y_m,prod_effect_1y_m,prod_effect_10y_m,\
         no_j2_vs_horizons_1y_m,j2earth_vs_horizons_1y_m,prod_vs_horizons_1y_m,\
         no_j2_vs_horizons_10y_m,j2earth_vs_horizons_10y_m,prod_vs_horizons_10y_m\n",
    );
    for r in rows {
        let _ = writeln!(
            csv,
            "{},{},{:.6},{:.6e},{:.6e},{:.6e},{:.6e},{:.6e},{:.6e},{:.6e},{:.6e},{:.6e},{:.6e}",
            r.designation.replace(',', ";"),
            r.population,
            r.q_au,
            r.j2_effect[0],
            r.j2_effect[1],
            r.prod_effect[0],
            r.prod_effect[1],
            r.vs_horizons[0][0],
            r.vs_horizons[0][1],
            r.vs_horizons[0][2],
            r.vs_horizons[1][0],
            r.vs_horizons[1][1],
            r.vs_horizons[1][2],
        );
    }
    std::fs::write(dir.join("ca114c-geocroiseurs.csv"), csv).expect("csv");
    let mut md = String::new();
    let _ = writeln!(
        md,
        "# CA-114 (c) : géocroiseurs, J2 terrestre (D113)\n\n{n} géocroiseurs (populations `neo` et `pha` du jeu complet, astéroïdes), \
         {skipped} écartés faute des trois époques annuelles. Départ : état Horizons du 2026-07-02 ; référence : états Horizons \
         stockés du 2027-07-02 (+ 1 an) et du 2036-07-02 (+ 10 ans). Modèle : chemin de production à 26 corps.\n"
    );
    let _ = writeln!(
        md,
        "| Grandeur (m) | horizon | médiane | p90 | p99 | max |\n|---|---|---|---|---|---|"
    );
    let series: [Series; 10] = [
        (
            "effet du J2 terrestre (écart J2T / sans)",
            0,
            Box::new(|r| r.j2_effect[0]),
        ),
        (
            "effet du J2 terrestre (écart J2T / sans)",
            1,
            Box::new(|r| r.j2_effect[1]),
        ),
        (
            "effet du produit (écart prod / sans)",
            0,
            Box::new(|r| r.prod_effect[0]),
        ),
        (
            "effet du produit (écart prod / sans)",
            1,
            Box::new(|r| r.prod_effect[1]),
        ),
        (
            "écart à Horizons, sans J2",
            0,
            Box::new(|r| r.vs_horizons[0][0]),
        ),
        (
            "écart à Horizons, J2 terrestre",
            0,
            Box::new(|r| r.vs_horizons[0][1]),
        ),
        (
            "écart à Horizons, produit",
            0,
            Box::new(|r| r.vs_horizons[0][2]),
        ),
        (
            "écart à Horizons, sans J2",
            1,
            Box::new(|r| r.vs_horizons[1][0]),
        ),
        (
            "écart à Horizons, J2 terrestre",
            1,
            Box::new(|r| r.vs_horizons[1][1]),
        ),
        (
            "écart à Horizons, produit",
            1,
            Box::new(|r| r.vs_horizons[1][2]),
        ),
    ];
    for (label, h, f) in &series {
        let mut v: Vec<f64> = rows.iter().map(f).filter(|x| x.is_finite()).collect();
        v.sort_by(f64::total_cmp);
        let _ = writeln!(
            md,
            "| {label} | + {} | {:.3e} | {:.3e} | {:.3e} | {:.3e} |",
            if *h == 0 { "1 an" } else { "10 ans" },
            percentile(&v, 0.5),
            percentile(&v, 0.9),
            percentile(&v, 0.99),
            v.last().copied().unwrap_or(f64::NAN)
        );
    }
    // Part des objets où le J2 rapproche d'Horizons, parmi ceux où il pèse plus de 1 m (en dessous, la différence est du bruit
    // d'arrondi et le signe n'a pas de sens).
    for (h, label) in [(0, "+ 1 an"), (1, "+ 10 ans")] {
        let moved: Vec<&Row> = rows.iter().filter(|r| r.j2_effect[h] > 1.0).collect();
        let better = moved
            .iter()
            .filter(|r| r.vs_horizons[h][1] < r.vs_horizons[h][0])
            .count();
        let _ = writeln!(
            md,
            "\n{label} : le J2 terrestre déplace {} objets de plus de 1 m ; il les rapproche d'Horizons pour {better}, les éloigne pour {}.",
            moved.len(),
            moved.len() - better
        );
    }
    let mut worst: Vec<&Row> = rows.iter().collect();
    worst.sort_by(|a, b| b.j2_effect[1].total_cmp(&a.j2_effect[1]));
    let _ = writeln!(
        md,
        "\n## 15 objets où le J2 terrestre pèse le plus à + 10 ans\n\n| objet | pop. | q (au) | effet J2 + 1 an (m) | effet J2 + 10 ans (m) | écart Horizons sans J2 + 10 ans (m) | écart Horizons J2T + 10 ans (m) |\n|---|---|---|---|---|---|---|"
    );
    for r in worst.iter().take(15) {
        let _ = writeln!(
            md,
            "| {} | {} | {:.3} | {:.3e} | {:.3e} | {:.3e} | {:.3e} |",
            r.designation,
            r.population,
            r.q_au,
            r.j2_effect[0],
            r.j2_effect[1],
            r.vs_horizons[1][0],
            r.vs_horizons[1][1]
        );
    }
    std::fs::write(dir.join("ca114c-geocroiseurs.md"), &md).expect("md");
    println!("{md}");
}

#[cfg(test)]
mod out_dir_tests {
    use super::*;
    use std::ffi::OsStr;

    #[test]
    fn the_output_dir_is_never_a_tracked_folder() {
        let root = repo_root();
        let bad = |v: &OsStr| checked_out_dir(v, &root).is_err();
        assert!(bad(OsStr::new("")), "vide");
        assert!(bad(OsStr::new("relatif/dossier")), "relatif");
        assert!(
            bad(root.join("measurements/e12-1b").as_os_str()),
            "dossier suivi"
        );
        assert!(bad(root.as_os_str()), "racine du dépôt");
        assert!(bad(root.join("crates/world").as_os_str()), "crate");
        assert!(bad(root.join("target/../measurements").as_os_str()), "`..`");
        assert!(!bad(root.join("target/ca114c").as_os_str()), "sous target/");
        let outside = if cfg!(windows) {
            "C:\\Temp\\ca114c"
        } else {
            "/tmp/ca114c"
        };
        assert!(!bad(OsStr::new(outside)), "hors du dépôt");
    }
}
