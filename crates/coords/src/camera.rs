//! `CameraView` : type partagé par navigation (producteur) et render (consommateur), lot R0.

use crate::universe_pos::UniversePos;

/// Vue de caméra produit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraView {
    pub position: UniversePos,
    pub orientation: glam::DQuat,
    pub fov_y_rad: f64,
    pub exposure_bias_ev: f64,
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
