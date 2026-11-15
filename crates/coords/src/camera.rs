//! `CameraView` : type partagé par navigation (producteur) et render (consommateur), lot R0.
//!
//! Convention : `orientation` fait passer du repère caméra au repère monde (ICRF). La caméra regarde vers -Z, son
//! haut est +Y et sa droite +X (repère main droite, comme la matrice de vue de `render`).

use glam::{DMat3, DQuat, DVec3};

use crate::universe_pos::UniversePos;

/// Champ vertical par défaut (rad), 60°.
pub const DEFAULT_FOV_Y_RAD: f64 = std::f64::consts::FRAC_PI_3;

/// Vue de caméra produit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraView {
    pub position: UniversePos,
    pub orientation: DQuat,
    pub fov_y_rad: f64,
    pub exposure_bias_ev: f64,
}

/// Haut de référence valide : `preferred` sauf s'il est (presque) parallèle à `forward`.
fn safe_up(forward: DVec3, preferred: DVec3) -> DVec3 {
    if forward.cross(preferred.normalize()).length() < 1.0e-6 {
        if forward.x.abs() < 0.9 {
            DVec3::X
        } else {
            DVec3::Y
        }
    } else {
        preferred
    }
}

impl CameraView {
    /// Caméra en `position` qui regarde vers `forward` (non nul, repère monde) avec `up_hint` pour haut de
    /// référence (remplacé si parallèle à `forward`). Biais d'exposition nul.
    pub fn looking_along(
        position: UniversePos,
        forward: DVec3,
        up_hint: DVec3,
        fov_y_rad: f64,
    ) -> Self {
        let forward = forward.normalize();
        let right = forward.cross(safe_up(forward, up_hint)).normalize();
        let up = right.cross(forward);
        Self {
            position,
            orientation: DQuat::from_mat3(&DMat3::from_cols(right, up, -forward)),
            fov_y_rad,
            exposure_bias_ev: 0.0,
        }
    }

    /// Direction de visée (unitaire, repère monde).
    pub fn forward(&self) -> DVec3 {
        self.orientation * DVec3::NEG_Z
    }

    /// Haut de la caméra (unitaire, repère monde).
    pub fn up(&self) -> DVec3 {
        self.orientation * DVec3::Y
    }

    /// Droite de la caméra (unitaire, repère monde).
    pub fn right(&self) -> DVec3 {
        self.orientation * DVec3::X
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looking_along_builds_an_orthonormal_right_handed_basis() {
        let forward = DVec3::new(0.3, -0.5, 0.8).normalize();
        let view = CameraView::looking_along(UniversePos::ORIGIN, forward, DVec3::Z, 1.0);
        assert!((view.forward() - forward).length() < 1.0e-12);
        assert!(view.right().dot(view.up()).abs() < 1.0e-12);
        assert!((view.right().cross(view.up()) + view.forward()).length() < 1.0e-12);
        assert!(view.up().dot(DVec3::Z) > 0.0);
    }

    #[test]
    fn a_parallel_up_hint_is_replaced() {
        let view = CameraView::looking_along(UniversePos::ORIGIN, DVec3::Y, DVec3::Y, 1.0);
        assert!((view.forward() - DVec3::Y).length() < 1.0e-12);
        assert!(view.up().is_finite() && (view.up().length() - 1.0).abs() < 1.0e-12);
    }
}
