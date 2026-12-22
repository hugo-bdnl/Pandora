//! Détection des contacts (lot P6b ; EF-24 ; modele-dynamique.md § Détection de collision continue).
//!
//! Fonctions pures : le limiteur de pas massif, le contact massif–massif le plus précoce d'un pas, la recherche du
//! premier franchissement d'un rayon par une distance (partagée avec les masses-tests, `testmass::contact`) et le
//! recouvrement des sphères. Rien ici ne modifie une trajectoire : la détection ne fait que lire.
//!
//! Notations : `r` position relative, `w` vitesse relative, `R_sum = R_i + R_j`, `mu_sum = mu_i + mu_j`,
//! `b_lin = |r x w| / |w|`, rayon de capture `R_cap = R_sum sqrt(1 + v_esc^2 / |w|^2)` avec
//! `v_esc^2 = 2 mu_sum / R_sum` (focalisation gravitationnelle à deux corps).
// `!(x > y)` : volontairement sensible au NaN (un NaN ne produit jamais un contact).
#![allow(clippy::neg_cmp_op_on_partial_ord, clippy::needless_range_loop)]

use crate::constants::{
    CONTACT_CAPTURE_RADIUS_MULTIPLE, CONTACT_DISTANCE_RELATIVE_TOLERANCE,
    CONTACT_ENDPOINT_DISTANCE_MULTIPLE, CONTACT_SAMPLES, CONTACT_TIME_TOLERANCE_S,
    MASSIVE_ENCOUNTER_DT_MIN_S, MASSIVE_ENCOUNTER_FRACTION,
};
use crate::ellipsoid::{BodyShape, ShapeBody};
use crate::state::BodyState;
use crate::step_polynomial::StepPolynomial;
use crate::testmass::ring::eval_body;

/// Contact entre deux corps de la région.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contact {
    pub t_tdb_s: f64,
    /// Indice local à la région.
    pub a: usize,
    /// Indice local à la région.
    pub b: usize,
}

/// `(sqrt(5) - 1) / 2` : constante mathématique de la section dorée.
const GOLDEN_RATIO_CONJUGATE: f64 = 0.618_033_988_749_894_9;
/// Garde de la recherche dichotomique et de la section dorée (l'intervalle `[0, 1]` est épuisé bien avant).
const MAX_SEARCH_ITERATIONS: usize = 80;

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn norm(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// Interrupteur du pré-filtre des recherches de franchissement ([`step_cannot_reach`]) : vrai en production. Il n'existe que pour
/// les tests de conformité (`d102_prefilter.rs`, `contact.rs`), qui comparent les événements et les hachages avec et sans filtre ;
/// aucune commande, aucun fichier ni aucune variable d'environnement ne le touche.
static MEMBER_PREFILTER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Active ou coupe le pré-filtre (tests de conformité seulement).
#[doc(hidden)]
pub fn set_member_prefilter_enabled(enabled: bool) {
    MEMBER_PREFILTER.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

/// Les tests qui basculent l'interrupteur le font un à la fois (un seul processus sous `cargo test`).
#[cfg(test)]
pub(crate) static PREFILTER_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Marge relative du pré-filtre sur le rayon visé : 1 %.
const PREFILTER_RELATIVE_MARGIN: f64 = 0.01;
/// Marge absolue du pré-filtre, m.
const PREFILTER_ABSOLUTE_MARGIN_M: f64 = 1.0e3;

/// Vrai si le pas `step` ne peut PAS amener la distance des corps `a` et `b` sous `target_m` (rayon cumulé, ou rayon de la lune
/// face à une planète aplatie) : la recherche de franchissement (`first_inward_crossing_with`) rendrait alors `None`, sans qu'une
/// seule de ses évaluations tombe sous le rayon. La sauter ne change donc aucun résultat. `d0` et `d1` sont les distances des
/// centres aux deux extrémités du pas ; `surface_offset_m` est le rayon de la sphère qui contient la surface de `a` (0 pour une
/// sphère déjà comptée dans `target_m`, le rayon équatorial pour une planète aplatie).
///
/// Rigueur de la borne.
/// 1. Le polynôme de position est l'intégrale exacte de celui de vitesse (`eval_body` : `x = x0 + v0 dt h + dt^2 (a0 h^2/2 + b0
///    h^3/6 + ...)`, `v = v0 + dt (a0 h + b0 h^2/2 + ...)`), donc `|r(t) - r(t0)| <= V (t - t0)`.
/// 2. `V` majore `|w|` sur `h` dans `[0, 1]` : inégalité triangulaire sur les coefficients relatifs de `b` moins ceux de `a`,
///    `|v0| + dt (|a0| + |b0|/2 + |b1|/3 + ... + |b6|/8)`, majorée de `1e-9` pour l'arrondi du calcul.
/// 3. Le minimum de `|r|` sur le pas est au moins `(d0 + d1 - V dt) / 2` (intersection des deux cônes `d0 - V s` et `d1 - V (dt - s)`).
/// 4. Planète aplatie : la surface est dans la sphère de son rayon équatorial `a_eq`, donc la distance signée à la surface vaut au
///    moins `|r| - a_eq` (le calcul numérique de `signed_distance_icrf` a une erreur relative de l'ordre de `1e-9`).
/// 5. Marge : on ne saute que si cette borne dépasse `1,01 target + 1 km`. Elle couvre l'erreur numérique du point 4 et les marges
///    de confirmation d'un contact (`TOL-54`, `CONTACT_DISTANCE_RELATIVE_TOLERANCE` = `1e-9` relatif et `CONTACT_CONFIRM_SLACK_M`
///    = 1 m, `TOL-78` (a) = `4e-10` relatif) : toutes sont bien plus petites que 1 % + 1 km. Ces tolérances ne servent qu'à ARRÊTER
///    la recherche ; elle ne rend `Some` que si une évaluation tombe sous `target_m`, ce que la borne exclut.
///
/// Un pas non fini (NaN, infini) n'est jamais sauté.
pub(crate) fn step_cannot_reach(
    step: &StepPolynomial,
    a: usize,
    b: usize,
    d0: f64,
    d1: f64,
    surface_offset_m: f64,
    target_m: f64,
) -> bool {
    if !MEMBER_PREFILTER.load(std::sync::atomic::Ordering::Relaxed) {
        return false;
    }
    let m = step.len();
    let rel = |arr: &[f64], offset: usize| {
        let mut sum = 0.0;
        for c in 0..3 {
            let d = arr[offset + 3 * b + c] - arr[offset + 3 * a + c];
            sum += d * d;
        }
        sum.sqrt()
    };
    let dt = step.dt_s.abs();
    let mut accel_bound = rel(&step.acceleration_m_per_s2, 0);
    for k in 0..7 {
        accel_bound += rel(&step.b, k * m) / (k as f64 + 2.0);
    }
    let v_max = (rel(&step.velocity_m_per_s, 0) + dt * accel_bound) * (1.0 + 1.0e-9);
    let floor_m = 0.5 * (d0 + d1 - v_max * dt) - surface_offset_m;
    // Écrit en positif : un NaN ne saute jamais la recherche.
    let skip = floor_m > (1.0 + PREFILTER_RELATIVE_MARGIN) * target_m + PREFILTER_ABSOLUTE_MARGIN_M;
    #[cfg(test)]
    if skip {
        PREFILTER_TEST_SKIPS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    skip
}

/// Recherches sautées par le pré-filtre (tests de `sim` : sous le verrou [`PREFILTER_TEST_LOCK`], la différence avant / après prouve que
/// le filtre saute des recherches et que la comparaison avec et sans filtre n'est pas vide).
#[cfg(test)]
pub(crate) static PREFILTER_TEST_SKIPS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

/// Seuil du pré-filtre pour une borne `floor_m` donnée (frontière exacte de [`step_cannot_reach`]) : tests de frontière.
#[cfg(test)]
pub(crate) fn prefilter_threshold_m(target_m: f64) -> f64 {
    (1.0 + PREFILTER_RELATIVE_MARGIN) * target_m + PREFILTER_ABSOLUTE_MARGIN_M
}

/// Candidat du limiteur et du test intra-pas : la paire est en approche (`r.w < 0`) et son paramètre d'impact
/// linéaire est inférieur à `2 R_cap`. `r` = position relative, `w` = vitesse relative, `r_sum_m` > 0.
pub(crate) fn is_encounter_candidate(
    r_m: [f64; 3],
    w_m_per_s: [f64; 3],
    r_sum_m: f64,
    mu_sum_m3_per_s2: f64,
) -> bool {
    let rw = dot(r_m, w_m_per_s);
    if !(rw < 0.0) {
        return false;
    }
    let w2 = dot(w_m_per_s, w_m_per_s);
    let cx = [
        r_m[1] * w_m_per_s[2] - r_m[2] * w_m_per_s[1],
        r_m[2] * w_m_per_s[0] - r_m[0] * w_m_per_s[2],
        r_m[0] * w_m_per_s[1] - r_m[1] * w_m_per_s[0],
    ];
    // b_lin < k R_cap, sans racine : |r x w|^2 / w^2 < k^2 R_sum^2 (1 + 2 mu / (R_sum w^2)).
    let k = CONTACT_CAPTURE_RADIUS_MULTIPLE;
    dot(cx, cx) < k * k * r_sum_m * (r_sum_m * w2 + 2.0 * mu_sum_m3_per_s2)
}

/// Premier instant de `[t0, t1]` où `distance_m(t) <= radius_m` (`distance_m` prend un instant sur le même axe que
/// `t0`, `t1`) : `CONTACT_SAMPLES` intervalles uniformes, section dorée autour de chaque minimum local d'échantillon,
/// bissection jusqu'à `|Δt| <= CONTACT_TIME_TOLERANCE_S`, ou `|f| <= CONTACT_DISTANCE_RELATIVE_TOLERANCE radius`, ou
/// quand l'instant médian égale une borne (`t_mid == t_lo || t_mid == t_hi` : l'ulp de `t` interdit de couper plus ;
/// 1,9e-6 s à 9e9 s). `Some(t0)` si la distance est déjà `<= radius_m` en `t0`. Rend le côté « contact » (`f <= 0`).
pub fn first_inward_crossing(
    distance_m: &dyn Fn(f64) -> f64,
    radius_m: f64,
    t0_tdb_s: f64,
    t1_tdb_s: f64,
) -> Option<f64> {
    first_inward_crossing_with(
        distance_m,
        radius_m,
        t0_tdb_s,
        t1_tdb_s,
        CrossingTolerance::STANDARD,
    )
}

/// Arrêt de la bissection d'un contact : largeur de l'intervalle en temps (s) ou distance au rayon relative à `radius_m`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossingTolerance {
    pub time_s: f64,
    pub relative_distance: f64,
}

impl CrossingTolerance {
    /// Celle du contact sphérique (`CONTACT_TIME_TOLERANCE_S`, `CONTACT_DISTANCE_RELATIVE_TOLERANCE`).
    pub const STANDARD: Self = Self {
        time_s: CONTACT_TIME_TOLERANCE_S,
        relative_distance: CONTACT_DISTANCE_RELATIVE_TOLERANCE,
    };
    /// Contact sur l'ellipsoïde d'une planète (`TOL-78` (a) : l'écart à la surface doit rester sous `10^-9` en valeur de
    /// l'équation implicite, soit `~ 0,03 m` sur Saturne à 60 km/s : `10^-6 s` ne suffit plus, la résolution de `t` (1,2e-7 s
    /// à 8e8 s TDB) est la limite).
    pub const SURFACE: Self = Self {
        time_s: 1.0e-8,
        relative_distance: 4.0e-10,
    };
}

/// [`first_inward_crossing`] avec une tolérance d'arrêt donnée.
pub fn first_inward_crossing_with(
    distance_m: &dyn Fn(f64) -> f64,
    radius_m: f64,
    t0_tdb_s: f64,
    t1_tdb_s: f64,
    tolerance: CrossingTolerance,
) -> Option<f64> {
    let n = CONTACT_SAMPLES;
    let t_of = |k: usize| {
        if k == n {
            t1_tdb_s
        } else {
            t0_tdb_s + (t1_tdb_s - t0_tdb_s) * (k as f64 / n as f64)
        }
    };
    let mut d = [0.0_f64; CONTACT_SAMPLES + 1];
    for (k, slot) in d.iter_mut().enumerate() {
        *slot = distance_m(t_of(k));
    }
    if d[0] <= radius_m {
        return Some(t0_tdb_s);
    }
    // Minimum local d'échantillon, extrémités comprises (k = 0 : d[0] < d[1] ; k = n : d[n] < d[n-1]) : sur une
    // distance unimodale, l'échantillon le plus bas en est un et le creux est à moins d'un intervalle de lui.
    let is_dip = |k: usize| {
        (k == 0 || d[k] <= d[k - 1]) && (k == n || d[k] < d[k + 1]) && !(k == 0 && k == n)
    };
    let dip_search = |k: usize| {
        let (lo, hi) = (t_of(k.saturating_sub(1)), t_of((k + 1).min(n)));
        let (t_min, d_min) = golden_minimum(distance_m, lo, hi, (t_of(k), d[k]), tolerance);
        (d_min <= radius_m)
            .then(|| bisect_inward(distance_m, radius_m, lo, t_min, d_min, tolerance))
    };
    if is_dip(0)
        && let Some(t) = dip_search(0)
    {
        return Some(t);
    }
    for k in 1..=n {
        if d[k] <= radius_m {
            return Some(bisect_inward(
                distance_m,
                radius_m,
                t_of(k - 1),
                t_of(k),
                d[k],
                tolerance,
            ));
        }
        if is_dip(k)
            && let Some(t) = dip_search(k)
        {
            return Some(t);
        }
    }
    None
}

/// Bissection de `[lo, hi]` avec `distance(lo) > radius` et `distance(hi) = d_hi <= radius` ; rend le côté contact.
fn bisect_inward(
    distance_m: &dyn Fn(f64) -> f64,
    radius_m: f64,
    mut lo: f64,
    mut hi: f64,
    mut d_hi: f64,
    tolerance: CrossingTolerance,
) -> f64 {
    for _ in 0..MAX_SEARCH_ITERATIONS {
        if hi - lo <= tolerance.time_s || radius_m - d_hi <= tolerance.relative_distance * radius_m
        {
            break;
        }
        let mid = 0.5 * (lo + hi);
        if mid == lo || mid == hi {
            break;
        }
        let d_mid = distance_m(mid);
        if d_mid <= radius_m {
            hi = mid;
            d_hi = d_mid;
        } else {
            lo = mid;
        }
    }
    hi
}

/// Minimum de `distance` sur `[a, b]` par section dorée, jusqu'à une largeur de `CONTACT_TIME_TOLERANCE_S` (ou tant
/// que les points internes sont distincts) ; le meilleur entre ce minimum et l'échantillon `fallback` est rendu.
fn golden_minimum(
    distance_m: &dyn Fn(f64) -> f64,
    mut a: f64,
    mut b: f64,
    fallback: (f64, f64),
    tolerance: CrossingTolerance,
) -> (f64, f64) {
    let mut c = b - GOLDEN_RATIO_CONJUGATE * (b - a);
    let mut e = a + GOLDEN_RATIO_CONJUGATE * (b - a);
    let (mut dc, mut de) = (distance_m(c), distance_m(e));
    for _ in 0..MAX_SEARCH_ITERATIONS {
        if b - a <= tolerance.time_s || !(a < c && c < e && e < b) {
            break;
        }
        if dc <= de {
            b = e;
            e = c;
            de = dc;
            c = b - GOLDEN_RATIO_CONJUGATE * (b - a);
            dc = distance_m(c);
        } else {
            a = c;
            c = e;
            dc = de;
            e = a + GOLDEN_RATIO_CONJUGATE * (b - a);
            de = distance_m(e);
        }
    }
    let best = if dc <= de { (c, dc) } else { (e, de) };
    if best.1 <= fallback.1 { best } else { fallback }
}

/// Contact massif–massif le plus précoce dans le pas `step` (instant, puis plus petit couple d'indices `a < b`).
/// Candidats : paire en approche avec `b_lin < 2 R_cap` au début du pas, ou distance minimale aux extrémités
/// `< 2 (R_i + R_j)` ; les paires sans rayon (`R_i + R_j <= 0`) ne peuvent pas se toucher. La distance est évaluée sur
/// le polynôme du pas (Rein & Spiegel 2015, éq. 6) et localisée par [`first_inward_crossing`]. `gm_m3_per_s2` ne sert
/// qu'au rayon de capture. Le contact ne coupe pas le pas : la coupe est celle de l'appelant (`step_to`).
pub fn earliest_contact(
    step: &StepPolynomial,
    gm_m3_per_s2: &[f64],
    radii_m: &[f64],
) -> Option<Contact> {
    earliest_contact_with_shapes(step, gm_m3_per_s2, radii_m, &[])
}

/// Comme [`earliest_contact`], avec les formes aplaties des planètes (lot 1f, passe 3, EF-04 (4), D104) : pour une paire dont un
/// corps `p` porte une forme (`ShapeBody::Global(p)`, la même numérotation que le polynôme), le contact est celui de l'ELLIPSOÏDE
/// de `p` (la distance signée du centre de l'autre corps à la surface atteint son rayon, [`CrossingTolerance::SURFACE`]), comme
/// pour les masses-tests ; le dépistage prend le rayon équatorial (un sur-ensemble de l'ellipsoïde, le franchissement exact
/// décide). Les autres paires sont des sphères de rayon moyen, bit à bit comme [`earliest_contact`] sans forme. Si les deux corps
/// d'une paire portent une forme, celle du plus petit indice est utilisée et l'autre reste une sphère.
pub fn earliest_contact_with_shapes(
    step: &StepPolynomial,
    gm_m3_per_s2: &[f64],
    radii_m: &[f64],
    shapes: &[BodyShape],
) -> Option<Contact> {
    let n = step.len() / 3;
    let mut best: Option<Contact> = None;
    for a in 0..n {
        for b in (a + 1)..n {
            let r_sum = radii_m[a] + radii_m[b];
            if !(r_sum > 0.0) {
                continue;
            }
            let mu_sum = gm_m3_per_s2[a] + gm_m3_per_s2[b];
            let shaped = shapes
                .iter()
                .find(|s| s.body == ShapeBody::Global(a))
                .map(|s| (s, a, b))
                .or_else(|| {
                    shapes
                        .iter()
                        .find(|s| s.body == ShapeBody::Global(b))
                        .map(|s| (s, b, a))
                });
            let found = match shaped {
                Some((shape, p, s)) => shaped_pair_contact_t(step, (shape, p, s), radii_m, mu_sum),
                None => pair_contact_t(step, a, b, r_sum, mu_sum),
            };
            let Some(h) = found else {
                continue;
            };
            let t = h;
            if best.is_none_or(|c| t < c.t_tdb_s) {
                best = Some(Contact { t_tdb_s: t, a, b });
            }
        }
    }
    best
}

fn pair_contact_t(
    step: &StepPolynomial,
    a: usize,
    b: usize,
    r_sum_m: f64,
    mu_sum_m3_per_s2: f64,
) -> Option<f64> {
    let relative = |h: f64| {
        let (pa, va) = eval_body(step, h, a);
        let (pb, vb) = eval_body(step, h, b);
        (sub(pa, pb), sub(va, vb))
    };
    let (r0, w0) = relative(0.0);
    let (r1, _) = relative(1.0);
    let near_ends = norm(r0).min(norm(r1)) < CONTACT_ENDPOINT_DISTANCE_MULTIPLE * r_sum_m;
    if !(near_ends || is_encounter_candidate(r0, w0, r_sum_m, mu_sum_m3_per_s2)) {
        return None;
    }
    let at = |t: f64| norm(relative(((t - step.t0_tdb_s) / step.dt_s).min(1.0)).0);
    first_inward_crossing(&at, r_sum_m, step.t0_tdb_s, step.t0_tdb_s + step.dt_s)
}

/// Contact de la planète aplatie `p` (forme `shape`) avec le corps `s` dans le pas `step` : la distance signée du centre de `s` à
/// la surface de l'ellipsoïde atteint `R_s` (`BodyShape::contact_distance_m` contre `R_p + R_s`).
fn shaped_pair_contact_t(
    step: &StepPolynomial,
    (shape, p, s): (&BodyShape, usize, usize),
    radii_m: &[f64],
    mu_sum_m3_per_s2: f64,
) -> Option<f64> {
    let screening_m = shape.ellipsoid.equatorial_m() + radii_m[s];
    if !(screening_m > 0.0 && radii_m[s] > 0.0) {
        return None;
    }
    // Position et vitesse de `s` relatives à `p`.
    let relative = |h: f64| {
        let (pp, vp) = eval_body(step, h, p);
        let (ps, vs) = eval_body(step, h, s);
        (sub(ps, pp), sub(vs, vp))
    };
    let (r0, w0) = relative(0.0);
    let (r1, _) = relative(1.0);
    let near_ends = norm(r0).min(norm(r1)) < CONTACT_ENDPOINT_DISTANCE_MULTIPLE * screening_m;
    if !(near_ends || is_encounter_candidate(r0, w0, screening_m, mu_sum_m3_per_s2)) {
        return None;
    }
    let at = |t: f64| {
        let rel = relative(((t - step.t0_tdb_s) / step.dt_s).min(1.0)).0;
        shape.contact_distance_m(rel, t, radii_m[p])
    };
    first_inward_crossing_with(
        &at,
        radii_m[p] + radii_m[s],
        step.t0_tdb_s,
        step.t0_tdb_s + step.dt_s,
        CrossingTolerance::SURFACE,
    )
}

/// Limiteur de pas massif (étape 1) : la plus petite borne `max(f (|d| - R_i - R_j) / |v|, dt_min)` sur les paires en
/// approche avec `b_lin < 2 R_cap`, infinie s'il n'y en a pas. `position_m`, `velocity_m_per_s` : `3 n` composantes
/// (corps après corps). Les paires sans rayon sont ignorées.
pub fn massive_encounter_limit_s(
    position_m: &[f64],
    velocity_m_per_s: &[f64],
    gm_m3_per_s2: &[f64],
    radii_m: &[f64],
) -> f64 {
    let n = radii_m.len();
    let at = |v: &[f64], i: usize| [v[3 * i], v[3 * i + 1], v[3 * i + 2]];
    let mut limit = f64::INFINITY;
    for a in 0..n {
        for b in (a + 1)..n {
            let r_sum = radii_m[a] + radii_m[b];
            if !(r_sum > 0.0) {
                continue;
            }
            let r = sub(at(position_m, b), at(position_m, a));
            let w = sub(at(velocity_m_per_s, b), at(velocity_m_per_s, a));
            if !is_encounter_candidate(r, w, r_sum, gm_m3_per_s2[a] + gm_m3_per_s2[b]) {
                continue;
            }
            let bound = MASSIVE_ENCOUNTER_FRACTION * (norm(r) - r_sum) / norm(w);
            limit = limit.min(bound.max(MASSIVE_ENCOUNTER_DT_MIN_S));
        }
    }
    limit
}

/// Paires `(i, j)`, `i < j`, dont les sphères se recouvrent ou se touchent (`|r_i - r_j| <= R_i + R_j`).
pub fn overlapping_pairs(bodies: &[BodyState]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for (i, a) in bodies.iter().enumerate() {
        for (j, b) in bodies.iter().enumerate().skip(i + 1) {
            let d = norm(sub(a.position_m, b.position_m));
            if d <= a.radius_m + b.radius_m {
                out.push((i, j));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn candidate_needs_approach_and_a_small_enough_impact_parameter() {
        let mu = 1.0e12;
        let approaching = is_encounter_candidate([1.0e9, 0.0, 0.0], [-1.0e3, 0.0, 0.0], 2.0e6, mu);
        let receding = is_encounter_candidate([1.0e9, 0.0, 0.0], [1.0e3, 0.0, 0.0], 2.0e6, mu);
        let wide = is_encounter_candidate([1.0e9, 1.0e8, 0.0], [-1.0e3, 0.0, 0.0], 2.0e6, mu);
        assert!(approaching && !receding && !wide);
    }

    #[test]
    fn crossing_is_none_when_the_distance_never_reaches_the_radius() {
        assert_eq!(first_inward_crossing(&|h| 5.0 + h, 1.0, 0.0, 10.0), None);
    }
}
