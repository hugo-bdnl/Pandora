//! Flux d'un petit disque d'étoile (lot 2 d'E2.1, CA-184). Le disque est dessiné par le test du centre de pixel : à
//! quelques pixels, la somme des pixels couverts s'écarte du flux exact (de -40 % à +30 % à 2 px selon la position), et le
//! raccord avec la source ponctuelle de la passe `stars` sauterait. La luminance est corrigée du rapport entre le flux exact
//! et la somme que le fragment va produire, calculée ici avec les mêmes opérations.

use glam::DVec3;

use super::sphere_footprint;
use crate::photometry;

/// Diamètre apparent (px) au-delà duquel l'écart de discrétisation est négligé (moins de 1 %).
pub(super) const CORRECTED_BELOW_PX: f64 = 32.0;

/// Facteur à appliquer à la luminance d'une étoile de rayon `radius_m` centrée en `center` (repère vue) pour que la somme
/// des pixels de son disque rende `luminance moyenne x angle solide`. La somme porte sur l'empreinte ENTIÈRE, même coupée
/// par le bord de l'écran : on la prend sur une grille trois fois plus grande aux mêmes centres de pixel. 1 si aucun
/// centre de pixel n'est couvert.
pub(super) fn flux_correction(
    center: DVec3,
    radius_m: f64,
    tan_half: [f64; 2],
    size_px: [u32; 2],
) -> f64 {
    let wide_tan = [3.0 * tan_half[0], 3.0 * tan_half[1]];
    let wide_size = [3 * size_px[0], 3 * size_px[1]];
    let Some(rect) = sphere_footprint(center, radius_m, wide_tan, wide_size) else {
        return 1.0;
    };
    let pixel_tan = [
        2.0 * tan_half[0] / f64::from(size_px[0]),
        2.0 * tan_half[1] / f64::from(size_px[1]),
    ];
    let pixel_area = pixel_tan[0] * pixel_tan[1] / photometry::limb_darkening_disc_mean();
    let outside = center.length_squared() - radius_m * radius_m;
    let mut drawn = 0.0;
    for y in rect.y..rect.y + rect.height {
        let ty = wide_tan[1] - (f64::from(y) + 0.5) * pixel_tan[1];
        for x in rect.x..rect.x + rect.width {
            let tx = (f64::from(x) + 0.5) * pixel_tan[0] - wide_tan[0];
            let norm2 = 1.0 + tx * tx + ty * ty;
            let inverse = 1.0 / norm2.sqrt();
            let along = (center.x * tx + center.y * ty - center.z) * inverse;
            // `h2 = R² - |centre - along x rayon|²`, demi-corde ; `mu = -normale . rayon = h / R`.
            let h2 = along * along - outside;
            if h2 < 0.0 || along <= 0.0 {
                continue;
            }
            let mu = (h2.sqrt() / radius_m).min(1.0);
            drawn += photometry::limb_darkening(mu) * pixel_area * inverse / norm2;
        }
    }
    if drawn > 0.0 {
        photometry::disc_solid_angle(radius_m, center.length()) / drawn
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [u32; 2] = [960, 540];

    #[test]
    fn a_disc_cut_by_the_screen_keeps_the_flux_factor_of_a_whole_one() {
        let tan_y = std::f64::consts::FRAC_PI_6.tan();
        let tan_half = [tan_y * 960.0 / 540.0, tan_y];
        let d = 1.0e11;
        let px = 2.0 * tan_y / 540.0 * d;
        for (name, diameter_px, outside_px) in [
            ("entier", 14.0, -400.0),
            ("à cheval sur le bord", 14.0, 0.0),
            ("centre 6 px dehors", 30.0, 6.0),
            ("centre 14 px dehors", 30.0, 14.0),
        ] {
            let radius = 0.5 * diameter_px * px;
            let center = DVec3::new(tan_half[0] * d + outside_px * px, 0.3 * px, -d);
            assert!(
                sphere_footprint(center, radius, tan_half, SIZE).is_some(),
                "{name} : disque visible"
            );
            let factor = flux_correction(center, radius, tan_half, SIZE);
            println!("correction de flux, {name} : {factor:.4} (tolérance 1 ± 0,05)");
            assert!((factor - 1.0).abs() < 0.05, "{name} : {factor}");
        }
    }
}
