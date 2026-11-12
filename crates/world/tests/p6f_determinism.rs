//! P6f, monde : preuves de bout en bout de déterminisme (CA-23 volet P6, ENF-08 ; démo EF-30, ADR-0014 § Preuves P6 ;
//! preuve 16 d'ADR-0021). Le script de CA-23 est `crates/sim-cli/tests/fixtures/ca23-p6-script.json` (le même que celui de
//! la CLI `pandora-sim events`), la démo est `fixtures/demo-meteor-moon.json`.
//!
//! | Test | Critère |
//! |---|---|
//! | `ef30_demo_*` | météore visé sur la Lune rejoué deux fois (1 et 6 fils) : même hachage, un impact, rapport présent |
//! | `p16_*` | impact rejoué à l'identique après `Rewind` (avant la création, entre la création et l'impact, juste avant) ; `Cancel` de l'impact refusé, monde inchangé ; `Cancel` de la cause : plus d'impact, état du monde sans événement |
//! | `ca23_p6_*` | 10 ans, un événement de chaque type, puis `Rewind` et `Cancel` : deux exécutions et 1, 2, 3, 6 fils, mêmes hachages ; `Rewind` = exécution directe ; `Cancel` du premier événement = script sans lui |
//! | `ca23_p6_*_full_set` (`#[ignore]`) | idem sur le jeu complet (hors git) : `cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only -E 'test(full_set)'` |
//! | `origin_*` | l'origine de la région ENTRE dans `state_hash` (la CLI `events` emploie `solar_system_origin()`, comme le monde) |

mod p5a_common;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use p5a_common::{Fixture, kind, t0};
use pandora_content::impact::scalar::{ScalarImpact, scalar_impact_report};
use pandora_coords::UniversePos;
use pandora_data::testmasses::{TestMassIndex, TestMassSet, load_index_of};
use pandora_events::{EventEnvelope, EventOrigin, Report};
use pandora_model::EventId;
use pandora_model::galactic::solar_system_origin;
use pandora_sim::constants::{DAY_S, JULIAN_YEAR_S};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{EventStatus, SolarBuild, World, WorldConfig, WorldError};
use serde_json::Value;

type Hash = [u8; 32];

fn manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn demo_path() -> PathBuf {
    manifest().join("tests/fixtures/demo-meteor-moon.json")
}

fn ca23_path() -> PathBuf {
    manifest().join("../sim-cli/tests/fixtures/ca23-p6-script.json")
}

/// Une entrée de script : jours après T0, type, charge utile.
struct Entry {
    offset_days: f64,
    kind: String,
    payload: Value,
}

fn load_script(path: &Path) -> Vec<Entry> {
    let text = std::fs::read_to_string(path).expect("script");
    let doc: Value = serde_json::from_str(&text).expect("JSON");
    doc.as_array()
        .expect("tableau")
        .iter()
        .map(|e| Entry {
            offset_days: e["offset_days"].as_f64().expect("offset_days"),
            kind: e["kind"].as_str().expect("kind").to_owned(),
            payload: e["payload"].clone(),
        })
        .collect()
}

fn full_index(fx: &Fixture) -> Arc<TestMassIndex> {
    let index = load_index_of(&fx.root, &fx.ds.sources, TestMassSet::Full)
        .expect("jeu complet data/testmasses/full/ requis : jamais de repli sur l'échantillon");
    assert_eq!(index.entries.len(), 10_000);
    Arc::new(index)
}

fn world_with(
    fx: &Fixture,
    index: &Arc<TestMassIndex>,
    origin: UniversePos,
    threads: usize,
) -> World {
    let build = SolarBuild {
        root: &fx.root,
        ds: &fx.ds,
        test_masses: Some(Arc::clone(index)),
        origin,
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads,
        },
    };
    let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
    World::new_solar(registries, &build, t0(), &mut |_| {}).expect("monde")
}

fn world(fx: &Fixture, index: &Arc<TestMassIndex>, threads: usize) -> World {
    world_with(fx, index, solar_system_origin(), threads)
}

/// Résultat d'un script joué : identifiants attribués et rapports des événements appliqués.
struct Played {
    ids: Vec<EventId>,
    reports: Vec<(EventId, Report)>,
}

/// Même procédé que `pandora-sim events` : avance à chaque époque, saisit, puis avance jusqu'à `t0 + years`.
fn play(w: &mut World, entries: &[Entry], years: f64) -> Played {
    let mut played = Played {
        ids: Vec::new(),
        reports: Vec::new(),
    };
    for e in entries {
        let epoch = t0() + e.offset_days * DAY_S;
        played
            .reports
            .extend(w.advance_to(epoch).expect("avance").reports);
        played.ids.push(
            w.submit(kind(&e.kind), epoch, e.payload.clone())
                .expect("saisie"),
        );
    }
    played.reports.extend(
        w.advance_to(t0() + years * JULIAN_YEAR_S)
            .expect("avance")
            .reports,
    );
    played
}

fn simulation_events(w: &World, k: &str) -> Vec<EventEnvelope> {
    w.event_log()
        .iter()
        .filter(|e| e.origin == EventOrigin::Simulation && e.kind.0 == k)
        .cloned()
        .collect()
}

/// Ce qui d'un événement de simulation doit se reproduire : époque (bits), type, charge (`id` et `seq` exclus).
fn signature(e: &EventEnvelope) -> (u64, String, String) {
    (
        e.epoch_tdb_s.to_bits(),
        e.kind.0.clone(),
        e.payload.to_string(),
    )
}

fn item(r: &Report, key: &str) -> f64 {
    r.items
        .iter()
        .find(|(k, _)| k.0 == key)
        .unwrap_or_else(|| panic!("grandeur {key}"))
        .1
        .value_si
}

// ------------------------------------------------------------------------------------------------------- EF-30

#[test]
fn ef30_demo_replayed_twice_gives_the_same_hash_and_an_impact_report() {
    let fx = Fixture::load();
    let demo = load_script(&demo_path());
    let mut hashes = Vec::new();
    for threads in [1, 6, 6] {
        let mut w = world(&fx, &fx.index, threads);
        let played = play(&mut w, &demo, 0.1);
        let impacts = simulation_events(&w, "impact");
        assert_eq!(impacts.len(), 1, "un impact");
        assert_eq!(impacts[0].payload["target"], 4, "sur la Lune");
        let report = &played
            .reports
            .iter()
            .find(|(id, _)| *id == impacts[0].id)
            .expect("rapport d'impact")
            .1;
        assert_eq!(report.title.0, "event-report-impact");
        // Rapport égal à `impact_report` évalué sur la vitesse et l'angle mesurés (Lune au repos, version scalaire).
        let expected = scalar_impact_report(&ScalarImpact {
            target_category: "moon".to_owned(),
            target_horizons_id: Some("301".to_owned()),
            target_gm_m3_per_s2: 4_902_800_118_457.551,
            target_radius_m: 1_737_400.0,
            projectile_radius_m: 10.0,
            projectile_density_kg_m3: 3000.0,
            speed_m_per_s: item(report, "impact-speed"),
            angle_from_horizontal_rad: item(report, "impact-angle"),
        });
        for key in [
            "impact-energy",
            "crater-final-diameter",
            "roche-fluid-limit",
        ] {
            let reference = expected
                .items
                .iter()
                .find(|(k, _)| k.0 == key)
                .unwrap()
                .1
                .value_si;
            assert!(
                (item(report, key) - reference).abs() <= 1e-12 * reference.abs(),
                "{key}"
            );
        }
        hashes.push(w.state_hash());
    }
    assert!(
        hashes.iter().all(|h| *h == hashes[0]),
        "même hachage : 1 fil, 6 fils, 6 fils"
    );
    println!("EF-30 : hachage {}", pandora_sim::to_hex(hashes[0]));
}

// -------------------------------------------------------------------------------------------- preuve 16 d'ADR-0021

#[test]
fn p16_an_impact_replays_identically_after_rewind_and_cannot_be_cancelled() {
    let fx = Fixture::load();
    let demo = load_script(&demo_path());
    let t_end = 0.1 * JULIAN_YEAR_S;
    let mut w = world(&fx, &fx.index, 2);
    let played = play(&mut w, &demo, 0.1);
    let reference = (simulation_events(&w, "impact"), w.state_hash());
    assert_eq!(reference.0.len(), 1);
    let signatures: Vec<_> = reference.0.iter().map(signature).collect();
    let t_c = reference.0[0].epoch_tdb_s;
    // Avant la création (10 j), entre la création et l'impact (20 j), et une heure avant le contact.
    for back in [t0() + 5.0 * DAY_S, t0() + 15.0 * DAY_S, t_c - 3600.0] {
        w.rewind_to(back).expect("retour arrière");
        assert!(
            simulation_events(&w, "impact").is_empty(),
            "impact retiré au retour à {back}"
        );
        w.advance_to(t0() + t_end).expect("avance");
        let again = simulation_events(&w, "impact");
        assert_eq!(
            again.iter().map(signature).collect::<Vec<_>>(),
            signatures,
            "retour à {back}"
        );
        assert_eq!(w.state_hash(), reference.1, "retour à {back} : mêmes bits");
    }
    // `Cancel` de l'impact : refusé (D54), le monde ne change pas.
    let impact_id = simulation_events(&w, "impact")[0].id;
    let refused = w.cancel(impact_id);
    assert!(
        matches!(refused, Err(WorldError::EventNotCancellable(e)) if e == impact_id),
        "{refused:?}"
    );
    assert_eq!(w.state_hash(), reference.1, "monde inchangé après le refus");
    assert_eq!(w.event_status(impact_id), Some(EventStatus::Applied));
    // On annule la cause : plus d'impact, l'état est celui d'un monde sans événement.
    w.cancel(played.ids[0]).expect("annulation de la cause");
    assert!(simulation_events(&w, "impact").is_empty());
    let mut bare = world(&fx, &fx.index, 2);
    bare.advance_to(t0() + t_end).expect("avance");
    assert_eq!(
        w.state_hash(),
        bare.state_hash(),
        "cause annulée = monde sans événement"
    );
}

// ---------------------------------------------------------------------------------------------------- CA-23

/// Retour arrière de CA-23 : `t0 + 15 j`, avant le survol du jour 20 et l'impact du jour 50 (ADR-0021 preuve 1).
const REWIND_DAYS: f64 = 15.0;

/// Hachages d'une exécution complète : directe, après `Rewind` à `t0 + 15 j` (avant le survol du jour 20 et l'impact du
/// jour 50) et ré-avance, puis après `Cancel` du premier événement. Chaque étape repart de l'état de la précédente (même monde).
struct Triple {
    direct: Hash,
    rewound: Hash,
    cancelled: Hash,
}

fn ca23_run(fx: &Fixture, index: &Arc<TestMassIndex>, threads: usize) -> Triple {
    let script = load_script(&ca23_path());
    let mut w = world(fx, index, threads);
    let played = play(&mut w, &script, 10.0);
    let kinds: Vec<String> = w.event_log().iter().map(|e| e.kind.0.clone()).collect();
    for required in [
        "modify-body",
        "remove-body",
        "set-fidelity",
        "spawn-body",
        "impact",
        "tidal-warning",
    ] {
        assert!(
            kinds.iter().any(|k| k == required),
            "type absent : {required}"
        );
    }
    let skipped = played
        .ids
        .iter()
        .filter(|id| matches!(w.event_status(**id), Some(EventStatus::Skipped(_))))
        .count();
    assert_eq!(skipped, 0, "aucun événement ignoré");
    let direct = w.state_hash();
    let t_end = w.time_tdb_s();
    w.rewind_to(t0() + REWIND_DAYS * DAY_S)
        .expect("retour arrière");
    w.advance_to(t_end).expect("ré-avance");
    let rewound = w.state_hash();
    w.cancel(played.ids[0]).expect("annulation");
    Triple {
        direct,
        rewound,
        cancelled: w.state_hash(),
    }
}

/// Hachage du script SANS sa première entrée, joué directement (référence du `Cancel`).
fn ca23_without_first(fx: &Fixture, index: &Arc<TestMassIndex>, threads: usize) -> Hash {
    let script = load_script(&ca23_path());
    let mut w = world(fx, index, threads);
    play(&mut w, &script[1..], 10.0);
    w.state_hash()
}

fn ca23_proof(fx: &Fixture, index: &Arc<TestMassIndex>, configurations: &[usize]) {
    let reference = ca23_run(fx, index, configurations[0]);
    assert_eq!(
        reference.rewound, reference.direct,
        "ADR-0021 preuve 1 : Rewind puis ré-avance"
    );
    assert_ne!(
        reference.cancelled, reference.direct,
        "l'annulation change l'état"
    );
    let without = ca23_without_first(fx, index, configurations[0]);
    assert_eq!(
        reference.cancelled, without,
        "Cancel = script sans l'événement"
    );
    for &threads in &configurations[1..] {
        let other = ca23_run(fx, index, threads);
        assert_eq!(other.direct, reference.direct, "{threads} fils : direct");
        assert_eq!(other.rewound, reference.rewound, "{threads} fils : Rewind");
        assert_eq!(
            other.cancelled, reference.cancelled,
            "{threads} fils : Cancel"
        );
    }
    println!(
        "CA-23 P6 monde, fils {configurations:?} : direct {} ; Rewind {} ; Cancel {}",
        pandora_sim::to_hex(reference.direct),
        pandora_sim::to_hex(reference.rewound),
        pandora_sim::to_hex(reference.cancelled)
    );
}

#[test]
fn ca23_p6_ten_years_with_every_event_type_rewind_and_cancel_is_bit_identical() {
    let fx = Fixture::load();
    // Deux exécutions à 6 fils, puis 1, 3 et 2 fils.
    ca23_proof(&fx, &fx.index, &[6, 6, 1, 3, 2]);
}

#[test]
#[ignore = "jeu complet data/testmasses/full/ (hors git) : voir l'en-tête du fichier"]
fn ca23_p6_ten_years_rewind_and_cancel_is_bit_identical_on_the_full_set() {
    let fx = Fixture::load();
    let index = full_index(&fx);
    ca23_proof(&fx, &index, &[6, 6, 1, 3]);
}

// ------------------------------------------------------------------------------------------------ origine

#[test]
fn origin_of_the_region_is_part_of_the_state_hash() {
    let fx = Fixture::load();
    let script = load_script(&demo_path());
    let mut hashes = Vec::new();
    for origin in [solar_system_origin(), UniversePos::ORIGIN] {
        let mut w = world_with(&fx, &fx.index, origin, 2);
        play(&mut w, &script, 0.1);
        hashes.push(w.state_hash());
    }
    assert_ne!(
        hashes[0], hashes[1],
        "si ceci échoue, l'origine ne compte plus : l'écart de `events_cmd.rs` disparaît"
    );
}
