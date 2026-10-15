//! TOL-19 : précession 1PN de Mercure (test NOUVEAU, absent du TS ; protocole de validation.md, « Précession 1PN »).
//!
//! Soleil + Mercure, états héliocentriques = différence des états barycentriques de la fixture Horizons T0
//! (2026-01-01), 1PN activé, 100 ans ; direction du vecteur de Laplace-Runge-Lenz échantillonnée 4001 fois
//! (t = k * 100 ans / 4000), pente par moindres carrés de l'angle déroulé. Référence analytique :
//! `6 pi mu / (c^2 a (1 - e^2) P)` avec a, e osculateurs initiaux, mu = GM du Soleil, P = 2 pi sqrt(a^3 / mu).
//! Seuil : TOL-19 = 1e-3 relatif (mesuré par l'oracle REBOUND : 4e-6).

mod common;

use common::*;
use pandora_sim::BodyState;
use pandora_sim::State;
use pandora_sim::constants::{JULIAN_YEAR_S, SPEED_OF_LIGHT_M_PER_S};
use pandora_sim::det_math::atan2;

const TOL_19_PRECESSION_RELATIVE: f64 = 1e-3;
const SAMPLES: usize = 4001;
const YEARS: f64 = 100.0;

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Vecteur de Laplace-Runge-Lenz sans dimension `(v x h) / mu - r / |r|` (pointe vers le périhélie, norme e).
fn lrl(r: [f64; 3], v: [f64; 3], mu: f64) -> [f64; 3] {
    let h = cross(r, v);
    let vh = cross(v, h);
    let rn = norm(r);
    [0, 1, 2].map(|c| vh[c] / mu - r[c] / rn)
}

#[test]
fn tol_19_mercury_perihelion_precession() {
    let scene = r1_scene();
    let sun = &scene.bodies[0];
    let mercury = &scene.bodies[1];
    assert_eq!((sun.id.as_str(), mercury.id.as_str()), ("sun", "mercury"));
    let mu = sun.gm_m3_per_s2;

    // Orbite osculante initiale (héliocentrique).
    let rel = |m: &BodyState, s: &BodyState| {
        (
            [0, 1, 2].map(|c| m.position_m[c] - s.position_m[c]),
            [0, 1, 2].map(|c| m.velocity_m_per_s[c] - s.velocity_m_per_s[c]),
        )
    };
    let (r0, v0) = rel(mercury, sun);
    let a = 1.0 / (2.0 / norm(r0) - dot(v0, v0) / mu);
    let e0 = lrl(r0, v0, mu);
    let e = norm(e0);
    let period = 2.0 * std::f64::consts::PI * (a * a * a / mu).sqrt();
    let c = SPEED_OF_LIGHT_M_PER_S;
    let analytic_rad_per_s = 6.0 * std::f64::consts::PI * mu / (c * c * a * (1.0 - e * e) * period);

    // Base du plan orbital : p = direction du périhélie initial, q = h^ x p.
    let h = cross(r0, v0);
    let p = e0.map(|x| x / e);
    let q = cross(h, p).map(|x| x / norm(h));

    let state = State {
        t_tdb_s: scene.epoch_tdb_s,
        primary_index: 0,
        bodies: vec![sun.clone(), mercury.clone()],
    };
    let mut it = started(&state, true);
    let dt_sample = YEARS * JULIAN_YEAR_S / (SAMPLES - 1) as f64;
    let (mut ts, mut angles) = (Vec::with_capacity(SAMPLES), Vec::with_capacity(SAMPLES));
    let mut previous = 0.0_f64;
    for k in 0..SAMPLES {
        let t = k as f64 * dt_sample;
        let (pos, vel) = if k == 0 {
            (
                vec![sun.position_m, mercury.position_m],
                vec![sun.velocity_m_per_s, mercury.velocity_m_per_s],
            )
        } else {
            dense_at(&mut it, scene.epoch_tdb_s + t, 2)
        };
        let (r, v) = (
            [0, 1, 2].map(|c| pos[1][c] - pos[0][c]),
            [0, 1, 2].map(|c| vel[1][c] - vel[0][c]),
        );
        let ev = lrl(r, v, mu);
        let mut angle = atan2(dot(ev, q), dot(ev, p));
        // Déroulage : l'angle varie de ~1e-7 rad par échantillon, les sauts de 2 pi sont des artefacts d'atan2.
        while angle - previous > std::f64::consts::PI {
            angle -= 2.0 * std::f64::consts::PI;
        }
        while angle - previous < -std::f64::consts::PI {
            angle += 2.0 * std::f64::consts::PI;
        }
        previous = angle;
        ts.push(t);
        angles.push(angle);
    }
    // Pente par moindres carrés.
    let n = SAMPLES as f64;
    let (mut st, mut sa, mut stt, mut sta) = (
        NeumaierSum::default(),
        NeumaierSum::default(),
        NeumaierSum::default(),
        NeumaierSum::default(),
    );
    for (t, a) in ts.iter().zip(&angles) {
        st.add(*t);
        sa.add(*a);
        stt.add(t * t);
        sta.add(t * a);
    }
    let slope =
        (n * sta.value() - st.value() * sa.value()) / (n * stt.value() - st.value() * st.value());
    let relative = (slope / analytic_rad_per_s - 1.0).abs();
    let arcsec_per_century =
        |rad_per_s: f64| rad_per_s * 100.0 * JULIAN_YEAR_S * 206_264.806_247_096_36;
    println!(
        "TOL-19 Mercure : a = {a:.6e} m, e = {e:.6}, mesuré {:.4} \"/siècle, analytique {:.4} \"/siècle, écart relatif {relative:.3e} (seuil {TOL_19_PRECESSION_RELATIVE:e}) ; {} pas",
        arcsec_per_century(slope),
        arcsec_per_century(analytic_rad_per_s),
        it.accepted_step_count().expect("pas")
    );
    assert!(
        relative <= TOL_19_PRECESSION_RELATIVE,
        "TOL-19 : {relative:e}"
    );
}
