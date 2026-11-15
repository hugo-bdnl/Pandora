//! Géométrie d'un contact : vitesse relative, normale, angle à l'horizontale et paramètre d'impact
//! (impacts.md § Paramètres d'entrée). Fonctions pures, sans table de hachage ni horloge.

use pandora_model::StateVector;
use pandora_sim::det_math;

/// Géométrie de l'impact, évaluée à l'instant de contact `t_c`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImpactGeometry {
    /// `v_p - v_t`, m/s.
    pub relative_velocity_m_per_s: [f64; 3],
    /// `V_i = |v_rel|`, m/s (inclut l'accélération gravitationnelle d'approche, déjà dans la trajectoire).
    pub speed_m_per_s: f64,
    /// `n = (r_p - r_t) / |r_p - r_t|`.
    pub normal: [f64; 3],
    /// `theta_C` de Collins : `sin theta_C = |v_rel_hat . n|` (90 degrés = vertical), rad.
    pub angle_from_horizontal_rad: f64,
    /// `b` de L&S : `|v_rel_hat x n|` = `cos theta_C` (0 = frontal).
    pub impact_parameter: f64,
}

fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn scaled(v: [f64; 3], factor: f64) -> [f64; 3] {
    [v[0] * factor, v[1] * factor, v[2] * factor]
}

/// Géométrie du contact de `projectile` sur `target` ; `None` si les positions sont confondues ou la vitesse relative
/// est nulle (normale ou angle indéfinis).
///
/// Échanger les deux corps change le signe de `v_rel` et de `n` ensemble : vitesse, angle et paramètre d'impact sont
/// inchangés au bit près (négations exactes).
pub fn impact_geometry(target: &StateVector, projectile: &StateVector) -> Option<ImpactGeometry> {
    let mut separation = [0.0; 3];
    let mut velocity = [0.0; 3];
    for k in 0..3 {
        separation[k] = projectile.position_m[k] - target.position_m[k];
        velocity[k] = projectile.velocity_m_per_s[k] - target.velocity_m_per_s[k];
    }
    let distance = norm(separation);
    let speed = norm(velocity);
    if !(distance > 0.0 && speed > 0.0) {
        return None;
    }
    let normal = scaled(separation, 1.0 / distance);
    let direction = scaled(velocity, 1.0 / speed);
    let along = dot(direction, normal).abs();
    let across = norm(cross(direction, normal));
    Some(ImpactGeometry {
        relative_velocity_m_per_s: velocity,
        speed_m_per_s: speed,
        normal,
        // atan2(sin, cos) reste précis près de 0 et de 90 degrés, contrairement à asin / acos.
        angle_from_horizontal_rad: det_math::atan2(along, across),
        impact_parameter: across,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(p: [f64; 3], v: [f64; 3]) -> StateVector {
        StateVector {
            position_m: p,
            velocity_m_per_s: v,
        }
    }

    #[test]
    fn vertical_impact_is_ninety_degrees_and_frontal() {
        let g = impact_geometry(
            &state([0.0; 3], [0.0; 3]),
            &state([2.0, 0.0, 0.0], [-3.0, 0.0, 0.0]),
        )
        .unwrap();
        assert_eq!(g.speed_m_per_s, 3.0);
        assert!((g.angle_from_horizontal_rad - std::f64::consts::FRAC_PI_2).abs() < 1e-15);
        assert_eq!(g.impact_parameter, 0.0);
    }

    #[test]
    fn tangential_graze_is_zero_degrees_and_b_one() {
        let g = impact_geometry(
            &state([0.0; 3], [0.0; 3]),
            &state([2.0, 0.0, 0.0], [0.0, 5.0, 0.0]),
        )
        .unwrap();
        assert_eq!(g.angle_from_horizontal_rad, 0.0);
        assert_eq!(g.impact_parameter, 1.0);
    }

    #[test]
    fn degenerate_inputs_have_no_geometry() {
        let s = state([1.0; 3], [1.0; 3]);
        assert!(impact_geometry(&s, &s).is_none());
        let at_rest = state([2.0; 3], [1.0; 3]);
        assert!(impact_geometry(&s, &at_rest).is_none());
    }

    #[test]
    fn swapping_the_bodies_keeps_speed_angle_and_b_to_the_bit() {
        let a = state([0.1, 0.2, 0.3], [1.0, -2.0, 0.5]);
        let b = state([1.1, -0.4, 0.9], [-3.0, 0.25, 4.0]);
        let (ab, ba) = (
            impact_geometry(&a, &b).unwrap(),
            impact_geometry(&b, &a).unwrap(),
        );
        assert_eq!(ab.speed_m_per_s.to_bits(), ba.speed_m_per_s.to_bits());
        assert_eq!(
            ab.angle_from_horizontal_rad.to_bits(),
            ba.angle_from_horizontal_rad.to_bits()
        );
        assert_eq!(ab.impact_parameter.to_bits(), ba.impact_parameter.to_bits());
    }
}
