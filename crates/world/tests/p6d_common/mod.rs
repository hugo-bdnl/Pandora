//! Outils communs des tests du lot P6d2 (tirs visés, EF-23 et EF-24) : monde du système solaire à 14 corps massifs
//! (scène de référence réelle, sans masse-test, registres livrés de `content::builtin()`), générateur congruentiel à
//! graine consignée, tirs visés et leurs issues.
//!
//! Le générateur est celui de Knuth (MMIX) : `s <- s * 6364136223846793005 + 1442695040888963407`, 53 bits de poids fort.
//! Aucune horloge, aucun `powi` / `powf` : `det_math` pour le sinus et le cosinus.
#![allow(dead_code)]

use std::sync::Arc;

use pandora_events::{EventEnvelope, EventOrigin};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{ObjectId, PropertyKey};
use pandora_sim::constants::{DAY_S, GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 as G};
use pandora_sim::det_math::{cos, sin};
use pandora_world::{EventStatus, SolarBuild, World, WorldConfig};
use serde_json::{Value, json};

use crate::p5a_common::{Fixture, default_policy, kind, t0};

/// Identifiant d'objet fourni à la saisie ; `assign_object_ids` le remplace.
pub const OBJECT_PLACEHOLDER: u64 = 1 << 32;
/// Instant de la dernière lecture, après `t_i` : marge pour que l'impact (`t_c <= t_i + TOL-24`) soit traité.
pub const TAIL_S: f64 = 3600.0;
/// `TOL-24` (tolerances.md) : `|t_c - t_i|`, s.
pub const TOL_24_S: f64 = 10.0;
/// Durée entre la création et l'impact visé (plan P6d2 : « création 10 j avant »).
pub const LEAD_S: f64 = 10.0 * DAY_S;

/// Monde de référence : 14 corps massifs, aucune masse-test, registres livrés.
pub fn world(fx: &Fixture, threads: usize) -> World {
    let build = SolarBuild {
        root: &fx.root,
        ds: &fx.ds,
        test_masses: None,
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: default_policy(),
            threads,
        },
    };
    let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
    World::new_solar(registries, &build, t0(), &mut |_| {}).expect("monde")
}

/// Identifiant d'un corps par son nom (`bodies.json`).
pub fn id_of(w: &World, name: &str) -> ObjectId {
    w.objects()
        .iter()
        .find(|o| o.name == name)
        .unwrap_or_else(|| panic!("corps {name}"))
        .id
}

/// Grandeur SI d'un objet ; 0 si absente.
pub fn quantity_of(w: &World, id: ObjectId, key: &str) -> f64 {
    w.objects()
        .get(id)
        .expect("objet")
        .properties
        .get(&PropertyKey::new(key))
        .map_or(0.0, |q| q.value_si)
}

/// Vitesse de libération mutuelle `sqrt(2 (mu_T + mu_p) / (R_T + R_p))`, m/s (A4).
pub fn mutual_escape_m_per_s(w: &World, target: ObjectId, radius_p_m: f64, gm_p: f64) -> f64 {
    let mu = quantity_of(w, target, "gm") + gm_p;
    (2.0 * mu / (quantity_of(w, target, "radius") + radius_p_m)).sqrt()
}

/// Générateur congruentiel à graine consignée (voir l'en-tête).
pub struct Lcg(u64);

impl Lcg {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// Tirage dans `[0 ; 1[`.
    pub fn unit(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1_u64 << 53) as f64
    }

    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }

    /// Direction uniforme sur la sphère.
    pub fn direction(&mut self) -> [f64; 3] {
        let z = self.range(-1.0, 1.0);
        let phi = self.range(0.0, 2.0 * std::f64::consts::PI);
        let r = (1.0 - z * z).sqrt();
        [r * cos(phi), r * sin(phi), z]
    }
}

/// Un tir visé : un météore créé à `t_e` qui doit toucher `target` à `t_e + LEAD_S`.
#[derive(Debug, Clone)]
pub struct Shot {
    pub target: ObjectId,
    pub t_e: f64,
    pub speed_m_per_s: f64,
    pub direction: [f64; 3],
    pub impact_parameter: f64,
    pub azimuth_rad: f64,
    pub radius_m: f64,
    pub mass_kg: f64,
    /// Durée de la création à l'impact visé, s (`LEAD_S` : 10 jours).
    pub lead_s: f64,
}

impl Shot {
    pub fn t_i(&self) -> f64 {
        self.t_e + self.lead_s
    }

    pub fn payload(&self) -> Value {
        json!({
            "object": OBJECT_PLACEHOLDER, "kind": "meteor", "name": "Tir", "region": 0,
            "mass_kg": self.mass_kg, "radius_m": self.radius_m,
            "trajectory": { "frame": "aimed", "target": self.target.0,
                "impact_epoch_tdb_s": self.t_i(), "impact_speed_m_per_s": self.speed_m_per_s,
                "arrival_direction": self.direction, "impact_parameter": self.impact_parameter,
                "azimuth_rad": self.azimuth_rad },
        })
    }
}

/// Masse d'une sphère de rayon `radius_m` et de masse volumique `density` (kg/m^3).
pub fn sphere_mass_kg(radius_m: f64, density: f64) -> f64 {
    4.0 / 3.0 * std::f64::consts::PI * radius_m * radius_m * radius_m * density
}

/// Issue d'un tir exécuté dans un monde neuf.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// Impact de simulation sur `target` (survivant) du projectile créé : `t_c` et hachage D7 final.
    Impact {
        t_c: f64,
        hash: [u8; 32],
        target: u64,
        projectile: u64,
    },
    /// `spawn-body` ignoré : clé et motif.
    Skipped { key: String, reason: String },
    /// Appliqué, mais aucun impact.
    NoImpact,
}

pub fn impacts(w: &World) -> Vec<EventEnvelope> {
    w.event_log()
        .iter()
        .filter(|e| e.origin == EventOrigin::Simulation && e.kind.0 == "impact")
        .cloned()
        .collect()
}

/// Lit l'issue du tir `spawn` dans `w`, avancé au-delà de `t_i`.
pub fn outcome_of(w: &World, spawn: pandora_model::EventId) -> Outcome {
    match w.event_status(spawn).expect("événement au journal") {
        EventStatus::Skipped(reason) => Outcome::Skipped {
            key: reason.key.to_owned(),
            reason: reason
                .args
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join(";"),
        },
        EventStatus::Pending => panic!("spawn-body encore en attente"),
        EventStatus::Applied => match impacts(w).first() {
            None => Outcome::NoImpact,
            Some(e) => Outcome::Impact {
                t_c: e.epoch_tdb_s,
                hash: w.state_hash(),
                target: e.payload["target"].as_u64().expect("cible"),
                projectile: e.payload["projectile"].as_u64().expect("projectile"),
            },
        },
    }
}

/// Avance `w` jusqu'à `end_s` : d'un trait (`slice_s` = `None`) ou par tranches.
pub fn advance(w: &mut World, end_s: f64, slice_s: Option<f64>) {
    match slice_s {
        None => {
            w.advance_to(end_s).expect("avance");
        }
        Some(slice) => {
            while w.time_tdb_s() < end_s {
                w.advance_to(end_s.min(w.time_tdb_s() + slice))
                    .expect("avance");
            }
        }
    }
}

/// Exécute `shot` dans un monde neuf (`threads` fils, avance par tranches de `slice_s`).
pub fn run_shot(fx: &Fixture, shot: &Shot, threads: usize, slice_s: Option<f64>) -> Outcome {
    let mut w = world(fx, threads);
    let spawn = w
        .submit(kind("spawn-body"), shot.t_e, shot.payload())
        .expect("saisie du tir");
    advance(&mut w, shot.t_i() + TAIL_S, slice_s);
    outcome_of(&w, spawn)
}

/// Bits de l'état local d'un objet à l'instant du monde.
pub fn local_bits(w: &World, id: ObjectId) -> Vec<u64> {
    let s = w
        .local_state_of(id, w.time_tdb_s())
        .expect("état de l'objet");
    s.position_m
        .iter()
        .chain(&s.velocity_m_per_s)
        .map(|v| v.to_bits())
        .collect()
}

/// `G m` (masse d'impact d'un projectile massif, kg -> m^3/s^2).
pub fn gm_of(mass_kg: f64) -> f64 {
    G * mass_kg
}
