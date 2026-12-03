//! Forme aplatie des corps au rendu (lot 2b d'E1.2, D104, EF-04 (4), `TOL-78` (c)).
//!
//! Un corps aplati est dessiné comme l'ellipsoïde de révolution d'axe le pôle IAU (`BodyDraw::orientation` tourne +Y, le pôle
//! nord, vers le repère monde) et de demi-axes équatorial `a` et polaire `c`. Les rayons sont ceux de `pck00011`
//! (`docs/physics/constantes.md`, « Formes et rayons », colonne équatorial / polaire), les MÊMES que ceux de la détection de
//! contact de la simulation (`pandora_sim::Ellipsoid`) : le rendu ne les calcule pas, il les lit dans cette table.
//!
//! Lot 2b : Saturne seule. Les autres planètes aplaties (Terre, Mars, Jupiter, Uranus, Neptune) viennent au lot 2c.
//!
//! `BodyDraw::radius_m` d'un corps aplati est le rayon de la simulation (58 232 km pour Saturne, `data/bodies/bodies.json`). Comme la
//! forme de collision du lot 1f (`crates/world/src/region/nbody_aim.rs`, facteur `k = radius_m / planet_radius_m`), l'ellipsoïde dessiné
//! est celui de pck00011 mis à l'échelle de `k` : `a k` et `c k`. À `radius_m` = rayon de référence, `k = 1` et les demi-axes sont
//! exactement 60 268 et 54 364 km ; en mode agrandi (EF-12) `radius_m` est le rayon affiché et `k` le facteur d'agrandissement.

/// Ellipsoïde de révolution (m).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spheroid {
    pub equatorial_m: f64,
    pub polar_m: f64,
    /// Rayon de la simulation pour lequel `k = 1` (`planet_radius_m` de la forme de collision).
    pub reference_radius_m: f64,
}

impl Spheroid {
    /// Rapport `c / a` (1 : sphère).
    pub fn polar_ratio(&self) -> f64 {
        self.polar_m / self.equatorial_m
    }
}

/// Saturne : `BODY699_RADII` de `pck00011.tpc` (60 268 / 54 364 km, niveau 1 bar), constantes.md « Formes et rayons ». Le rayon de
/// référence (58 232 km, rayon volumétrique moyen) est le `radius_m` de Saturne (`horizons_id` 6) de `data/bodies/bodies.json` (source :
/// JPL SSD Planetary Physical Parameters, Archinal et al. 2018) ; `render` ne dépend pas de `data`, l'égalité est vérifiée par le test
/// d'intégration `crates/render/tests/e12_2b_saturn_shape.rs::the_saturn_reference_radius_is_the_one_of_the_data`.
pub const SATURN: Spheroid = Spheroid {
    equatorial_m: 60_268.0e3,
    polar_m: 54_364.0e3,
    reference_radius_m: 58_232.0e3,
};

/// Forme aplatie d'une clé de matériau ; `None` : sphère de rayon `BodyDraw::radius_m`.
pub fn spheroid_for(material: &str) -> Option<Spheroid> {
    (material == "saturn").then_some(SATURN)
}

impl Spheroid {
    /// Rayon équatorial dessiné pour le rayon `radius_m` du corps : `a k`, `k = radius_m / reference_radius_m` (1 exactement si égaux).
    pub fn equatorial_for_radius_m(&self, radius_m: f64) -> f64 {
        if radius_m.to_bits() == self.reference_radius_m.to_bits() {
            self.equatorial_m
        } else {
            self.equatorial_m * (radius_m / self.reference_radius_m)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saturn_is_flattened_by_the_pck_radii() {
        let s = spheroid_for("saturn").expect("Saturne aplatie");
        assert!((s.polar_ratio() - 54_364.0 / 60_268.0).abs() < 1e-15);
        assert!(spheroid_for("earth").is_none(), "autres planètes : lot 2c");
    }

    #[test]
    fn the_drawn_ellipsoid_is_the_pck_one_scaled_by_k_like_the_collision_shape() {
        assert_eq!(SATURN.equatorial_for_radius_m(58_232.0e3), 60_268.0e3);
        let k = 20.0;
        assert!(
            (SATURN.equatorial_for_radius_m(58_232.0e3 * k) / (60_268.0e3 * k) - 1.0).abs() < 1e-15
        );
    }
}
