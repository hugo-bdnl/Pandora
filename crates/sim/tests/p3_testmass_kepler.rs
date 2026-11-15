//! Lot P3, CA-26 (volet analytique) : le chemin masse-test (IAS15 mono-particule, pas par blocs dyadiques, positions
//! massives lues dans l'anneau) contre la solution de Kepler analytique, Soleil fixe.
//!
//! - `TOL-37` : sortie dense (4000 instants de la dernière orbite après 100 ans, a = 2,5 au, e = 0,2, ε = 10⁻⁹) <= 1 m ;
//! - `TOL-16` : e = 0, 1000 périodes, `|Δr|/a` <= 1e-10 ;
//! - `TOL-17` : e = 0,9, 1000 périodes, `|Δr|/a` <= 1e-8 ;
//! - `TOL-18` : réversibilité e = 0,9, 10 périodes aller-retour (pas négatifs, CA-12) <= 1e-10.
//!
//! Références : formules de manuel de `common` (jamais produites par le simulateur).

mod common;
mod p3_harness;

use common::{KeplerOrbit, diff_norm, rotation};
use p3_harness::{Harness, Options};
use pandora_sim::constants::{AU_M, GM_SUN_M3_PER_S2, JULIAN_YEAR_S};
use pandora_sim::{BodyState, State};

const TOL_16: f64 = 1.0e-10;
const TOL_17: f64 = 1.0e-8;
const TOL_18: f64 = 1.0e-10;
const TOL_37_M: f64 = 1.0;

fn sun_alone() -> State {
    State {
        t_tdb_s: 0.0,
        bodies: vec![BodyState {
            position_m: [0.0; 3],
            velocity_m_per_s: [0.0; 3],
            gm_m3_per_s2: GM_SUN_M3_PER_S2,
            radius_m: 6.957e8,
        }],
    }
}

fn orbit(a_au: f64, e: f64) -> KeplerOrbit {
    KeplerOrbit {
        mu: GM_SUN_M3_PER_S2,
        a: a_au * AU_M,
        e,
        mean_anomaly_at_epoch: 0.0, // périhélie
        rotation: rotation(0.7, 0.3, 1.1),
    }
}

fn harness(o: &KeplerOrbit) -> Harness {
    let (x, v) = o.state(0.0);
    Harness::new(
        &sun_alone(),
        &[x],
        &[v],
        &Options {
            solar_1pn: false,
            ..Options::default()
        },
    )
}

#[test]
fn tol_37_dense_output_over_the_last_orbit_after_100_years() {
    let o = orbit(2.5, 0.2);
    let mut h = harness(&o);
    let period = o.period_s();
    let t_end = 100.0 * JULIAN_YEAR_S;
    let t_start = t_end - period;
    let samples = 4000;
    let mut worst = 0.0_f64;
    for j in 0..samples {
        let t = t_start + period * (j as f64) / (samples as f64 - 1.0);
        h.advance(t);
        let p = h.sample(t)[0];
        let reference = o.state(t).0;
        worst = worst.max(diff_norm(p, reference));
    }
    eprintln!(
        "TOL-37 : max |r_dense - r_kepler| = {worst:.4} m, sous-pas = {}",
        h.prop.stats().steps
    );
    assert!(worst <= TOL_37_M, "TOL-37 : {worst} m > {TOL_37_M} m");
}

fn relative_error_after(o: &KeplerOrbit, periods: f64) -> f64 {
    let mut h = harness(o);
    let t = periods * o.period_s();
    h.advance(t);
    let p = h.sample(t)[0];
    diff_norm(p, o.state(t).0) / o.a
}

#[test]
fn tol_16_circular_orbit_1000_periods() {
    let err = relative_error_after(&orbit(1.0, 0.0), 1000.0);
    eprintln!("TOL-16 (chemin masse-test) : {err:.3e}");
    assert!(err <= TOL_16, "TOL-16 : {err} > {TOL_16}");
}

#[test]
fn tol_17_eccentric_orbit_1000_periods() {
    let err = relative_error_after(&orbit(1.0, 0.9), 1000.0);
    eprintln!("TOL-17 (chemin masse-test) : {err:.3e}");
    assert!(err <= TOL_17, "TOL-17 : {err} > {TOL_17}");
}

#[test]
fn tol_18_forward_then_backward_returns_to_the_initial_state() {
    let o = orbit(1.0, 0.9);
    let (x0, v0) = o.state(0.0);
    let mut h = harness(&o);
    h.advance(10.0 * o.period_s());
    let (x_fwd, _) = h.sample_state(h.prop.validated_time_tdb_s());
    assert!(diff_norm(x_fwd[0], o.state(h.prop.validated_time_tdb_s()).0) / o.a < TOL_17);
    h.prop.propagate_back_to(0.0).expect("retour");
    assert_eq!(h.prop.validated_time_tdb_s(), 0.0);
    let (x, v) = h.prop.validated_state(0);
    let (err_x, err_v) = (
        diff_norm(x, x0) / o.a,
        diff_norm(v, v0) / diff_norm(v0, [0.0; 3]),
    );
    eprintln!(
        "TOL-18 (chemin masse-test, pas négatifs) : position {err_x:.3e}, vitesse relative {err_v:.3e}"
    );
    assert!(err_x <= TOL_18, "TOL-18 : {err_x} > {TOL_18}");
}
