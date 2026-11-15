//! Borne de `TOL-39` des tests de masses-tests (`docs/physics/tolerances.md`), avec le retard de dégazage `DT`.
//!
//! `TOL-39` : `|Δr| <= 1 km + 3 x 1/2 |A| g(r_min) Δt²`, `g(r) = ALN (r/R0)^-NM` (facteur de Marsden `<= 1` omis),
//! `|A| = (A1² + A2² + A3²)^(1/2)` en au/j². **Retard `DT`** (arbitrage CA-26, décision owner D59, R1 ;
//! `docs/physics/arbitrage-ca26-fermeture.md` § 2.3) : l'accélération de dégazage suit `g(r(t - DT))`, la distance
//! héliocentrique qu'avait l'objet `DT` jours plus tôt (7P : `DT` = +149,75 j, l'accélération d'un point à 2,07 au est
//! celle de 0,84 au). `r_min` est donc la plus petite de `r(t)` et de `r(t - DT)` sur l'intervalle : la borne n'est
//! jamais plus serrée qu'avec `r(t)` seul.
//!
//! Utilisé par `p3_nbody_region.rs`, `p4b_testmass_accuracy.rs` et `p4b_closure_full.rs`, qui ne gardent qu'une
//! formule. `r_min` vient de la sortie dense de la propagation (un échantillon toutes les 6 h,
//! `propagate_test_masses_tracked`).
#![allow(dead_code)]

use pandora_data::testmasses::NonGravitational;
use pandora_data::{DataRoot, DataSet, initial_conditions};
use pandora_model::{PropertyKey, StateVector, keys};
use pandora_sim::constants::{AU_M, DAY_S};
use pandora_sim::det_math;

/// Terme constant de `TOL-39` : 1 km.
pub const BASE_M: f64 = 1000.0;

/// Borne de `TOL-39` (m) pour une distance héliocentrique minimale effective `r_eff_m` (voir [`effective_r_min_m`])
/// et un intervalle de `dt_d` jours.
///
/// # Errors
/// `AMRAT` non nul (`TOL-39` ne le couvre pas, `masses-tests-donnees.md` § 3.6) ou modèle `g(r)` absent de l'index.
pub fn bound_m(n: &NonGravitational, r_eff_m: f64, dt_d: f64) -> Result<f64, String> {
    if n.amrat_m2_per_kg != 0.0 {
        return Err(format!(
            "AMRAT = {} non nul, que TOL-39 ne couvre pas",
            n.amrat_m2_per_kg
        ));
    }
    let law = n
        .law
        .ok_or("modèle g(r) absent de l'index (TOL-39)".to_owned())?;
    Ok(BASE_M
        + 3.0
            * 0.5
            * n.acceleration_scale_au_per_d2()
            * law.aln
            * det_math::pow(r_eff_m / AU_M / law.r0_au, -law.nm)
            * dt_d
            * dt_d
            * AU_M)
}

/// `r_min` de `TOL-39` : la plus petite de la distance minimale sur l'intervalle et de celle sur l'intervalle retardé.
pub fn effective_r_min_m(own_m: f64, delayed_m: Option<f64>) -> f64 {
    delayed_m.map_or(own_m, |d| own_m.min(d))
}

/// Retard `DT` (jours) à appliquer : `None` si l'index n'en donne pas ou s'il est nul.
pub fn delay_d(n: &NonGravitational) -> Option<f64> {
    n.dt_d.filter(|d| *d != 0.0)
}

/// Plus petite distance héliocentrique (m) sur l'intervalle retardé `[lo - DT, hi - DT]` (`lo`, `hi` en s TDB), lue sur
/// les intervalles `(lo, hi, r_min en m)` voisins du MÊME objet, déjà propagés : celui dont la durée recouvre une part
/// de la fenêtre retardée y contribue par son `r_min` entier. Le minimum porte donc sur un intervalle au moins aussi
/// large que la fenêtre : la borne qui en résulte n'est jamais plus serrée que celle de `r(t - DT)` exact.
/// `None` si aucun intervalle ne recouvre la fenêtre (bord de la plage) ou si `DT` est nul.
pub fn delayed_r_min_m(
    delay_d: f64,
    lo_s: f64,
    hi_s: f64,
    pairs: &[(f64, f64, f64)],
) -> Option<f64> {
    if delay_d == 0.0 {
        return None;
    }
    let (w_lo, w_hi) = (lo_s - delay_d * DAY_S, hi_s - delay_d * DAY_S);
    pairs
        .iter()
        .filter(|(a, b, _)| *b > w_lo && *a < w_hi)
        .map(|(_, _, r)| *r)
        .reduce(f64::min)
}

/// Vrai si l'union des intervalles `(lo, hi, _)` recouvre toute la fenêtre retardée `[lo_s - DT, hi_s - DT]` : sinon
/// (bord de la plage, voisin absent), `r(t - DT)` ne se lit pas sur les voisins et on se replie sur la conique
/// ([`conic_r_min_m`], `TOL-39`).
pub fn window_covered(delay_d: f64, lo_s: f64, hi_s: f64, pairs: &[(f64, f64, f64)]) -> bool {
    let (w_lo, w_hi) = (lo_s - delay_d * DAY_S, hi_s - delay_d * DAY_S);
    let mut overlapping: Vec<(f64, f64)> = pairs
        .iter()
        .filter(|(a, b, _)| *b > w_lo && *a < w_hi)
        .map(|(a, b, _)| (*a, *b))
        .collect();
    overlapping.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut reached = w_lo;
    for (a, b) in overlapping {
        if a > reached {
            return false;
        }
        reached = reached.max(b);
    }
    reached >= w_hi
}

/// Fonctions de Stumpff `(C(z), S(z))` (série pour `|z| < 0,01`, formes fermées sinon ; `det_math` : D3).
fn stumpff(z: f64) -> (f64, f64) {
    if z.abs() < 1e-2 {
        let z2 = z * z;
        (
            0.5 - z / 24.0 + z2 / 720.0 - z2 * z / 40_320.0,
            1.0 / 6.0 - z / 120.0 + z2 / 5_040.0 - z2 * z / 362_880.0,
        )
    } else if z > 0.0 {
        let s = z.sqrt();
        (
            (1.0 - det_math::cos(s)) / z,
            (s - det_math::sin(s)) / (z * s),
        )
    } else {
        let s = (-z).sqrt();
        let (e, inv) = (det_math::exp(s), det_math::exp(-s));
        (
            (0.5 * (e + inv) - 1.0) / -z,
            (0.5 * (e - inv) - s) / ((-z) * s),
        )
    }
}

/// Distance au corps central (m) à `dt_s` secondes de l'état osculateur `(r0, v0)` (SI, repère du corps central,
/// `mu` en m³/s²), orbite képlérienne à deux corps en variables universelles (ellipse, parabole, hyperbole), `dt_s`
/// positif ou négatif. La fonction `dt(chi)` est strictement croissante : bissection, sans cas particulier.
pub fn conic_r_m(mu: f64, r0: [f64; 3], v0: [f64; 3], dt_s: f64) -> f64 {
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let r0n = dot(r0, r0).sqrt();
    let sqrt_mu = mu.sqrt();
    let rv = dot(r0, v0) / sqrt_mu;
    let alpha = 2.0 / r0n - dot(v0, v0) / mu;
    let time_of = |chi: f64| {
        let (c, s) = stumpff(alpha * chi * chi);
        (rv * chi * chi * c + (1.0 - alpha * r0n) * chi * chi * chi * s + r0n * chi) / sqrt_mu
    };
    let mut hi = (sqrt_mu * dt_s.abs() / r0n).max(1.0);
    // Encadrement de la racine de time_of(chi) = dt_s (fonction croissante de chi).
    for _ in 0..1100 {
        if time_of(hi) >= dt_s && time_of(-hi) <= dt_s {
            break;
        }
        hi *= 2.0;
    }
    let (mut a, mut b) = (-hi, hi);
    for _ in 0..200 {
        let m = 0.5 * (a + b);
        if time_of(m) < dt_s {
            a = m;
        } else {
            b = m;
        }
    }
    let chi = 0.5 * (a + b);
    let (c, s) = stumpff(alpha * chi * chi);
    let f = 1.0 - chi * chi * c / r0n;
    let g = dt_s - chi * chi * chi * s / sqrt_mu;
    let p = [0, 1, 2].map(|i| f * r0[i] + g * v0[i]);
    dot(p, p).sqrt()
}

/// Pas d'échantillonnage de la conique, s (6 h, comme la sortie dense de la propagation).
const CONIC_SAMPLE_S: f64 = 21_600.0;

/// Plus petite distance au corps central (m) sur la fenêtre `[w_lo_s, w_hi_s]`, conique osculatrice de l'état
/// `(r0, v0)` à l'instant `t0_s` (au bord de l'intervalle, `TOL-39` : repli au bord de la plage ou sans voisin),
/// échantillon toutes les 6 h bornes comprises.
pub fn conic_r_min_m(
    mu: f64,
    r0: [f64; 3],
    v0: [f64; 3],
    t0_s: f64,
    w_lo_s: f64,
    w_hi_s: f64,
) -> f64 {
    let mut best = f64::INFINITY;
    let mut t = w_lo_s;
    loop {
        best = best.min(conic_r_m(mu, r0, v0, t - t0_s));
        if t >= w_hi_s {
            break;
        }
        t = (t + CONIC_SAMPLE_S).min(w_hi_s);
    }
    best
}

/// Plus petite distance héliocentrique (m) de la fenêtre retardée `[lo_s - DT, hi_s - DT]` par la conique osculatrice de
/// l'état barycentrique `edge_state` à l'instant `edge_tdb_s` (un nœud de grille : bord de l'intervalle, `lo_s` si
/// `DT > 0`, `hi_s` sinon). Repli de `TOL-39` au bord de la plage ou sans voisin ; le Soleil et son GM viennent de la
/// grille Horizons du produit à ce nœud.
///
/// # Errors
/// Nœud absent des données, GM du Soleil absent.
pub fn conic_delayed_r_min_m(
    root: &DataRoot,
    ds: &DataSet,
    delay_d: f64,
    edge_tdb_s: f64,
    edge_state: StateVector,
    lo_s: f64,
    hi_s: f64,
) -> Result<f64, String> {
    let init = initial_conditions(root, ds, edge_tdb_s).map_err(|e| format!("{e:?}"))?;
    let (sun, sun_state) = &init.objects[0];
    let mu = sun
        .properties
        .get(&PropertyKey::new(keys::GM))
        .map(|q| q.value_si)
        .ok_or("GM du Soleil absent")?;
    let rel = |a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|i| a[i] - b[i]);
    Ok(conic_r_min_m(
        mu,
        rel(edge_state.position_m, sun_state.position_m),
        rel(edge_state.velocity_m_per_s, sun_state.velocity_m_per_s),
        edge_tdb_s,
        lo_s - delay_d * DAY_S,
        hi_s - delay_d * DAY_S,
    ))
}
