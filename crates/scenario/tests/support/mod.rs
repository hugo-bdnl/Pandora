//! Outils communs des tests du format (lot P8a) : registres factices (`scenario` n'a pas `content` en dépendance),
//! scénario valide de référence, mutations de JSON, dossier temporaire.
#![allow(dead_code)] // chaque fichier de test n'emploie qu'une partie des outils

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use pandora_coords::UniversePos;
use pandora_coords::glam::DVec3;
use pandora_events::{
    EventContext, EventEnvelope, EventError, EventKind, EventOrigin, EventOutcome, EventRegistry,
    EventType, Registries,
};
use pandora_model::{
    CategoryRegistry, EventId, Fidelity, FileDigest, ObjectId, Region, RegionId, Selection,
};
use pandora_scenario::{
    CURRENT_VERSION, FORMAT_ID, ImportLimits, Scenario, Settings, TestMassSetName, ViewState,
};
use serde_json::{Value, json};

pub const FIRST_RUNTIME: u64 = 1000;
pub const T_MIN: f64 = -1.0e10;
pub const T_MAX: f64 = 1.0e10;
pub const KNOWN_KEYS: &[&str] = &["k1"];
pub const KNOWN_GENERATORS: &[(&str, u32)] = &[("gen-a", 3)];
pub const BUILD: &str = "build-1";

/// Crée des objets (`objects` dans la charge utile) ; schéma 1.
pub struct SpawnDummy;
/// Schéma 2 ; migration 1 -> 2 : `{"old": x}` devient `{"new": x}`. `validate` contrôle le contexte d'import.
pub struct Evolving;
/// Schéma 1 ; `validate` refuse `{"bad": true}`.
pub struct Strict;

fn outcome() -> EventOutcome {
    EventOutcome {
        changes: Vec::new(),
        report: None,
    }
}

fn invalid(reason: &str) -> EventError {
    EventError::InvalidPayload(reason.to_owned())
}

impl EventType for SpawnDummy {
    fn kind(&self) -> EventKind {
        EventKind("spawn-dummy".into())
    }
    fn schema_version(&self) -> u32 {
        1
    }
    fn validate(&self, _: &Value, _: &EventContext<'_>) -> Result<(), EventError> {
        Ok(())
    }
    fn apply(&self, _: &Value, _: &EventContext<'_>) -> Result<EventOutcome, EventError> {
        Ok(outcome())
    }
    fn migrate(&self, _: u32, payload: Value) -> Result<Value, EventError> {
        Ok(payload)
    }
    fn created_object_ids(&self, payload: &Value) -> Vec<u64> {
        payload["objects"]
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_u64).collect())
            .unwrap_or_default()
    }
}

impl EventType for Evolving {
    fn kind(&self) -> EventKind {
        EventKind("evolving".into())
    }
    fn schema_version(&self) -> u32 {
        2
    }
    /// Le contexte d'import : magasin vide dont le prochain identifiant est le premier d'exécution, aucun état,
    /// `known_message_keys` et `t_tdb_s` venus de l'appelant et de l'enveloppe.
    fn validate(&self, payload: &Value, ctx: &EventContext<'_>) -> Result<(), EventError> {
        if payload.get("new").is_none() {
            return Err(invalid("champ `new` absent"));
        }
        if !ctx.objects.is_empty() || ctx.objects.next_id() != ObjectId(FIRST_RUNTIME) {
            return Err(invalid("magasin d'import"));
        }
        if ctx.states.state(ObjectId(0)).is_some() {
            return Err(invalid("états d'import"));
        }
        if ctx.first_runtime_object_id != FIRST_RUNTIME || !ctx.known_message_keys.contains(&"k1") {
            return Err(invalid("limites d'import"));
        }
        match payload.get("t").and_then(Value::as_f64) {
            Some(t) if t.to_bits() != ctx.t_tdb_s.to_bits() => Err(invalid("époque du contexte")),
            _ => Ok(()),
        }
    }
    fn apply(&self, _: &Value, _: &EventContext<'_>) -> Result<EventOutcome, EventError> {
        Ok(outcome())
    }
    fn migrate(&self, from: u32, payload: Value) -> Result<Value, EventError> {
        if from != 1 {
            return Err(EventError::UnsupportedVersion {
                kind: self.kind(),
                version: from,
            });
        }
        Ok(json!({ "new": payload["old"].clone() }))
    }
    fn created_object_ids(&self, _: &Value) -> Vec<u64> {
        Vec::new()
    }
}

impl EventType for Strict {
    fn kind(&self) -> EventKind {
        EventKind("strict".into())
    }
    fn schema_version(&self) -> u32 {
        1
    }
    fn validate(&self, payload: &Value, _: &EventContext<'_>) -> Result<(), EventError> {
        if payload["bad"] == Value::Bool(true) {
            return Err(invalid("bad"));
        }
        Ok(())
    }
    fn apply(&self, _: &Value, _: &EventContext<'_>) -> Result<EventOutcome, EventError> {
        Ok(outcome())
    }
    fn migrate(&self, _: u32, payload: Value) -> Result<Value, EventError> {
        Ok(payload)
    }
    fn created_object_ids(&self, _: &Value) -> Vec<u64> {
        Vec::new()
    }
}

pub fn registries() -> Registries {
    let events = EventRegistry::new()
        .register(Arc::new(SpawnDummy))
        .and_then(|r| r.register(Arc::new(Evolving)))
        .and_then(|r| r.register(Arc::new(Strict)))
        .expect("types distincts");
    Registries {
        categories: CategoryRegistry::new(),
        events,
    }
}

pub fn limits() -> ImportLimits<'static> {
    ImportLimits {
        t_min_tdb_s: T_MIN,
        t0_max_tdb_s: T_MAX,
        t_max_tdb_s: T_MAX,
        first_runtime_object_id: FIRST_RUNTIME,
        known_message_keys: KNOWN_KEYS,
        known_generators: KNOWN_GENERATORS,
        current_build_id: BUILD,
    }
}

pub fn envelope(
    id: u64,
    seq: u64,
    epoch: f64,
    kind: &str,
    schema: u32,
    payload: Value,
) -> EventEnvelope {
    EventEnvelope {
        id: EventId(id),
        seq,
        epoch_tdb_s: epoch,
        kind: EventKind(kind.into()),
        schema_version: schema,
        origin: EventOrigin::User,
        payload,
    }
}

pub fn region(id: u32) -> Region {
    Region {
        id: RegionId(id),
        name: format!("region-{id}"),
        origin: UniversePos {
            cell: [0, 0, 0],
            offset_m: DVec3::ZERO,
        },
        fidelity: Fidelity::NBody,
        primary: Some(ObjectId(0)),
    }
}

/// Scénario valide, aux valeurs repérables dans le texte JSON (t0 = 0.0, présent = 100.0, warp = 2.0, première
/// époque = 50.0, caméra = [1.0, 2.0, 3.0]).
pub fn valid_scenario() -> Scenario {
    Scenario {
        format: FORMAT_ID.into(),
        version: CURRENT_VERSION,
        app_version: "0.0.0-test".into(),
        build_id: BUILD.into(),
        t0_tdb_s: 0.0,
        present_tdb_s: 100.0,
        data_digests: vec![
            FileDigest {
                path: "data/sources.json".into(),
                sha256: std::array::from_fn(|i| (i * 7 + 1) as u8),
            },
            FileDigest {
                path: "data/bodies.json".into(),
                sha256: [0xab; 32],
            },
        ],
        test_mass_set: Some(TestMassSetName::Sample),
        universe_seed: 0,
        generators: Vec::new(),
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 2.0,
            paused: false,
        },
        regions: vec![region(0)],
        events: vec![
            envelope(
                1,
                1,
                50.0,
                "spawn-dummy",
                1,
                json!({ "objects": [FIRST_RUNTIME] }),
            ),
            envelope(2, 2, 60.0, "evolving", 2, json!({ "new": 1.5 })),
        ],
        view: Some(ViewState {
            target: Some(Selection::Object(ObjectId(3))),
            camera: UniversePos {
                cell: [1, -2, 3],
                offset_m: DVec3::new(1.0, 2.0, 3.0),
            },
            orientation_xyzw: [0.0, 0.0, 0.0, 1.0],
        }),
    }
}

/// Octets du scénario sans passer par `to_bytes` (les refus se testent indépendamment de l'écriture).
pub fn compact(s: &Scenario) -> Vec<u8> {
    serde_json::to_vec(s).expect("sérialisation")
}

pub fn compact_text(s: &Scenario) -> String {
    String::from_utf8(compact(s)).expect("utf-8")
}

/// Le scénario valide, un champ du `Value` modifié.
pub fn mutated(f: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut v = serde_json::to_value(valid_scenario()).expect("valeur");
    f(&mut v);
    serde_json::to_vec(&v).expect("octets")
}

/// Le texte JSON compact du scénario valide dont la première occurrence de `from` devient `to`.
pub fn replaced(from: &str, to: &str) -> Vec<u8> {
    let text = compact_text(&valid_scenario());
    assert!(text.contains(from), "`{from}` absent de {text}");
    text.replacen(from, to, 1).into_bytes()
}

static COUNTER: AtomicUsize = AtomicUsize::new(0);

/// Dossier temporaire unique, supprimé à la fin du test.
pub struct TempDir(pub PathBuf);

impl TempDir {
    pub fn new(label: &str) -> Self {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("pandora-p8a-{label}-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("création du dossier temporaire");
        Self(dir)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// Noms des fichiers du dossier, triés.
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.0)
            .expect("lecture du dossier")
            .map(|e| {
                e.expect("entrée")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
