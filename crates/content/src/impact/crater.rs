//! Cratère (EF-27), lot P6 : Collins, Melosh & Marcus 2005, Meteoritics & Planetary Science 40(6):817-840,
//! doi:10.1111/j.1945-5100.2005.tb00157.x (impacts.md § Cratère ; équations 21, 22, 25, 27, 46). Estimation affichée,
//! sans effet sur la dynamique.

use pandora_sim::det_math;

/// Constante de l'éq. 21 de Collins et al. 2005 (cible rocheuse solide), sans dimension.
const TRANSIENT_COEFFICIENT: f64 = 1.161;
/// Exposant de `L` dans l'éq. 21.
const EXPONENT_LENGTH: f64 = 0.78;
/// Exposant de `V_i` dans l'éq. 21.
const EXPONENT_SPEED: f64 = 0.44;
/// Exposant (négatif) de `g` dans l'éq. 21.
const EXPONENT_GRAVITY: f64 = -0.22;
/// Facteur du cratère final simple, `D_fr = 1,25 D_tc` (éq. 22).
const SIMPLE_FINAL_FACTOR: f64 = 1.25;
/// Cratère final complexe, `D_fr = 1,17 D_tc^1,13 / D_c^0,13` avec D en km (éq. 27, McKinnon & Schenk 1985).
const COMPLEX_COEFFICIENT: f64 = 1.17;
const COMPLEX_EXPONENT_DTC: f64 = 1.13;
const COMPLEX_EXPONENT_DC: f64 = 0.13;
/// Diamètre de transition simple/complexe sur Terre, m : 3,2 km (Collins et al. 2005, p. 824).
pub const TRANSITION_DIAMETER_EARTH_M: f64 = 3200.0;
/// Gravité de surface de la Terre, m/s² : 9,82 (dérivée, constantes.md § Rayons ; ancrage de l'échelle en 1/g de
/// Pike 1980, extrapolation de l'astrophysicist, impacts.md § Cratère).
pub const EARTH_SURFACE_GRAVITY_M_PER_S2: f64 = 9.82;

const SQRT_2: f64 = std::f64::consts::SQRT_2;
const PI: f64 = std::f64::consts::PI;

/// Entrées de la loi de cratère.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CraterInput {
    pub projectile_density_kg_m3: f64,
    pub target_density_kg_m3: f64,
    /// `L = 2 R_p`, m.
    pub projectile_diameter_m: f64,
    pub speed_m_per_s: f64,
    /// `g_t = μ_t / R_t²`, m/s².
    pub surface_gravity_m_per_s2: f64,
    /// `θ_C`, angle à l'horizontale, rad.
    pub angle_from_horizontal_rad: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CraterKind {
    Simple,
    Complex,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crater {
    pub transient_diameter_m: f64,
    pub transient_depth_m: f64,
    pub transient_volume_m3: f64,
    pub transition_diameter_m: f64,
    pub final_diameter_m: f64,
    pub kind: CraterKind,
}

/// Raison pour laquelle le cratère est « sans objet » (impacts.md § Cratère, domaine de validité).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CraterNotApplicable {
    /// Cible sans surface solide (Soleil, planètes géantes).
    NoSolidSurface,
    /// `γ > 10⁻³` (impact géant, régime L&S seul).
    GiantImpact,
    /// Régime L&S autre que fusion parfaite ou accrétion partielle.
    Regime,
    /// `D_fr > R_t`.
    LargerThanTarget,
    /// Masse d'impact inconnue (D62, A5).
    UnknownMass,
    /// Rayon d'un des deux corps inconnu (non fini ou non positif).
    UnknownRadius,
}

/// Diamètre de transition simple/complexe, m : `3,2 km × g_Terre / g` (échelle en 1/g).
pub fn transition_diameter_m(surface_gravity_m_per_s2: f64) -> f64 {
    TRANSITION_DIAMETER_EARTH_M * (EARTH_SURFACE_GRAVITY_M_PER_S2 / surface_gravity_m_per_s2)
}

/// Cratère transitoire puis final (éq. 21, 22, 25, 27, 46 de Collins et al. 2005).
pub fn crater(input: &CraterInput) -> Crater {
    let density_ratio = det_math::cbrt(input.projectile_density_kg_m3 / input.target_density_kg_m3);
    let transient = TRANSIENT_COEFFICIENT
        * density_ratio
        * det_math::pow(input.projectile_diameter_m, EXPONENT_LENGTH)
        * det_math::pow(input.speed_m_per_s, EXPONENT_SPEED)
        * det_math::pow(input.surface_gravity_m_per_s2, EXPONENT_GRAVITY)
        * det_math::cbrt(det_math::sin(input.angle_from_horizontal_rad));
    let transition = transition_diameter_m(input.surface_gravity_m_per_s2);
    let (final_diameter, kind) = if SIMPLE_FINAL_FACTOR * transient <= transition {
        (SIMPLE_FINAL_FACTOR * transient, CraterKind::Simple)
    } else {
        let km = 1.0e3;
        let d = COMPLEX_COEFFICIENT * det_math::pow(transient / km, COMPLEX_EXPONENT_DTC)
            / det_math::pow(transition / km, COMPLEX_EXPONENT_DC);
        (d * km, CraterKind::Complex)
    };
    Crater {
        transient_diameter_m: transient,
        transient_depth_m: transient / (2.0 * SQRT_2),
        transient_volume_m3: PI * transient * transient * transient / (16.0 * SQRT_2),
        transition_diameter_m: transition,
        final_diameter_m: final_diameter,
        kind,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_and_volume_follow_the_transient_diameter() {
        let c = crater(&CraterInput {
            projectile_density_kg_m3: 3000.0,
            target_density_kg_m3: 3000.0,
            projectile_diameter_m: 100.0,
            speed_m_per_s: 15_000.0,
            surface_gravity_m_per_s2: 9.82,
            angle_from_horizontal_rad: std::f64::consts::FRAC_PI_2,
        });
        assert!((c.transient_depth_m * 2.0 * SQRT_2 / c.transient_diameter_m - 1.0).abs() < 1e-15);
        assert_eq!(c.transition_diameter_m, 3200.0);
        assert_eq!(c.kind, CraterKind::Simple);
    }
}
