//! Outils des tests des visiteurs (lot A5a d'E2.2a) : le monde du produit AVEC les visiteurs, la saisie d'un visiteur
//! inventé, et le contexte d'aperçu que l'interface construit.
#![allow(dead_code)]

use pandora_content::creator::{VisitorEvaluation, evaluate_visitor};
use pandora_data::FIRST_RUNTIME_OBJECT_ID;
use pandora_events::{EventContext, EventError, StateLookup};
use pandora_model::{EventId, ObjectId, StateVector};
use pandora_scenario::Settings;
use pandora_sim::constants::{AU_M, DAY_S};
use pandora_world::{GameMeta, World};
use serde_json::{Value, json};

use crate::p8b_common::*;

pub const SUN: u64 = 0;

pub fn env() -> Env {
    let mut env = Env::load();
    env.ds = env.ds.with_visitors(&env.root).expect("visiteurs");
    env
}

struct Now<'a>(&'a World);

impl StateLookup for Now<'_> {
    fn state(&self, id: ObjectId) -> Option<StateVector> {
        self.0.local_state_of(id, self.0.time_tdb_s())
    }
}

/// L'aperçu, par la fonction que l'interface appelle.
pub fn preview(w: &World, payload: &Value) -> Result<VisitorEvaluation, EventError> {
    let registries = registries();
    let states = Now(w);
    evaluate_visitor(
        payload,
        &EventContext {
            t_tdb_s: w.time_tdb_s(),
            event: EventId(0),
            objects: w.objects(),
            states: &states,
            categories: &registries.categories,
            first_runtime_object_id: FIRST_RUNTIME_OBJECT_ID,
            known_message_keys: &[],
        },
    )
}

/// Une ligne du tableau de contrôle du § 3.2.
#[derive(Clone, Copy)]
pub struct Line {
    pub v_inf_km_s: f64,
    pub longitude_deg: f64,
    pub latitude_deg: f64,
    pub q_au: f64,
    /// Passage, en jours après la saisie.
    pub passage_days: f64,
    pub side_deg: f64,
}

pub const LINE: Line = Line {
    v_inf_km_s: 26.0,
    longitude_deg: 100.0,
    latitude_deg: 20.0,
    q_au: 0.7,
    passage_days: 200.0,
    side_deg: 30.0,
};

pub fn payload(w: &World, line: Line, mass_kg: f64) -> Value {
    json!({
        "object": w.next_runtime_object_id(),
        "kind": "asteroid",
        "name": "Visiteur",
        "region": 0,
        "mass_kg": mass_kg,
        "radius_m": 100.0,
        "trajectory": {
            "frame": "visitor",
            "center": { "body": SUN },
            "v_inf_m_per_s": line.v_inf_km_s * 1.0e3,
            "source_longitude_rad": line.longitude_deg.to_radians(),
            "source_latitude_rad": line.latitude_deg.to_radians(),
            "periapsis_m": line.q_au * AU_M,
            "passage_tdb_s": w.time_tdb_s() + line.passage_days * DAY_S,
            "side_rad": line.side_deg.to_radians(),
        }
    })
}

/// Saisit un visiteur à l'instant du monde ; rend l'événement et l'objet créé.
pub fn spawn(w: &mut World, line: Line, mass_kg: f64) -> (EventId, ObjectId) {
    let id = ObjectId(w.next_runtime_object_id());
    let p = payload(w, line, mass_kg);
    let event = w
        .submit(kind("spawn-body"), w.time_tdb_s(), p)
        .expect("saisie");
    // L'événement s'applique à la prochaine avance, ici sur place.
    w.advance_to(w.time_tdb_s()).expect("application");
    (event, id)
}

pub fn run(w: &mut World, to: f64) {
    while w.time_tdb_s() < to {
        w.advance_to(to.min(w.time_tdb_s() + 32.0 * DAY_S))
            .expect("avance");
    }
}

pub fn bits(w: &World, id: ObjectId) -> [u64; 6] {
    let s = w.local_state_of(id, w.time_tdb_s()).expect("état");
    let (p, v) = (s.position_m, s.velocity_m_per_s);
    [p[0], p[1], p[2], v[0], v[1], v[2]].map(f64::to_bits)
}

/// Les bits de tous les objets de `w` sauf `without`.
pub fn all_bits(w: &World, without: &[ObjectId]) -> Vec<(ObjectId, [u64; 6])> {
    w.objects()
        .iter()
        .filter(|o| !without.contains(&o.id))
        .filter(|o| w.local_state_of(o.id, w.time_tdb_s()).is_some())
        .map(|o| (o.id, bits(w, o.id)))
        .collect()
}

pub fn visitor_bits(w: &World) -> Vec<(ObjectId, [u64; 6])> {
    w.real_visitors()
        .into_iter()
        .map(|id| (id, bits(w, id)))
        .collect()
}

pub fn game_meta() -> GameMeta {
    GameMeta {
        app_version: "0.0.0-test".to_owned(),
        build_id: "test-build".to_owned(),
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 1.0,
            paused: true,
        },
        view: None,
    }
}

/// Partie enregistrée, passée en octets puis relue dans `env`.
pub fn reload(env: &Env, w: &mut World, threads: usize) -> World {
    use pandora_world::snapshots::SnapshotPolicy;
    let file = w.to_game(&game_meta()).expect("partie enregistrable");
    let bytes = pandora_scenario::save::to_bytes(&file).expect("octets");
    let file = pandora_scenario::save::parse_save(&bytes).expect("relecture");
    let build = env.build(threads, SnapshotPolicy::default());
    let (loaded, warnings) =
        World::from_game(registries(), &build, &file, &[]).expect("chargement");
    assert!(warnings.is_empty(), "{warnings:?}");
    loaded
}
