//! Contacts internes d'un système (lot 1f d'E1.2, passe 2, CA-113 : une lune qui percute sa planète aplatie, ou une lune qui en
//! percute une autre ; lunes-et-aplatissement.md § 10).
//!
//! Détection sur le polynôme de chaque pas NATUREL du sous-système (positions `rho` barycentriques, planète en rang 0) :
//! - planète contre lune, planète aplatie : la distance du centre de la lune à la SURFACE de l'ellipsoïde (pôle à l'instant,
//!   [`Ellipsoid::signed_distance_icrf`]) atteint le rayon de la lune ; recherche du franchissement avec la tolérance `SURFACE`
//!   (`TOL-78` (a)) ;
//! - lune contre lune, et planète sans ellipsoïde : sphères, comme le contact massif–massif (`collision::earliest_contact`).
//!
//! Le tri des candidats est celui de `earliest_contact` (paire en approche ou extrémité proche), avec pour la planète aplatie le
//! rayon équatorial comme rayon de dépistage : un sur-ensemble de l'ellipsoïde, le franchissement exact décide.

use crate::collision::{CrossingTolerance, first_inward_crossing_with, is_encounter_candidate};
use crate::constants::{
    CONTACT_ENDPOINT_DISTANCE_MULTIPLE, MASSIVE_ENCOUNTER_DT_MIN_S, MASSIVE_ENCOUNTER_FRACTION,
};
use crate::ellipsoid::Ellipsoid;
use crate::iau_pole::IauPole;
use crate::step_polynomial::StepPolynomial;
use crate::testmass::ring::eval_body;

/// Géométrie de contact d'un système : rayon de chaque membre et, pour la planète, son ellipsoïde.
#[derive(Debug, Clone, PartialEq)]
pub struct ContactWatch {
    /// Rayon de chaque membre (rang 0 : la planète), m. Un rayon nul ne touche jamais.
    pub radii_m: Vec<f64>,
    /// Ellipsoïde de la planète (rayon courant déjà pris en compte) ; `None` : sphère de `radii_m[0]`.
    pub planet: Option<Ellipsoid>,
}

/// Contact entre deux membres d'un système : rangs `a < b` dans le système.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MemberContact {
    pub t_tdb_s: f64,
    pub a: usize,
    pub b: usize,
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// Contact le plus précoce du pas `step` entre deux membres (instant, puis plus petit couple `a < b`).
pub fn earliest_member_contact(
    step: &StepPolynomial,
    gm_m3_per_s2: &[f64],
    watch: &ContactWatch,
    pole: &IauPole,
) -> Option<MemberContact> {
    let n = step.len() / 3;
    let mut best: Option<MemberContact> = None;
    for a in 0..n {
        for b in (a + 1)..n {
            let Some(t) = pair_contact(step, gm_m3_per_s2, watch, pole, a, b) else {
                continue;
            };
            if best.is_none_or(|c| t < c.t_tdb_s) {
                best = Some(MemberContact { t_tdb_s: t, a, b });
            }
        }
    }
    best
}

fn pair_contact(
    step: &StepPolynomial,
    gm_m3_per_s2: &[f64],
    watch: &ContactWatch,
    pole: &IauPole,
    a: usize,
    b: usize,
) -> Option<f64> {
    let ellipsoid = watch.planet.filter(|_| a == 0);
    let screening_m = match &ellipsoid {
        Some(e) => e.equatorial_m() + watch.radii_m[b],
        None => watch.radii_m[a] + watch.radii_m[b],
    };
    if !(screening_m > 0.0 && watch.radii_m[b] > 0.0) {
        return None;
    }
    let mu_sum = gm_m3_per_s2[a] + gm_m3_per_s2[b];
    // Position de `b` relative à `a`, et vitesse relative, à l'abscisse normalisée `h` du pas.
    let relative = |h: f64| {
        let (pa, va) = eval_body(step, h, a);
        let (pb, vb) = eval_body(step, h, b);
        (sub(pb, pa), sub(vb, va))
    };
    let (r0, w0) = relative(0.0);
    let (r1, _) = relative(1.0);
    let near_ends = norm(r0).min(norm(r1)) < CONTACT_ENDPOINT_DISTANCE_MULTIPLE * screening_m;
    // Le dépistage de rencontre est écrit pour `r` de a vers b et `w` relative dans le même sens.
    if !(near_ends || is_encounter_candidate(r0, w0, screening_m, mu_sum)) {
        return None;
    }
    let h_of = |t: f64| ((t - step.t0_tdb_s) / step.dt_s).min(1.0);
    match ellipsoid {
        Some(e) => {
            let at = |t: f64| {
                let (rel, _) = relative(h_of(t));
                e.signed_distance_icrf(rel, pole.direction_at(t))
            };
            first_inward_crossing_with(
                &at,
                watch.radii_m[b],
                step.t0_tdb_s,
                step.t0_tdb_s + step.dt_s,
                CrossingTolerance::SURFACE,
            )
        }
        None => {
            let at = |t: f64| norm(relative(h_of(t)).0);
            first_inward_crossing_with(
                &at,
                watch.radii_m[a] + watch.radii_m[b],
                step.t0_tdb_s,
                step.t0_tdb_s + step.dt_s,
                CrossingTolerance::STANDARD,
            )
        }
    }
}

/// Limiteur de pas de rencontre d'un système (étape 1 d'EF-24, comme `collision::massive_encounter_limit_s` pour le global) : la
/// plus petite borne `max(f (écart - R) / |w|, dt_min)` sur les paires en approche dont le paramètre d'impact linéaire est
/// inférieur à `2 R_cap` ; infinie sans rencontre. Sans lui, un pas naturel enjambe la planète d'un bout à l'autre (force singulière,
/// valeur non finie). L'écart d'une lune à une planète aplatie est la distance signée à la SURFACE (moins le rayon de la lune) : le
/// pas ne dépasse jamais la fraction `f` de l'espace restant avant le contact exact. `position_m`, `velocity_m_per_s` : `3 n`
/// composantes ; `pole` : direction du pôle à l'instant (ICRF).
pub fn encounter_limit_s(
    position_m: &[f64],
    velocity_m_per_s: &[f64],
    gm_m3_per_s2: &[f64],
    watch: &ContactWatch,
    pole: [f64; 3],
) -> f64 {
    let n = watch.radii_m.len();
    let at = |v: &[f64], i: usize| [v[3 * i], v[3 * i + 1], v[3 * i + 2]];
    let mut limit = f64::INFINITY;
    for a in 0..n {
        for b in (a + 1)..n {
            let ellipsoid = watch.planet.filter(|_| a == 0);
            let screening_m = match &ellipsoid {
                Some(e) => e.equatorial_m() + watch.radii_m[b],
                None => watch.radii_m[a] + watch.radii_m[b],
            };
            if !(screening_m > 0.0 && watch.radii_m[b] > 0.0) {
                continue;
            }
            let r = sub(at(position_m, b), at(position_m, a));
            let w = sub(at(velocity_m_per_s, b), at(velocity_m_per_s, a));
            if !is_encounter_candidate(r, w, screening_m, gm_m3_per_s2[a] + gm_m3_per_s2[b]) {
                continue;
            }
            let space_m = match &ellipsoid {
                Some(e) => e.signed_distance_icrf(r, pole) - watch.radii_m[b],
                None => norm(r) - screening_m,
            };
            let bound = MASSIVE_ENCOUNTER_FRACTION * space_m / norm(w);
            limit = limit.min(bound.max(MASSIVE_ENCOUNTER_DT_MIN_S));
        }
    }
    limit
}
