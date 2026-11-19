//! ADR-0028, étape 1 : vue de lecture immuable du propagateur de masses-tests.
//!
//! | Test | Invariant |
//! |---|---|
//! | `view_samples_are_bit_identical_to_the_live_propagator` | I1 : `sample_particle` et `sample_state_into` égaux bit à bit, sur 3 blocs, avant et après contact, erreurs comprises |
//! | `a_view_is_isolated_from_events_and_further_blocks` | I2 : ajout, modification, retrait, bloc de plus, retour arrière : la vue rend ses valeurs d'avant |
//! | `retaining_a_view_changes_neither_snapshots_nor_results` | I3 : snapshots, événements et propagation identiques avec ou sans vue retenue |
//! | `the_view_is_send_and_sync` | I4 |
//! | `block_size_and_copy_on_write_cost_are_measured` | I5 et R2 : taille d'un bloc, durée de la copie sur écriture (affichées) |

mod common;
mod p3_harness;
mod p6b_support;

use p6b_support::*;
use pandora_sim::det_math;
use pandora_sim::testmass::{TestMassProps, TestMassReadView};
use pandora_sim::{TestMassPropagator, constants::DAY_S};

fn props(radius_m: f64, gm: f64) -> TestMassProps {
    TestMassProps {
        radius_m,
        gm_m3_per_s2: gm,
    }
}

/// Une particule qui touche la Lune dans le bloc 1, une qui passe, une orbite lente et une avec propriétés.
fn population() -> Vec<Particle> {
    let speed = 20.0e3;
    let r_cap = capture_radius_m(MOON_GM, MOON_RADIUS_M, speed);
    let (x0, v0) = inbound(2.0e8, 0.2 * r_cap, speed);
    let (x1, v1) = inbound(2.0e8, 3.0 * r_cap, speed);
    vec![
        Particle {
            x: x0,
            v: v0,
            props: props(10.0, 1.0e3),
        },
        Particle {
            x: x1,
            v: v1,
            props: props(0.0, 5.0e3),
        },
        particle([4.0e8, 1.0e8, 0.0], [-1.0e3, 0.0, 0.0]),
        particle([1.0e8, 0.0, 2.0e7], [0.0, 900.0, 100.0]),
    ]
}

fn live_three_blocks() -> TestMassPropagator {
    let mut live = propagator(&[moon_at_origin()], None, &population(), 1);
    for k in 1..=3 {
        live.advance_validated_to(f64::from(k) * BLOCK_S)
            .expect("bloc");
    }
    live
}

/// Grille d'instants (s TDB) qui couvre les blocs gardés : bornes, frontières de blocs, intérieur, tolérance.
fn time_grid(live: &TestMassPropagator) -> Vec<f64> {
    let (a, b) = (live.oldest_retained_tdb_s(), live.validated_time_tdb_s());
    let mut grid: Vec<f64> = (0..=400)
        .map(|k| a + (b - a) * f64::from(k) / 400.0)
        .collect();
    for k in 0..=4 {
        let edge = f64::from(k) * BLOCK_S;
        grid.extend([edge - 1.0e-7, edge, edge + 1.0e-7]);
    }
    grid.extend([a - 0.5e-6, b + 0.5e-6, a - 10.0, b + 10.0]); // dont deux instants hors fenêtre
    grid
}

type Sample = Result<([u64; 3], [u64; 3]), String>;

fn bits(r: Result<([f64; 3], [f64; 3]), pandora_sim::SimError>) -> Sample {
    r.map(|(x, v)| (bits3(x), bits3(v)))
        .map_err(|e| e.to_string())
}

fn view_samples(view: &TestMassReadView, grid: &[f64]) -> Vec<Sample> {
    let mut out = Vec::new();
    for &t in grid {
        for i in 0..view.len() + 1 {
            out.push(bits(view.sample_particle(t, i)));
        }
    }
    out
}

fn live_samples(live: &TestMassPropagator, grid: &[f64]) -> Vec<Sample> {
    let mut out = Vec::new();
    for &t in grid {
        for i in 0..live.len() + 1 {
            out.push(bits(live.sample_particle(t, i)));
        }
    }
    out
}

#[test]
fn view_samples_are_bit_identical_to_the_live_propagator() {
    let mut live = live_three_blocks();
    // Un événement dans le dernier bloc : ajout après contact de la particule 0.
    live.add_particle_with(
        2.5 * BLOCK_S,
        [3.0e8, 2.0e7, 0.0],
        [-500.0, 0.0, 0.0],
        props(7.0, 3.0e3),
    )
    .expect("ajout");
    assert_eq!(live.retained_span_count(), 3);
    let contacts = live.contacts();
    assert_eq!(contacts.len(), 1, "une particule gelée en contact");
    let t_contact = contacts[0].t_tdb_s;
    assert!(t_contact > live.oldest_retained_tdb_s() && t_contact < live.validated_time_tdb_s());

    let view = live.read_view();
    assert_eq!(view.len(), live.len());
    assert_eq!(
        view.validated_time_tdb_s().to_bits(),
        live.validated_time_tdb_s().to_bits()
    );
    assert_eq!(
        view.oldest_retained_tdb_s().to_bits(),
        live.oldest_retained_tdb_s().to_bits()
    );
    let mut grid = time_grid(&live);
    grid.extend([t_contact - 1.0, t_contact, t_contact + 1.0]);
    let (v, l) = (view_samples(&view, &grid), live_samples(&live, &grid));
    assert_eq!(v, l);
    let ok = l.iter().filter(|s| s.is_ok()).count();
    assert!(ok > 1500, "assez d'échantillons valides : {ok}");
    assert!(l.iter().any(Result::is_err), "erreurs aussi comparées");

    // Toutes les particules d'un coup.
    let n = live.len();
    for &t in &grid {
        let (mut xl, mut vl) = (vec![[0.0; 3]; n], vec![[0.0; 3]; n]);
        let (mut xv, mut vv) = (vec![[0.0; 3]; n], vec![[0.0; 3]; n]);
        let a = live.sample_state_into(t, &mut xl, &mut vl);
        let b = view.sample_state_into(t, &mut xv, &mut vv);
        assert_eq!(a.is_ok(), b.is_ok(), "t = {t}");
        if let (Err(ea), Err(eb)) = (&a, &b) {
            assert_eq!(ea.to_string(), eb.to_string());
        }
        if a.is_ok() {
            assert_eq!(
                xl.into_iter().map(bits3).collect::<Vec<_>>(),
                xv.into_iter().map(bits3).collect::<Vec<_>>()
            );
            assert_eq!(
                vl.into_iter().map(bits3).collect::<Vec<_>>(),
                vv.into_iter().map(bits3).collect::<Vec<_>>()
            );
        }
    }
    // Mauvaise taille de sortie : même erreur.
    let mut short = vec![[0.0; 3]; n - 1];
    let mut ok_v = vec![[0.0; 3]; n];
    let ea = live.sample_state_into(grid[0], &mut short, &mut ok_v);
    let eb = view.sample_state_into(grid[0], &mut short, &mut ok_v);
    assert_eq!(
        ea.expect_err("taille").to_string(),
        eb.expect_err("taille").to_string()
    );
}

#[test]
fn a_view_is_isolated_from_events_and_further_blocks() {
    let mut live = live_three_blocks();
    let grid = time_grid(&live);
    let view = live.read_view();
    let before = view_samples(&view, &grid);
    assert_eq!(before, live_samples(&live, &grid));
    let before_oldest = view.oldest_retained_tdb_s();
    let t_late = 2.9 * BLOCK_S;
    let late_before = bits(view.sample_particle(t_late, 2));

    let t_e = 2.6 * BLOCK_S;
    // Modification d'état (troncature de la sortie dense de la particule 2 à partir de t_e).
    live.set_particle_state(2, t_e, [2.5e8, 5.0e7, 0.0], [300.0, -200.0, 0.0])
        .expect("état");
    assert!(
        !view.shares_span_with(2, &live.read_view(), 2),
        "le dernier bloc a été copié à l'écriture"
    );
    // Seule la particule touchée est copiée : les autres partagent encore leurs enregistrements avec la vue.
    let after = live.read_view();
    assert!(!view.shares_particle_records_with(2, 2, &after));
    assert!(view.shares_particle_records_with(2, 3, &after));
    assert!(
        view.shares_particle_records_with(0, 2, &after),
        "blocs plus anciens intacts"
    );
    assert_eq!(view_samples(&view, &grid), before, "après set");
    // Le monde, lui, a changé.
    assert_ne!(bits(live.sample_particle(t_late, 2)), late_before);

    // Ajout puis retrait d'une particule.
    live.add_particle(2.7 * BLOCK_S, [1.0e8, 1.0e8, 0.0], [10.0, 0.0, 0.0])
        .expect("ajout");
    live.remove_particle(1).expect("retrait");
    assert_eq!(view_samples(&view, &grid), before, "après ajout et retrait");
    assert_eq!(view.len(), population().len());

    // Un bloc de plus (le plus ancien est élagué du propagateur, pas de la vue).
    live.advance_validated_to(4.0 * BLOCK_S).expect("bloc 4");
    assert_ne!(
        live.oldest_retained_tdb_s().to_bits(),
        before_oldest.to_bits()
    );
    assert_eq!(view_samples(&view, &grid), before, "après un bloc de plus");
    assert_eq!(
        view.oldest_retained_tdb_s().to_bits(),
        before_oldest.to_bits()
    );

    // Retour arrière : les blocs gardés du propagateur sont abandonnés.
    live.propagate_back_to(3.5 * BLOCK_S).expect("retour");
    assert_eq!(live.retained_span_count(), 0);
    assert_eq!(view_samples(&view, &grid), before, "après retour arrière");

    // Une vue prise après reflète le propagateur.
    let fresh = live.read_view();
    let g2 = [3.5 * BLOCK_S];
    assert_eq!(view_samples(&fresh, &g2), live_samples(&live, &g2));
}

#[test]
fn retaining_a_view_changes_neither_snapshots_nor_results() {
    fn drive(retain: bool) -> (Vec<TestMassReadView>, TestMassPropagator) {
        let mut live = live_three_blocks();
        let mut views = Vec::new();
        let mut keep = |l: &TestMassPropagator| {
            if retain {
                views.push(l.read_view());
            }
        };
        keep(&live);
        live.set_particle_state(2, 2.6 * BLOCK_S, [2.5e8, 5.0e7, 0.0], [300.0, -200.0, 0.0])
            .expect("état");
        keep(&live);
        live.add_particle_with(
            2.7 * BLOCK_S,
            [1.0e8, 1.0e8, 0.0],
            [10.0, 0.0, 0.0],
            props(3.0, 1.0),
        )
        .expect("ajout");
        live.set_particle_props(3, props(5.0, 2.0)).expect("props");
        keep(&live);
        live.remove_particle(1).expect("retrait");
        live.advance_validated_to(4.0 * BLOCK_S).expect("bloc 4");
        keep(&live);
        (views, live)
    }
    let (_views, with) = drive(true);
    let (_none, without) = drive(false);
    assert_eq!(with.snapshot(), without.snapshot());
    let t = 3.7 * BLOCK_S;
    assert_eq!(
        with.snapshot_at(t).expect("a"),
        without.snapshot_at(t).expect("b")
    );
    assert_eq!(
        live_samples(&with, &time_grid(&with)),
        live_samples(&without, &time_grid(&without))
    );
    assert_eq!(with.contacts(), without.contacts());
}

#[test]
fn the_view_is_send_and_sync() {
    fn check<T: Send + Sync + Clone + 'static>() {}
    check::<TestMassReadView>();
    // Lue depuis un autre fil.
    let live = live_three_blocks();
    let view = live.read_view();
    let t = live.validated_time_tdb_s() - DAY_S;
    let expected = bits(live.sample_particle(t, 2));
    let got = std::thread::spawn(move || bits(view.sample_particle(t, 2)))
        .join()
        .expect("fil");
    assert_eq!(got, expected);
}

/// `n` orbites autour de la Lune de rayons `r_min_m` à `r_min_m + r_span_m`, plan légèrement incliné. Avec 5e7 et
/// 1,5e8 m, les périodes sont de 4 à 30 j (dense : environ 50 sous-pas par bloc) ; avec 4e8 et 6e8 m, de 0,7 à 3,9 ans
/// (environ 5 sous-pas par bloc, plus proche d'un essaim héliocentrique).
fn orbiting(n: usize, r_min_m: f64, r_span_m: f64) -> Vec<Particle> {
    (0..n)
        .map(|k| {
            let f = k as f64 / n as f64;
            let r = r_min_m + r_span_m * f;
            let v = (MOON_GM / r).sqrt();
            let a = std::f64::consts::TAU * f * 37.0;
            let (s, c) = (det_math::sin(a), det_math::cos(a));
            particle([r * c, r * s, 0.1 * r * s], [-v * s, v * c, 0.05 * v])
        })
        .collect()
}

fn measure(n: usize, r_min_m: f64, r_span_m: f64) -> (usize, usize, f64, f64) {
    let mut live = propagator(
        &[moon_at_origin()],
        None,
        &orbiting(n, r_min_m, r_span_m),
        1,
    );
    for k in 1..=3 {
        live.advance_validated_to(f64::from(k) * BLOCK_S)
            .expect("bloc");
    }
    let view = live.read_view();
    let (dense, last) = (view.dense_bytes(), view.last_span_bytes());
    // Copie sur écriture : première modification du dernier bloc avec une vue retenue, puis sans.
    let t_e = 2.5 * BLOCK_S;
    let start = std::time::Instant::now();
    live.set_particle_state(0, t_e, [2.0e8, 0.0, 0.0], [0.0, 600.0, 0.0])
        .expect("état");
    let cow_ms = start.elapsed().as_secs_f64() * 1e3;
    let start = std::time::Instant::now();
    live.set_particle_state(1, t_e, [2.0e8, 1.0e7, 0.0], [0.0, 600.0, 0.0])
        .expect("état");
    let no_cow_ms = start.elapsed().as_secs_f64() * 1e3;
    drop(view);
    (dense, last, cow_ms, no_cow_ms)
}

#[test]
fn block_size_and_copy_on_write_cost_are_measured() {
    let n = 1000;
    let (dense, last, cow_ms, no_cow_ms) = measure(n, 5.0e7, 1.5e8);
    eprintln!(
        "ADR-0028 I5/R2 : n = {n} masses-tests, 3 blocs = {dense} o ({:.1} o par particule et par bloc), \
         dernier bloc = {last} o ; set_particle_state : {cow_ms:.3} ms avec vue retenue, {no_cow_ms:.3} ms ensuite",
        dense as f64 / (3.0 * n as f64)
    );
    assert!(dense >= last && last > 0);
}

/// Mesure à l'échelle du produit (10^4 masses-tests), deux régimes d'orbites ; release : `cargo nextest run -p
/// pandora-sim --release --run-ignored only --no-capture block_size_at_product_scale`.
#[test]
#[ignore = "mesure, release"]
fn block_size_at_product_scale() {
    let n = 10_000;
    for (name, r_min_m, r_span_m) in [("dense", 5.0e7, 1.5e8), ("annuel", 4.0e8, 6.0e8)] {
        let (dense, last, cow_ms, no_cow_ms) = measure(n, r_min_m, r_span_m);
        eprintln!(
            "ADR-0028 I5/R2 ({name}) : n = {n}, 3 blocs = {:.2} Mo, dernier bloc = {:.2} Mo ;              set_particle_state : {cow_ms:.3} ms avec vue retenue, {no_cow_ms:.3} ms ensuite",
            dense as f64 / 1e6,
            last as f64 / 1e6
        );
    }
}
