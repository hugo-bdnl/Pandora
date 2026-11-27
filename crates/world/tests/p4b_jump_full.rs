//! Lot P4b : durée de construction du monde et d'un `Jump` (`World::jump_to`) sur le JEU COMPLET `data/testmasses/full/`
//! (10 000 masses-tests), au profil et au nombre de fils du produit (`crates/app/src/product.rs` : `threads` =
//! `available_parallelism`, `SnapshotPolicy::default()`). Registre de catégories : `support::product_registry()` comme tous
//! les tests du monde, car `pandora_content::builtin()` est encore `unimplemented!` (lots P7, P5, P6) au commit bc3f955 :
//! l'appel de `product.rs` paniquerait, ce qui est signalé dans le rapport de mesure.
//!
//! C'est une MESURE, rapportée sur stderr (lignes `MESURE ...`) et, si `PANDORA_JUMP_REPORT` est défini, dans un CSV.
//! Elle ne tient pas lieu de CA-81 (ENF-03, lancement jusqu'à la première frame, harnais `tools/harness`) : elle isole la
//! part « monde » du démarrage. La RAM du processus se mesure de l'extérieur (`measurements/p4b/measure_process_memory.py`).
//!
//! L'assertion unique est celle d'ENF-03 appliquée à la part monde (5 s) : une construction ou un saut plus long que le
//! budget de démarrage entier fait échouer le test.
//!
//! `cargo test -p pandora-world --locked --release --test p4b_jump_full -- --ignored --nocapture`

mod support;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use pandora_data::testmasses::{TestMassSet, load_index_of};
// Scène d'E1.1 (`load_e11_scene`, 14 corps) : le critère de saut complet est celui d'E1.1 (14 corps, `data/testmasses/full/`).
use pandora_data::{DataRoot, DataSet, calendar, load_e11_scene as load, locate_root};
use pandora_model::galactic::solar_system_origin;
use pandora_sim::constants::DAY_S;
use pandora_world::SolarBuild;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::world::{World, WorldConfig};

/// Date de départ du produit (`product.rs::DEFAULT_T0_TDB_S`).
const DEFAULT_T0_TDB_S: f64 = 820_497_600.0;
/// ENF-03 : du lancement à la première frame, médiane de 5 essais, 5 s.
const ENF_03_S: f64 = 5.0;
const CONSTRUCTIONS: usize = 5;
const JUMP_REPEATS: usize = 3;

fn tdb(year: i32, days: f64) -> f64 {
    calendar::jan_1_tdb_s(year) + days * DAY_S
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

#[test]
#[ignore = "jeu complet data/testmasses/full/ : mesure de durée, voir l'en-tête du fichier"]
fn construction_and_jumps_on_the_full_set_fit_the_startup_budget() {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let t = Instant::now();
    let root: DataRoot = locate_root(Some(&dir), Path::new(".")).expect("racine des données");
    let ds: DataSet = load(&root).expect("chargement");
    let load_s = t.elapsed().as_secs_f64();
    let t = Instant::now();
    let index = Arc::new(load_index_of(&root, &ds.sources, TestMassSet::Full).expect("index"));
    let index_s = t.elapsed().as_secs_f64();
    assert_eq!(
        index.set,
        TestMassSet::Full,
        "jeu complet exigé, pas de repli"
    );
    assert_eq!(index.entries.len(), 10_000);
    // `PANDORA_JUMP_THREADS` : nombre de fragments de masses-tests (défaut : `available_parallelism`, comme le produit).
    let threads = std::env::var("PANDORA_JUMP_THREADS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, usize::from));
    let build = SolarBuild {
        root: &root,
        ds: &ds,
        test_masses: Some(Arc::clone(&index)),
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads,
        },
    };
    let mut csv = String::from("mesure,date_tdb_s,essai,secondes\n");
    eprintln!(
        "MESURE fils={threads} chargement_donnees_s={load_s:.3} chargement_index_s={index_s:.3}"
    );

    // Construction (chemin du produit, `World::new_solar`), 5 essais ; le premier est « à froid » pour le cache disque.
    let mut builds = Vec::new();
    let mut world = None;
    for k in 0..CONSTRUCTIONS {
        drop(world.take());
        let t = Instant::now();
        let w = World::new_solar_with_categories(
            support::product_registry(),
            &build,
            DEFAULT_T0_TDB_S,
            &mut |_| {},
        )
        .expect("construction");
        let s = t.elapsed().as_secs_f64();
        let _ = writeln!(csv, "construction,{DEFAULT_T0_TDB_S},{k},{s:.4}");
        eprintln!("MESURE construction essai {k} : {s:.3} s");
        builds.push(s);
        world = Some(w);
    }
    let mut world = world.expect("monde");
    // La mesure ne vaut que si le monde porte bien les 10 000 masses-tests en plus des 14 corps massifs.
    assert_eq!(world.objects().iter().count(), 14 + 10_000);
    let build_worst = builds.iter().copied().fold(0.0, f64::max);
    let build_median = median(&mut builds);
    eprintln!(
        "MESURE construction : médiane {build_median:.3} s, pire {build_worst:.3} s sur {CONSTRUCTIONS} essais"
    );

    // Sauts vers des dates variées : bords de la plage (183 j de propagation pour les astéroïdes), nœuds d'époque,
    // jour de fenêtre (Apophis 2029-04-13), 2P/Mercure 2013-11-17, périhélies de 1P.
    let dates: [(&str, f64); 11] = [
        ("1976-01-01 (T0_MIN)", tdb(1976, 0.0)),
        ("2076-12-31 (T0_MAX)", tdb(2076, 365.0)),
        ("2026-07-02 (époque des astéroïdes)", tdb(2026, 182.0)),
        ("2026-01-01", tdb(2026, 0.0)),
        ("2029-01-01", tdb(2029, 0.0)),
        ("2029-04-13 (jour de fenêtre d'Apophis)", tdb(2029, 102.0)),
        ("2000-01-01", tdb(2000, 0.0)),
        ("2050-03-15", tdb(2050, 73.0)),
        ("2013-11-17 (fenêtre, Mercure)", tdb(2013, 320.0)),
        ("1986-02-09 (périhélie de 1P)", tdb(1986, 39.0)),
        ("2061-07-28 (périhélie de 1P)", tdb(2061, 208.0)),
    ];
    let mut all = Vec::new();
    let mut worst = (0.0_f64, "");
    for (label, t_to) in dates {
        let mut runs = Vec::new();
        for k in 0..JUMP_REPEATS {
            // Départ d'une autre date à chaque essai : le saut reconstruit tout, sa durée ne doit pas en dépendre.
            let t = Instant::now();
            world
                .jump_to(&root, &ds, t_to)
                .unwrap_or_else(|e| panic!("saut vers {label} : {e:?}"));
            let s = t.elapsed().as_secs_f64();
            assert_eq!(world.objects().iter().count(), 14 + 10_000, "{label}");
            let _ = writeln!(csv, "saut {label},{t_to},{k},{s:.4}");
            runs.push(s);
            // Sauts vers la même date refusés ? non : un saut vers la date courante est un saut ordinaire.
        }
        let w = runs.iter().copied().fold(0.0, f64::max);
        if w > worst.0 {
            worst = (w, label);
        }
        all.extend(runs.iter().copied());
        eprintln!(
            "MESURE saut vers {label} : médiane {:.3} s, pire {w:.3} s ({JUMP_REPEATS} essais)",
            median(&mut runs)
        );
    }
    let all_worst = all.iter().copied().fold(0.0, f64::max);
    let all_median = median(&mut all);
    eprintln!(
        "MESURE sauts : {} sauts, médiane {all_median:.3} s, pire {all_worst:.3} s ({})",
        dates.len() * JUMP_REPEATS,
        worst.1
    );
    eprintln!(
        "MESURE ENF-03 (5 s, part monde seulement) : construction médiane {build_median:.3} s, saut pire {all_worst:.3} s"
    );
    if let Some(path) = std::env::var_os("PANDORA_JUMP_REPORT") {
        std::fs::write(path, csv).expect("écriture du CSV");
    }
    assert!(
        build_median <= ENF_03_S,
        "construction médiane {build_median:.2} s > {ENF_03_S} s"
    );
    assert!(
        all_worst <= ENF_03_S,
        "saut le plus long {all_worst:.2} s ({}) > {ENF_03_S} s",
        worst.1
    );
}
