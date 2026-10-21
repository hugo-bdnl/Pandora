//! Types d'entrée du rendu (lots R0, R1).

use pandora_coords::{CameraView, UniversePos};

/// Table d'assets : texture, anneaux, atmosphère.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialKey(pub String);

#[derive(Debug, Clone, PartialEq)]
pub struct BodyDraw {
    pub key: u64,
    pub position: UniversePos,
    pub radius_m: f64,
    pub orientation: glam::DQuat,
    pub material: MaterialKey,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkerDraw {
    pub position: UniversePos,
    pub label_px: Option<[f32; 2]>,
    pub selected: bool,
}

/// Directions propagées à T0 par `app` (`StarRecord::direction_icrf_at`) ; température de couleur calculée par
/// `app` depuis `StarColor` (§ 6).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StarDraw {
    pub direction_icrf: [f32; 3],
    pub v_mag: f32,
    pub color_temperature_k: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct RenderFrame<'a> {
    pub camera: CameraView,
    pub sun: UniversePos,
    pub bodies: &'a [BodyDraw],
    pub points: &'a [UniversePos],
    pub markers: &'a [MarkerDraw],
    /// EF-12 : 1,0 = échelle réelle ; > 1 = mode agrandi (rayons affichés seulement).
    pub radius_scale: f64,
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
