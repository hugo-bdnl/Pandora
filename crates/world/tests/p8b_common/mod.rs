//! Outils communs des tests du lot P8b : monde du système solaire sur l'échantillon (18 masses-tests), registres livrés
//! de `content`, script de CA-23 et démo EF-30, export et import PAR FICHIER (`write_file` puis `read_file`).
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use pandora_data::testmasses::{TestMassIndex, TestMassSet, load_index_of};
use pandora_data::{
    DataRoot, DataSet, FIRST_RUNTIME_OBJECT_ID, calendar, load, load_e11_scene, locate_root,
};
use pandora_events::{EventEnvelope, EventKind, EventOrigin, Registries};
use pandora_model::EventId;
use pandora_model::galactic::solar_system_origin;
use pandora_scenario::{ImportLimits, ImportWarning, Scenario, Settings, read_file, write_file};
use pandora_sim::constants::{DAY_S, JULIAN_YEAR_S};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::time::{SIM_MAX_TDB_S, T0_MAX_TDB_S, T0_MIN_TDB_S};
use pandora_world::{AdvanceReport, ScenarioMeta, SolarBuild, World, WorldConfig};
use serde_json::Value;

pub type Hash = [u8; 32];

pub struct Env {
    pub root: DataRoot,
    pub ds: DataSet,
    pub index: Arc<TestMassIndex>,
}

impl Env {
    /// Le monde du produit : les 26 corps massifs d'E1.2.
    pub fn load() -> Self {
        Self::with(load)
    }

    /// La scène d'E1.1 (14 corps, barycentres : `pandora_data::load_e11_scene`), pour les tests dont le critère est celui
    /// d'E1.1 : niveau analytique (refusé tant qu'une lune est dans le bloc : l'orbite d'Io autour du Soleil peut ne pas
    /// être liée, remède au lot 1d), budget de rejeu du chargement calibré à 14 corps (R29, lot 1g).
    pub fn load_e11() -> Self {
        Self::with(load_e11_scene)
    }

    fn with(loader: fn(&DataRoot) -> Result<DataSet, pandora_data::DataError>) -> Self {
        let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let root = locate_root(Some(&dir), Path::new(".")).expect("racine des données");
        let ds = loader(&root).expect("chargement");
        let index = load_index_of(&root, &ds.sources, TestMassSet::Sample).expect("échantillon");
        assert_eq!(index.entries.len(), 18, "l'échantillon versionné");
        Self {
            root,
            ds,
            index: Arc::new(index),
        }
    }

    pub fn build(&self, threads: usize, policy: SnapshotPolicy) -> SolarBuild<'_> {
        SolarBuild {
            root: &self.root,
            ds: &self.ds,
            test_masses: Some(Arc::clone(&self.index)),
            origin: solar_system_origin(),
            cfg: WorldConfig {
                snapshot_policy: policy,
                threads,
            },
        }
    }

    pub fn world(&self, threads: usize) -> World {
        self.world_at(t0(), threads)
    }

    pub fn world_at(&self, t: f64, threads: usize) -> World {
        World::new_solar(
            registries(),
            &self.build(threads, SnapshotPolicy::default()),
            t,
            &mut |_| {},
        )
        .expect("monde")
    }
}

pub fn registries() -> Arc<Registries> {
    Arc::new(pandora_content::builtin().expect("registres livrés"))
}

pub fn t0() -> f64 {
    calendar::jan_1_tdb_s(2026)
}

pub fn kind(k: &str) -> EventKind {
    EventKind(k.to_owned())
}

pub fn limits() -> ImportLimits<'static> {
    ImportLimits {
        t_min_tdb_s: T0_MIN_TDB_S,
        t0_max_tdb_s: T0_MAX_TDB_S,
        t_max_tdb_s: SIM_MAX_TDB_S,
        first_runtime_object_id: FIRST_RUNTIME_OBJECT_ID,
        known_message_keys: &[],
        known_generators: &[],
        current_build_id: "test-build",
    }
}

pub fn meta(present_tdb_s: f64) -> ScenarioMeta {
    ScenarioMeta {
        app_version: "0.0.0-test".to_owned(),
        build_id: "test-build".to_owned(),
        present_tdb_s,
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 86_400.0,
            paused: false,
        },
        view: None,
    }
}

/// Fichier temporaire propre au processus et au test ; retiré à la destruction.
pub struct TempFile(pub PathBuf);

impl TempFile {
    pub fn new(name: &str) -> Self {
        Self(std::env::temp_dir().join(format!(
            "pandora-p8b-{}-{name}.pandora.json",
            std::process::id()
        )))
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Export de `w` puis relecture PAR FICHIER (le chemin du produit).
pub fn through_file(w: &World, present_tdb_s: f64, name: &str) -> (Scenario, Vec<ImportWarning>) {
    let s = w.to_scenario(&meta(present_tdb_s)).expect("export");
    let file = TempFile::new(name);
    write_file(&file.0, &s).expect("écriture");
    read_file(&file.0, &registries(), &limits()).expect("relecture")
}

/// Import sur l'échantillon, sans repli : le monde rendu est à son ancre.
pub fn import(env: &Env, s: &Scenario, threads: usize) -> (World, Vec<ImportWarning>) {
    World::from_scenario(
        registries(),
        &env.build(threads, SnapshotPolicy::default()),
        s,
        &mut |_| {},
    )
    .expect("import")
}

// ------------------------------------------------------------------------------------------------- scripts

pub struct Entry {
    pub offset_days: f64,
    pub kind: String,
    pub payload: Value,
}

pub fn load_script(path: &Path) -> Vec<Entry> {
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

pub fn ca23_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../sim-cli/tests/fixtures/ca23-p6-script.json")
}

pub fn demo_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/demo-meteor-moon.json")
}

pub struct Played {
    pub ids: Vec<EventId>,
    pub reports: Vec<(EventId, pandora_events::Report)>,
}

/// Comme `pandora-sim events` : avance à chaque époque, saisit, puis avance jusqu'à `t0 + years`.
pub fn play(w: &mut World, entries: &[Entry], years_after_t0: f64) -> Played {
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
    played
        .reports
        .extend(advance(w, years(years_after_t0)).reports);
    played
}

/// Saisit toutes les entrées À T0 pour leur époque (ajout seul, comme `pandora-sim scenario export`).
pub fn submit_all_at_t0(w: &mut World, entries: &[Entry]) -> Vec<EventId> {
    entries
        .iter()
        .map(|e| {
            w.submit(
                kind(&e.kind),
                t0() + e.offset_days * DAY_S,
                e.payload.clone(),
            )
            .expect("saisie")
        })
        .collect()
}

pub fn advance(w: &mut World, t: f64) -> AdvanceReport {
    w.advance_to(t).expect("avance")
}

pub fn years(y: f64) -> f64 {
    t0() + y * JULIAN_YEAR_S
}

/// Événements de simulation du journal, du type `k`.
pub fn simulation_events(w: &World, k: &str) -> Vec<EventEnvelope> {
    w.event_log()
        .iter()
        .filter(|e| e.origin == EventOrigin::Simulation && e.kind.0 == k)
        .cloned()
        .collect()
}

/// Ce qui d'un événement de simulation doit se reproduire : époque (bits), type, charge (`id` et `seq` exclus).
pub fn signature(e: &EventEnvelope) -> (u64, String, String) {
    (
        e.epoch_tdb_s.to_bits(),
        e.kind.0.clone(),
        e.payload.to_string(),
    )
}

pub fn user_events(w: &World) -> Vec<EventEnvelope> {
    w.event_log()
        .iter()
        .filter(|e| e.origin == EventOrigin::User)
        .cloned()
        .collect()
}

/// Signatures des événements de simulation (impacts et `tidal-warning`) avec leur rapport, dans l'ordre du journal.
pub fn simulation_signatures(
    w: &World,
    reports: &[(EventId, pandora_events::Report)],
) -> Vec<String> {
    w.event_log()
        .iter()
        .filter(|e| e.origin == EventOrigin::Simulation)
        .map(|e| {
            let report = reports.iter().find(|(id, _)| *id == e.id).map(|(_, r)| r);
            format!("{:?}|{report:?}", signature(e))
        })
        .collect()
}

/// Critère commun d'EF-31 : même hachage, mêmes compteurs, mêmes journaux hors `id` et `seq` de simulation.
pub fn assert_same_world(a: &World, b: &World, context: &str) {
    assert_eq!(
        a.time_tdb_s().to_bits(),
        b.time_tdb_s().to_bits(),
        "{context} : instant"
    );
    assert_eq!(a.state_hash(), b.state_hash(), "{context} : hachage D7");
    assert_eq!(
        a.next_runtime_object_id(),
        b.next_runtime_object_id(),
        "{context} : compteur d'objets"
    );
    assert_eq!(
        user_events(a),
        user_events(b),
        "{context} : journal de l'utilisateur"
    );
    let sims = |w: &World| -> Vec<(u64, String, String)> {
        w.event_log()
            .iter()
            .filter(|e| e.origin == EventOrigin::Simulation)
            .map(signature)
            .collect()
    };
    assert_eq!(sims(a), sims(b), "{context} : événements de simulation");
    let statuses = |w: &World| -> Vec<String> {
        user_events(w)
            .iter()
            .map(|e| format!("{:?}", w.event_status(e.id)))
            .collect()
    };
    assert_eq!(statuses(a), statuses(b), "{context} : statuts");
}
