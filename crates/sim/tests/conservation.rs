//! Conservation (ENF-07), 14 corps r1 à T0 = 2026-01-01, échantillon tous les 0,1 an à l'instant d'intégration
//! réel (les pas ne sont jamais coupés) :
//! - TOL-15 : Newton pur, 10 ans, `max |dE/E0|` et `max |dL|/|L0|` ;
//! - TOL-10 à TOL-13 : Newton pur, 100 ans (énergie, moment cinétique, quantité de mouvement, barycentre) ;
//! - TOL-14 : Newton + 1PN, 100 ans, oscillation bornée de l'énergie newtonienne.
//!
//! Invariants calculés côté test avec des sommes de Neumaier et les GM de la scène. Seuils : `TOL-10` à `TOL-15`
//! de `docs/physics/tolerances.md` (colonne « Seuil »). Chaque test affiche la valeur mesurée et son `TOL-xx`.

mod common;

use common::*;
use pandora_sim::Integrator;
use pandora_sim::constants::JULIAN_YEAR_S;

const TOL_10_ENERGY: f64 = 1e-12;
const TOL_11_ANGULAR_MOMENTUM: f64 = 1e-12;
const TOL_12_MOMENTUM: f64 = 1e-14;
const TOL_13_BARYCENTRE_M: f64 = 1.0;
const TOL_14_ENERGY_1PN: f64 = 1e-8;
const TOL_15_CONSERVATION_10Y: f64 = 1e-13;
const SAMPLE_INTERVAL_YEARS: f64 = 0.1;

struct Drift {
    energy: f64,
    angular_momentum: f64,
    momentum: f64,
    barycentre_m: f64,
    samples: usize,
}

fn drift(years: f64, pn: bool) -> Drift {
    let scene = r1_scene();
    let mut it = started(&scene.state, pn);
    let i0 = invariants(&it.state());
    let l0 = norm(i0.angular_momentum);
    let mut d = Drift {
        energy: 0.0,
        angular_momentum: 0.0,
        momentum: 0.0,
        barycentre_m: 0.0,
        samples: 0,
    };
    let n = (years / SAMPLE_INTERVAL_YEARS).round() as usize;
    for k in 1..=n {
        it.advance_past(scene.epoch_tdb_s + k as f64 * SAMPLE_INTERVAL_YEARS * JULIAN_YEAR_S)
            .expect("avance");
        let s = it.state();
        let inv = invariants(&s);
        let t = s.t_tdb_s - scene.epoch_tdb_s;
        let expected = [0, 1, 2].map(|c| i0.barycentre_m[c] + i0.momentum[c] / i0.total_mu * t);
        d.energy = d.energy.max(((inv.energy - i0.energy) / i0.energy).abs());
        d.angular_momentum = d
            .angular_momentum
            .max(diff_norm(inv.angular_momentum, i0.angular_momentum) / l0);
        d.momentum = d
            .momentum
            .max(diff_norm(inv.momentum, i0.momentum) / i0.momentum_scale);
        d.barycentre_m = d.barycentre_m.max(diff_norm(inv.barycentre_m, expected));
        d.samples += 1;
    }
    d
}

#[test]
fn tol_15_newton_10_years() {
    let d = drift(10.0, false);
    println!(
        "TOL-15 Newton 10 ans : |dE/E0| {:.3e}, |dL|/|L0| {:.3e} (seuil {TOL_15_CONSERVATION_10Y:e}) ; {} échantillons",
        d.energy, d.angular_momentum, d.samples
    );
    assert_eq!(d.samples, 100);
    assert!(d.energy <= TOL_15_CONSERVATION_10Y, "TOL-15 énergie");
    assert!(
        d.angular_momentum <= TOL_15_CONSERVATION_10Y,
        "TOL-15 moment cinétique"
    );
}

#[test]
fn tol_10_to_13_newton_100_years() {
    let d = drift(100.0, false);
    println!(
        "TOL-10 |dE/E0| {:.3e} (seuil {TOL_10_ENERGY:e}) ; TOL-11 |dL|/|L0| {:.3e} ({TOL_11_ANGULAR_MOMENTUM:e}) ; TOL-12 |dP|/sum|mu v| {:.3e} ({TOL_12_MOMENTUM:e}) ; TOL-13 barycentre {:.3e} m ({TOL_13_BARYCENTRE_M} m)",
        d.energy, d.angular_momentum, d.momentum, d.barycentre_m
    );
    assert_eq!(d.samples, 1000);
    assert!(d.energy <= TOL_10_ENERGY, "TOL-10");
    assert!(d.angular_momentum <= TOL_11_ANGULAR_MOMENTUM, "TOL-11");
    assert!(d.momentum <= TOL_12_MOMENTUM, "TOL-12");
    assert!(d.barycentre_m <= TOL_13_BARYCENTRE_M, "TOL-13");
}

#[test]
fn tol_14_newton_plus_1pn_100_years() {
    let d = drift(100.0, true);
    println!(
        "TOL-14 Newton + 1PN 100 ans : |dE/E0| {:.3e} (seuil {TOL_14_ENERGY_1PN:e})",
        d.energy
    );
    assert!(d.energy <= TOL_14_ENERGY_1PN, "TOL-14");
}
