//! U4k (ADR-0027 point 11, D83, A-45) : `pandora-sim game demo`, la partie de démo EF-30.
//!
//! | Test | Critère |
//! |---|---|
//! | `k1_game_demo_is_deterministic` | deux exécutions sur l'échantillon : fichiers identiques octet pour octet, `build_id` vide, pas de vue |
//! | `k2_the_demo_game_reloads_and_accepts_the_aimed_shot` | rechargement par `World::from_game` : hachage égal à celui de la commande ; aucun événement ; un `spawn-body` visé sur la Lune à `DEMO_DATE`, impact à + 6 h, est accepté et produit un impact |
//! | `k3_the_game_is_stopped_at_the_date_before_the_impact` | date = impact du scénario de démo - 6 h ; pause, facteur 3 600 |
//! | `k4_bad_inputs_are_refused_and_write_nothing` | scénario absent, jeu inconnu : code non nul, aucun fichier |
//!
//! Le tir n'est pas dans la partie : le directeur de démo (U4e) le fait en direct.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::Arc;

use pandora_data::testmasses::{TestMassSet, load_index_of};
use pandora_data::{load, locate_root};
use pandora_model::galactic::solar_system_origin;
use pandora_scenario::save::read_save;
use pandora_sim::constants::DAY_S;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{SolarBuild, World, WorldConfig};
use serde_json::Value;

/// Avance de la partie sur l'impact du scénario de démo (plan U4, § 2.5).
const LEAD_S: f64 = 6.0 * 3600.0;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Self {
        Self(std::env::temp_dir().join(format!("pandora-u4k-{}-{name}", std::process::id())))
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn demo_cmd(out: &Path, threads: &str, extra: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_pandora-sim"))
        .args(["game", "demo", "--data"])
        .arg(repo())
        .args(["--set", "sample", "--threads", threads, "--out"])
        .arg(out)
        .args(extra)
        .output()
        .expect("lancement de pandora-sim")
}

fn ok(out: &Output) -> Value {
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).expect("JSON")
}

fn demo_scenario() -> Value {
    let path = repo().join("data/scenarios/demo-meteor-moon.pandora.json");
    serde_json::from_slice(&std::fs::read(path).expect("scénario")).expect("JSON")
}

fn demo_date_tdb_s() -> f64 {
    let impact = demo_scenario()["events"][0]["payload"]["trajectory"]["impact_epoch_tdb_s"]
        .as_f64()
        .expect("impact");
    impact - LEAD_S
}

fn load_sample(file: &pandora_scenario::save::SaveFile) -> World {
    let root = locate_root(Some(&repo()), Path::new(".")).expect("racine");
    let ds = load(&root).expect("données");
    let index = load_index_of(&root, &ds.sources, TestMassSet::Sample).expect("échantillon");
    let build = SolarBuild {
        root: &root,
        ds: &ds,
        test_masses: Some(Arc::new(index)),
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads: 2,
        },
    };
    let registries = Arc::new(pandora_content::builtin().expect("registres"));
    World::from_game(registries, &build, file, &[])
        .expect("chargement")
        .0
}

#[test]
#[ignore = "lot 3f : démo à régénérer"]
fn k1_game_demo_is_deterministic() {
    let (a, b) = (Temp::new("k1a.pandora-save"), Temp::new("k1b.pandora-save"));
    ok(&demo_cmd(&a.0, "2", &[]));
    ok(&demo_cmd(&b.0, "1", &[]));
    let (bytes_a, bytes_b) = (std::fs::read(&a.0).unwrap(), std::fs::read(&b.0).unwrap());
    assert!(!bytes_a.is_empty());
    assert_eq!(
        bytes_a, bytes_b,
        "mêmes octets, quel que soit le nombre de fils"
    );
    let file = read_save(&a.0).expect("relecture");
    assert_eq!(file.header.build_id, "", "fichier lié à aucun build");
    assert!(file.header.view.is_none());
}

#[test]
#[ignore = "lot 3f : démo à régénérer"]
fn k2_the_demo_game_reloads_and_accepts_the_aimed_shot() {
    let out = Temp::new("k2.pandora-save");
    let report = ok(&demo_cmd(&out.0, "2", &[]));
    let file = read_save(&out.0).expect("relecture");
    let mut world = load_sample(&file);
    let hash: String = world
        .state_hash()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(
        report["state_hash"],
        hash.as_str(),
        "hachage de la commande"
    );
    assert_eq!(
        world.event_log().len(),
        0,
        "la partie ne contient pas le tir"
    );

    // Le tir du directeur : la charge utile du scénario de démo, visée sur la Lune, impact 6 h plus tard.
    let present = world.time_tdb_s();
    let mut payload = demo_scenario()["events"][0]["payload"].clone();
    payload["trajectory"]["impact_epoch_tdb_s"] = Value::from(present + LEAD_S);
    let kind = pandora_content::builtin()
        .expect("registres")
        .events
        .kinds()
        .find(|k| k.0 == "spawn-body")
        .cloned()
        .expect("type spawn-body");
    world.submit(kind, present, payload).expect("tir accepté");
    world.advance_to(present + DAY_S).expect("avance");
    let impacts = world
        .event_log()
        .iter()
        .filter(|e| e.kind.0 == "impact")
        .count();
    assert_eq!(impacts, 1, "le tir produit un impact");
}

#[test]
#[ignore = "lot 3f : démo à régénérer"]
fn k3_the_game_is_stopped_at_the_date_before_the_impact() {
    let out = Temp::new("k3.pandora-save");
    ok(&demo_cmd(&out.0, "2", &[]));
    let file = read_save(&out.0).expect("relecture");
    assert_eq!(file.header.present_tdb_s, demo_date_tdb_s());
    assert!(file.header.settings.paused);
    assert_eq!(file.header.settings.warp_s_per_s, 3_600.0);
    assert!(file.header.events.is_empty());
}

#[test]
fn k4_bad_inputs_are_refused_and_write_nothing() {
    let out = Temp::new("k4.pandora-save");
    let missing = demo_cmd(&out.0, "2", &["--scenario", "n-existe-pas.pandora.json"]);
    assert_eq!(missing.status.code(), Some(1));
    assert!(!out.0.exists());
    let unknown = Command::new(env!("CARGO_BIN_EXE_pandora-sim"))
        .args(["game", "demo", "--set", "huge", "--out"])
        .arg(&out.0)
        .output()
        .expect("lancement");
    assert_eq!(unknown.status.code(), Some(2), "clap refuse le jeu");
    assert!(!out.0.exists());
}
