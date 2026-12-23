//! Forme aplatie des corps au rendu (lots 2b et 2c d'E1.2, D104, EF-04 (4), `TOL-78` (c)).
//!
//! Un corps aplati est dessiné comme l'ellipsoïde de révolution d'axe le pôle IAU (`BodyDraw::orientation` tourne +Y, le pôle
//! nord, vers le repère monde) et de demi-axes équatorial `a` et polaire `c`. **Le rendu ne possède aucune table de formes** :
//! la forme arrive par [`crate::frame::BodyDraw::shape`], construite par le pont de l'application depuis la simulation
//! (`pck00011`, `docs/physics/constantes.md` « Formes et rayons », colonne équatorial / polaire), les MÊMES `a` et `c` que la
//! détection de contact (`pandora_sim::Ellipsoid`, `crates/world/src/region/nbody_aim.rs`).
//!
//! `BodyDraw::radius_m` d'un corps aplati reste le rayon de la simulation (58 232 km pour Saturne, `data/bodies/bodies.json`).
//! Comme la forme de collision du lot 1f (facteur `k = radius_m / planet_radius_m`), l'ellipsoïde dessiné est celui de pck00011
//! mis à l'échelle de `k` : `a k` et `c k`. À `radius_m` = rayon de référence, `k = 1` et les demi-axes sont exactement ceux de
//! pck00011 ; après une édition du rayon (`modify-body`) `k` change et la forme suit ; en mode agrandi (EF-12) le rendu applique
//! en plus le facteur d'agrandissement. Un corps sans forme est une sphère de rayon `radius_m`.

/// Ellipsoïde de révolution dessiné pour un corps (`BodyDraw::shape`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodyShape {
    /// Demi-axe équatorial `a k` (m), à l'échelle du rayon courant de la simulation.
    pub equatorial_m: f64,
    /// Rapport `c / a`, dans `]0, 1[` : la forme est aplatie (une sphère n'a pas de forme).
    pub polar_ratio: f64,
}

impl BodyShape {
    /// Forme d'un corps de rayon courant `radius_m` depuis les demi-axes de pck00011 `equatorial_m` (`a`) et `polar_m` (`c`) et le
    /// rayon `reference_radius_m` des données pour lequel `k = 1`. Même règle que `nbody_aim.rs` : `k = radius_m /
    /// reference_radius_m`, 1 exactement à rayon inchangé (mêmes bits : aucun arrondi de plus), demi-axes `a k` et `c k`.
    ///
    /// `None` : sphère (`a = c`), ou donnée invalide (non finie, non positive, `c > a`) : la sphère de rayon `radius_m` est le
    /// repli sûr, jamais un ellipsoïde dégénéré.
    pub fn from_pck(
        equatorial_m: f64,
        polar_m: f64,
        reference_radius_m: f64,
        radius_m: f64,
    ) -> Option<Self> {
        let valid = |v: f64| v.is_finite() && v > 0.0;
        if !(valid(equatorial_m) && valid(polar_m) && valid(reference_radius_m) && valid(radius_m))
            || polar_m >= equatorial_m
        {
            return None;
        }
        let equatorial = if radius_m.to_bits() == reference_radius_m.to_bits() {
            equatorial_m
        } else {
            equatorial_m * (radius_m / reference_radius_m)
        };
        Some(Self {
            equatorial_m: equatorial,
            polar_ratio: polar_m / equatorial_m,
        })
    }

    /// Demi-axe polaire `c k` (m).
    pub fn polar_m(&self) -> f64 {
        self.equatorial_m * self.polar_ratio
    }

    /// Demi-axe équatorial AFFICHÉ (m) d'un corps de rayon de simulation `body_radius_m` dessiné au rayon `displayed_m`
    /// (`displayed_radius_m`, échelle d'affichage comprise) à `camera_distance_m` : celui de la passe `planets` et de l'atmosphère
    /// (une seule règle, pour que la coquille suive l'ellipsoïde dessiné). Agrandi (`radius_scale` > 1), la caméra reste hors de
    /// l'ellipsoïde.
    pub fn drawn_equatorial_m(
        &self,
        body_radius_m: f64,
        displayed_m: f64,
        radius_scale: f64,
        camera_distance_m: f64,
    ) -> f64 {
        let equatorial = if displayed_m.to_bits() == body_radius_m.to_bits() {
            self.equatorial_m
        } else {
            self.equatorial_m * (displayed_m / body_radius_m)
        };
        if radius_scale > 1.0 {
            equatorial.min(0.99 * camera_distance_m).max(displayed_m)
        } else {
            equatorial
        }
    }

    /// La même forme à l'échelle `factor` (mode agrandi : le rapport `c / a` ne change pas).
    pub fn scaled(&self, factor: f64) -> Self {
        Self {
            equatorial_m: self.equatorial_m * factor,
            polar_ratio: self.polar_ratio,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SATURN: (f64, f64, f64) = (60_268.0e3, 54_364.0e3, 58_232.0e3);

    #[test]
    fn the_pck_radii_are_exact_at_the_reference_radius() {
        let s = BodyShape::from_pck(SATURN.0, SATURN.1, SATURN.2, SATURN.2).expect("aplatie");
        assert_eq!(s.equatorial_m, 60_268.0e3);
        assert!((s.polar_ratio - 54_364.0 / 60_268.0).abs() < 1e-15);
        assert!((s.polar_m() / 54_364.0e3 - 1.0).abs() < 1e-15);
    }

    #[test]
    fn an_edited_radius_scales_both_axes_by_k_like_the_collision_shape() {
        let k = 20.0;
        let s = BodyShape::from_pck(SATURN.0, SATURN.1, SATURN.2, SATURN.2 * k).expect("aplatie");
        assert!((s.equatorial_m / (60_268.0e3 * k) - 1.0).abs() < 1e-15);
        assert!((s.polar_m() / (54_364.0e3 * k) - 1.0).abs() < 1e-15);
    }

    #[test]
    fn the_drawn_equatorial_radius_follows_the_scale_and_never_swallows_the_camera() {
        let s = BodyShape::from_pck(SATURN.0, SATURN.1, SATURN.2, SATURN.2).expect("aplatie");
        let r = SATURN.2;
        // Échelle réelle : demi-axe de pck00011, aucun arrondi de plus.
        assert_eq!(s.drawn_equatorial_m(r, r, 1.0, 1.0e9), SATURN.0);
        // Agrandi x20, loin : demi-axe x20.
        let d = s.drawn_equatorial_m(r, 20.0 * r, 20.0, 1.0e12);
        assert!((d / (20.0 * SATURN.0) - 1.0).abs() < 1e-15);
        // Agrandi, caméra proche : borné à 0,99 fois la distance (jamais sous le rayon affiché).
        let near = 1.5 * SATURN.0;
        let d = s.drawn_equatorial_m(r, 0.99 * near, 20.0, near);
        assert!((d - 0.99 * near).abs() < 1e-6, "{d}");
        assert!(d >= 0.99 * near);
    }

    #[test]
    fn a_sphere_or_an_invalid_shape_has_no_shape() {
        assert!(BodyShape::from_pck(6_051.8e3, 6_051.8e3, 6_051.8e3, 6_051.8e3).is_none());
        assert!(BodyShape::from_pck(1.0e6, 2.0e6, 1.0e6, 1.0e6).is_none());
        assert!(BodyShape::from_pck(f64::NAN, 1.0, 1.0, 1.0).is_none());
        assert!(BodyShape::from_pck(2.0, 1.0, 0.0, 1.0).is_none());
        assert!(BodyShape::from_pck(2.0, 1.0, 1.0, -1.0).is_none());
    }
}
