//! Caméra : pose en coordonnées hiérarchiques, `view` en rotation pure, projection reverse-Z à plan lointain infini
//! (F3, F4). La translation n'entre jamais dans `view` : les objets sont envoyés relatifs à la caméra.

use glam::{DVec3, Mat4, Vec4};
use pandora_coords::UniversePos;
use pandora_render::pass::CameraInput;

/// Champ vertical par défaut (rad), 60°.
pub const DEFAULT_FOV_Y_RAD: f32 = std::f32::consts::FRAC_PI_3;
/// Plan proche par défaut (m) ; le cahier des charges impose <= 0,05 m.
pub const DEFAULT_NEAR_M: f32 = 0.05;

#[derive(Debug, Clone, Copy)]
pub struct Camera {
    pub position: UniversePos,
    /// Direction de visée (vecteur unitaire, repère monde).
    pub forward: DVec3,
    /// Direction « haut » de référence (non nécessairement orthogonale à `forward`).
    pub up: DVec3,
    pub fov_y_rad: f32,
    pub near_m: f32,
    /// Largeur / hauteur de l'image.
    pub aspect: f32,
}

/// Haut de référence valide : `preferred` sauf s'il est (presque) parallèle à `forward`.
pub fn safe_up(forward: DVec3, preferred: DVec3) -> DVec3 {
    if forward.normalize().cross(preferred.normalize()).length() < 1.0e-6 {
        if forward.x.abs() < 0.9 {
            DVec3::X
        } else {
            DVec3::Y
        }
    } else {
        preferred
    }
}

impl Camera {
    pub fn new(position: UniversePos, forward: DVec3, up: DVec3, aspect: f32) -> Self {
        let forward = forward.normalize();
        Self {
            position,
            forward,
            up: safe_up(forward, up),
            fov_y_rad: DEFAULT_FOV_Y_RAD,
            near_m: DEFAULT_NEAR_M,
            aspect,
        }
    }

    /// Matrice de vue (rotation seule, œil à l'origine).
    pub fn view(&self) -> Mat4 {
        let forward = self.forward.normalize();
        let right = forward.cross(self.up).normalize();
        let up = right.cross(forward);
        let (r, u, f) = (right.as_vec3(), up.as_vec3(), forward.as_vec3());
        Mat4::from_cols(
            Vec4::new(r.x, u.x, -f.x, 0.0),
            Vec4::new(r.y, u.y, -f.y, 0.0),
            Vec4::new(r.z, u.z, -f.z, 0.0),
            Vec4::W,
        )
    }

    /// Projection reverse-Z, plan lointain infini, profondeur [0 ; 1] (proche = 1, infini = 0).
    pub fn projection(&self) -> Mat4 {
        let f = 1.0 / (self.fov_y_rad * 0.5).tan();
        Mat4::from_cols(
            Vec4::new(f / self.aspect, 0.0, 0.0, 0.0),
            Vec4::new(0.0, f, 0.0, 0.0),
            Vec4::new(0.0, 0.0, 0.0, -1.0),
            Vec4::new(0.0, 0.0, self.near_m, 0.0),
        )
    }

    pub fn input(&self) -> CameraInput {
        CameraInput::new(
            self.position,
            self.view(),
            self.projection(),
            self.forward.as_vec3(),
            self.fov_y_rad,
            self.near_m,
        )
    }
}

/// Pose « regarde vers `target` depuis `position`, haut de référence `up` ».
pub fn look_at(position: UniversePos, target: UniversePos, up: DVec3, aspect: f32) -> Camera {
    Camera::new(position, UniversePos::sub(target, position), up, aspect)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_is_declared() {}

    #[test]
    fn near_plane_respects_the_spec() {
        const { assert!(DEFAULT_NEAR_M <= 0.05) };
    }

    #[test]
    fn reverse_z_maps_near_to_one_and_infinity_to_zero() {
        let camera = Camera::new(UniversePos::ORIGIN, DVec3::NEG_Z, DVec3::Y, 16.0 / 9.0);
        let p = camera.input().view_proj;
        let ndc_z = |z: f32| {
            let clip = p * Vec4::new(0.0, 0.0, -z, 1.0);
            clip.z / clip.w
        };
        assert!((ndc_z(DEFAULT_NEAR_M) - 1.0).abs() < 1.0e-5);
        assert!(ndc_z(1.0e30) >= 0.0 && ndc_z(1.0e30) < 1.0e-20);
        assert!(ndc_z(10.0) > ndc_z(100.0));
    }

    #[test]
    fn safe_up_avoids_degenerate_bases() {
        assert_ne!(safe_up(DVec3::Y, DVec3::Y), DVec3::Y);
        assert_eq!(safe_up(DVec3::X, DVec3::Y), DVec3::Y);
    }
}
