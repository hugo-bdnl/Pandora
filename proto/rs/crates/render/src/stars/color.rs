//! Couleur d'une étoile depuis son indice B-V : température effective (Ballesteros 2012), corps noir de cette
//! température intégré contre les fonctions colorimétriques CIE 1931 (ajustement analytique de Wyman, Sloan et
//! Shirley 2013), puis sRGB linéaire normalisé à une luminance de 1 (le flux est porté à part).
//!
//! Sources :
//! - F. J. Ballesteros, « New insights into black bodies », EPL 97, 34008 (2012), arXiv:1201.1809 :
//!   T = 4600 K (1 / (0,92 (B-V) + 1,7) + 1 / (0,92 (B-V) + 0,62)) ;
//! - C. Wyman, P.-P. Sloan, P. Shirley, « Simple Analytic Approximations to the CIE XYZ Color Matching Functions »,
//!   JCGT 2(2), 2013 (coefficients relus sur https://en.wikipedia.org/wiki/CIE_1931_color_space le 2026-10-19) ;
//! - deuxième constante de rayonnement c2 = h c / k = 1,438 776 877... x 10^-2 m K (SI 2019, valeur exacte) ;
//! - matrice XYZ vers sRGB linéaire et luminance : IEC 61966-2-1 (illuminant D65).

use std::sync::OnceLock;

/// Deuxième constante de rayonnement (m K).
const C2_M_K: f64 = 1.438_776_877e-2;
/// Bornes de température (K) : au-delà, l'ajustement B-V n'a pas de sens physique.
const T_MIN_K: f64 = 1500.0;
const T_MAX_K: f64 = 40_000.0;
/// Indice B-V supposé quand le catalogue n'en donne pas (étoile de type solaire, B-V = 0,65).
pub const DEFAULT_BV: f64 = 0.65;
/// Pas et plage d'intégration spectrale (nm).
const LAMBDA_MIN_NM: f64 = 360.0;
const LAMBDA_STEP_NM: f64 = 5.0;
const LAMBDA_COUNT: usize = 95; // 360 à 830 nm

/// Température effective (K) d'un corps noir d'indice B-V donné (Ballesteros 2012), bornée.
pub fn temperature_from_bv(bv: f64) -> f64 {
    let t = 4600.0 * (1.0 / (0.92 * bv + 1.7) + 1.0 / (0.92 * bv + 0.62));
    t.clamp(T_MIN_K, T_MAX_K)
}

/// Lobe gaussien par morceaux de Wyman et al. : `tau1` et `tau2` sont les inverses des écarts-types (1/nm).
fn lobe(lambda: f64, mu: f64, tau1: f64, tau2: f64) -> f64 {
    let tau = if lambda < mu { tau1 } else { tau2 };
    (-0.5 * tau * tau * (lambda - mu) * (lambda - mu)).exp()
}

/// Fonctions colorimétriques CIE 1931 (x, y, z), ajustement de Wyman, Sloan et Shirley (2013).
fn cie_1931(lambda_nm: f64) -> [f64; 3] {
    [
        1.056 * lobe(lambda_nm, 599.8, 0.0264, 0.0323)
            + 0.362 * lobe(lambda_nm, 442.0, 0.0624, 0.0374)
            - 0.065 * lobe(lambda_nm, 501.1, 0.0490, 0.0382),
        0.821 * lobe(lambda_nm, 568.8, 0.0213, 0.0247)
            + 0.286 * lobe(lambda_nm, 530.9, 0.0613, 0.0322),
        1.217 * lobe(lambda_nm, 437.0, 0.0845, 0.0278)
            + 0.681 * lobe(lambda_nm, 459.0, 0.0385, 0.0725),
    ]
}

fn color_matching_table() -> &'static [(f64, [f64; 3]); LAMBDA_COUNT] {
    static TABLE: OnceLock<[(f64, [f64; 3]); LAMBDA_COUNT]> = OnceLock::new();
    TABLE.get_or_init(|| {
        std::array::from_fn(|i| {
            let lambda = LAMBDA_MIN_NM + LAMBDA_STEP_NM * i as f64;
            (lambda, cie_1931(lambda))
        })
    })
}

/// Luminance relative (Y) d'un sRGB linéaire.
pub fn luminance(rgb: [f32; 3]) -> f32 {
    0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]
}

/// sRGB linéaire d'un corps noir de température `t_k`, normalisé à une luminance de 1 (composantes hors gamut
/// ramenées à 0 avant normalisation).
pub fn blackbody_rgb(t_k: f64) -> [f32; 3] {
    let mut xyz = [0.0_f64; 3];
    for (lambda_nm, cmf) in color_matching_table() {
        let lambda_m = lambda_nm * 1.0e-9;
        // Planck, sans les constantes multiplicatives (la normalisation les absorbe).
        let spectral = lambda_m.powi(-5) / ((C2_M_K / (lambda_m * t_k)).exp() - 1.0);
        for (sum, c) in xyz.iter_mut().zip(cmf) {
            *sum += spectral * c;
        }
    }
    let [x, y, z] = xyz;
    let linear = [
        3.240_454_2 * x - 1.537_138_5 * y - 0.498_531_4 * z,
        -0.969_266_0 * x + 1.876_010_8 * y + 0.041_556_0 * z,
        0.055_643_4 * x - 0.204_025_9 * y + 1.057_225_2 * z,
    ];
    let rgb = linear.map(|c| c.max(0.0) as f32);
    let l = luminance(rgb);
    if l > 0.0 {
        rgb.map(|c| c / l)
    } else {
        [1.0; 3]
    }
}

/// Chrominance d'une étoile d'indice B-V `bv` (luminance relative 1).
pub fn star_rgb(bv: f64) -> [f32; 3] {
    blackbody_rgb(temperature_from_bv(bv))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_is_declared() {}

    #[test]
    fn the_sun_is_about_5800_kelvin() {
        // B-V solaire 0,65 : Ballesteros donne ~5 790 K (la température effective solaire nominale est 5 772 K).
        let t = temperature_from_bv(0.65);
        assert!((5700.0..5900.0).contains(&t), "{t}");
    }

    #[test]
    fn temperature_decreases_with_bv_and_is_bounded() {
        let mut last = f64::INFINITY;
        for i in 0..60 {
            let t = temperature_from_bv(-0.4 + 0.1 * f64::from(i));
            assert!(t <= last && (T_MIN_K..=T_MAX_K).contains(&t), "{t}");
            last = t;
        }
        assert_eq!(temperature_from_bv(5.46), temperature_from_bv(6.0));
    }

    #[test]
    fn d65_white_point_maps_to_neutral() {
        // Un corps noir à 6 504 K est proche du D65 : sRGB quasi neutre (écart < 5 %).
        let rgb = blackbody_rgb(6504.0);
        for c in rgb {
            assert!((c - 1.0).abs() < 0.05, "{rgb:?}");
        }
    }

    #[test]
    fn hot_stars_are_blue_and_cool_stars_are_orange() {
        let hot = blackbody_rgb(15_000.0);
        let cool = blackbody_rgb(3_300.0);
        assert!(hot[2] > hot[1] && hot[1] > hot[0], "{hot:?}");
        assert!(cool[0] > cool[1] && cool[1] > cool[2], "{cool:?}");
        // Betelgeuse (B-V = 1,5) : rouge-orangé marqué.
        let betelgeuse = star_rgb(1.5);
        assert!(betelgeuse[0] > 2.0 * betelgeuse[2], "{betelgeuse:?}");
    }

    #[test]
    fn colors_have_unit_luminance_and_are_non_negative() {
        for bv in [-0.4, -0.2, 0.0, 0.65, 1.0, 1.5, 2.5, 5.46] {
            let rgb = star_rgb(bv);
            assert!(rgb.iter().all(|c| *c >= 0.0 && c.is_finite()), "{rgb:?}");
            assert!((luminance(rgb) - 1.0).abs() < 1.0e-4, "{bv} {rgb:?}");
        }
    }
}
