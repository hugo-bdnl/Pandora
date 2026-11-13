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
}
