//! Lot P8f, CA-54 (volet P8) : critère d'ENF-25 « sauvegardée, rechargée », plan-p8.md § 2.7 et § 6.3.
//!
//! Une catégorie factice `probe-test` (rôle `TestMass`, propriété `radius`) et un type d'événement factice
//! `spawn-probe-test` sont définis **dans ce fichier**, hors de `model`, `events`, `world`, `scenario` et `content`.
//! Un objet de cette catégorie est créé par événement, le monde est exporté PAR FICHIER, relu, reconstruit par
//! `World::from_scenario`, puis avancé jusqu'au même instant : l'objet existe, sa catégorie est `probe-test`, il est
//! sélectionnable (`state_of`) et le hachage D7 est égal. Contre-épreuve : le même fichier lu avec les registres livrés
//! seuls est refusé (`Event(UnknownKind)`), par `read_file` comme par `from_scenario`, et un monde courant passé à
//! l'hôte reste intact.
//!
//! Preuve « 0 ligne de noyau » : ce fichier est commité seul (aucun fichier de `crates/*/src/` dans le commit) ; la
//! sortie de `git show --stat` et celle du test sont archivées dans `measurements/p8/ca54-diff.txt`.

mod p8b_common;

use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use p8b_common::*;
use pandora_data::FIRST_RUNTIME_OBJECT_ID;
use pandora_events::{
    Change, EventContext, EventError, EventKind, EventOutcome, EventType, Registries,
};
use pandora_model::{
    Category, CategoryId, DynamicsRole, EventId, MessageKey, Object, ObjectId, PropertyKey,
    PropertySpec, Provenance, Quantity, RegionId, RenderHint, StateVector, Unit, keys,
};
use pandora_scenario::{ImportError, read_file, write_file};
use pandora_sim::constants::DAY_S;
use pandora_world::WorldError;
use pandora_world::host::{HostCommand, HostNotice, spawn};
use serde_json::{Value, json};

const CATEGORY: &str = "probe-test";
const KIND: &str = "spawn-probe-test";

/// Catégorie factice : une sonde, masse-test dont seul le rayon est déclaré.
struct ProbeTest;

impl Category for ProbeTest {
    fn id(&self) -> CategoryId {
        CategoryId::new(CATEGORY)
    }
    fn label(&self) -> MessageKey {
        MessageKey::from_static("category-probe-test")
    }
    fn properties(&self) -> &[PropertySpec] {
        static SPECS: OnceLock<Vec<PropertySpec>> = OnceLock::new();
        SPECS.get_or_init(|| {
            vec![PropertySpec {
                key: PropertyKey::new(keys::RADIUS),
                unit: Unit::M,
                required: true,
                editable: true,
                min_si: f64::MIN_POSITIVE,
                max_si: 1.0e6,
            }]
        })
    }
    fn dynamics_role(&self) -> DynamicsRole {
        DynamicsRole::TestMass
    }
    fn render_hint(&self, _object: &Object) -> RenderHint {
        RenderHint::Point
    }
}

/// Type d'événement factice (schéma 1) : crée une sonde `{ object, radius_m, state }`.
struct SpawnProbeTest;

struct ProbePayload {
    object: u64,
    radius_m: f64,
    state: StateVector,
}

fn invalid(reason: &str) -> EventError {
    EventError::InvalidPayload(reason.to_owned())
}

fn vec3(v: &Value) -> Option<[f64; 3]> {
    let a = v.as_array()?;
    (a.len() == 3).then_some(())?;
    Some([a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?])
}

fn parse_probe(payload: &Value) -> Result<ProbePayload, EventError> {
    let object = payload["object"]
        .as_u64()
        .ok_or_else(|| invalid("object"))?;
    let radius_m = payload["radius_m"]
        .as_f64()
        .filter(|r| r.is_finite() && *r > 0.0)
        .ok_or_else(|| invalid("radius_m"))?;
    let state = StateVector {
        position_m: vec3(&payload["state"]["position_m"]).ok_or_else(|| invalid("position_m"))?,
        velocity_m_per_s: vec3(&payload["state"]["velocity_m_per_s"])
            .ok_or_else(|| invalid("velocity_m_per_s"))?,
    };
    Ok(ProbePayload {
        object,
        radius_m,
        state,
    })
}

impl EventType for SpawnProbeTest {
    fn kind(&self) -> EventKind {
        EventKind(KIND.to_owned())
    }
    fn schema_version(&self) -> u32 {
        1
    }
    fn validate(&self, payload: &Value, ctx: &EventContext<'_>) -> Result<(), EventError> {
        let p = parse_probe(payload)?;
        if p.object < ctx.first_runtime_object_id {
            return Err(invalid(
                "identifiant sous le premier identifiant d'exécution",
            ));
        }
        Ok(())
    }
    fn apply(&self, payload: &Value, ctx: &EventContext<'_>) -> Result<EventOutcome, EventError> {
        self.validate(payload, ctx)?;
        let p = parse_probe(payload)?;
        let created = Provenance::Created { event: ctx.event };
        let mut properties = std::collections::BTreeMap::new();
        properties.insert(
            PropertyKey::new(keys::RADIUS),
            Quantity {
                value_si: p.radius_m,
                unit: Unit::M,
                provenance: created.clone(),
            },
        );
        let object = Object {
            id: ObjectId(p.object),
            category: CategoryId::new(CATEGORY),
            name: "probe".to_owned(),
            horizons_id: None,
            region: RegionId(0),
            provenance: created.clone(),
            state_provenance: created,
            properties,
        };
        Ok(EventOutcome {
            changes: vec![Change::AddObject {
                object,
                state: Some(p.state),
            }],
            report: None,
        })
    }
    fn migrate(&self, from_version: u32, payload: Value) -> Result<Value, EventError> {
        if from_version == 1 {
            Ok(payload)
        } else {
            Err(EventError::UnsupportedVersion {
                kind: self.kind(),
                version: from_version,
            })
        }
    }
    fn created_object_ids(&self, payload: &Value) -> Vec<u64> {
        payload["object"].as_u64().into_iter().collect()
    }
    fn assign_object_ids(
        &self,
        mut payload: Value,
        first_free: u64,
    ) -> Result<(Value, u64), EventError> {
        let next = first_free
            .checked_add(1)
            .ok_or_else(|| invalid("compteur d'identifiants épuisé"))?;
        payload
            .as_object_mut()
            .ok_or_else(|| invalid("objet JSON exigé"))?
            .insert("object".to_owned(), first_free.into());
        Ok((payload, next))
    }
}

/// Registres livrés plus la catégorie et le type d'événement factices : une ligne chacun, comme `content::builtin()`.
fn extended_registries() -> Arc<Registries> {
    let builtin = pandora_content::builtin().expect("registres livrés");
    Arc::new(Registries {
        categories: builtin
            .categories
            .register(Arc::new(ProbeTest))
            .expect("catégorie distincte"),
        events: builtin
            .events
            .register(Arc::new(SpawnProbeTest))
            .expect("type distinct"),
    })
}

fn probe_payload() -> Value {
    json!({ "object": 0, "radius_m": 2.5,
        "state": { "position_m": [1.5e11, 0.0, 0.0], "velocity_m_per_s": [0.0, 2.0e4, 0.0] } })
}

/// Un hôte sur un monde courant aux registres livrés reçoit le fichier : refusé (`scenario-event-invalid`), et hachage,
/// journal et instant du monde courant sont inchangés.
fn assert_current_world_intact_after_refused_import(path: &Path) {
    let env = Env::load();
    let host = spawn(env.world(2), env.root, Arc::new(env.ds)).expect("hôte");
    host.send(HostCommand::Pause(true)).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    let before = (host.state_hash(), host.event_log(), host.time_tdb_s());
    host.send(HostCommand::Import(path.to_path_buf())).unwrap();
    let begun = Instant::now();
    let key = loop {
        assert!(begun.elapsed() < Duration::from_secs(60), "pas de refus");
        let found = host.notices().into_iter().find_map(|n| match n {
            HostNotice::Rejected { key, .. } => Some(key.0.to_string()),
            HostNotice::Imported(_) => panic!("le fichier ne doit pas être importé"),
            _ => None,
        });
        if let Some(key) = found {
            break key;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(key, "scenario-event-invalid");
    std::thread::sleep(Duration::from_millis(100));
    let after = (host.state_hash(), host.event_log(), host.time_tdb_s());
    assert_eq!(after, before, "le monde courant reste intact");
    host.stop().unwrap();
}

/// f4
#[test]
fn p8f_ca54_fake_category_is_saved_and_reloaded() {
    let env = Env::load();
    let reg = extended_registries();
    let present = t0() + 30.0 * DAY_S;

    // Création par événement, avance, export par fichier.
    let mut a = pandora_world::World::new_solar(
        Arc::clone(&reg),
        &env.build(2, pandora_world::snapshots::SnapshotPolicy::default()),
        t0(),
        &mut |_| {},
    )
    .expect("monde");
    let kind = EventKind(KIND.to_owned());
    a.submit(kind, t0() + 10.0 * DAY_S, probe_payload())
        .expect("saisie");
    advance(&mut a, present);
    let probe = ObjectId(FIRST_RUNTIME_OBJECT_ID);
    let original = a.objects().get(probe).expect("la sonde existe");
    assert_eq!(original.category, CategoryId::new(CATEGORY));
    assert_eq!(
        original.provenance,
        Provenance::Created { event: EventId(0) }
    );
    assert!(
        a.state_of(probe).is_some(),
        "sélectionnable avant la sauvegarde"
    );

    let file = TempFile::new("ca54");
    write_file(&file.0, &a.to_scenario(&meta(present)).expect("export")).expect("écriture");
    let text = std::fs::read_to_string(&file.0).expect("fichier");
    assert!(
        text.contains(KIND),
        "la sauvegarde nomme le type d'événement, pas la sonde"
    );
    assert!(
        !text.contains(&format!("\"{CATEGORY}\"")),
        "aucune catégorie n'est écrite dans le fichier"
    );

    // Relecture, reconstruction, avance jusqu'au même instant.
    let (scenario, warnings) = read_file(&file.0, &reg, &limits()).expect("relecture");
    assert!(warnings.is_empty(), "{warnings:?}");
    let (mut b, warnings) = pandora_world::World::from_scenario(
        Arc::clone(&reg),
        &env.build(3, pandora_world::snapshots::SnapshotPolicy::default()),
        &scenario,
        &mut |_| {},
    )
    .expect("import");
    assert!(warnings.is_empty(), "{warnings:?}");
    advance(&mut b, scenario.present_tdb_s);

    let reloaded = b.objects().get(probe).expect("la sonde est rechargée");
    assert_eq!(reloaded.category, CategoryId::new(CATEGORY));
    assert_eq!(reloaded, original, "même objet, mêmes provenances");
    assert!(
        b.state_of(probe).is_some(),
        "sélectionnable après rechargement"
    );
    assert_eq!(b.state_hash(), a.state_hash(), "hachage D7 égal");
    assert_same_world(&a, &b, "ca54");

    // Contre-épreuve : registres livrés seuls, fichier refusé avec la clé du type inconnu ; `from_scenario` le refuse
    // aussi de lui-même (d9 de la revue P8) ; un monde courant, passé réellement à l'hôte, reste intact.
    let refused = read_file(&file.0, &registries(), &limits());
    match refused {
        Err(ImportError::Event(EventError::UnknownKind(k))) => assert_eq!(k.0, KIND),
        other => panic!("refus attendu `Event(UnknownKind)`, obtenu {other:?}"),
    }
    let rebuilt = pandora_world::World::from_scenario(
        registries(),
        &env.build(2, pandora_world::snapshots::SnapshotPolicy::default()),
        &scenario,
        &mut |_| {},
    );
    match rebuilt {
        Err(WorldError::Event(EventError::UnknownKind(k))) => assert_eq!(k.0, KIND),
        other => panic!(
            "from_scenario doit refuser le type inconnu, obtenu {:?}",
            other.map(|(_, w)| w)
        ),
    }
    assert_current_world_intact_after_refused_import(&file.0);
    println!("ca54 hachage {}", pandora_sim::to_hex(a.state_hash()));
}
