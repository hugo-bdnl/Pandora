//! Empreinte écran d'une sphère : rectangle de pixels qui contient tous les pixels dont le CENTRE est dans la
//! silhouette. Sert à découper le rendu par corps (quadrilatère ajusté et rectangle de ciseau) et à ne rien
//! enregistrer pour un corps qui ne couvre aucun centre de pixel (hors champ, ou plus petit qu'un pixel).
//!
//! Calcul en f64 dans le repère vue (caméra à l'origine, regard vers -Z) : les distances atteignent 10²⁶ m, leurs
//! carrés (10⁵²) dépassent la plage du f32. Les bornes sont exactes par axe : les plans tangents à la sphère et
//! contenant l'axe Y (resp. X) donnent les pentes extrêmes en x / z (resp. y / z) par la formule fermée de la
//! tangente à un cercle, sans fonction trigonométrique.

use glam::DVec3;

/// Tolérance sur la position des centres de pixel (pixels) : garde un corps dont la silhouette effleure un centre,
/// à l'erreur d'arrondi près ; le shader fait le test exact.
const CENTER_EPS_PX: f64 = 1.0e-3;

/// Rectangle de pixels (origine en haut à gauche).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl PixelRect {
    /// Coin min et max en coordonnées normalisées de l'appareil (y vers le haut), alignés sur les pixels.
    pub fn ndc(self, size_px: [u32; 2]) -> [f32; 4] {
        let to_ndc_x = |px: u32| (f64::from(px) / f64::from(size_px[0]) * 2.0 - 1.0) as f32;
        let to_ndc_y = |px: u32| (1.0 - f64::from(px) / f64::from(size_px[1]) * 2.0) as f32;
        [
            to_ndc_x(self.x),
            to_ndc_y(self.y + self.height),
            to_ndc_x(self.x + self.width),
            to_ndc_y(self.y),
        ]
    }

    pub fn area(self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }
}

/// Bornes en pente (x / profondeur) de la silhouette sur un axe, divisées par `tan_half` : coordonnée NDC.
/// `lateral` : coordonnée du centre sur l'axe ; `depth` : distance du centre le long de l'axe de vue.
/// Si la sphère coupe le plan de la caméra (`depth <= radius`), l'étendue n'est pas bornée : [-1 ; 1] (conservateur).
fn axis_bounds_ndc(lateral: f64, depth: f64, radius: f64, tan_half: f64) -> [f64; 2] {
    if depth <= radius {
        return [-1.0, 1.0];
    }
    let discriminant = (lateral * lateral + depth * depth - radius * radius).sqrt();
    let denominator = depth * depth - radius * radius;
    let low = (lateral * depth - radius * discriminant) / denominator;
    let high = (lateral * depth + radius * discriminant) / denominator;
    [low / tan_half, high / tan_half]
}

/// Intervalle de pixels `[first ; last]` dont le centre est dans `[low ; high]` (NDC), pour `count` pixels, avec
/// `to_pixel` qui convertit une coordonnée NDC en coordonnée de pixel (continue).
fn centers_inside(low_px: f64, high_px: f64, count: u32) -> Option<(u32, u32)> {
    let first = (low_px - 0.5 - CENTER_EPS_PX).ceil().max(0.0);
    let last = (high_px - 0.5 + CENTER_EPS_PX)
        .floor()
        .min(f64::from(count) - 1.0);
    (first <= last).then_some((first as u32, last as u32))
}

/// Empreinte de la sphère de centre `center_view_m` (repère vue, m) et de rayon `radius_m` pour une image de
/// `size_px`, `tan_half` = `[tan(fov_x / 2), tan(fov_y / 2)]`. `None` : aucun centre de pixel n'est dans la
/// silhouette (le corps est derrière la caméra, hors champ, ou plus petit qu'un pixel).
pub fn sphere_footprint(
    center_view_m: DVec3,
    radius_m: f64,
    tan_half: [f64; 2],
    size_px: [u32; 2],
) -> Option<PixelRect> {
    let depth = -center_view_m.z;
    let full = PixelRect {
        x: 0,
        y: 0,
        width: size_px[0],
        height: size_px[1],
    };
    if center_view_m.length_squared() <= radius_m * radius_m {
        return Some(full); // caméra dans la sphère : tout l'écran est candidat
    }
    if depth + radius_m <= 0.0 {
        return None; // entièrement derrière la caméra
    }
    let [x_low, x_high] = axis_bounds_ndc(center_view_m.x, depth, radius_m, tan_half[0]);
    let [y_low, y_high] = axis_bounds_ndc(center_view_m.y, depth, radius_m, tan_half[1]);
    let (width, height) = (f64::from(size_px[0]), f64::from(size_px[1]));
    // Pixel x = (ndc + 1) / 2 * largeur ; pixel y = (1 - ndc) / 2 * hauteur (y vers le bas).
    let (x0, x1) = centers_inside(
        (x_low + 1.0) * 0.5 * width,
        (x_high + 1.0) * 0.5 * width,
        size_px[0],
    )?;
    let (y0, y1) = centers_inside(
        (1.0 - y_high) * 0.5 * height,
        (1.0 - y_low) * 0.5 * height,
        size_px[1],
    )?;
    Some(PixelRect {
        x: x0,
        y: y0,
        width: x1 - x0 + 1,
        height: y1 - y0 + 1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [u32; 2] = [1920, 1080];
    /// Champ vertical de 60°, rapport 16/9.
    fn tan_half() -> [f64; 2] {
        let ty = (30.0_f64).to_radians().tan();
        [ty * 16.0 / 9.0, ty]
    }

    /// Référence par force brute : pixels dont le centre est dans la sphère (intersection rayon / sphère).
    fn brute_force_bounds(center: DVec3, radius: f64) -> Option<(u32, u32, u32, u32)> {
        let t = tan_half();
        let mut bounds: Option<(u32, u32, u32, u32)> = None;
        for py in 0..SIZE[1] {
            for px in 0..SIZE[0] {
                let ndc_x = (f64::from(px) + 0.5) / f64::from(SIZE[0]) * 2.0 - 1.0;
                let ndc_y = 1.0 - (f64::from(py) + 0.5) / f64::from(SIZE[1]) * 2.0;
                let ray = DVec3::new(ndc_x * t[0], ndc_y * t[1], -1.0).normalize();
                let along = center.dot(ray);
                let perp2 = (center - along * ray).length_squared();
                if along > 0.0 && perp2 <= radius * radius {
                    bounds = Some(match bounds {
                        None => (px, py, px, py),
                        Some((a, b, c, d)) => (a.min(px), b.min(py), c.max(px), d.max(py)),
                    });
                }
            }
        }
        bounds
    }

    fn rect_bounds(r: PixelRect) -> (u32, u32, u32, u32) {
        (r.x, r.y, r.x + r.width - 1, r.y + r.height - 1)
    }

    #[test]
    fn the_footprint_contains_every_covered_pixel_and_is_tight_on_a_grid_of_poses() {
        // Positions et rayons variés : centré, décalé, sur un bord, grand, petit.
        let cases = [
            (DVec3::new(0.0, 0.0, -100.0), 10.0),
            (DVec3::new(30.0, -12.0, -100.0), 10.0),
            (DVec3::new(-70.0, 40.0, -120.0), 25.0),
            (DVec3::new(1.0e4, 0.0, -1.0e5), 3.0e3),
            (DVec3::new(0.0, 0.0, -1.64e7), 6.371e6),
            (DVec3::new(2.0e6, -1.0e6, -1.0e7), 1.7e6),
            (DVec3::new(0.0, 0.0, -2.0), 1.0),
        ];
        for (center, radius) in cases {
            let rect = sphere_footprint(center, radius, tan_half(), SIZE);
            let brute = brute_force_bounds(center, radius);
            match (rect, brute) {
                (Some(r), Some((x0, y0, x1, y1))) => {
                    let (rx0, ry0, rx1, ry1) = rect_bounds(r);
                    assert!(
                        rx0 <= x0 && ry0 <= y0 && rx1 >= x1 && ry1 >= y1,
                        "{center:?} r={radius} : {r:?} ne contient pas {brute:?}"
                    );
                    // Ajustement : au plus 1 pixel de marge par côté (formule exacte, arrondi des pixels).
                    assert!(
                        x0 - rx0 <= 1 && y0 - ry0 <= 1 && rx1 - x1 <= 1 && ry1 - y1 <= 1,
                        "{center:?} r={radius} : {r:?} trop large pour {brute:?}"
                    );
                }
                (None, None) => {}
                other => panic!("{center:?} r={radius} : {other:?}"),
            }
        }
    }

    #[test]
    fn bodies_behind_outside_or_smaller_than_a_pixel_have_no_footprint() {
        let behind = sphere_footprint(DVec3::new(0.0, 0.0, 50.0), 10.0, tan_half(), SIZE);
        assert_eq!(behind, None);
        let outside = sphere_footprint(DVec3::new(1.0e3, 0.0, -100.0), 10.0, tan_half(), SIZE);
        assert_eq!(outside, None);
        // Soleil à 1,5e11 m, 7e8 m de rayon : 0,53° de diamètre (9 px) ; à 1e14 m : 6e-3 px, centré sur un coin
        // de pixel (l'axe de visée passe entre quatre centres), donc sans centre à l'intérieur.
        let tiny = sphere_footprint(DVec3::new(0.0, 0.0, -1.0e14), 7.0e8, tan_half(), SIZE);
        assert_eq!(tiny, None);
        let sun = sphere_footprint(DVec3::new(0.0, 0.0, -1.5e11), 7.0e8, tan_half(), SIZE)
            .expect("le Soleil couvre des pixels");
        assert!((7..=12).contains(&sun.width), "{sun:?}");
    }

    #[test]
    fn extreme_distances_do_not_overflow() {
        // 10²⁶ m : le carré (10⁵²) dépasse le f32, pas le f64.
        let far = sphere_footprint(DVec3::new(1.0e24, 0.0, -1.0e26), 6.4e6, tan_half(), SIZE);
        assert_eq!(far, None);
        let huge = sphere_footprint(DVec3::new(0.0, 0.0, -1.0e26), 1.0e25, tan_half(), SIZE);
        assert!(huge.is_some_and(|r| r.area() > 1_000));
    }

    #[test]
    fn a_camera_inside_the_sphere_or_a_sphere_crossing_the_camera_plane_is_conservative() {
        let inside = sphere_footprint(DVec3::new(0.0, 0.0, -1.0), 6.0e6, tan_half(), SIZE);
        assert_eq!(inside.map(PixelRect::area), Some(1920 * 1080));
        // Sphère qui coupe le plan de la caméra : étendue non bornée, donc tout l'écran (conservateur).
        let crossing = sphere_footprint(DVec3::new(50.0, 0.0, -5.0), 10.0, tan_half(), SIZE)
            .expect("couvre des pixels");
        assert_eq!(crossing.x + crossing.width, 1920);
    }

    #[test]
    fn ndc_corners_are_pixel_aligned() {
        let r = PixelRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        assert_eq!(r.ndc(SIZE), [-1.0, -1.0, 1.0, 1.0]);
        let r = PixelRect {
            x: 960,
            y: 540,
            width: 960,
            height: 540,
        };
        assert_eq!(r.ndc(SIZE), [0.0, -1.0, 1.0, 0.0]);
    }
}
