//! Couleur d'affichage d'une étoile depuis sa température (`docs/physics/catalogue-etoiles.md` § 6.3).
//!
//! Chromaticité du corps noir par l'approximation du lieu de Planck de Kang et al. 2002 (domaine 1 667 à 25 000 K,
//! bornée aux bords), puis xyY -> sRGB linéaire (matrice IEC 61966-2-1) à Y = 1. La couleur ne porte aucun flux :
//! l'éclairement V reste le seul porteur (CA-62 d). Les composantes d'un triplet à Y = 1 sortent de [0 ; 1] ; on stocke
//! donc `rgb / max(rgb)` en `unorm8x4`, et le shader renormalise à Y = 1 avec les mêmes poids de luminance.

/// Bornes du domaine de l'approximation de Kang et al. (K).
pub const LOCUS_MIN_K: f64 = 1_667.0;
pub const LOCUS_MAX_K: f64 = 25_000.0;

/// Température effective du Soleil, IAU 2015 Résolution B3 (`docs/physics/constantes.md`).
pub const SUN_TEMPERATURE_K: f64 = 5_772.0;

/// Poids de la luminance d'un triplet sRGB linéaire (ligne Y de la matrice inverse, arrondie à 4 décimales). Les mêmes
/// valeurs sont dans `stars.wgsl` : le test de luminance et le shader normalisent avec les mêmes poids.
pub const LUMA_WEIGHTS: [f32; 3] = [0.2126, 0.7152, 0.0722];

/// Chromaticité CIE 1931 `(x, y)` du corps noir à `t_k` (bornée à [`LOCUS_MIN_K`, `LOCUS_MAX_K`]).
///
/// Kang, B., Moon, O., Hong, C., Lee, H., Cho, B., Kim, Y. 2002, J. Korean Phys. Soc. 41(6), 865 ; coefficients de
/// `catalogue-etoiles.md` § 6.3, validés à Δ(u, v) <= 3,9e-4 contre l'intégrale de Planck x CIE 1931 (1 667 à 25 000 K).
pub fn planck_locus_xy(t_k: f64) -> [f64; 2] {
    let t = if t_k.is_nan() {
        LOCUS_MIN_K
    } else {
        t_k.clamp(LOCUS_MIN_K, LOCUS_MAX_K)
    };
    let (t2, t3) = (t * t, t * t * t);
    let x = if t <= 4_000.0 {
        -0.266_123_9e9 / t3 - 0.234_358_0e6 / t2 + 0.877_695_6e3 / t + 0.179_910
    } else {
        -3.025_846_9e9 / t3 + 2.107_037_9e6 / t2 + 0.222_634_7e3 / t + 0.240_390
    };
    let (x2, x3) = (x * x, x * x * x);
    let y = if t <= 2_222.0 {
        -1.106_381_4 * x3 - 1.348_110_20 * x2 + 2.185_558_32 * x - 0.202_196_83
    } else if t <= 4_000.0 {
        -0.954_947_6 * x3 - 1.374_185_93 * x2 + 2.091_370_15 * x - 0.167_488_67
    } else {
        3.081_758_0 * x3 - 5.873_386_70 * x2 + 3.751_129_97 * x - 0.370_014_83
    };
    [x, y]
}

/// xyY (Y = 1) -> sRGB linéaire : matrice IEC 61966-2-1 (amendement 2003, 7 décimales), composantes bornées à 0.
const XYZ_TO_SRGB: [[f64; 3]; 3] = [
    [3.240_625_5, -1.537_208_0, -0.498_628_6],
    [-0.968_930_7, 1.875_756_1, 0.041_517_5],
    [0.055_710_1, -0.204_021_1, 1.056_995_9],
];

/// sRGB linéaire du corps noir à `t_k`, luminance Y = 1 (composantes éventuellement hors de [0 ; 1], jamais négatives).
pub fn blackbody_srgb_linear(t_k: f64) -> [f64; 3] {
    let [x, y] = planck_locus_xy(t_k);
    let xyz = [x / y, 1.0, (1.0 - x - y) / y];
    let rgb = XYZ_TO_SRGB.map(|row| (row[0] * xyz[0] + row[1] * xyz[1] + row[2] * xyz[2]).max(0.0));
    let [wr, wg, wb] = LUMA_WEIGHTS.map(f64::from);
    // Renormalisation de précaution avec les poids du shader (les coefficients exacts de Y diffèrent de 1e-4).
    let y_rgb = wr * rgb[0] + wg * rgb[1] + wb * rgb[2];
    rgb.map(|c| c / y_rgb)
}

/// Couleur stockée dans l'instance (`unorm8x4`, alpha = 255) : `rgb / max(rgb)` du corps noir à `temperature_k`. Une
/// température absente ou non finie donne du blanc D65 (R = G = B, `catalogue-etoiles.md` § 6.2).
pub fn star_rgb8(temperature_k: Option<f32>) -> [u8; 4] {
    let Some(t) = temperature_k.filter(|t| t.is_finite() && *t > 0.0) else {
        return [255, 255, 255, 255];
    };
    let rgb = blackbody_srgb_linear(f64::from(t));
    let max = rgb[0].max(rgb[1]).max(rgb[2]);
    let q = |c: f64| (c / max * 255.0).round().clamp(0.0, 255.0) as u8;
    [q(rgb[0]), q(rgb[1]), q(rgb[2]), 255]
}

/// Couleur telle que le shader l'utilise : triplet `unorm8` dé-quantifié puis renormalisé à Y = 1.
pub fn shader_colour(rgb8: [u8; 4]) -> [f32; 3] {
    let c = [0, 1, 2].map(|i| f32::from(rgb8[i]) / 255.0);
    let y = LUMA_WEIGHTS[0] * c[0] + LUMA_WEIGHTS[1] * c[1] + LUMA_WEIGHTS[2] * c[2];
    if y <= 0.0 {
        return [1.0; 3];
    }
    c.map(|v| v / y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn planck_locus_bounds() {
        // Bords du domaine : 25 000 K donne (0,2525 ; 0,2522) (§ 6.3) ; au-delà, la valeur du bord.
        let hot = planck_locus_xy(LOCUS_MAX_K);
        assert!(
            (hot[0] - 0.2525).abs() < 5e-4 && (hot[1] - 0.2522).abs() < 5e-4,
            "{hot:?}"
        );
        assert_eq!(planck_locus_xy(1.0e5), hot);
        assert_eq!(planck_locus_xy(f64::INFINITY), hot);
        let cold = planck_locus_xy(LOCUS_MIN_K);
        assert_eq!(planck_locus_xy(500.0), cold);
        // Lieu de Planck : x décroît avec T de 1 667 à 25 000 K, y reste dans le domaine physique.
        let mut last = f64::INFINITY;
        for t in (1_667..=25_000).step_by(100) {
            let [x, y] = planck_locus_xy(f64::from(t));
            assert!(x < last, "x non décroissant à {t} K");
            assert!(
                (0.2..0.7).contains(&x) && (0.2..0.7).contains(&y),
                "{t} K : ({x}, {y})"
            );
            last = x;
        }
        // Continuité aux raccords de l'approximation par morceaux (4 000 K ; 2 222 K).
        for t in [2_222.0, 4_000.0] {
            let (a, b) = (planck_locus_xy(t - 1e-6), planck_locus_xy(t + 1e-6));
            assert!(
                (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3,
                "raccord à {t} K"
            );
        }
    }

    #[test]
    fn blackbody_5772_k_is_the_sun_tint() {
        // § 6.3, mesure : [1,113 ; 0,975 ; 0,913] à 5 772 K, luminance 1.
        let rgb = blackbody_srgb_linear(SUN_TEMPERATURE_K);
        for (c, expected) in rgb.iter().zip([1.113, 0.975, 0.913]) {
            assert!((c - expected).abs() < 0.01, "{rgb:?}");
        }
        let y = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
        assert!((y - 1.0).abs() < 2e-4, "Y = {y}");
        // Le Soleil est plus chaud en rouge qu'en bleu, une étoile à 25 000 K l'inverse.
        let blue = blackbody_srgb_linear(25_000.0);
        assert!(rgb[0] > rgb[2] && blue[2] > blue[0]);
        // Aucune composante négative sur toute la table de températures (2 380 à 44 900 K) et au bord bas du lieu.
        for t in [1_667.0, 2_000.0, 2_380.0, 3_500.0, 44_900.0] {
            assert!(blackbody_srgb_linear(t).iter().all(|c| *c >= 0.0), "{t} K");
        }
    }

    #[test]
    fn star_colour_keeps_luminance() {
        // CA-62 d : la couleur ne change pas le flux. |Y - 1| <= 1e-3 sur la couleur telle que le shader l'utilise (après
        // quantification), de 1 667 à 25 000 K, pour le blanc neutre (sans couleur) et pour une température non finie.
        let [wr, wg, wb] = LUMA_WEIGHTS;
        let luminance = |c: [f32; 3]| wr * c[0] + wg * c[1] + wb * c[2];
        let mut cases: Vec<Option<f32>> = (1_667..=25_000)
            .step_by(37)
            .map(|t| Some(t as f32))
            .collect();
        cases.extend([
            None,
            Some(f32::NAN),
            Some(f32::INFINITY),
            Some(-5.0),
            Some(0.0),
            Some(44_900.0),
        ]);
        for case in cases {
            let rgb8 = star_rgb8(case);
            assert_eq!(rgb8[3], 255);
            let y = luminance(shader_colour(rgb8));
            assert!((y - 1.0).abs() <= 1e-3, "{case:?} : Y = {y}");
        }
        // Blanc neutre : R = G = B.
        for case in [None, Some(f32::NAN)] {
            let c = star_rgb8(case);
            assert!(c[0] == c[1] && c[1] == c[2] && c[0] == 255, "{c:?}");
        }
        // La quantification garde la chromaticité : rapports R/G et B/G à 1,5 % près du corps noir exact.
        for t in [3_500.0, 5_000.0, 5_772.0, 7_500.0, 10_000.0, 25_000.0] {
            let exact = blackbody_srgb_linear(t);
            let got = shader_colour(star_rgb8(Some(t as f32)));
            for i in [0, 2] {
                let (e, g) = (exact[i] / exact[1], f64::from(got[i] / got[1]));
                assert!(
                    (g / e - 1.0).abs() < 0.015,
                    "{t} K, canal {i} : {g} contre {e}"
                );
            }
        }
        // Une température absente ne se confond pas avec le Soleil.
        assert_ne!(star_rgb8(None), star_rgb8(Some(5_772.0)));
    }
}
