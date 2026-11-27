//! Lot CA-26 (décision owner D59 R2, restreinte par D60) : le recalage du massif sur la grille Horizons tous les 16 jours
//! est RÉSERVÉ au contrôle (modèle de référence à 27 corps, `docs/physics/arbitrage-ca26-fermeture.md` § 2.3).
//!
//! - Modèle du PRODUIT (`ProductModel`, `propagate_test_masses`) : aucun recalage, un seul tronçon. Son identité avec le
//!   commit `f6f77f6` est prouvée par `p4b_product_path_golden.rs`.
//! - Modèle qui demande 16 jours : la propagation est, bit à bit, la chaîne de tronçons de 16 jours au plus, chacun
//!   repartant de l'état Horizons des corps massifs au nœud de grille qui en est la borne la plus ancienne et de l'état
//!   des masses-tests au bout du tronçon précédent (avant : de `from` vers `to` ; arrière : de `from`, le plus récent, vers
//!   le passé). `propagate_test_masses_tracked_with` suit la même chaîne. Le résultat ne dépend pas du nombre de fils.
//! - Arguments refusés en tête des fonctions publiques : instants non finis, intervalle NaN ou inférieur à un jour.

use std::path::{Path, PathBuf};

use pandora_data::testmasses::{TestMassIndex, TestMassSet, load_index_of, load_year};
// Scène d'E1.1 (`load_e11_scene`, 14 corps) : la resynchronisation est comparée à la référence figée à 14 corps.
use pandora_data::{DataRoot, DataSet, calendar, load_e11_scene as load, locate_root};
use pandora_model::StateVector;
use pandora_sim::State;
use pandora_sim::constants::DAY_S;
use pandora_world::WorldError;
use pandora_world::region::testmass_start::{
    MASSIVE_RESYNC_INTERVAL_D, MassiveExtension, ProductModel, propagate_test_masses,
    propagate_test_masses_tracked, propagate_test_masses_tracked_with, propagate_test_masses_with,
    propagate_test_masses_with_interval,
};

/// Modèle du produit (14 corps) qui demande le recalage de 16 jours : isole R2 du reste du modèle de référence.
struct Resync16;

impl MassiveExtension for Resync16 {
    fn extend(&self, _node_tdb_s: f64, _massive: &mut State) -> Result<(), WorldError> {
        Ok(())
    }

    fn resync_interval_d(&self) -> f64 {
        MASSIVE_RESYNC_INTERVAL_D
    }
}

/// Modèle dont l'intervalle de recalage est trop petit pour faire avancer l'instant.
struct Tiny;

impl MassiveExtension for Tiny {
    fn extend(&self, _node_tdb_s: f64, _massive: &mut State) -> Result<(), WorldError> {
        Ok(())
    }

    fn resync_interval_d(&self) -> f64 {
        1e-300
    }
}

fn real() -> (DataRoot, DataSet) {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = locate_root(Some(&dir), Path::new(".")).expect("racine des données");
    let ds = load(&root).expect("chargement");
    (root, ds)
}

/// États stockés des objets de l'échantillon qui ont une époque le 2026-07-02 00:00 TDB (un nœud).
fn stored_2026(root: &DataRoot, ds: &DataSet) -> (f64, Vec<StateVector>) {
    let index: TestMassIndex =
        load_index_of(root, &ds.sources, TestMassSet::Sample).expect("échantillon");
    let year = load_year(root, 2026, &index).expect("année 2026");
    let t = calendar::jan_1_tdb_s(2026) + 182.0 * DAY_S;
    let states: Vec<StateVector> = index
        .entries
        .iter()
        .filter_map(|e| year.objects[&e.id].iter().find(|s| s.t_tdb_s == t))
        .map(|s| s.state)
        .collect();
    assert!(states.len() >= 8, "{} états", states.len());
    (t, states)
}

#[test]
fn the_product_model_does_not_resync_and_the_reference_resyncs_every_sixteen_days() {
    assert_eq!(MASSIVE_RESYNC_INTERVAL_D, 16.0);
    assert_eq!(ProductModel.resync_interval_d(), f64::INFINITY);
    assert_eq!(Resync16.resync_interval_d(), 16.0);
}

#[test]
fn the_product_propagation_is_one_leg_whatever_the_length() {
    let (root, ds) = real();
    let (t0, states) = stored_2026(&root, &ds);
    let to = t0 + 100.0 * DAY_S;
    let product = propagate_test_masses(&root, &ds, t0, &states, to, 1).unwrap();
    let single = propagate_test_masses_with_interval(
        &root,
        &ds,
        t0,
        &states,
        to,
        1,
        &ProductModel,
        f64::INFINITY,
    )
    .unwrap();
    assert_eq!(product, single);
    let with = propagate_test_masses_with(&root, &ds, t0, &states, to, 1, &ProductModel).unwrap();
    assert_eq!(product, with);
    let chained = propagate_test_masses_with(&root, &ds, t0, &states, to, 1, &Resync16).unwrap();
    assert_ne!(
        product, chained,
        "le recalage change les bits au-delà de 16 j"
    );
}

#[test]
fn a_forward_propagation_with_resync_is_a_chain_of_sixteen_day_legs() {
    let (root, ds) = real();
    let (t0, states) = stored_2026(&root, &ds);
    let leg = MASSIVE_RESYNC_INTERVAL_D * DAY_S;
    let end = t0 + 100.0 * DAY_S; // 6 x 16 j + 4 j
    let long = propagate_test_masses_with(&root, &ds, t0, &states, end, 1, &Resync16).unwrap();
    let (mut chain, mut t) = (states.clone(), t0);
    while t < end {
        let next = (t + leg).min(end);
        chain = propagate_test_masses(&root, &ds, t, &chain, next, 1).unwrap();
        t = next;
    }
    assert_eq!(long, chain, "100 j vers l'avant = tronçons de 16 j");
}

#[test]
fn a_backward_propagation_with_resync_is_a_chain_of_legs_from_the_later_end() {
    let (root, ds) = real();
    let (t0, states) = stored_2026(&root, &ds);
    let leg = MASSIVE_RESYNC_INTERVAL_D * DAY_S;
    let hi = t0 + 100.0 * DAY_S;
    let back = propagate_test_masses_with(&root, &ds, hi, &states, t0, 1, &Resync16).unwrap();
    let (mut chain, mut t) = (states.clone(), hi);
    while t > t0 {
        let next = (t - leg).max(t0);
        chain = propagate_test_masses(&root, &ds, t, &chain, next, 1).unwrap();
        t = next;
    }
    assert_eq!(
        back, chain,
        "100 j vers l'arrière = tronçons de 16 j depuis le plus récent"
    );
}

#[test]
fn an_interval_of_sixteen_days_or_less_is_one_leg_and_tracked_follows_the_same_chain() {
    let (root, ds) = real();
    let (t0, states) = stored_2026(&root, &ds);
    for days in [1.0, 16.0] {
        let to = t0 + days * DAY_S;
        let a = propagate_test_masses(&root, &ds, t0, &states, to, 1).unwrap();
        let b = propagate_test_masses_with(&root, &ds, t0, &states, to, 1, &Resync16).unwrap();
        assert_eq!(a, b, "{days} j");
    }
    for days in [17.0, 100.0, 365.0] {
        let to = t0 + days * DAY_S;
        let plain = propagate_test_masses_with(&root, &ds, t0, &states, to, 1, &Resync16).unwrap();
        let tracked =
            propagate_test_masses_tracked_with(&root, &ds, t0, &states, to, 1, &Resync16).unwrap();
        assert_eq!(plain, tracked.states, "{days} j");
        assert!(
            tracked
                .min_primary_distance_m
                .iter()
                .all(|r| r.is_finite() && *r > 0.0)
        );
        // Le chemin produit relevé reste, lui, d'un seul tenant.
        let product = propagate_test_masses(&root, &ds, t0, &states, to, 1).unwrap();
        let product_tracked =
            propagate_test_masses_tracked(&root, &ds, t0, &states, to, 1).unwrap();
        assert_eq!(product, product_tracked.states, "{days} j, produit");
    }
}

#[test]
fn the_result_does_not_depend_on_the_number_of_threads() {
    let (root, ds) = real();
    let (t0, states) = stored_2026(&root, &ds);
    let to = t0 + 100.0 * DAY_S;
    let run = |threads: usize| {
        (
            propagate_test_masses(&root, &ds, t0, &states, to, threads).unwrap(),
            propagate_test_masses_with(&root, &ds, to, &states, t0, threads, &Resync16).unwrap(),
            propagate_test_masses_tracked_with(&root, &ds, t0, &states, to, threads, &Resync16)
                .unwrap(),
        )
    };
    let reference = run(1);
    for threads in [2, 3, 6] {
        assert_eq!(run(threads), reference, "{threads} fils");
    }
}

#[test]
fn non_finite_instants_and_a_too_small_or_nan_interval_are_refused_up_front() {
    let (root, ds) = real();
    let (t0, states) = stored_2026(&root, &ds);
    let ok = t0 + 10.0 * DAY_S;
    for (from, to) in [
        (f64::NAN, ok),
        (t0, f64::NAN),
        (f64::INFINITY, ok),
        (t0, f64::NEG_INFINITY),
        (f64::NAN, f64::NAN),
    ] {
        assert!(
            propagate_test_masses(&root, &ds, from, &states, to, 1).is_err(),
            "{from} -> {to}"
        );
        assert!(
            propagate_test_masses_with(&root, &ds, from, &states, to, 1, &Resync16).is_err(),
            "{from} -> {to}"
        );
        assert!(
            propagate_test_masses_tracked(&root, &ds, from, &states, to, 1).is_err(),
            "{from} -> {to}"
        );
    }
    for interval in [f64::NAN, 0.0, -16.0, 0.5, 1e-300, f64::MIN_POSITIVE] {
        let e = propagate_test_masses_with_interval(
            &root,
            &ds,
            t0,
            &states,
            ok,
            1,
            &ProductModel,
            interval,
        );
        assert!(e.is_err(), "intervalle {interval}");
    }
    for interval in [1.0, 16.0, f64::INFINITY] {
        assert!(
            propagate_test_masses_with_interval(
                &root,
                &ds,
                t0,
                &states,
                ok,
                1,
                &ProductModel,
                interval
            )
            .is_ok()
        );
    }
    assert!(propagate_test_masses_with(&root, &ds, t0, &states, ok, 1, &Tiny).is_err());
    assert!(propagate_test_masses_tracked_with(&root, &ds, t0, &states, ok, 1, &Tiny).is_err());
}
