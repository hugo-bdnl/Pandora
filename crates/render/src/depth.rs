//! Reverse-Z, plan lointain infini, D32 flottant, plan proche <= 0,05 m (ADR-0010 règle 3, ENF-21), porté du
//! prototype. La matrice de vue est une rotation pure : la translation n'y entre jamais, les objets sont envoyés
//! relatifs à la caméra (`UniversePos::to_camera_relative_f32`).

use glam::{DQuat, Mat4, Vec4};

pub use crate::device::DEPTH_FORMAT;

/// Valeur d'effacement de la profondeur (plan lointain, reverse-Z).
pub const CLEAR_DEPTH: f32 = 0.0;
/// Comparaison de profondeur des pipelines (reverse-Z : le plus grand est le plus proche).
pub const DEPTH_COMPARE: wgpu::CompareFunction = wgpu::CompareFunction::Greater;
/// Plan proche maximal admis (m).
pub const MAX_NEAR_M: f32 = 0.05;
/// Plan proche utilisé par le rendu (m).
pub const NEAR_M: f32 = MAX_NEAR_M;

/// Matrice de vue (rotation seule, œil à l'origine) d'une caméra d'orientation `orientation` (repère caméra vers
/// repère monde, la caméra regarde vers -Z).
pub fn view_matrix(orientation: DQuat) -> Mat4 {
    Mat4::from_quat(orientation.inverse().as_quat())
}

/// Projection reverse-Z, plan lointain infini, profondeur [0 ; 1] (proche = 1, infini = 0).
pub fn projection_reverse_z(fov_y_rad: f32, aspect: f32, near_m: f32) -> Mat4 {
    let f = 1.0 / (fov_y_rad * 0.5).tan();
    Mat4::from_cols(
        Vec4::new(f / aspect, 0.0, 0.0, 0.0),
        Vec4::new(0.0, f, 0.0, 0.0),
        Vec4::new(0.0, 0.0, 0.0, -1.0),
        Vec4::new(0.0, 0.0, near_m, 0.0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{DVec3, Vec3};

    #[test]
    fn reverse_z_conventions() {
        assert_eq!(CLEAR_DEPTH, 0.0);
        assert_eq!(DEPTH_COMPARE, wgpu::CompareFunction::Greater);
        const { assert!(NEAR_M <= MAX_NEAR_M) };
    }

    #[test]
    fn reverse_z_maps_near_to_one_and_infinity_to_zero() {
        let p = projection_reverse_z(std::f32::consts::FRAC_PI_3, 16.0 / 9.0, NEAR_M);
        let ndc_z = |z: f32| {
            let clip = p * Vec4::new(0.0, 0.0, -z, 1.0);
            clip.z / clip.w
        };
        assert!((ndc_z(NEAR_M) - 1.0).abs() < 1.0e-5);
        assert!((0.0..1.0e-20).contains(&ndc_z(1.0e30)));
        assert!(ndc_z(10.0) > ndc_z(100.0));
    }

    #[test]
    fn view_matrix_sends_the_forward_direction_to_minus_z() {
        let q = DQuat::from_rotation_y(0.7) * DQuat::from_rotation_x(-0.3);
        let forward = (q * DVec3::NEG_Z).as_vec3();
        let in_view = view_matrix(q).transform_vector3(forward);
        assert!((in_view - Vec3::NEG_Z).length() < 1.0e-6);
    }
}
