//! Lot P6c2 (correctifs de coût, MJ1) : surcoût d'un `World::advance_to` SANS survenue sur le JEU COMPLET
//! `data/testmasses/full/` (10 000 masses-tests), au motif d'appel de l'hôte (`host.rs`, `produce` : une avance courte à
//! chaque réveil, verrou du monde tenu).
//!
//! Protocole : monde de production à `DEFAULT_T0_TDB_S` (comme `p4b_jump_full.rs`), chauffe d'un jour (le premier bloc de
//! 32 j est validé), puis `CALLS` avances de `STEP_S` secondes de simulation chacune (à l'échelle 1x, 1 ms de temps mural par
//! réveil ; le résultat ne dépend pas du pas). La grande majorité de ces avances ne franchit aucune frontière de bloc : leur
//! coût est celui de la boucle d'avance du monde, hors intégration. La médiane et le minimum en sont rapportés ; les appels
//! plus longs que `OUTLIER_S` (franchissement d'un bloc de 32 j : propagation réelle) sont comptés à part et exclus de la
//! moyenne.
//!
//! Variables : `PANDORA_COST_CALLS` (défaut 4000), `PANDORA_COST_ROUNDS` (défaut 5), `PANDORA_COST_THREADS` (défaut 1 :
//! sans objet pour une avance sans propagation). Le temps vit ici, jamais dans le code déterministe.
//!
//! `cargo test -p pandora-world --locked --release --test p6c_advance_cost_measure -- --ignored --nocapture`

mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use pandora_data::testmasses::{TestMassSet, load_index_of};
use pandora_data::{DataRoot, DataSet, load, locate_root};
use pandora_model::galactic::solar_system_origin;
use pandora_sim::constants::DAY_S;
use pandora_world::SolarBuild;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::world::{World, WorldConfig};

/// Date de départ du produit (`product.rs::DEFAULT_T0_TDB_S`).
const DEFAULT_T0_TDB_S: f64 = 820_497_600.0;
const STEP_S: f64 = 1.0;
const OUTLIER_S: f64 = 0.05;

fn env_usize(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

#[test]
#[ignore = "jeu complet data/testmasses/full/ : mesure de durée, voir l'en-tête du fichier"]
fn advance_without_occurrence_cost_on_the_full_set() {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root: DataRoot = locate_root(Some(&dir), Path::new(".")).expect("racine des données");
    let ds: DataSet = load(&root).expect("chargement");
    let index = Arc::new(load_index_of(&root, &ds.sources, TestMassSet::Full).expect("index"));
    assert_eq!(index.set, TestMassSet::Full, "jeu complet exigé");
    assert_eq!(index.entries.len(), 10_000);
    let build = SolarBuild {
        root: &root,
        ds: &ds,
        test_masses: Some(Arc::clone(&index)),
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads: env_usize("PANDORA_COST_THREADS", 1),
        },
    };
    let mut world = World::new_solar_with_categories(
        support::product_registry(),
        &build,
        DEFAULT_T0_TDB_S,
        &mut |_| {},
    )
    .expect("construction");
    assert_eq!(world.objects().iter().count(), 14 + 10_000);
    world.advance_to(DEFAULT_T0_TDB_S + DAY_S).expect("chauffe");
    let calls = env_usize("PANDORA_COST_CALLS", 4000);
    let rounds = env_usize("PANDORA_COST_ROUNDS", 5);
    let mut medians = Vec::new();
    for round in 0..rounds {
        let mut micros = Vec::with_capacity(calls);
        let mut outliers = 0;
        for _ in 0..calls {
            let target = world.time_tdb_s() + STEP_S;
            let begun = Instant::now();
            world.advance_to(target).expect("avance");
            let s = begun.elapsed().as_secs_f64();
            if s > OUTLIER_S {
                outliers += 1;
            } else {
                micros.push(s * 1.0e6);
            }
        }
        micros.sort_by(f64::total_cmp);
        let median = micros[micros.len() / 2];
        let mean = micros.iter().sum::<f64>() / micros.len() as f64;
        eprintln!(
            "MESURE tour {round} : {calls} avances de {STEP_S} s, médiane {median:.2} us, moyenne {mean:.2} us, \
             minimum {:.2} us, p90 {:.2} us, appels > {OUTLIER_S} s : {outliers}",
            micros[0],
            micros[micros.len() * 9 / 10]
        );
        medians.push(median);
    }
    medians.sort_by(f64::total_cmp);
    eprintln!(
        "MESURE médiane des médianes : {:.2} us (minimum {:.2} us, maximum {:.2} us sur {rounds} tours)",
        medians[medians.len() / 2],
        medians[0],
        medians[medians.len() - 1]
    );
}
