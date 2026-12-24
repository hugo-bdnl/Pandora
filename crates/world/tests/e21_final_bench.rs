//! Bancs de la campagne finale d'E2.1 (spec 005, lot 6), joués par `tools/e21f/run_final.py` : `#[ignore]`, profil release,
//! machine au repos. Les astres sont créés par `create-body`, le chemin du produit.
//!
//! - `ca193_latency` (CA-193) : de l'envoi de la commande à la première image exacte qui montre le changement, à 1 an/s sur
//!   la scène de référence, hôte réel, présentation à 60 Hz. 20 essais par classe : étoile créée, planète créée, astre
//!   modifié. Lignes `E21F-LATENCY class=<c> trial=<k> seconds=<s|inf>`. Ne compte pas la saisie dans l'interface ni la
//!   présentation par le GPU.
//! - `ca194_throughput` (CA-194) : débit estimé par la fonction du formulaire, contre `World::advance_to` sans rendu ni
//!   plafond, variante serrée et variante lune. Lignes `E21F-RATE scene=<s> estimated=<an/s> measured=<an/s>` et, pour la
//!   construction de la référence, `E21F-BUILD body=<nom> estimated=<an/s> warns=<bool>`.
//!
//! ```text
//! cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only --test-threads 1 --no-capture \
//!     -E 'binary(e21_final_bench)'
//! ```

#![allow(clippy::disallowed_methods)] // chronométrage, hors chemin déterministe

mod e21_common;
mod p8b_common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use e21_common::*;
use p8b_common::{Env, kind};
use pandora_data::calendar;
use pandora_data::testmasses::{TestMassSet, load_index_of};
use pandora_model::{ObjectId, keys};
use pandora_sim::constants::JULIAN_YEAR_S;
use pandora_world::host::{HostCommand, HostHandle, HostNotice, spawn};
use pandora_world::{FrameState, World};
use serde_json::{Value, json};

const TRIALS: usize = 20;
const TICK: Duration = Duration::from_micros(16_667);
const TRIAL_TIMEOUT: Duration = Duration::from_secs(10);
/// Masse de la lune de la variante lune (spec 005 § 5), en M⊕, et son rayon orbital en rayons de Hill de la planète 3.
const MOON_EARTHS: f64 = 1.23e-4;
const MOON_HILL_FRACTION: f64 = 0.257;
const MEASURE_YEARS: f64 = 3.0;
const ROUNDS: usize = 3;

/// Réglage de répétition (`PANDORA_E21F_TRIALS`, `_ROUNDS`, `_YEARS`) ; absent : la valeur de la campagne officielle.
fn env_or(name: &str, default: f64) -> f64 {
    std::env::var(name).map_or(default, |v| v.parse().expect("nombre"))
}

fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, usize::from)
}

/// Monde du produit (26 corps) avec le jeu COMPLET de 10^4 masses-tests, au 1980-01-01.
fn env_full() -> Env {
    let mut env = Env::load();
    let index = load_index_of(&env.root, &env.ds.sources, TestMassSet::Full)
        .expect("data/testmasses/full/ requis : jamais de repli sur l'échantillon");
    assert_eq!(index.entries.len(), 10_000);
    env.index = Arc::new(index);
    env
}

fn world(env: &Env) -> World {
    env.world_at(calendar::jan_1_tdb_s(1980), threads())
}

fn orbit(center: ObjectId, a_au: f64, m_deg: f64) -> Value {
    orbital(
        center,
        "ecliptic_j2000",
        elements(a_au * AU, 0.0, 0.0, m_deg),
    )
}

/// Saisie appliquée à l'instant du monde ; rend l'identifiant du corps créé.
fn create_now(w: &mut World, payload: Value) -> ObjectId {
    let name = payload["name"].as_str().expect("nom").to_owned();
    let t = w.time_tdb_s();
    apply_at(w, t, "create-body", payload);
    id_of(w, &name)
}

/// Construit la scène de référence E2.1 ; `seen` reçoit (nom, évaluation du formulaire) avant chaque validation.
fn build_reference(w: &mut World, seen: &mut dyn FnMut(&str, f64, bool)) -> Vec<ObjectId> {
    let mut add = |w: &mut World, payload: Value| {
        let evaluation = evaluate(w, &payload).expect("évaluation");
        seen(
            payload["name"].as_str().expect("nom"),
            evaluation.years_per_s,
            evaluation.warns_slowdown,
        );
        create_now(w, payload)
    };
    let sun = id_of(w, "Sun");
    let a = add(w, star("A", 1.0, orbit(sun, 1000.0, 0.0)));
    let b = add(w, star("B", 0.3, orbit(a, 40.0, 0.0)));
    let mut ids = vec![a, b];
    // (M⊕, glace, gaz, demi-grand axe au) : table du § 5.
    let planets = [
        (1.0, 0.0, 0.0, 0.4),
        (1.0, 0.0, 0.0, 0.7),
        (1.0, 0.0, 0.0, 1.0),
        (1.0, 0.5, 0.0, 1.5),
        (1.0, 0.5, 0.0, 2.2),
        (17.0, 0.3, 0.1, 3.2),
        (17.0, 0.3, 0.1, 4.1),
        (17.0, 0.3, 0.1, 5.2),
    ];
    for (k, (earths, ice, gas, a_au)) in planets.into_iter().enumerate() {
        let trajectory = orbit(a, a_au, 45.0 * k as f64);
        let name = format!("P{}", k + 1);
        ids.push(add(
            w,
            planet(&name, earths * MEARTH_KG, ice, gas, trajectory),
        ));
    }
    ids
}

/// Saisie qui fait de la référence la variante demandée.
fn variant_extra(w: &World, ids: &[ObjectId], scene: &str) -> Value {
    match scene {
        "tight" => planet("Close", MEARTH_KG, 0.0, 0.0, orbit(ids[0], 0.05, 0.0)),
        "moon" => {
            let (a, p3) = (ids[0], ids[4]);
            let ratio = value(w, p3, keys::GM) / (3.0 * value(w, a, keys::GM));
            let hill_au = pandora_sim::det_math::cbrt(ratio); // planète 3 à 1 au de A
            let trajectory = orbit(p3, MOON_HILL_FRACTION * hill_au, 0.0);
            planet("Moon", MOON_EARTHS * MEARTH_KG, 0.0, 0.0, trajectory)
        }
        other => panic!("variante {other}"),
    }
}

fn advance_timed(w: &mut World, span_s: f64) -> f64 {
    let target = w.time_tdb_s() + span_s;
    let begun = Instant::now();
    w.advance_to(target).expect("avance");
    assert_eq!(
        w.time_tdb_s().to_bits(),
        target.to_bits(),
        "avance partielle"
    );
    begun.elapsed().as_secs_f64()
}

#[test]
#[ignore = "banc de la campagne finale d'E2.1 (CA-194) : profil release, machine au repos"]
fn ca194_throughput() {
    let env = env_full();
    let rounds = env_or("PANDORA_E21F_ROUNDS", ROUNDS as f64) as usize;
    let years = env_or("PANDORA_E21F_YEARS", MEASURE_YEARS);
    for scene in ["tight", "moon"] {
        let mut estimated = f64::NAN;
        let mut s_per_year = Vec::new();
        for round in 0..rounds {
            let mut w = world(&env);
            let ids = build_reference(&mut w, &mut |name, rate, warns| {
                if scene == "tight" && round == 0 {
                    println!("E21F-BUILD body={name} estimated={rate:.4} warns={warns}");
                }
            });
            let extra = variant_extra(&w, &ids, scene);
            let evaluation = evaluate(&w, &extra).expect("évaluation");
            estimated = evaluation.years_per_s;
            create_now(&mut w, extra);
            advance_timed(&mut w, 0.05 * JULIAN_YEAR_S);
            s_per_year.push(advance_timed(&mut w, years * JULIAN_YEAR_S) / years);
        }
        s_per_year.sort_by(f64::total_cmp);
        println!(
            "E21F-RATE scene={scene} estimated={estimated:.4} measured={:.4} rounds={rounds} years={years} threads={}",
            1.0 / s_per_year[rounds / 2],
            threads()
        );
    }
}

/// Présentation à 60 Hz (attente active : `sleep` a la granularité du minuteur de Windows).
struct Presenter {
    frame: FrameState,
    next_tick: Instant,
}

impl Presenter {
    fn new() -> Self {
        Self {
            frame: FrameState {
                t_tdb_s: 0.0,
                objects: Vec::new(),
                test_mass_positions: Vec::new(),
                fidelity_by_region: Vec::new(),
            },
            next_tick: Instant::now(),
        }
    }

    /// Une image : notices relevées, puis (image exacte, instant présenté).
    fn tick(&mut self, host: &HostHandle) -> (Vec<HostNotice>, bool, f64) {
        self.next_tick = (self.next_tick + TICK).max(Instant::now());
        while Instant::now() < self.next_tick {
            std::thread::yield_now();
        }
        let notices = host.notices();
        for n in &notices {
            assert!(
                !matches!(
                    n,
                    HostNotice::Rejected { .. }
                        | HostNotice::Fatal { .. }
                        | HostNotice::EventSkipped { .. }
                ),
                "notice d'échec : {n:?}"
            );
        }
        let (t, _) = host.present_tdb_s();
        let exact = host.latest_into(t, &mut self.frame);
        (notices, exact, t)
    }

    fn run_for(&mut self, host: &HostHandle, span: Duration) {
        let end = Instant::now() + span;
        while Instant::now() < end {
            self.tick(host);
        }
    }

    /// Envoie l'événement et rend le délai, s, jusqu'à la première image exacte, postérieure à la notice d'application,
    /// où `shown` est vrai ; `None` au bout de `TRIAL_TIMEOUT`.
    fn latency(
        &mut self,
        host: &HostHandle,
        event: &str,
        payload: Value,
        shown: &dyn Fn(&FrameState) -> bool,
    ) -> Option<f64> {
        let _ = host.notices();
        let begun = Instant::now();
        host.send(HostCommand::SubmitNow {
            kind: kind(event),
            payload,
        })
        .expect("commande");
        let mut applied = false;
        while begun.elapsed() < TRIAL_TIMEOUT {
            let (notices, exact, _) = self.tick(host);
            applied |= notices
                .iter()
                .any(|n| matches!(n, HostNotice::EventApplied(_)));
            if applied && exact && shown(&self.frame) {
                return Some(begun.elapsed().as_secs_f64());
            }
        }
        None
    }
}

fn report(class: &str, trial: usize, latency: Option<f64>) {
    let seconds = latency.map_or_else(|| "inf".to_owned(), |s| format!("{s:.4}"));
    println!("E21F-LATENCY class={class} trial={trial} seconds={seconds}");
}

/// Objet apparu depuis `known` (identifiants de la dernière image avant l'envoi).
fn new_object(frame: &FrameState, known: &[ObjectId]) -> Option<ObjectId> {
    frame
        .objects
        .iter()
        .map(|o| o.id)
        .find(|id| !known.contains(id))
}

fn ids_of(frame: &FrameState) -> Vec<ObjectId> {
    frame.objects.iter().map(|o| o.id).collect()
}

#[test]
#[ignore = "banc de la campagne finale d'E2.1 (CA-193) : profil release, machine au repos"]
fn ca193_latency() {
    let env = env_full();
    let trials = env_or("PANDORA_E21F_TRIALS", TRIALS as f64) as usize;
    let mut w = world(&env);
    let ids = build_reference(&mut w, &mut |_, _, _| {});
    let (a, target) = (ids[0], ids[4]);
    let sun = id_of(&w, "Sun");
    let gm = value(&w, target, keys::GM);
    let Env { root, ds, .. } = env;
    let host = spawn(w, root, Arc::new(ds)).expect("hôte");
    let mut p = Presenter::new();
    host.send(HostCommand::SetWarp(JULIAN_YEAR_S))
        .expect("vitesse");
    p.run_for(&host, Duration::from_secs(3));
    assert_eq!(p.frame.objects.len(), 36, "scène de référence : 36 corps");

    // Étoile puis planète créées, chacune retirée après la mesure : la scène reste celle du § 5.
    for (class, centre) in [("star", sun), ("planet", a)] {
        for trial in 0..trials {
            p.run_for(&host, Duration::from_millis(1500));
            let known = ids_of(&p.frame);
            let phase = 17.0 * trial as f64;
            let name = format!("L-{class}-{trial}");
            let payload = if class == "star" {
                star(&name, 0.3, orbit(centre, 3000.0, phase))
            } else {
                planet(&name, MEARTH_KG, 0.0, 0.0, orbit(centre, 8.0, phase))
            };
            let latency = p.latency(&host, "create-body", payload, &|f| {
                new_object(f, &known).is_some()
            });
            report(class, trial, latency);
            if let Some(id) = new_object(&p.frame, &known) {
                p.latency(&host, "remove-body", json!({ "object": id.0 }), &|f| {
                    f.objects.iter().all(|o| o.id != id)
                })
                .expect("retrait du corps d'essai");
            }
        }
    }

    // Planète 3 modifiée : masse x 1,05 puis retour ; le rayon verrouillé suit, c'est le changement vu à l'image.
    for trial in 0..trials {
        p.run_for(&host, Duration::from_millis(1500));
        let radius = radius_of(&p.frame, target);
        let next = if trial % 2 == 0 { gm * 1.05 } else { gm };
        let payload =
            json!({ "object": target.0, "properties": [property("gm", next, "M3PerS2")] });
        let latency = p.latency(&host, "modify-body", payload, &|f| {
            radius_of(f, target) != radius
        });
        report("modify", trial, latency);
    }
    host.stop().expect("arrêt");
}

fn radius_of(frame: &FrameState, id: ObjectId) -> f64 {
    frame
        .objects
        .iter()
        .find(|o| o.id == id)
        .expect("objet modifié à l'image")
        .radius_m
}
