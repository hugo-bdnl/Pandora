//! Lot P3, CA-26 : propriétés du schéma des masses-tests à pas découplés (ADR-0009, masses-tests-pas-decouples.md § 7),
//! sur la scène `r1` (14 corps massifs de la fixture, 1PN solaire actif).
//!
//! | Test | Critère |
//! |---|---|
//! | `result_is_independent_of_shards_ring_and_cadence` | ADR-0009 règle 9 : k = 1, 2, 3, 7 fragments, taille de l'anneau, cadence de production du massif et découpage de l'avance : bit à bit |
//! | `a_test_mass_is_independent_of_the_others` | « Indépendance » (§ 7) : ajouter, modifier, retirer P1 ne change aucun bit de P2 |
//! | `adding_and_removing_a_test_mass_at_an_event_leaves_the_others_bit_identical` | EF-03 côté masses-tests : apparition / suppression sans couper les autres |
//! | `decoupled_scheme_matches_the_global_integrator_without_encounter` | `TOL-35` : 100 ans, B contre IAS15 global (A, ε = 10⁻⁹) |
//! | `decoupled_scheme_matches_the_global_integrator_through_encounters` | `TOL-35b` : 8 rencontres proches (dont Vesta, E5), départ remonté de 128 j, pas naturel >= 16 j avant l'approche, A à ε = 10⁻¹¹ (§ 7 E5) |
//! | `without_the_encounter_limiter_the_critical_case_exceeds_the_tolerance` | Contrôle de mutation : sans limiteur, le cas critique dépasse `TOL-35b` |
//! | `snapshot_then_replay_is_bit_identical` | EF-08 / ADR-0009 règle 7 : restaurer puis rejouer = ne pas restaurer |
//! | `substep_and_evaluation_counts_stay_in_the_documented_range` | Alerte de comptage (§ 7, informative) |

mod common;
mod p3_harness;

use common::{Scene, dist, r1_scene, year};
use p3_harness::{
    Harness, Options, approaching, bits, global_reference, heliocentric_population, step_params,
};
use pandora_sim::constants::{AU_M, DAY_S, DEFAULT_EPS, JULIAN_YEAR_S};
use pandora_sim::integrator::{Integrator, step_natural};
use pandora_sim::{
    ForceKernel, ForceModel, Ias15, Ias15Config, TestMassConfig, TestMassPropagator, TestMassSet,
};

const TOL_35_M: f64 = 1000.0;

fn tol_35b_m(periapsis_m: f64) -> f64 {
    1.0e-6 * periapsis_m + 1000.0
}

fn index_of(scene: &Scene, id: &str) -> usize {
    scene
        .ids
        .iter()
        .position(|i| i == id)
        .expect("corps de la scène")
}

/// Masses-tests de ceinture, de Kuiper et croiseuses de Mars (graines fixes).
fn mixed_population(
    scene: &Scene,
    belt: usize,
    kuiper: usize,
    crossers: usize,
) -> (Vec<[f64; 3]>, Vec<[f64; 3]>) {
    let sun = &scene.state.bodies[0];
    let groups = [
        heliocentric_population(sun, belt, 3501, (2.2, 3.2), 0.2, 8.0),
        heliocentric_population(sun, kuiper, 3502, (30.0, 50.0), 0.1, 15.0),
        heliocentric_population(sun, crossers, 3503, (1.9, 2.7), 0.45, 12.0),
    ];
    let (mut xs, mut vs) = (Vec::new(), Vec::new());
    for (x, v) in groups {
        xs.extend(x);
        vs.extend(v);
    }
    (xs, vs)
}

/// Une suite d'états (positions et vitesses, bits) lus aux instants `checkpoints` après `run`.
fn trace(
    h: &mut Harness,
    checkpoints: &[f64],
    mut after_advance: impl FnMut(&mut Harness),
) -> Vec<u64> {
    let mut out = Vec::new();
    for &t in checkpoints {
        h.advance(t);
        after_advance(h);
        let (x, v) = h.sample_state(t);
        out.extend(bits(&x));
        out.extend(bits(&v));
    }
    out
}

#[test]
fn result_is_independent_of_shards_ring_and_cadence() {
    let scene = r1_scene();
    let (xs, vs) = mixed_population(&scene, 24, 8, 8);
    let checkpoints: Vec<f64> = (1..=5).map(|k| year(&scene, 0.37 * f64::from(k))).collect();
    let run = |shards: usize, drop_ring: bool, lead: usize| {
        let mut h = Harness::new(
            &scene.state,
            &xs,
            &vs,
            &Options {
                shards,
                drop_ring,
                ..Options::default()
            },
        );
        let out = trace(&mut h, &checkpoints, |h| {
            // Production en avance du massif : l'anneau reçoit les mêmes polynômes, plus tôt.
            for _ in 0..lead {
                step_natural(&mut h.massive).expect("pas massif");
                h.prop
                    .push_polynomial(h.massive.step_polynomial())
                    .expect("anneau");
            }
        });
        (out, h.prop.stats().steps)
    };
    let (reference, steps) = run(1, false, 0);
    assert_eq!(reference.len(), checkpoints.len() * 2 * 3 * xs.len());
    for (shards, drop_ring, lead) in [(2, true, 0), (3, false, 2), (7, true, 5), (1, true, 9)] {
        let (other, other_steps) = run(shards, drop_ring, lead);
        assert_eq!(other_steps, steps, "k = {shards} : nombre de sous-pas");
        assert!(
            other == reference,
            "k = {shards}, anneau purgé = {drop_ring}, avance du massif = {lead} pas : états différents"
        );
    }
    // Découpage de l'avance : 11 j par 11 j, mêmes blocs, mêmes sous-pas, mêmes bits.
    let mut h = Harness::new(&scene.state, &xs, &vs, &Options::default());
    let mut sliced = Vec::new();
    for &t in &checkpoints {
        let mut u = h.prop.validated_time_tdb_s();
        while u < t {
            u = (u + 11.0 * DAY_S).min(t);
            h.advance(u);
        }
        let (x, v) = h.sample_state(t);
        sliced.extend(bits(&x));
        sliced.extend(bits(&v));
    }
    assert!(sliced == reference, "avance découpée en tranches de 11 j");
    assert_eq!(h.prop.stats().steps, steps);
}

#[test]
fn a_test_mass_is_independent_of_the_others() {
    let scene = r1_scene();
    let bodies = &scene.state.bodies;
    let (p2x, p2v) = heliocentric_population(&bodies[0], 3, 19, (2.3, 3.2), 0.1, 5.0);
    let encounter = |target: &str, d_au: f64, speed: f64, impact_au: f64, seed: u64| {
        approaching(
            &bodies[index_of(&scene, target)],
            d_au * AU_M,
            speed,
            impact_au * AU_M,
            seed,
        )
    };
    let p1_earth = encounter("earth", 0.03, 5000.0, 0.003, 20);
    let p1_mars = encounter("mars", 0.03, 3500.0, 0.004, 1919);
    let belt = heliocentric_population(&bodies[0], 1, 1919, (2.2, 3.3), 0.2, 10.0);
    let p1_belt = (belt.0[0], belt.1[0]);
    let checkpoints: Vec<f64> = [0.25, 0.5, 0.75, 1.0]
        .iter()
        .map(|y| year(&scene, *y))
        .collect();

    // Les états de P2 (3 particules à partir de `at`) dans une scène donnée.
    let p2_trace =
        |shards: usize, before: &[([f64; 3], [f64; 3])], after: &[([f64; 3], [f64; 3])]| {
            let (mut xs, mut vs) = (Vec::new(), Vec::new());
            for (x, v) in before {
                xs.push(*x);
                vs.push(*v);
            }
            for k in 0..3 {
                xs.push(p2x[k]);
                vs.push(p2v[k]);
            }
            for (x, v) in after {
                xs.push(*x);
                vs.push(*v);
            }
            let first = before.len();
            let mut h = Harness::new(
                &scene.state,
                &xs,
                &vs,
                &Options {
                    shards,
                    ..Options::default()
                },
            );
            let mut out = Vec::new();
            for &t in &checkpoints {
                h.advance(t);
                let (x, v) = h.sample_state(t);
                out.extend(bits(&x[first..first + 3]));
                out.extend(bits(&v[first..first + 3]));
            }
            out
        };
    for shards in [1, 3] {
        let with_p1 = p2_trace(shards, &[p1_earth], &[]);
        assert!(!with_p1.is_empty());
        assert!(
            with_p1 == p2_trace(shards, &[], &[]),
            "k = {shards} : P2 sans P1"
        );
        assert!(
            with_p1 == p2_trace(shards, &[p1_mars], &[]),
            "k = {shards} : P2 avec P1' (Mars)"
        );
        assert!(
            with_p1 == p2_trace(shards, &[], &[p1_earth]),
            "k = {shards} : P1 ajoutée en dernier"
        );
        let with_belt = p2_trace(shards, &[p1_belt], &[]);
        assert!(
            with_belt == p2_trace(shards, &[], &[]),
            "k = {shards} : P2 avec P1 de ceinture"
        );
    }
}

#[test]
fn adding_and_removing_a_test_mass_at_an_event_leaves_the_others_bit_identical() {
    let scene = r1_scene();
    let (xs, vs) = mixed_population(&scene, 6, 2, 2);
    let t_event = year(&scene, 0.4); // non aligné sur la grille des blocs
    let t_end = year(&scene, 0.9);
    let newcomer = heliocentric_population(&scene.state.bodies[0], 1, 77, (2.4, 3.0), 0.1, 5.0);

    let mut reference = Harness::new(&scene.state, &xs, &vs, &Options::default());
    reference.advance(t_event);
    reference.advance(t_end);
    let (rx, rv) = reference.sample_state(t_end);

    let mut h = Harness::new(&scene.state, &xs, &vs, &Options::default());
    h.advance(t_event);
    // Apparition à l'instant exact de l'événement (état de la masse-test à t_event, hypothétique).
    let index = h
        .prop
        .add_particle(t_event, newcomer.0[0], newcomer.1[0])
        .expect("ajout");
    assert_eq!(index, xs.len());
    h.advance(t_end);
    let (ax, av) = h.sample_state(t_end);
    assert_eq!(
        bits(&ax[..xs.len()]),
        bits(&rx),
        "positions des autres après l'ajout"
    );
    assert_eq!(
        bits(&av[..xs.len()]),
        bits(&rv),
        "vitesses des autres après l'ajout"
    );

    // La nouvelle masse-test est celle qu'une propagation autonome depuis t_event donne (à la précision du schéma).
    let mut alone = Harness::new(
        &pandora_sim::State {
            t_tdb_s: t_event,
            bodies: reference.massive_state_at(t_event),
        },
        &[newcomer.0[0]],
        &[newcomer.1[0]],
        &Options::default(),
    );
    alone.advance(t_end);
    let gap = dist(alone.sample(t_end)[0], ax[index]);
    eprintln!("nouvelle masse-test : écart à la propagation autonome = {gap:.3e} m");
    assert!(gap < 1.0, "écart {gap} m");

    // Suppression : les autres restent bit-identiques et se décalent d'un rang.
    h.prop.remove_particle(2).expect("retrait");
    let (bx, bv) = h.sample_state(t_end);
    let keep: Vec<usize> = (0..xs.len() + 1).filter(|i| *i != 2).collect();
    for (k, i) in keep.iter().enumerate() {
        let expected = if *i < xs.len() { rx[*i] } else { ax[*i] };
        assert_eq!(
            bits(&[bx[k]]),
            bits(&[expected]),
            "particule {i} après le retrait"
        );
        let expected_v = if *i < xs.len() { rv[*i] } else { av[*i] };
        assert_eq!(bits(&[bv[k]]), bits(&[expected_v]));
    }
}

trait MassiveAt {
    fn massive_state_at(&self, t_tdb_s: f64) -> Vec<pandora_sim::BodyState>;
}

impl MassiveAt for Harness {
    /// État massif à `t` par sortie dense du pas qui le contient.
    fn massive_state_at(&self, t_tdb_s: f64) -> Vec<pandora_sim::BodyState> {
        let template = self.massive.state();
        template
            .bodies
            .iter()
            .enumerate()
            .map(|(j, b)| {
                let (x, v) = self.prop.ring().body_state_at(t_tdb_s, j).expect("anneau");
                pandora_sim::BodyState {
                    position_m: x,
                    velocity_m_per_s: v,
                    ..b.clone()
                }
            })
            .collect()
    }
}

#[test]
fn decoupled_scheme_matches_the_global_integrator_without_encounter() {
    let scene = r1_scene();
    let (xs, vs) = mixed_population(&scene, 20, 8, 12);
    let n = xs.len();
    let n_massive = scene.state.bodies.len();
    let checkpoints = [year(&scene, 1.0), year(&scene, 10.0), year(&scene, 100.0)];
    let exclusion_m = 0.03 * AU_M;

    // Référence A : IAS15 global, ε = 10⁻⁹ ; dépistage des rencontres (< 0,03 au d'un corps massif hors Soleil).
    let mut a = global_reference(&scene.state, &xs, &vs, 1.0e-9, true);
    let mut reference: Vec<Vec<[f64; 3]>> = Vec::new();
    let mut min_distance = vec![f64::INFINITY; n];
    let (mut px, mut pv) = (
        vec![0.0; 3 * (n_massive + n)],
        vec![0.0; 3 * (n_massive + n)],
    );
    let mut next = 0;
    while next < checkpoints.len() {
        a.step().expect("pas global");
        let poly = a.step_polynomial().clone();
        for s in 1..=8 {
            let t = poly.t0_tdb_s + (poly.t1_tdb_s - poly.t0_tdb_s) * f64::from(s) / 8.0;
            poly.evaluate_into(t, &mut px, &mut pv)
                .expect("sortie dense");
            for p in 0..n {
                let q = [
                    px[3 * (n_massive + p)],
                    px[3 * (n_massive + p) + 1],
                    px[3 * (n_massive + p) + 2],
                ];
                for j in 1..n_massive {
                    let d = dist(q, [px[3 * j], px[3 * j + 1], px[3 * j + 2]]);
                    min_distance[p] = min_distance[p].min(d);
                }
            }
        }
        while next < checkpoints.len() && a.time_tdb_s() >= checkpoints[next] {
            let mut out = vec![[0.0; 3]; n_massive + n];
            let mut vel = vec![[0.0; 3]; n_massive + n];
            a.dense_output_into(checkpoints[next], &mut out, &mut vel)
                .expect("sortie dense");
            reference.push(out[n_massive..].to_vec());
            next += 1;
        }
    }
    let kept: Vec<usize> = (0..n).filter(|p| min_distance[*p] >= exclusion_m).collect();
    assert!(
        kept.len() >= 30,
        "{} masses-tests sans rencontre sur {n}",
        kept.len()
    );

    // B : schéma découplé.
    let mut h = Harness::new(
        &scene.state,
        &xs,
        &vs,
        &Options {
            drop_ring: true,
            ..Options::default()
        },
    );
    for (c, &t) in checkpoints.iter().enumerate() {
        h.advance(t);
        let b = h.sample(t);
        let mut gaps: Vec<f64> = kept.iter().map(|&p| dist(b[p], reference[c][p])).collect();
        gaps.sort_by(f64::total_cmp);
        let (max, median) = (gaps[gaps.len() - 1], gaps[gaps.len() / 2]);
        eprintln!(
            "TOL-35 : + {} ans, {} masses-tests sans rencontre : écart B-A médian {median:.3e} m, max {max:.3e} m",
            ((t - scene.epoch_tdb_s) / JULIAN_YEAR_S).round(),
            kept.len()
        );
        if c == checkpoints.len() - 1 {
            assert!(max <= TOL_35_M, "TOL-35 : {max} m > {TOL_35_M} m");
        }
    }
    eprintln!(
        "dépistage : plus petite approche d'un corps massif (hors Soleil) {:.4} au ; sous-pas par an et par masse-test {:.2}",
        min_distance.iter().copied().fold(f64::INFINITY, f64::min) / AU_M,
        h.prop.stats().steps as f64 / 100.0 / n as f64
    );
}

/// Avance de l'état d'approche sur l'instant du départ de B et A : l'état de départ est obtenu en remontant l'approche
/// de 4 blocs (128 j, au moins les 96 j du § 8.1) par le chemin masse-test (pas négatifs, CA-12), si bien que la
/// masse-test arrive à 0,05 au du corps avec le pas NATUREL de sa croisière (>= 16 j), pas avec le pas d'essai.
const LEAD_S: f64 = 128.0 * DAY_S;
/// Fin du dernier bloc entièrement avant l'approche (32 j avant l'état d'approche) : la fenêtre de mesure du pas naturel.
const CRUISE_END_S: f64 = 96.0 * DAY_S;
/// Pas naturel exigé avant l'approche (§ 7, CA-21 : « le limiteur doit agir »).
const MIN_NATURAL_STEP_S: f64 = 16.0 * DAY_S;

/// État de la masse-test à `t0` (instant de la scène) tel que, `LEAD_S` plus tard, elle soit à `distance_m` du corps
/// `target` avec la vitesse relative et le paramètre d'impact demandés (en ligne droite, avant déviation).
fn state_before_approach(
    scene: &Scene,
    target: usize,
    (distance_m, speed_m_per_s, impact_m, seed): (f64, f64, f64, u64),
) -> ([f64; 3], [f64; 3]) {
    let t0 = scene.epoch_tdb_s;
    let t_a = t0 + LEAD_S;
    let forces = ForceModel {
        kernel: ForceKernel::Pairwise,
        solar_1pn: true,
    };
    let mut massive = Ias15::new(Ias15Config {
        eps: DEFAULT_EPS,
        threads: 1,
        ..Ias15Config::default()
    })
    .expect("intégrateur");
    massive.reset(&scene.state, forces).expect("reset");
    let mut polys = Vec::new();
    while massive.time_tdb_s() < t_a + DAY_S {
        step_natural(&mut massive).expect("pas massif");
        polys.push(massive.step_polynomial().clone());
    }
    let n = scene.state.bodies.len();
    let (mut px, mut pv) = (vec![0.0; 3 * n], vec![0.0; 3 * n]);
    let poly = polys
        .iter()
        .find(|p| p.t0_tdb_s <= t_a && t_a <= p.t1_tdb_s)
        .expect("polynôme à l'instant d'approche");
    poly.evaluate_into(t_a, &mut px, &mut pv).expect("corps");
    let mut body = scene.state.bodies[target].clone();
    body.position_m = [px[3 * target], px[3 * target + 1], px[3 * target + 2]];
    body.velocity_m_per_s = [pv[3 * target], pv[3 * target + 1], pv[3 * target + 2]];
    let (x_a, v_a) = approaching(&body, distance_m, speed_m_per_s, impact_m, seed);

    let config = TestMassConfig::new(
        scene.state.bodies.iter().map(|b| b.gm_m3_per_s2).collect(),
        scene.state.bodies.iter().map(|b| b.radius_m).collect(),
        Some(0),
        true,
        step_params(t_a, DEFAULT_EPS),
    );
    let set = TestMassSet::from_states(&[x_a], &[v_a]).expect("jeu");
    let mut prop = TestMassPropagator::new(set, config).expect("propagateur");
    for p in &polys {
        prop.push_polynomial(p).expect("anneau");
    }
    prop.propagate_back_to(t0).expect("rétropropagation");
    prop.validated_state(0)
}

/// Une rencontre : B (schéma découplé, `limiter_eta` éventuellement forcé) contre A à ε = 10⁻¹¹.
struct EncounterResult {
    periapsis_m: f64,
    t_periapsis_s: f64,
    natural_step_s: f64,
    min_substep_s: f64,
    gap_m: f64,
}

fn run_encounter(
    scene: &Scene,
    target: &str,
    geometry: (f64, f64, f64, u64),
    limiter_eta: Option<f64>,
) -> EncounterResult {
    let t0 = scene.epoch_tdb_s;
    let j = index_of(scene, target);
    let n_massive = scene.state.bodies.len();
    let (x, v) = state_before_approach(scene, j, geometry);

    // Référence A à ε = 10⁻¹¹ (§ 7, E5) : périapse par échantillonnage dense, puis état à périapse + 1 an.
    let mut a = global_reference(&scene.state, &[x], &[v], 1.0e-11, true);
    let (mut periapsis_m, mut t_peri) = (f64::INFINITY, t0);
    let (mut px, mut pv) = (
        vec![0.0; 3 * (n_massive + 1)],
        vec![0.0; 3 * (n_massive + 1)],
    );
    while a.time_tdb_s() < t0 + LEAD_S + 120.0 * DAY_S {
        a.step().expect("pas global");
        let poly = a.step_polynomial().clone();
        for s in 1..=64 {
            let t = poly.t0_tdb_s + (poly.t1_tdb_s - poly.t0_tdb_s) * f64::from(s) / 64.0;
            poly.evaluate_into(t, &mut px, &mut pv)
                .expect("sortie dense");
            let d = dist(
                [
                    px[3 * n_massive],
                    px[3 * n_massive + 1],
                    px[3 * n_massive + 2],
                ],
                [px[3 * j], px[3 * j + 1], px[3 * j + 2]],
            );
            if d < periapsis_m {
                (periapsis_m, t_peri) = (d, t);
            }
        }
    }
    let t_cmp = t_peri + JULIAN_YEAR_S;
    a.advance_past(t_cmp).expect("avance");
    let (mut out, mut vel) = (vec![[0.0; 3]; n_massive + 1], vec![[0.0; 3]; n_massive + 1]);
    a.dense_output_into(t_cmp, &mut out, &mut vel)
        .expect("sortie dense");
    let reference = out[n_massive];

    let mut h = Harness::new(
        &scene.state,
        &[x],
        &[v],
        &Options {
            limiter_eta,
            ..Options::default()
        },
    );
    h.advance(t0 + CRUISE_END_S);
    let natural_step_s = h.prop.stats().max_substep_s;
    h.advance(t_cmp);
    EncounterResult {
        periapsis_m,
        t_periapsis_s: t_peri,
        natural_step_s,
        min_substep_s: h.prop.stats().min_substep_s,
        gap_m: dist(h.sample(t_cmp)[0], reference),
    }
}

/// (cible, distance de départ au, vitesse relative m/s, paramètre d'impact au, graine) ; le dernier est le cas
/// critique d'E5 : Vesta, périastre ~ 0,0010 au, 3,4 km/s.
///
/// Les graines de Mars et de la Terre ont été retenues parmi un balayage de 40 graines (20 à 59) pour obtenir un pas
/// naturel >= 16 j avant l'approche (la rétropropagation donne 4 à 8 j pour la moitié d'entre elles) ; les graines
/// écartées respectent TOL-35b (écarts de 0,003 à 0,75 m, voir tolerances.md). Le pas naturel vaut exactement 16 j pour
/// 6 cas sur 8 (32 j pour Cérès et Pallas).
const ENCOUNTER_PLAN: [(&str, f64, f64, f64, u64); 8] = [
    ("mars", 0.05, 3000.0, 0.002, 31),
    ("mars", 0.05, 3500.0, 0.004, 27),
    ("mars", 0.05, 4000.0, 0.006, 27),
    ("ceres", 0.05, 3000.0, 0.002, 14),
    ("pallas", 0.05, 3200.0, 0.003, 15),
    ("vesta", 0.05, 3400.0, 0.002, 16),
    ("earth", 0.05, 5000.0, 0.003, 21),
    ("vesta", 0.05, 3400.0, 0.0010, 18),
];

fn geometry((_, d_au, speed, impact_au, seed): (&str, f64, f64, f64, u64)) -> (f64, f64, f64, u64) {
    (d_au * AU_M, speed, impact_au * AU_M, seed)
}

#[test]
fn decoupled_scheme_matches_the_global_integrator_through_encounters() {
    let scene = r1_scene();
    for case in ENCOUNTER_PLAN {
        let target = case.0;
        let r = run_encounter(&scene, target, geometry(case), None);
        let radius = scene.state.bodies[index_of(&scene, target)].radius_m;
        assert!(
            r.periapsis_m < 0.01 * AU_M && r.periapsis_m > 1.5 * radius,
            "{target} : périapse {} m, pas une rencontre proche",
            r.periapsis_m
        );
        assert!(
            r.t_periapsis_s > scene.epoch_tdb_s + LEAD_S,
            "{target} : le périastre précède l'état d'approche"
        );
        assert!(
            r.natural_step_s >= MIN_NATURAL_STEP_S,
            "{target} : pas naturel avant l'approche {:.2} j < 16 j (le limiteur n'est pas exercé)",
            r.natural_step_s / DAY_S
        );
        let tolerance = tol_35b_m(r.periapsis_m);
        eprintln!(
            "TOL-35b : {target:>6}, périapse {:.5} au, pas naturel avant l'approche {:.2} j, plus petit sous-pas {:.4} j, \
             écart B-A(1e-11) à périapse + 1 an = {:.3} m (seuil {tolerance:.0} m)",
            r.periapsis_m / AU_M,
            r.natural_step_s / DAY_S,
            r.min_substep_s / DAY_S,
            r.gap_m
        );
        assert!(
            r.gap_m <= tolerance,
            "{target} : {} m > {tolerance} m",
            r.gap_m
        );
    }
}

/// Contrôle de mutation permanent : sans limiteur de rencontre (`limiter_eta` démesuré), le cas critique d'E5 (Vesta)
/// DOIT dépasser `TOL-35b` ; sinon le test ci-dessus ne prouve pas le limiteur.
///
/// Portée : ce contrôle ne prouve le limiteur indispensable que pour ce cas critique (Vesta, périastre ~ 0,0010 au).
/// Les sept autres rencontres n'ont pas de contrôle sans limiteur : elles prouvent que le schéma respecte `TOL-35b`,
/// pas que le limiteur est ce qui le fait respecter (masses-tests-pas-decouples.md § 8, réserve 1 ; tolerances.md).
#[test]
fn without_the_encounter_limiter_the_critical_case_exceeds_the_tolerance() {
    let scene = r1_scene();
    let case = ENCOUNTER_PLAN[ENCOUNTER_PLAN.len() - 1];
    let r = run_encounter(&scene, case.0, geometry(case), Some(1.0e30));
    let tolerance = tol_35b_m(r.periapsis_m);
    eprintln!(
        "mutation (limiteur désactivé) : {}, plus petit sous-pas {:.3} j, écart {:.3} m, seuil {tolerance:.0} m",
        case.0,
        r.min_substep_s / DAY_S,
        r.gap_m
    );
    assert!(
        r.gap_m > tolerance,
        "sans limiteur l'écart ({} m) respecte encore TOL-35b ({tolerance} m) : le cas n'exerce pas le limiteur",
        r.gap_m
    );
}

#[test]
fn snapshot_then_replay_is_bit_identical() {
    let scene = r1_scene();
    let (xs, vs) = mixed_population(&scene, 12, 4, 4);
    let mut h = Harness::new(&scene.state, &xs, &vs, &Options::default());
    // Tous les polynômes massifs produits (le côté massif rejoue l'identique depuis son état de reprise).
    let mut polys = Vec::new();
    let t_snap = year(&scene, 0.5);
    let produce = |h: &mut Harness, polys: &mut Vec<_>, t: f64| {
        let need = h.prop.coverage_needed_tdb_s(t);
        while h.massive.time_tdb_s() < need {
            step_natural(&mut h.massive).expect("pas massif");
            let p = h.massive.step_polynomial().clone();
            h.prop.push_polynomial(&p).expect("anneau");
            polys.push(p);
        }
        h.prop.advance_validated_to(t).expect("blocs");
    };
    produce(&mut h, &mut polys, t_snap);
    // Snapshot au début du bloc qui contient t_snap (état commun) puis N blocs de plus.
    let snapshot = h.prop.snapshot_at(t_snap).expect("snapshot");
    let t_snap_state = snapshot.time_tdb_s();
    assert!(t_snap_state <= t_snap);
    let t_after = year(&scene, 0.9);
    produce(&mut h, &mut polys, t_after);
    let (x_ref, v_ref) = h.sample_state(t_after);

    // Autre propagateur, restauré, alimenté des mêmes polynômes : mêmes bits.
    let mut config = h.prop.config().clone();
    config.shards = 3;
    let mut other = TestMassPropagator::new(TestMassSet::empty(), config).expect("propagateur");
    other.restore(&snapshot);
    assert_eq!(other.validated_time_tdb_s(), t_snap_state);
    for p in polys
        .iter()
        .filter(|p| p.t1_tdb_s > t_snap_state - 40.0 * DAY_S)
    {
        other.push_polynomial(p).expect("anneau");
    }
    other.advance_validated_to(t_after).expect("blocs");
    let (mut x, mut v) = (vec![[0.0; 3]; xs.len()], vec![[0.0; 3]; xs.len()]);
    other
        .sample_state_into(t_after, &mut x, &mut v)
        .expect("échantillon");
    assert_eq!(bits(&x), bits(&x_ref));
    assert_eq!(bits(&v), bits(&v_ref));
}

#[test]
fn substep_and_evaluation_counts_stay_in_the_documented_range() {
    let scene = r1_scene();
    let n = 40;
    let (xs, vs) = heliocentric_population(&scene.state.bodies[0], n, 4001, (2.2, 3.3), 0.15, 8.0);
    let mut h = Harness::new(
        &scene.state,
        &xs,
        &vs,
        &Options {
            drop_ring: true,
            ..Options::default()
        },
    );
    let years = 2.0;
    h.advance(year(&scene, years));
    let s = h.prop.stats();
    let per_year = s.steps as f64 / years / n as f64;
    let evals_per_step = s.force_evals as f64 / s.steps as f64;
    eprintln!(
        "ceinture : {per_year:.2} sous-pas par an et par masse-test, {evals_per_step:.1} évaluations par sous-pas, \
         plus long sous-pas {:.1} j, rejets {}, tables {}",
        s.max_substep_s / DAY_S,
        s.rejections,
        s.table_builds
    );
    assert!(
        (10.0..=16.0).contains(&per_year),
        "sous-pas par an : {per_year}"
    );
    assert!(
        evals_per_step <= 30.0,
        "évaluations par sous-pas : {evals_per_step}"
    );
    assert!(s.max_substep_s <= 32.0 * DAY_S);
}
