//! Chemin optimal zoom + déplacement de van Wijk et Nuij (lot U1c).
//!
//! Source : J. J. van Wijk et W. A. A. Nuij, « Smooth and efficient zooming and panning », IEEE InfoVis 2003,
//! p. 15-23. Calcul pur : aucune `UniversePos`, que des longueurs en mètres.
//!
//! Une vue est un couple (position `u` du centre sur l'axe de déplacement, largeur `w` de la vue). Le chemin de
//! plus faible longueur `S` (métrique de l'article) de la vue `(0, w0)` à la vue `(d1, w1)` vaut :
//! `b_i = (w1² - w0² + (-1)^i ρ⁴ d1²) / (2 w_i ρ² d1)`, `r_i = ln(-b_i + sqrt(b_i² + 1)) = -asinh(b_i)`,
//! `S = (r1 - r0) / ρ`, `u(s) = w0/ρ² (cosh r0 tanh(ρ s + r0) - sinh r0)`, `w(s) = w0 cosh r0 / cosh(ρ s + r0)`.
//! La forme `-asinh(b)` remplace `ln(sqrt(b² + 1) - b)`, qui perd tous ses chiffres pour `b` ≈ 10⁹ (10⁵ au -> Terre).

use glam::DVec3;

use crate::orbit::ECLIPTIC_NORTH_ICRF;

/// Paramètre `ρ` de l'article (√2) : compromis recommandé entre zoom et déplacement.
pub(crate) const ZOOM_PAN_RHO: f64 = std::f64::consts::SQRT_2;
/// Sous cette fraction de `max(w0, w1)`, la distance `d1` est jugée nulle : zoom pur.
const PURE_ZOOM_DISTANCE_FRACTION: f64 = 1.0e-9;

/// Chemin de zoom et déplacement entre deux vues (calcul pur, sans `UniversePos`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ZoomPanPath {
    /// Longueur `S` du chemin (sans unité, en unités de la métrique de l'article).
    pub length: f64,
    w0_m: f64,
    w1_m: f64,
    d1_m: f64,
    /// `None` : zoom pur (`d1` nul).
    pan: Option<PanTerms>,
}

/// `r0` et `cosh r0 = sqrt(b0² + 1)`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct PanTerms {
    r0: f64,
    cosh_r0: f64,
}

/// Largeurs et distance utilisables : finies, `w0` et `w1` > 0, `d1` ≥ 0.
fn inputs_are_valid(w0_m: f64, w1_m: f64, d1_m: f64) -> bool {
    [w0_m, w1_m, d1_m].iter().all(|v| v.is_finite()) && w0_m > 0.0 && w1_m > 0.0 && d1_m >= 0.0
}

impl ZoomPanPath {
    /// Chemin entre une vue de largeur `w0_m` et une vue de largeur `w1_m` dont les centres sont distants de
    /// `d1_m`. Entrée inutilisable (non finie, largeur ≤ 0, distance < 0) : chemin de longueur nulle qui reste à
    /// la largeur `w0_m` (1 m si elle est elle-même inutilisable).
    pub(crate) fn new(w0_m: f64, w1_m: f64, d1_m: f64) -> Self {
        if !inputs_are_valid(w0_m, w1_m, d1_m) {
            let w = if w0_m.is_finite() && w0_m > 0.0 {
                w0_m
            } else {
                1.0
            };
            return Self {
                length: 0.0,
                w0_m: w,
                w1_m: w,
                d1_m: 0.0,
                pan: None,
            };
        }
        if d1_m < PURE_ZOOM_DISTANCE_FRACTION * w0_m.max(w1_m) {
            let length = (w1_m / w0_m).ln().abs() / ZOOM_PAN_RHO;
            return Self {
                length,
                w0_m,
                w1_m,
                d1_m,
                pan: None,
            };
        }
        let rho2 = ZOOM_PAN_RHO * ZOOM_PAN_RHO;
        let dw2 = w1_m * w1_m - w0_m * w0_m;
        let rho4_d2 = rho2 * rho2 * d1_m * d1_m;
        let b0 = (dw2 + rho4_d2) / (2.0 * w0_m * rho2 * d1_m);
        let b1 = (dw2 - rho4_d2) / (2.0 * w1_m * rho2 * d1_m);
        let (r0, r1) = (-b0.asinh(), -b1.asinh());
        let pan = PanTerms {
            r0,
            cosh_r0: b0.hypot(1.0),
        };
        Self {
            length: (r1 - r0) / ZOOM_PAN_RHO,
            w0_m,
            w1_m,
            d1_m,
            pan: Some(pan),
        }
    }

    /// `(u, w_m)` à la fraction `s` (0 à 1) de la longueur : avancement du centre (0 à 1) et largeur de la vue.
    /// Les extrémités sont exactes : `(0, w0)` et `(1, w1)`. Zoom pur : `u = s`, `w = w0 (w1/w0)^s`.
    pub(crate) fn at(&self, s: f64) -> (f64, f64) {
        let s = if s.is_nan() { 0.0 } else { s.clamp(0.0, 1.0) };
        if s == 0.0 {
            return (0.0, self.w0_m);
        }
        if s == 1.0 {
            return (1.0, self.w1_m);
        }
        let Some(p) = self.pan else {
            return (s, self.w0_m * (s * (self.w1_m / self.w0_m).ln()).exp());
        };
        let x = ZOOM_PAN_RHO * s * self.length + p.r0;
        // cosh r0 tanh x - sinh r0 = sinh(x - r0) / cosh x : sans soustraire deux termes voisins (b ≈ 10^9).
        let u_m = self.w0_m / (ZOOM_PAN_RHO * ZOOM_PAN_RHO) * (x - p.r0).sinh() / x.cosh();
        let w_m = self.w0_m * p.cosh_r0 / x.cosh();
        ((u_m / self.d1_m).clamp(0.0, 1.0), w_m)
    }
}

/// Smootherstep `6t⁵ - 15t⁴ + 10t³` : vitesse et accélération nulles aux deux bouts.
pub(crate) fn smootherstep(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * t * (t * (6.0 * t - 15.0) + 10.0)
}

// ---------------------------------------------------------------------------------------------------------------
// Évitement des corps : bosses latérales continues sur la trajectoire nominale.
//
// Une application « position -> position » ne peut pas contourner une sphère de façon continue (un trajet qui passe par
// le centre n'a pas de côté privilégié, et le côté change avec le signe). On déforme donc le **trajet** : pour chaque
// passage de la trajectoire nominale `x(p)` près d'un corps (minimum local interne de la distance au centre), on
// ajoute à `x` une bosse latérale `A n W(p - p_c)` dont la direction `n` est fixée par le passage lui-même (le
// décalage latéral du passage, biaisé vers le haut de l'écliptique quand il est presque nul) et dont l'amplitude `A`
// porte la distance minimale du passage à `rho (1 + marge)`. `W` est lisse (smootherstep), de largeur bien plus
// grande que le pas des images : ni saut de position, ni saut de vitesse, que les images soient à 1 ms ou à 60 Hz.

/// Marge de la distance minimale visée, en fraction de `rho` (flèche de la corde entre deux images comprise).
const DETOUR_MARGIN: f64 = 0.05;
/// Nombre d'intervalles du balayage de la trajectoire nominale.
const DETOUR_SCAN_INTERVALS: usize = 64;
/// Itérations de la section dorée qui affine le passage au plus près.
const DETOUR_REFINE_ITERATIONS: usize = 36;
/// Demi-largeur minimale d'une bosse, en fraction du chemin (`p`).
const DETOUR_MIN_HALF_WIDTH: f64 = 0.05;
/// Demi-largeur maximale d'une bosse.
const DETOUR_MAX_HALF_WIDTH: f64 = 0.5;
/// Longueur de trajet couverte par la bosse, en `rho` : au-delà de 2,7 `rho` la bosse tient la distance minimale
/// (la distance à la sphère reste ≥ rho : `a² + rho² W² >= rho²` pour `a` jusqu'à `L`).
const DETOUR_SPAN_RHO: f64 = 6.0;
/// Les bosses s'annulent aux deux bouts du chemin (départ au repos, arrivée exacte) sur cette fraction de `p`.
const DETOUR_END_GATE: f64 = 0.02;
/// Biais vers le haut de l'écliptique de la direction de la bosse, en fraction de `rho (1 + marge)` : direction
/// continue quand le passage est presque au centre (jamais de côté choisi au hasard).
const DETOUR_UP_BIAS: f64 = 0.2;
/// Rapport maximal supposé entre la longueur d'un arc et celle de sa corde (élimination des corps trop loin).
const DETOUR_ARC_OVER_CHORD: f64 = 3.0;
/// Sous cette norme, un vecteur est jugé nul.
const NEGLIGIBLE: f64 = 1.0e-9;

/// Un corps à éviter : centre (m, dans le repère de la trajectoire) et sphère d'exclusion.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Obstacle {
    pub centre_m: DVec3,
    pub rho_m: f64,
}

/// Bosse latérale : centre `p_c`, demi-largeur et décalage maximal.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Detour {
    centre: f64,
    half_width: f64,
    offset_m: DVec3,
}

impl Detour {
    /// Décalage (m) à la fraction `p` : `offset (1 - smootherstep(|p - p_c| / demi-largeur))`.
    fn at(&self, p: f64) -> DVec3 {
        self.offset_m * (1.0 - smootherstep((p - self.centre).abs() / self.half_width))
    }
}

/// Section dorée du minimum de `f` sur `[lo ; hi]`.
fn refine_minimum(f: impl Fn(f64) -> f64, lo: f64, hi: f64) -> f64 {
    const INV_PHI: f64 = 0.618_033_988_749_894_9;
    let (mut lo, mut hi) = (lo, hi);
    let (mut a, mut b) = (hi - INV_PHI * (hi - lo), lo + INV_PHI * (hi - lo));
    let (mut fa, mut fb) = (f(a), f(b));
    for _ in 0..DETOUR_REFINE_ITERATIONS {
        if fa <= fb {
            (hi, b, fb) = (b, a, fa);
            a = hi - INV_PHI * (hi - lo);
            fa = f(a);
        } else {
            (lo, a, fa) = (a, b, fb);
            b = lo + INV_PHI * (hi - lo);
            fb = f(b);
        }
    }
    0.5 * (lo + hi)
}

/// Direction du haut de l'écliptique perpendiculaire à `tangent` (unitaire), repli `X` si la tangente est le nord.
fn up_perpendicular(tangent: DVec3) -> DVec3 {
    let north = ECLIPTIC_NORTH_ICRF - tangent * ECLIPTIC_NORTH_ICRF.dot(tangent);
    if north.length() > 1.0e-6 {
        north.normalize()
    } else {
        (DVec3::X - tangent * DVec3::X.dot(tangent)).normalize()
    }
}

/// La bosse d'un passage au plus près en `p_c` : `lateral` est `x(p_c)` moins le centre du corps.
fn detour_at_pass(
    nominal: &impl Fn(f64) -> DVec3,
    p_c: f64,
    lateral: DVec3,
    rho_target_m: f64,
) -> Option<Detour> {
    if lateral.length() >= rho_target_m {
        return None;
    }
    let step = 0.5 / DETOUR_SCAN_INTERVALS as f64;
    let (before, after) = ((p_c - step).max(0.0), (p_c + step).min(1.0));
    let velocity = nominal(after) - nominal(before);
    let speed_per_p = velocity.length() / (after - before);
    let tangent = velocity.try_normalize().unwrap_or(DVec3::X);
    let up = up_perpendicular(tangent);
    let direction = (lateral + up * (DETOUR_UP_BIAS * rho_target_m))
        .try_normalize()
        .unwrap_or(up);
    let along = lateral.dot(direction);
    let amplitude_m = -along
        + (along * along + rho_target_m * rho_target_m - lateral.length_squared())
            .max(0.0)
            .sqrt();
    let half_width = (DETOUR_SPAN_RHO * rho_target_m / speed_per_p.max(NEGLIGIBLE))
        .clamp(DETOUR_MIN_HALF_WIDTH, DETOUR_MAX_HALF_WIDTH);
    Some(Detour {
        centre: p_c,
        half_width,
        offset_m: direction * amplitude_m,
    })
}

/// Les bosses d'un corps : un passage par minimum local interne de la distance, assez proche pour compter.
fn detours_of(
    nominal: &impl Fn(f64) -> DVec3,
    points: &[DVec3],
    obstacle: &Obstacle,
) -> Vec<Detour> {
    let n = DETOUR_SCAN_INTERVALS;
    let rho_target_m = obstacle.rho_m * (1.0 + DETOUR_MARGIN);
    let distance = |i: usize| (points[i] - obstacle.centre_m).length();
    let mut found = Vec::new();
    for i in 1..n {
        let (before, here, after) = (distance(i - 1), distance(i), distance(i + 1));
        let is_minimum = here <= before && here <= after && (here < before || here < after);
        let chord = (points[i] - points[i - 1])
            .length()
            .max((points[i + 1] - points[i]).length());
        if !is_minimum || here - DETOUR_ARC_OVER_CHORD * chord > 2.0 * rho_target_m {
            continue;
        }
        let squared = |p: f64| (nominal(p) - obstacle.centre_m).length_squared();
        let p_c = refine_minimum(
            squared,
            (i - 1) as f64 / n as f64,
            (i + 1) as f64 / n as f64,
        );
        let lateral = nominal(p_c) - obstacle.centre_m;
        found.extend(detour_at_pass(nominal, p_c, lateral, rho_target_m));
    }
    found
}

/// Annulation aux deux bouts : 0 en `p = 0` et `p = 1`, 1 à partir de `DETOUR_END_GATE`.
fn end_gate(p: f64) -> f64 {
    smootherstep(p / DETOUR_END_GATE) * smootherstep((1.0 - p) / DETOUR_END_GATE)
}

/// Décalage total (m) à ajouter à la trajectoire nominale `nominal` (`p` de 0 à 1, position en m dans le repère des
/// `obstacles`) à la fraction `p_now`, pour garder tous les passages à `rho (1 + marge)` au moins du centre des corps.
pub(crate) fn detour_offset_m(
    nominal: &impl Fn(f64) -> DVec3,
    obstacles: &[Obstacle],
    p_now: f64,
) -> DVec3 {
    let gate = end_gate(p_now);
    if gate == 0.0 || obstacles.is_empty() {
        return DVec3::ZERO;
    }
    let n = DETOUR_SCAN_INTERVALS;
    let points: Vec<DVec3> = (0..=n).map(|i| nominal(i as f64 / n as f64)).collect();
    let total = obstacles
        .iter()
        .flat_map(|o| detours_of(nominal, &points, o))
        .fold(DVec3::ZERO, |sum, d| sum + d.at(p_now));
    total * gate
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Écart relatif.
    fn rel(a: f64, b: f64) -> f64 {
        ((a - b) / b).abs()
    }

    /// Valeurs de référence recalculées hors du code, en `decimal` Python à 60 chiffres, par les formules de
    /// l'article (van Wijk et Nuij 2003, éq. 1 à 5) avec `r_i = ln(-b_i + sqrt(b_i² + 1))` (forme de l'article,
    /// pas `asinh`) et `ρ = √2` :
    /// `b_i = (w1² - w0² + (-1)^i ρ⁴ d1²) / (2 w_i ρ² d1)`, `S = (r1 - r0) / ρ`,
    /// `u(s) = w0/ρ² (cosh r0 tanh(ρ s + r0) - sinh r0)`, `w(s) = w0 cosh r0 / cosh(ρ s + r0)`.
    /// Cas A : `w0 = 1, w1 = 1, d1 = 10` ; B : `w0 = 100, w1 = 1, d1 = 1000` (la vue s'élargit à mi-parcours) ;
    /// C : `w0 = 2, w1 = 50, d1 = 30` ; D : `w0 = w1 = 1, d1 = 10⁹` (`b ≈ 10⁹`, cas 10⁵ au -> Terre).
    /// Chaque ligne : `(w0, w1, d1, [S, u(¼S)/d1, w(¼S), u(½S)/d1, w(½S), u(¾S)/d1, w(¾S)])`.
    /// Contrôle indépendant des cas A et D (largeurs égales) : `S = (2/ρ) asinh(ρ² d1 / (2 w))`, soit
    /// √2 asinh(10) = 4,24012755932966 et √2 asinh(10⁹) = 30,2873817467412.
    #[rustfmt::skip]
    #[allow(clippy::excessive_precision)] // chiffres du calcul à 60 chiffres recopiés tels quels
    const REFERENCE: [(f64, f64, f64, [f64; 7]); 4] = [
        (1.0, 1.0, 10.0, [4.24012755932966279, 4.52493781056044486e-2, 4.27559922755444877, 0.5,
                          10.0498756211208899, 0.954750621894395524, 4.27559922755444877]),
        (100.0, 1.0, 1000.0, [7.49471801434545970, 0.331944849396798691, 945.362760464903658,
                              0.990099009900990090, 198.272141200615550, 0.999950314228374548, 14.1502657158340615]),
        (2.0, 50.0, 30.0, [2.90710045172088627, 4.45445543881809944e-3, 5.57520659090872073,
                           3.84615384615384637e-2, 15.2687948009840060, 0.263401090467227983, 36.8771550344471706]),
        (1.0, 1.0, 1.0e9, [30.2873817467411897, 4.99999999499999957e-10, 44721.3595276351116, 0.5,
                           1.0e9, 0.999999999499999959, 44721.3595276351116]),
    ];

    #[test]
    fn zoom_pan_path_matches_the_reference_and_is_stable() {
        let mut worst = 0.0_f64;
        for (w0, w1, d1, expected) in REFERENCE {
            let path = ZoomPanPath::new(w0, w1, d1);
            assert!(path.length.is_finite());
            let mut errors = vec![rel(path.length, expected[0])];
            for (k, s) in [0.25, 0.5, 0.75].into_iter().enumerate() {
                let (u, w) = path.at(s);
                errors.push(rel(u, expected[1 + 2 * k]));
                errors.push(rel(w, expected[2 + 2 * k]));
            }
            let case_worst = errors.iter().copied().fold(0.0, f64::max);
            assert!(
                case_worst <= 1.0e-12,
                "({w0}, {w1}, {d1}) : écarts relatifs {errors:?}"
            );
            worst = worst.max(case_worst);
            assert_eq!(path.at(0.0), (0.0, w0));
            assert_eq!(path.at(1.0), (1.0, w1));
        }
        eprintln!("f1 écart relatif max = {worst:.3e}");
    }

    #[test]
    fn zoom_pan_pure_zoom_branch_when_the_centres_coincide() {
        // d1 = 0 : S = |ln(w1/w0)| / ρ (article, cas d1 = 0) ; ln(50) / √2 = 2,76621799529602 (decimal 60 chiffres).
        let zoom_in = ZoomPanPath::new(1.0, 50.0, 0.0);
        assert!(rel(zoom_in.length, 2.766_217_995_296_02) <= 1.0e-12);
        let zoom_out = ZoomPanPath::new(1000.0, 1.0, 0.0);
        assert!(rel(zoom_out.length, 4.884_520_600_545_44) <= 1.0e-12);
        let (u, w) = zoom_in.at(0.5);
        assert!(
            u.is_finite() && rel(w, 50.0_f64.sqrt()) <= 1.0e-12,
            "w(½) = {w}"
        );
        // Une distance négligeable devant les largeurs suit la même branche : S fini, sans NaN.
        let tiny = ZoomPanPath::new(1.0, 50.0, 1.0e-12);
        assert_eq!(tiny.length, zoom_in.length);
    }

    #[test]
    fn zoom_pan_rejects_unusable_inputs_without_nan() {
        let bad = [
            (f64::NAN, 1.0, 1.0),
            (1.0, 0.0, 1.0),
            (1.0, 1.0, -1.0),
            (-1.0, 1.0, 1.0),
            (1.0, 1.0, f64::INFINITY),
        ];
        for (w0, w1, d1) in bad {
            let path = ZoomPanPath::new(w0, w1, d1);
            let (u, w) = path.at(0.5);
            assert_eq!(path.length, 0.0);
            assert!(u.is_finite() && w.is_finite() && w > 0.0);
        }
    }

    /// Droite de 1e11 m le long de X, parcourue de `p = 0` à `p = 1`.
    fn straight(p: f64) -> DVec3 {
        DVec3::new(1.0e11 * p, 0.0, 0.0)
    }

    #[test]
    fn detour_clears_an_obstacle_on_the_path_and_stays_continuous() {
        let rho = 1.0e7;
        let nominal_step = 1.0e11 / 20_000.0;
        for lateral in [0.0, 1.0e6, 5.0e6, 9.0e6, -5.0e6] {
            let obstacle = Obstacle {
                centre_m: DVec3::new(4.0e10, lateral, 0.0),
                rho_m: rho,
            };
            let mut previous = straight(0.0);
            let (mut worst, mut worst_gap) = (f64::INFINITY, 0.0_f64);
            for i in 0..=20_000 {
                let p = f64::from(i) / 20_000.0;
                let x = straight(p) + detour_offset_m(&straight, &[obstacle], p);
                worst = worst.min((x - obstacle.centre_m).length());
                // Écart du pas au pas régulier : la bosse (1e7 m sur 5 % de 1e11 m) change le pas de 0,3 % au plus.
                if i > 0 {
                    worst_gap = worst_gap.max(((x - previous) - DVec3::X * nominal_step).length());
                }
                previous = x;
            }
            assert!(worst >= rho, "latéral {lateral} : {worst}");
            assert!(
                worst_gap < 0.02 * nominal_step,
                "latéral {lateral} : {worst_gap}"
            );
        }
    }

    #[test]
    fn detour_is_zero_at_both_ends_without_obstacles_and_far_from_them() {
        let obstacle = Obstacle {
            centre_m: DVec3::new(1.0e9, 0.0, 0.0),
            rho_m: 1.0e7,
        };
        assert_eq!(detour_offset_m(&straight, &[obstacle], 0.0), DVec3::ZERO);
        assert_eq!(detour_offset_m(&straight, &[obstacle], 1.0), DVec3::ZERO);
        assert_eq!(detour_offset_m(&straight, &[], 0.5), DVec3::ZERO);
        let far = Obstacle {
            centre_m: DVec3::new(4.0e10, 1.0e10, 0.0),
            rho_m: 1.0e7,
        };
        assert_eq!(detour_offset_m(&straight, &[far], 0.4), DVec3::ZERO);
    }
}
