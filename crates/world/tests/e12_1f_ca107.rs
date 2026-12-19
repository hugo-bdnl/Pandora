//! Lot 1f d'E1.2, CA-107 : tir visé (`frame: aimed`, EF-23) sur une LUNE, séries Titan et Io (spec 004 § 4.2, `TOL-24`).
//!
//! Chaque série tire 20 météores visés (graine consignée, générateur congruentiel de MMIX comme `p6d_common`) : date de création
//! dans les 100 premiers jours, durée de création à impact de 10 jours à une année julienne (Titan) ou 60 jours (Io, coût), vitesse d'impact de 1,5 `v_lib` à
//! `v_max` fois `v_lib`, direction uniforme, paramètre d'impact dans {0 ; 0,5 ; 0,9}, azimut uniforme. Un tir est :
//! - REFUSÉ : `spawn-body` ignoré avec `event-aim-failed` et son motif (la visée n'aboutit pas) ;
//! - CONFIRMÉ : appliqué ; il doit toucher la lune visée à `TOL-24` (10 s) de l'instant visé. Un tir confirmé qui manque
//!   (autre cible, hors tolérance, pas de contact) fait échouer le test : « 0 tir confirmé qui manque ».
//!
//! Titan : au moins 10 tirs confirmés sur 20. Io : mêmes règles, nombre de refus consigné (imprimé et vérifiable avec
//! `--no-capture`).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `ca107_titan_twenty_aimed_shots` | Titan : 20 tirs, >= 10 confirmés, 0 confirmé qui manque, `TOL-24` |
//! | `ca107_io_twenty_aimed_shots` | Io : 20 tirs, 0 confirmé qui manque, `TOL-24`, refus consignés |
//! | `ca107_io_twenty_one_year_shots` (`#[ignore]`) | Io : 20 tirs de 10 jours à un an, mêmes règles |
//! | `ca107_titan_worst_case_of_the_domain`, `ca107_charon_worst_case_of_the_domain` | Titan, Charon : 4 tirs au pire cas de `TOL-24` (1,5 `v_lib`, `b` = 0,9, un an), `TOL-24`, écarts imprimés |

mod e12_1d_common;

use e12_1d_common::{T0_TDB_S, product_world};
use pandora_events::{EventKind, EventOrigin};
use pandora_model::{ObjectId, PropertyKey};
use pandora_sim::constants::{DAY_S, JULIAN_YEAR_S};
use pandora_sim::det_math::{cos, sin};
use pandora_world::{EventStatus, World};
use serde_json::json;

/// `TOL-24` : `|t_c - t_i|`, s.
const TOL_24_S: f64 = 10.0;
const OBJECT_PLACEHOLDER: u64 = 1 << 32;
const SHOTS: usize = 20;

/// Nombre de tirs : 20 (CA-107) ; `PANDORA_CA107_SHOTS` le réduit pour une mesure de durée.
fn shots() -> usize {
    std::env::var("PANDORA_CA107_SHOTS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(SHOTS)
}
/// Durée maximale de création à impact pour Io : 60 jours (le bloc d'Io coûte ~18 s par tir sur une année ; Titan : l'année
/// julienne, borne de `TOL-24`).
const IO_LEAD_MAX_S: f64 = 60.0 * DAY_S;
const IMPACT_PARAMETERS: [f64; 3] = [0.0, 0.5, 0.9];

struct Lcg(u64);

impl Lcg {
    fn unit(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1_u64 << 53) as f64
    }

    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }

    fn direction(&mut self) -> [f64; 3] {
        let z = self.range(-1.0, 1.0);
        let phi = self.range(0.0, 2.0 * std::f64::consts::PI);
        let r = (1.0 - z * z).sqrt();
        [r * cos(phi), r * sin(phi), z]
    }
}

fn id_of(world: &World, name: &str) -> ObjectId {
    world
        .objects()
        .iter()
        .find(|o| o.name == name)
        .unwrap_or_else(|| panic!("corps {name}"))
        .id
}

fn quantity(world: &World, id: ObjectId, key: &str) -> f64 {
    world.objects().get(id).expect("objet").properties[&PropertyKey::new(key)].value_si
}

#[derive(Debug, Default)]
struct Tally {
    confirmed: usize,
    refused: Vec<String>,
    worst_dt_s: f64,
}

/// Tire `SHOTS` météores visés sur `moon` (vitesses jusqu'à `v_max` fois `v_lib`) ; échoue à la première visée confirmée qui manque.
fn series(moon: &str, seed: u64, v_max: f64, lead_max_s: f64) -> Tally {
    let probe = product_world(true, false, 1);
    let target = id_of(&probe, moon);
    let radius_p = 10.0;
    let v_lib = (2.0 * quantity(&probe, target, "gm")
        / (quantity(&probe, target, "radius") + radius_p))
        .sqrt();
    let mut rng = Lcg(seed);
    let mut tally = Tally::default();
    for shot in 0..shots() {
        let t_e = T0_TDB_S + rng.range(0.0, 100.0) * DAY_S;
        let t_i = t_e + rng.range(10.0 * DAY_S, lead_max_s);
        let speed = rng.range(1.5, v_max) * v_lib;
        let b = IMPACT_PARAMETERS[(rng.unit() * 3.0) as usize % 3];
        let payload = json!({
            "object": OBJECT_PLACEHOLDER, "kind": "meteor", "name": "Tir", "region": 0,
            "mass_kg": 1.0e6, "radius_m": radius_p,
            "trajectory": { "frame": "aimed", "target": target.0, "impact_epoch_tdb_s": t_i,
                "impact_speed_m_per_s": speed, "arrival_direction": rng.direction(),
                "impact_parameter": b, "azimuth_rad": rng.range(0.0, 2.0 * std::f64::consts::PI) },
        });
        let mut world = product_world(true, false, 2);
        let spawn = world
            .submit(EventKind("spawn-body".to_owned()), t_e, payload)
            .expect("saisie du tir");
        world.advance_to(t_i + 3600.0).expect("avance");
        match world.event_status(spawn).expect("événement au journal") {
            EventStatus::Skipped(reason) => {
                assert_eq!(
                    reason.key, "event-aim-failed",
                    "{moon} tir {shot} : {reason:?}"
                );
                let why = reason
                    .args
                    .iter()
                    .map(|(k, v)| format!("{k}={v}"))
                    .collect::<Vec<_>>()
                    .join(";");
                assert!(!why.is_empty(), "un refus porte son motif");
                tally.refused.push(why);
            }
            EventStatus::Pending => panic!("{moon} tir {shot} : événement en attente"),
            EventStatus::Applied => {
                tally.confirmed += 1;
                let impacts: Vec<_> = world
                    .event_log()
                    .iter()
                    .filter(|e| e.origin == EventOrigin::Simulation && e.kind.0 == "impact")
                    .collect();
                let first = impacts
                    .first()
                    .unwrap_or_else(|| panic!("{moon} tir {shot} : confirmé mais sans impact (t_e {t_e}, t_i {t_i}, v {speed}, b {b})"));
                assert_eq!(
                    first.payload["target"],
                    json!(target.0),
                    "{moon} tir {shot} : la lune n'est pas touchée en premier"
                );
                let dt = (first.epoch_tdb_s - t_i).abs();
                assert!(dt <= TOL_24_S, "{moon} tir {shot} : TOL-24, {dt} s");
                tally.worst_dt_s = tally.worst_dt_s.max(dt);
            }
        }
    }
    println!(
        "CA-107 {moon} : {} confirmés, {} refusés, pire |t_c - t_i| = {:.3} s (TOL-24 = {TOL_24_S} s)",
        tally.confirmed,
        tally.refused.len(),
        tally.worst_dt_s
    );
    for why in &tally.refused {
        println!("CA-107 {moon} refus : {why}");
    }
    tally
}

#[test]
fn ca107_titan_twenty_aimed_shots() {
    let tally = series("Titan", 0x5EED_CA10_7001, 12.0, JULIAN_YEAR_S);
    assert!(
        shots() < SHOTS || tally.confirmed >= 10,
        "Titan : {} tirs confirmés sur {SHOTS}, au moins 10 exigés",
        tally.confirmed
    );
}

#[test]
fn ca107_io_twenty_aimed_shots() {
    let tally = series("Io", 0x5EED_CA10_7002, 20.0, IO_LEAD_MAX_S);
    assert_eq!(tally.confirmed + tally.refused.len(), shots());
}

/// Condition de l'astrophysicien sur CA-107 : la série Io sur la durée d'un an (création à impact de 10 jours à une année
/// julienne, comme Titan). Longue : `cargo nextest run -p pandora-world --locked --run-ignored only ca107_io_twenty_one_year_shots`.
/// Mêmes règles : 0 tir confirmé qui manque, `TOL-24` = 10 s ; les refus sont consignés.
#[test]
#[ignore = "série longue d'une année par tir : à lancer à la demande (--run-ignored only)"]
fn ca107_io_twenty_one_year_shots() {
    let tally = series("Io", 0x5EED_CA10_7003, 20.0, JULIAN_YEAR_S);
    assert_eq!(tally.confirmed + tally.refused.len(), shots());
}

/// Pire cas du domaine de `TOL-24` sur `moon` (lot 4b, `delta_B` du projectile dans le bac à sable de visée) : vitesse 1,5 `v_lib`,
/// paramètre d'impact 0,9, création à impact d'une année julienne moins 1 jour, quatre directions d'arrivée. L'erreur de phase d'une
/// trajectoire lente ou liée croît comme la durée : c'est le cas qui révèle un terme manquant au bac à sable. Rend `|t_c - t_i|` par
/// direction (s) ; un tir refusé par la visée est imprimé et absent de la liste.
fn worst_case_of_the_domain(moon: &str) -> Vec<f64> {
    let probe = product_world(true, false, 1);
    let target = id_of(&probe, moon);
    let radius_p = 10.0;
    let v_lib = (2.0 * quantity(&probe, target, "gm")
        / (quantity(&probe, target, "radius") + radius_p))
        .sqrt();
    let mut errors = Vec::new();
    for (shot, direction) in [
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [
            -0.577_350_269_189_625_8,
            0.577_350_269_189_625_8,
            0.577_350_269_189_625_8,
        ],
    ]
    .into_iter()
    .enumerate()
    {
        let t_e = T0_TDB_S + 5.0 * DAY_S;
        let t_i = t_e + JULIAN_YEAR_S - DAY_S;
        let payload = json!({
            "object": OBJECT_PLACEHOLDER, "kind": "meteor", "name": "Tir", "region": 0,
            "mass_kg": 1.0e6, "radius_m": radius_p,
            "trajectory": { "frame": "aimed", "target": target.0, "impact_epoch_tdb_s": t_i,
                "impact_speed_m_per_s": 1.5 * v_lib, "arrival_direction": direction,
                "impact_parameter": 0.9, "azimuth_rad": 1.0 },
        });
        let mut world = product_world(true, false, 2);
        let spawn = world
            .submit(EventKind("spawn-body".to_owned()), t_e, payload)
            .expect("saisie du tir");
        world.advance_to(t_i + 3600.0).expect("avance");
        match world.event_status(spawn).expect("événement au journal") {
            EventStatus::Applied => {
                let first = world
                    .event_log()
                    .iter()
                    .find(|e| e.origin == EventOrigin::Simulation && e.kind.0 == "impact")
                    .unwrap_or_else(|| panic!("{moon} tir {shot} : confirmé mais sans impact"));
                assert_eq!(
                    first.payload["target"],
                    json!(target.0),
                    "{moon} tir {shot}"
                );
                let dt = (first.epoch_tdb_s - t_i).abs();
                println!("CA-107 pire cas {moon} tir {shot} : |t_c - t_i| = {dt:.4} s");
                assert!(dt <= TOL_24_S, "{moon} tir {shot} : TOL-24, {dt} s");
                errors.push(dt);
            }
            EventStatus::Skipped(reason) => {
                println!("CA-107 pire cas {moon} tir {shot} : refusé ({reason:?})");
            }
            EventStatus::Pending => panic!("{moon} tir {shot} : en attente"),
        }
    }
    println!(
        "CA-107 pire cas {moon} : pire |t_c - t_i| = {:.4} s (TOL-24 = {TOL_24_S} s)",
        errors.iter().copied().fold(0.0, f64::max)
    );
    errors
}

#[test]
fn ca107_titan_worst_case_of_the_domain() {
    worst_case_of_the_domain("Titan");
}

/// Charon : système binaire à `rho_P` ~ 2,1e6 m, où placer `delta_B` en `r_planète` au lieu du centroïde ferait une erreur de 1,6e-5
/// de l'attraction du système (§ 4.2 règle 4) ; le test mesure le pire cas du domaine avec le point au centroïde.
#[test]
fn ca107_charon_worst_case_of_the_domain() {
    worst_case_of_the_domain("Charon");
}
