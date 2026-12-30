//! Banc de la campagne finale d'E2.2a (CA-254, spec 006 § 5, KA4), joué par `tools/e22f/run_final.py` : `#[ignore]`, profil
//! release, machine au repos. Débit du monde sans rendu ni plafond (`World::advance_to`), consigné sans seuil, autour d'une
//! explosion dans la scène de référence E2.1 (26 corps, 10 astres créés, 10^4 masses-tests).
//!
//! | Cas | Scène |
//! |---|---|
//! | `reference` | scène de référence, témoin |
//! | `destroyed` | après la supernova forcée de l'étoile A (1 M☉ : détruite, sans reste, EVA § 1) |
//! | `remnant` | A portée à 15 M☉ puis explosée : étoile à neutrons |
//! | `remnant-close` | le même, plus 1 M⊕ à 0,05 au du reste |
//!
//! Lignes `E22F-RATE case=<c> measured=<an/s> bodies=<n> years=<y> rounds=<r> threads=<t>`.
//! Réglages de répétition : `PANDORA_E22F_ROUNDS`, `PANDORA_E22F_YEARS`, `PANDORA_E22F_SET=sample` (jamais en campagne).
//!
//! ```text
//! cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only --test-threads 1 --no-capture \
//!     -E 'binary(e22a_final_bench)'
//! ```

mod e21_common;
mod p8b_common;

use std::sync::Arc;
use std::time::Instant;

use e21_common::*;
use p8b_common::Env;
use pandora_data::calendar;
use pandora_data::testmasses::{TestMassSet, load_index_of};
use pandora_model::ObjectId;
use pandora_sim::constants::{GM_SUN_NOMINAL_M3_PER_S2 as GM_SUN, JULIAN_YEAR_S};
use pandora_world::World;
use serde_json::{Value, json};

const MEASURE_YEARS: f64 = 3.0;
/// Avance non chronométrée après la construction et après l'explosion.
const SETTLE_YEARS: f64 = 0.05;
const ROUNDS: usize = 3;
const CASES: [&str; 4] = ["reference", "destroyed", "remnant", "remnant-close"];

fn env_or(name: &str, default: f64) -> f64 {
    std::env::var(name).map_or(default, |v| v.parse().expect("nombre"))
}

fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, usize::from)
}

fn env_bench() -> Env {
    let mut env = Env::load();
    if std::env::var("PANDORA_E22F_SET").as_deref() != Ok("sample") {
        let index = load_index_of(&env.root, &env.ds.sources, TestMassSet::Full)
            .expect("data/testmasses/full/ requis : jamais de repli sur l'échantillon");
        assert_eq!(index.entries.len(), 10_000);
        env.index = Arc::new(index);
    }
    env
}

fn orbit(center: ObjectId, a_au: f64, m_deg: f64) -> Value {
    orbital(
        center,
        "ecliptic_j2000",
        elements(a_au * AU, 0.0, 0.0, m_deg),
    )
}

fn create_now(w: &mut World, payload: Value) -> ObjectId {
    let name = payload["name"].as_str().expect("nom").to_owned();
    let t = w.time_tdb_s();
    apply_at(w, t, "create-body", payload);
    id_of(w, &name)
}

/// Scène de référence E2.1 (spec 005 § 5) ; rend l'étoile A.
fn build_reference(w: &mut World) -> ObjectId {
    let sun = id_of(w, "Sun");
    let a = create_now(w, star("A", 1.0, orbit(sun, 1000.0, 0.0)));
    create_now(w, star("B", 0.3, orbit(a, 40.0, 0.0)));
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
        create_now(w, planet(&name, earths * MEARTH_KG, ice, gas, trajectory));
    }
    a
}

fn apply_now(w: &mut World, kind: &str, payload: Value) {
    let t = w.time_tdb_s();
    apply_at(w, t, kind, payload);
}

fn build_case(w: &mut World, case: &str) {
    let a = build_reference(w);
    if case == "reference" {
        return;
    }
    if case.starts_with("remnant") {
        let gm = property("gm", 15.0 * GM_SUN, "M3PerS2");
        apply_now(
            w,
            "modify-body",
            json!({ "object": a.0, "properties": [gm] }),
        );
    }
    apply_now(w, "supernova", json!({ "object": a.0, "seed": 1 }));
    let remnant = w.objects().get(a).is_some();
    assert_eq!(remnant, case.starts_with("remnant"), "{case}");
    if case == "remnant-close" {
        let close = planet("Close", MEARTH_KG, 0.0, 0.0, orbit(a, 0.05, 0.0));
        create_now(w, close);
    }
}

fn advance_timed(w: &mut World, years: f64) -> f64 {
    let target = w.time_tdb_s() + years * JULIAN_YEAR_S;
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
#[ignore = "banc de la campagne finale d'E2.2a (CA-254) : profil release, machine au repos"]
fn ca254_throughput_around_a_remnant() {
    let env = env_bench();
    let rounds = env_or("PANDORA_E22F_ROUNDS", ROUNDS as f64) as usize;
    let years = env_or("PANDORA_E22F_YEARS", MEASURE_YEARS);
    for case in CASES {
        let mut s_per_year = Vec::new();
        let mut bodies = 0;
        for _ in 0..rounds {
            let mut w = env.world_at(calendar::jan_1_tdb_s(1980), threads());
            build_case(&mut w, case);
            bodies = w.objects().iter().count();
            advance_timed(&mut w, SETTLE_YEARS);
            s_per_year.push(advance_timed(&mut w, years) / years);
        }
        s_per_year.sort_by(f64::total_cmp);
        println!(
            "E22F-RATE case={case} measured={:.4} bodies={bodies} years={years} rounds={rounds} threads={}",
            1.0 / s_per_year[rounds / 2],
            threads()
        );
    }
}
