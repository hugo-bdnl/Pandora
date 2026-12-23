//! Banc d'entrée d'E2.1 (CA-169) : coût d'un pas, SANS rendu, pour calibrer le débit estimé. Consigné, sans seuil.
//! `#[ignore]` : profil release, machine au repos, joué par `tools/e21/run_e21.py` (étape `e21-cost`) :
//!
//! ```text
//! cargo nextest run -p pandora-app --release --locked --run-ignored ignored-only --test-threads 1 --no-capture \
//!     -E 'binary(e21_step_cost)'
//! ```
//!
//! Trois configurations : `e12` (monde du produit seul), `reference`, `tight` (les scènes de `--e21-scene`).
//!
//! - `E21COST-BLOCK` : le BLOC MASSIF GLOBAL seul, intégré par `pandora-sim` avec les réglages du monde (IAS15, limiteur de
//!   rencontre, 1PN solaire) : les 14 corps de la scène d'E1.1 (planètes à lunes portées par leur barycentre) plus les astres
//!   posés. C'est le bloc qu'une création agrandit ; les lunes ont leurs propres pas, inchangés. Hors termes d'aplatissement :
//!   une hypothèse, contrôlée en comparant les astres posés à ceux du monde après 0,1 an. Donne les pas par an simulé et le
//!   coût d'un pas.
//! - `E21COST-WORLD` : le MONDE du produit (`World::advance_to`), avec et sans les 10^4 masses-tests : temps de calcul par an
//!   simulé, soit le débit maximal sans rendu ni plafond de vitesse.

#![allow(clippy::disallowed_methods)] // hors chemin déterministe (clippy.toml)

mod support;

use std::sync::Arc;
use std::time::Instant;

use pandora_app::e21_scene::{self, E21Variant, T0_TDB_S, astres, object_id};
use pandora_app::load_scene;
use pandora_data::testmasses::{TestMassSet, load_index_of};
use pandora_model::{ObjectId, PropertyKey, keys};
use pandora_sim::constants::{DAY_S, JULIAN_YEAR_S};
use pandora_sim::integrator::Integrator;
use pandora_sim::{BodyState, ForceKernel, ForceModel, Ias15, Ias15Config, State};
use pandora_world::{SnapshotPolicy, SolarBuild, World, WorldConfig};
use support::Fixture;

const SCENES: [(&str, Option<E21Variant>); 3] = [
    ("e12", None),
    ("reference", Some(E21Variant::Reference)),
    ("tight", Some(E21Variant::Tight)),
];
/// Durée simulée du banc du bloc global, années.
const BLOCK_YEARS: f64 = 10.0;

fn env_or(name: &str, default: f64) -> f64 {
    std::env::var(name)
        .ok()
        .map(|v| v.parse().expect("nombre"))
        .unwrap_or(default)
}

fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, usize::from)
}

fn world(fx: &Fixture, scene: Option<E21Variant>, test_masses: bool) -> World {
    let index = test_masses.then(|| {
        Arc::new(
            load_index_of(&fx.root, &fx.data.sources, TestMassSet::Full)
                .expect("jeu complet data/testmasses/full/ requis"),
        )
    });
    let build = SolarBuild {
        root: &fx.root,
        ds: &fx.data,
        test_masses: index,
        origin: pandora_model::galactic::solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads: threads(),
        },
    };
    let mut world =
        World::new_solar(Arc::clone(&fx.registries), &build, T0_TDB_S, &mut |_| {}).expect("monde");
    if let Some(variant) = scene {
        e21_scene::place(&mut world, variant).expect("scène");
    }
    world
}

fn advance(world: &mut World, span_s: f64) -> f64 {
    let end = world.time_tdb_s() + span_s;
    let start = Instant::now();
    while world.time_tdb_s() < end {
        let next = end.min(world.time_tdb_s() + 32.0 * DAY_S);
        world.advance_to(next).expect("avance");
    }
    start.elapsed().as_secs_f64()
}

/// Bloc massif global : scène d'E1.1 à T0, puis les astres posés, lus dans un monde qui vient de les recevoir.
fn block_state(fx: &Fixture, scene: Option<E21Variant>) -> State {
    let e11 = pandora_data::load_e11_scene(&fx.root).expect("scène d'E1.1");
    let init = pandora_data::initial_conditions(&fx.root, &e11, T0_TDB_S).expect("état initial");
    let value = |object: &pandora_model::Object, key: &str| {
        object
            .properties
            .get(&PropertyKey::new(key))
            .map_or(0.0, |q| q.value_si)
    };
    let mut bodies: Vec<BodyState> = init
        .objects
        .iter()
        .map(|(o, s)| BodyState {
            position_m: s.position_m,
            velocity_m_per_s: s.velocity_m_per_s,
            gm_m3_per_s2: value(o, keys::GM),
            radius_m: value(o, keys::RADIUS),
        })
        .collect();
    if let Some(variant) = scene {
        let placed = world(fx, scene, false);
        for index in 0..astres(variant).len() {
            let id: ObjectId = object_id(index);
            let object = placed.objects().get(id).expect("astre");
            let s = placed.local_state_of(id, T0_TDB_S).expect("état");
            bodies.push(BodyState {
                position_m: s.position_m,
                velocity_m_per_s: s.velocity_m_per_s,
                gm_m3_per_s2: value(object, keys::GM),
                radius_m: value(object, keys::RADIUS),
            });
        }
    }
    State {
        t_tdb_s: T0_TDB_S,
        bodies,
    }
}

fn integrator(state: &State) -> Ias15 {
    let mut it = Ias15::new(Ias15Config {
        encounter_limiter: true,
        ..Ias15Config::default()
    })
    .expect("intégrateur");
    it.reset(
        state,
        ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn: true,
        },
    )
    .expect("reset");
    it
}

/// (pas acceptés, durée simulée en années, temps de calcul en s) au pas naturel.
fn block_run(state: &State, years: f64) -> (u64, f64, f64) {
    let mut it = integrator(state);
    let end = T0_TDB_S + years * JULIAN_YEAR_S;
    let start = Instant::now();
    while it.time_tdb_s() < end {
        it.step_toward(f64::INFINITY).expect("pas");
    }
    let wall = start.elapsed().as_secs_f64();
    (
        it.accepted_step_count(),
        (it.time_tdb_s() - T0_TDB_S) / JULIAN_YEAR_S,
        wall,
    )
}

/// Le bloc isolé représente le monde : après 0,1 an, chaque astre posé est au même endroit à 100 km près (l'écart vient des
/// termes d'aplatissement et des coupes de pas ; l'orbite la plus serrée parcourt 2 au en 0,1 an).
fn check_block_matches_world(fx: &Fixture, variant: E21Variant, state: &State) {
    let t = T0_TDB_S + 0.1 * JULIAN_YEAR_S;
    let mut it = integrator(state);
    while it.time_tdb_s() < t {
        it.step_toward(t).expect("pas");
    }
    let mut world = world(fx, Some(variant), false);
    world.advance_to(t).expect("avance");
    let bodies = it.state().bodies;
    let first = bodies.len() - astres(variant).len();
    for (index, astre) in astres(variant).iter().enumerate() {
        let w = world
            .local_state_of(object_id(index), t)
            .expect("état")
            .position_m;
        let b = bodies[first + index].position_m;
        let gap = (0..3).map(|k| (w[k] - b[k]).powi(2)).sum::<f64>().sqrt();
        assert!(gap < 1.0e5, "{} : bloc et monde à {gap} m", astre.name);
    }
}

fn median(values: &mut [f64]) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

#[test]
#[ignore = "banc de coût du banc d'entrée d'E2.1 : profil release, machine au repos, joué par tools/e21"]
fn e21_step_cost() {
    let fx = Fixture::load();
    let rounds = env_or("PANDORA_E21_COST_ROUNDS", 3.0) as usize;
    let years = env_or("PANDORA_E21_COST_YEARS", 3.0);
    for (name, scene) in SCENES {
        let state = block_state(&fx, scene);
        if let Some(variant) = scene {
            check_block_matches_world(&fx, variant, &state);
        }
        let mut per_step = Vec::new();
        let mut counted = (0, 0.0);
        for _ in 0..rounds {
            let (steps, span, wall) = block_run(&state, BLOCK_YEARS);
            per_step.push(1e6 * wall / steps as f64);
            counted = (steps, span);
        }
        println!(
            "E21COST-BLOCK scene={name} bodies={} steps={} span_years={:.4} steps_per_year={:.1} us_per_step={:.3}",
            state.bodies.len(),
            counted.0,
            counted.1,
            counted.0 as f64 / counted.1,
            median(&mut per_step),
        );
    }
    for test_masses in [true, false] {
        let mut measured = [Vec::new(), Vec::new(), Vec::new()];
        let mut counts = [(0, 0); 3];
        // Tours alternés entre configurations : le bruit de la machine se répartit.
        for _ in 0..rounds {
            for (k, (_, scene)) in SCENES.into_iter().enumerate() {
                let mut w = world(&fx, scene, test_masses);
                advance(&mut w, 0.05 * JULIAN_YEAR_S);
                measured[k].push(advance(&mut w, years * JULIAN_YEAR_S) / years);
                counts[k] = load_scene::count_in(&w);
            }
        }
        for (k, (name, _)) in SCENES.into_iter().enumerate() {
            let s_per_year = median(&mut measured[k]);
            println!(
                "E21COST-WORLD scene={name} threads={} massive={} test_masses={} rounds={rounds} years={years} s_per_year={s_per_year:.4} years_per_s={:.4} min_s_per_year={:.4} max_s_per_year={:.4}",
                threads(),
                counts[k].0,
                counts[k].1,
                1.0 / s_per_year,
                measured[k][0],
                measured[k][measured[k].len() - 1],
            );
        }
    }
}
