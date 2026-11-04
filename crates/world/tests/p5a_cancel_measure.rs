//! Lot P5a, mesure de `Cancel` (protocole d'ADR-0021) : coût d'une reconstruction selon l'âge de l'événement, la politique
//! de cache et le nombre de fils, sur le JEU COMPLET `data/testmasses/full/` (10 000 masses-tests).
//!
//! Protocole : monde de production à T0 = 1976-01-01 (début de la plage de l'index complet), un événement `modify-body` (état d'une masse-test) à T0 + 10 j ; le
//! monde est avancé jusqu'à T0 + D ans (D = 1, 10, 50, 100) par tranches de 32 j, le temps de calcul de chaque tranche
//! alimentant la cadence des snapshots comme le fait l'hôte. À chaque distance, des paires `cancel` / saisie rétroactive
//! du même événement : chacune est une reconstruction (ADR-0021 règle 5) et donne un échantillon, lu dans
//! `SnapshotStats::last_replay_wall_s` (`record_replay_wall_s`). Médiane de `PANDORA_P5_REPS` (défaut 5 ; `PANDORA_P5_REPS_LONG` pour les âges > 20 ans).
//! Politique par défaut, puis ancre seule (`event_slots`, `recent_slots`, `history_slots` à 0).
//!
//! Critère `[proposition architecte]` : débit de rejeu >= 1 an/s (ENF-05) au pire, soit <= 101 s sur la plage.
//!
//! Variables : `PANDORA_P5_THREADS` (défaut `1,2,3,6`), `PANDORA_P5_POLICIES` (`default,anchor`),
//! `PANDORA_P5_DISTANCES` (années, `1,10,50,100`), `PANDORA_P5_REPS`, `PANDORA_P5_REPORT` (chemin du CSV, relatif à la racine du dépôt).
//!
//! `cargo test -p pandora-world --locked --release --test p5a_cancel_measure -- --ignored --nocapture`

mod p5a_common;
mod support;

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Instant;

use p5a_common::{Fixture, kind, modify_state, tm_ids};
use pandora_data::calendar;
use pandora_data::testmasses::{TestMassSet, load_index_of};
use pandora_model::galactic::solar_system_origin;
use pandora_sim::constants::{DAY_S, JULIAN_YEAR_S};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{ReplaySlice, SolarBuild, World, WorldConfig};

const SLICE_DAYS: f64 = 32.0;

fn list(name: &str, default: &str) -> Vec<String> {
    std::env::var(name)
        .unwrap_or_else(|_| default.to_owned())
        .split(',')
        .map(|s| s.trim().to_owned())
        .collect()
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// Avance jusqu'à `to` par tranches de 32 j en comptant le temps de calcul mesuré (cadence des snapshots).
fn advance_timed(w: &mut World, to: f64) {
    while w.time_tdb_s() < to {
        let next = to.min(w.time_tdb_s() + SLICE_DAYS * DAY_S);
        let begun = Instant::now();
        w.advance_to(next).expect("avance");
        w.account_compute(begun.elapsed().as_secs_f64());
    }
}

#[test]
#[ignore = "mesure longue sur le jeu complet data/testmasses/full/, voir l'en-tête du fichier"]
fn cancel_cost_by_age_policy_and_threads() {
    let fx = Fixture::load();
    let index = Arc::new(
        load_index_of(&fx.root, &fx.ds.sources, TestMassSet::Full).expect("index du jeu complet"),
    );
    assert_eq!(
        index.set,
        TestMassSet::Full,
        "jeu complet exigé, pas de repli"
    );
    assert_eq!(index.entries.len(), 10_000);
    let env_usize = |name: &str, default: usize| {
        std::env::var(name)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };
    let reps = env_usize("PANDORA_P5_REPS", 5);
    // Au-delà de 20 ans, le nombre d'essais peut être réduit (durée de la campagne) ; l'écart au protocole est consigné.
    let reps_long = env_usize("PANDORA_P5_REPS_LONG", reps);
    let distances: Vec<f64> = list("PANDORA_P5_DISTANCES", "1,10,50,100")
        .iter()
        .map(|d| d.parse().expect("distance en années"))
        .collect();
    // T0 = 1976-01-01 : la plage de l'index complet est 1976-2076, un âge de 100 ans doit y tenir.
    let t0 = calendar::jan_1_tdb_s(1976);
    let at = |days: f64| t0 + days * DAY_S;
    let mut csv = String::from("politique,fils,distance_ans,essai,operation,secondes\n");
    let mut worst_rate = f64::INFINITY;
    for policy_name in list("PANDORA_P5_POLICIES", "default,anchor") {
        let policy = match policy_name.as_str() {
            "default" => SnapshotPolicy::default(),
            "anchor" => SnapshotPolicy {
                event_slots: 0,
                recent_slots: 0,
                history_slots: 0,
                ..SnapshotPolicy::default()
            },
            other => panic!("politique inconnue : {other}"),
        };
        for threads in list("PANDORA_P5_THREADS", "1,2,3,6")
            .iter()
            .map(|n| n.parse::<usize>().expect("fils"))
        {
            let build = SolarBuild {
                root: &fx.root,
                ds: &fx.ds,
                test_masses: Some(Arc::clone(&index)),
                origin: solar_system_origin(),
                cfg: WorldConfig {
                    snapshot_policy: policy,
                    threads,
                },
            };
            let mut w =
                World::new_solar(Arc::new(p5a_common::registries()), &build, t0, &mut |_| {})
                    .expect("monde");
            assert_eq!(w.objects().len(), 14 + 10_000);
            let target = tm_ids(&w)[0];
            let payload = modify_state(target, 0.0);
            let mut event = w
                .submit(kind("modify-body"), at(10.0), payload.clone())
                .expect("saisie");
            for &years in &distances {
                advance_timed(&mut w, t0 + years * JULIAN_YEAR_S);
                let mut samples = Vec::new();
                let mut k = 0;
                let reps = if years > 20.0 { reps_long } else { reps };
                while samples.len() < reps {
                    // Annulation, puis saisie rétroactive du même événement : deux reconstructions de même âge.
                    for op in ["cancel", "submit"] {
                        if samples.len() >= reps {
                            break;
                        }
                        let begun = Instant::now();
                        let mut last = Instant::now();
                        let mut slice = |_fraction: f64| {
                            let s = last.elapsed().as_secs_f64();
                            last = Instant::now();
                            ReplaySlice {
                                compute_s: s,
                                stop: false,
                            }
                        };
                        if op == "cancel" {
                            w.cancel_with_progress(event, &mut slice).expect("cancel");
                        } else {
                            event = w
                                .submit_with_progress(
                                    kind("modify-body"),
                                    at(10.0),
                                    payload.clone(),
                                    &mut slice,
                                )
                                .expect("saisie rétroactive")
                                .0;
                        }
                        w.record_replay_wall_s(begun.elapsed().as_secs_f64());
                        let s = w.snapshot_stats().last_replay_wall_s;
                        let _ = writeln!(csv, "{policy_name},{threads},{years},{k},{op},{s:.4}");
                        samples.push(s);
                        k += 1;
                    }
                }
                // L'événement doit être présent à la distance suivante (un nombre impair d'échantillons finit par un cancel).
                if w.event_log().is_empty() {
                    event = w
                        .submit(kind("modify-body"), at(10.0), payload.clone())
                        .expect("saisie rétroactive");
                }
                let med = median(&mut samples.clone());
                let worst = samples.iter().copied().fold(0.0, f64::max);
                let rate = years / med;
                worst_rate = worst_rate.min(years / worst);
                eprintln!(
                    "MESURE politique={policy_name} fils={threads} age={years} ans : médiane {med:.3} s, pire {worst:.3} s, \
                     débit {rate:.2} an/s ({reps} essais)"
                );
            }
        }
    }
    if let Some(path) = std::env::var_os("PANDORA_P5_REPORT") {
        // Chemin relatif à la racine du dépôt (le test s'exécute dans `crates/world`).
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let path = root.join(path);
        std::fs::write(&path, csv)
            .unwrap_or_else(|e| panic!("écriture de {}: {e}", path.display()));
    }
    eprintln!("MESURE débit de rejeu au pire : {worst_rate:.2} an/s (critère >= 1 an/s)");
    assert!(
        worst_rate >= 1.0,
        "débit de rejeu {worst_rate:.2} an/s < 1 an/s : rouvrir l'option « rejeu local » (ADR-0021)"
    );
}
