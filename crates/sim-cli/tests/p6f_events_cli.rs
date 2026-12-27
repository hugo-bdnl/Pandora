//! P6f, sortie de CLI : `pandora-sim events` (CA-23 volet P6, ENF-08 ; démo EF-30, ADR-0014 § Preuves P6).
//!
//! | Test | Critère |
//! |---|---|
//! | `ca23_p6_*` (échantillon) | script de 10 ans, un événement de chaque type : deux exécutions à 6 fils, sortie identique ; 1, 2, 3 et 6 fils : même hachage, mêmes compteurs, journaux égaux hors `id` et `seq` de simulation |
//! | `ca23_p6_*_full_set` (`#[ignore]`) | même chose sur le jeu complet de 10 000 masses-tests (hors git) : `cargo nextest run -p pandora-sim-cli --release --locked --run-ignored ignored-only` |
//! | `ef30_demo_*` | météore visé sur la Lune, deux exécutions : sortie identique, un impact, rapport égal à `scalar_impact_report` évalué sur la vitesse et l'angle mesurés |
//! | `bad_*` | script ou événement refusé : code 1, message sur stderr |

use std::path::{Path, PathBuf};
use std::process::Command;

use pandora_content::impact::scalar::{ScalarImpact, scalar_impact_report};
use serde_json::Value;

/// Événements que le script de CA-23 doit contenir (au moins un de chaque type).
const REQUIRED_KINDS: [&str; 6] = [
    "modify-body",
    "remove-body",
    "set-fidelity",
    "spawn-body",
    "impact",
    "tidal-warning",
];

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn ca23_script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ca23-p6-script.json")
}

fn demo_script() -> PathBuf {
    repo().join("crates/world/tests/fixtures/demo-meteor-moon.json")
}

fn command(script: &Path, years: f64, threads: usize, set: &str) -> Command {
    command_in(&repo(), script, years, threads, set)
}

fn command_in(data: &Path, script: &Path, years: f64, threads: usize, set: &str) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_pandora-sim"));
    c.arg("events")
        .arg("--data")
        .arg(data)
        .arg("--script")
        .arg(script)
        .args(["--years", &years.to_string()])
        .args(["--threads", &threads.to_string()])
        .args(["--testmasses", set]);
    c
}

/// Sortie standard brute (octets) d'une exécution réussie.
fn run_raw(script: &Path, years: f64, threads: usize, set: &str) -> Vec<u8> {
    let out = command(script, years, threads, set)
        .output()
        .expect("lancement de pandora-sim");
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

fn run_json(script: &Path, years: f64, threads: usize, set: &str) -> Value {
    serde_json::from_slice(&run_raw(script, years, threads, set)).expect("JSON")
}

/// Journal sans `id` ni `seq` des événements de simulation (non reproductibles par construction, ADR-0023 point 4).
fn normalized_journal(doc: &Value) -> Vec<Value> {
    doc["journal"]
        .as_array()
        .expect("journal")
        .iter()
        .map(|e| {
            let mut e = e.clone();
            if e["origin"] == "simulation" {
                let map = e.as_object_mut().expect("objet");
                map.remove("id");
                map.remove("seq");
            }
            e
        })
        .collect()
}

fn assert_all_kinds_present_and_applied(doc: &Value) {
    let kinds: Vec<&str> = doc["journal"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["kind"].as_str().unwrap())
        .collect();
    for required in REQUIRED_KINDS {
        assert!(
            kinds.contains(&required),
            "type absent du journal : {required}"
        );
    }
    assert_eq!(doc["counters"]["skipped"], 0, "{}", doc["journal"]);
    assert!(doc["counters"]["impacts"].as_u64().unwrap() >= 1);
    assert!(doc["counters"]["tidal_warnings"].as_u64().unwrap() >= 1);
}

/// CA-23 : 4 exécutions (deux à 6 fils, 1 fil, 3 fils, puis 2 fils) du même binaire, processus distincts.
fn ca23_p6(set: &str) {
    let first = run_raw(&ca23_script(), 10.0, 6, set);
    let second = run_raw(&ca23_script(), 10.0, 6, set);
    assert_eq!(
        first, second,
        "deux exécutions à 6 fils : sortie identique octet pour octet"
    );
    let reference: Value = serde_json::from_slice(&first).unwrap();
    assert_all_kinds_present_and_applied(&reference);
    for threads in [1, 2, 3] {
        let other = run_json(&ca23_script(), 10.0, threads, set);
        assert_eq!(
            other["state_hash"], reference["state_hash"],
            "{threads} fils"
        );
        assert_eq!(other["counters"], reference["counters"], "{threads} fils");
        assert_eq!(
            other["t_end_tdb_s"], reference["t_end_tdb_s"],
            "{threads} fils"
        );
        assert_eq!(
            normalized_journal(&other),
            normalized_journal(&reference),
            "{threads} fils : journal"
        );
        assert_eq!(
            other["reports"], reference["reports"],
            "{threads} fils : rapports"
        );
    }
    println!(
        "CA-23 P6 ({set}) : hachage {} ; compteurs {}",
        reference["state_hash"], reference["counters"]
    );
}

#[test]
fn ca23_p6_ten_years_with_every_event_type_is_bit_identical_for_1_2_3_and_6_threads() {
    ca23_p6("sample");
}

#[test]
#[ignore = "jeu complet data/testmasses/full/ (hors git) : voir l'en-tête du fichier"]
fn ca23_p6_ten_years_with_every_event_type_is_bit_identical_on_the_full_set() {
    ca23_p6("full");
}

#[test]
fn ef30_demo_is_replayed_identically_and_its_report_equals_the_impact_report() {
    let first = run_raw(&demo_script(), 0.1, 2, "sample");
    let second = run_raw(&demo_script(), 0.1, 2, "sample");
    assert_eq!(first, second, "deux rejeux de la démo : sortie identique");
    let doc: Value = serde_json::from_slice(&first).unwrap();
    assert_eq!(doc["counters"]["impacts"], 1);
    assert_eq!(doc["counters"]["skipped"], 0);
    let report = doc["reports"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["title"] == "event-report-impact")
        .expect("rapport d'impact");
    let measured = |key: &str| -> f64 {
        report["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["key"] == key)
            .unwrap_or_else(|| panic!("grandeur {key}"))["value"]
            .as_f64()
            .unwrap()
    };
    // Lune (bodies.json, DE440 et constantes.md), météore R = 10 m, 3000 kg/m^3, vitesse et angle mesurés au contact.
    let expected = scalar_impact_report(&ScalarImpact {
        target_category: "moon".to_owned(),
        target_horizons_id: Some("301".to_owned()),
        target_gm_m3_per_s2: 4_902_800_118_457.551,
        target_radius_m: 1_737_400.0,
        projectile_radius_m: 10.0,
        projectile_density_kg_m3: 3000.0,
        speed_m_per_s: measured("impact-speed"),
        angle_from_horizontal_rad: measured("impact-angle"),
    });
    assert!(
        (measured("impact-speed") - 2.0e4).abs() < 1.0,
        "vitesse visée 20 km/s"
    );
    for (key, q) in &expected.items {
        let key = key.0.as_ref();
        let (value, relative) = (measured(key), 1.0e-12);
        match key {
            // Ce que la cible au repos de la version scalaire ne représente pas : l'énergie du troisième corps et le
            // moment cinétique (géométrie réelle du contact, `b` = 0,7071 visé à 1e-4 près).
            "impact-third-body-energy" => assert!(value != 0.0, "le Soleil agit sur le contact"),
            "impact-angular-momentum" => {
                assert!(
                    (value - q.value_si).abs() <= 1.0e-6 * q.value_si.abs(),
                    "{key}"
                );
            }
            _ => assert!(
                (value - q.value_si).abs() <= relative * q.value_si.abs(),
                "{key} : monde {value}, impact_report {}",
                q.value_si
            ),
        }
    }
    let warnings: Vec<&str> = report["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w.as_str().unwrap())
        .collect();
    let scalar_warnings: Vec<&str> = expected.warnings.iter().map(|w| w.0.as_ref()).collect();
    assert_eq!(warnings, scalar_warnings, "mêmes mentions");
}

fn run_failing(script_text: &str, name: &str) -> String {
    let dir = std::env::temp_dir().join(format!("pandora-p6f-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("script.json");
    std::fs::write(&script, script_text).unwrap();
    let out = command(&script, 0.05, 1, "sample")
        .output()
        .expect("lancement");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn bad_scripts_and_refused_events_exit_with_code_1_and_a_message() {
    let malformed = run_failing(r#"[{"offset_days":1}]"#, "malformed");
    assert!(malformed.contains("script : entrée 0"), "{malformed}");
    let unknown = run_failing(
        r#"[{"offset_days":1,"kind":"explode","payload":{}}]"#,
        "unknown",
    );
    assert!(unknown.contains("explode"), "{unknown}");
    let invalid = run_failing(
        r#"[{"offset_days":1,"kind":"remove-body","payload":{"nope":1}}]"#,
        "invalid",
    );
    assert!(invalid.contains("refusée"), "{invalid}");
    // 0,05 an = 18,3 j : une entrée à 30 j tombe après la fin.
    let late = run_failing(
        r#"[{"offset_days":30,"kind":"remove-body","payload":{"object":1048576}}]"#,
        "late",
    );
    assert!(late.contains("après la fin"), "{late}");
}

/// Dossier temporaire supprimé à la fin du test (même en cas d'échec).
struct TempRoot(PathBuf);

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Copie récursive de `from` vers `to`, sans le dossier `skip_dir` (nom exact d'un dossier, à tout niveau).
fn copy_tree_without(from: &Path, to: &Path, skip_dir: &str) {
    std::fs::create_dir_all(to).expect("création du dossier");
    for entry in std::fs::read_dir(from).expect("lecture du dossier") {
        let entry = entry.expect("entrée");
        let (src, dst) = (entry.path(), to.join(entry.file_name()));
        if entry.file_type().expect("type").is_dir() {
            if entry.file_name() != skip_dir {
                copy_tree_without(&src, &dst, skip_dir);
            }
        } else {
            std::fs::copy(&src, &dst).expect("copie");
        }
    }
}

/// Copie de `data/` sans `testmasses/full/` : la racine de données d'une installation qui n'a pas le jeu complet.
fn data_root_without_full_set(tag: &str) -> TempRoot {
    let root =
        TempRoot(std::env::temp_dir().join(format!("pandora-p6f-{tag}-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&root.0);
    copy_tree_without(&repo().join("data"), &root.0.join("data"), "full");
    assert!(!root.0.join("data/testmasses/full").exists());
    root
}

#[test]
fn a_missing_full_set_is_an_explicit_error_never_a_fallback_on_the_sample() {
    let root = data_root_without_full_set("nofull");
    let out = command_in(&root.0, &demo_script(), 0.1, 1, "full")
        .output()
        .expect("lancement");
    assert_eq!(out.status.code(), Some(1), "code de sortie 1 attendu");
    assert!(out.stdout.is_empty(), "aucune sortie sans le jeu complet");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("erreur") && stderr.contains("testmasses/full"),
        "message explicite attendu : {stderr}"
    );
    // Le même dossier sans `full/` reste utilisable avec l'échantillon : c'est bien `full` qui est refusé.
    let ok = command_in(&root.0, &demo_script(), 0.1, 1, "sample")
        .output()
        .expect("lancement");
    assert_eq!(
        ok.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
}

#[test]
fn a_present_full_set_is_used_when_requested() {
    if !repo().join("data/testmasses/full/index.json").exists() {
        return;
    }
    let out = command(&demo_script(), 0.1, 1, "full")
        .output()
        .expect("lancement");
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let doc: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(doc["testmasses"], "full");
}

/// Le `state_hash` de la CLI égale celui du monde construit par le chemin de production (origine
/// `solar_system_origin()`, registres livrés, mêmes appels que la commande) sur la démo EF-30.
#[test]
fn the_cli_hash_equals_the_hash_of_a_production_built_world() {
    use pandora_data::testmasses::{TestMassSet, load_index_of};
    use pandora_sim::constants::{DAY_S, JULIAN_YEAR_S};
    use pandora_world::snapshots::SnapshotPolicy;
    use pandora_world::{SolarBuild, World, WorldConfig};

    let root = pandora_data::locate_root(Some(&repo()), Path::new(".")).expect("racine");
    let data = pandora_data::load(&root).expect("données");
    let index = load_index_of(&root, &data.sources, TestMassSet::Sample).expect("index");
    let registries = std::sync::Arc::new(pandora_content::builtin().expect("registres"));
    let build = SolarBuild {
        root: &root,
        ds: &data,
        test_masses: Some(std::sync::Arc::new(index)),
        origin: pandora_model::galactic::solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads: 2,
        },
    };
    let t0 = 820_497_600.0;
    let mut world = World::new_solar(registries.clone(), &build, t0, &mut |_| {}).expect("monde");
    let script: Value =
        serde_json::from_str(&std::fs::read_to_string(demo_script()).unwrap()).unwrap();
    for e in script.as_array().unwrap() {
        let epoch = t0 + e["offset_days"].as_f64().unwrap() * DAY_S;
        world.advance_to(epoch).expect("avance");
        let kind = registries
            .events
            .kinds()
            .find(|k| k.0 == e["kind"].as_str().unwrap())
            .cloned()
            .expect("type");
        world
            .submit(kind, epoch, e["payload"].clone())
            .expect("saisie");
    }
    world.advance_to(t0 + 0.1 * JULIAN_YEAR_S).expect("avance");
    let cli = run_json(&demo_script(), 0.1, 2, "sample");
    assert_eq!(cli["state_hash"], pandora_sim::to_hex(world.state_hash()));
}

#[test]
fn bad_durations_are_refused_before_any_world_is_built() {
    let mut messages = Vec::new();
    // Au-delà de `RUN_MAX_YEARS`, puis fin après `SIM_MAX_TDB_S` (départ 2026, 20 000 ans ; ADR-0033 § 2).
    for years in [2_000_000.0, 20_000.0] {
        let out = command(&demo_script(), years, 1, "sample")
            .output()
            .expect("lancement");
        assert_eq!(out.status.code(), Some(1), "{years} ans : {out:?}");
        messages.push(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    assert!(messages[0].contains("--years"), "{}", messages[0]);
    assert!(messages[1].contains("plage"), "{}", messages[1]);
}
