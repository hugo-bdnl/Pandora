//! `CameraRig` et types d'entrée / sortie de navigation (lot U1).
#![expect(unused_variables)]

use pandora_coords::{CameraView, UniversePos};
use pandora_model::{ObjectId, Selection, StarId};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NavTarget {
    pub id: ObjectId,
    pub position: UniversePos,
    pub radius_m: f64,
    pub min_altitude_m: f64,
    /// Repère du suivi (Q1 A, amendement A-1) : vrai pour une étoile (même règle que `bridge.rs`).
    pub is_light_source: bool,
}

/// Direction propagée à T0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StarTarget {
    pub id: StarId,
    pub direction_icrf: glam::DVec3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KeyState {
    pub forward: bool,
    pub back: bool,
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub fast: bool,
    pub roll_left: bool,
    pub roll_right: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NavInput {
    pub drag_px: [f32; 2],
    pub pan_px: [f32; 2],
    pub scroll: f32,
    pub keys: KeyState,
    pub click_px: Option<[f32; 2]>,
    pub viewport_px: [u32; 2],
    /// Échap (amendement A-2) : interrompt un vol, sans autre effet.
    pub cancel: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraModeRequest {
    Orbit,
    Follow,
    Free,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraMode {
    Orbit { target: ObjectId },
    Follow { target: ObjectId },
    Free,
    FlyTo { target: ObjectId },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NavOutput {
    pub picked: Option<Selection>,
    pub arrived: Option<ObjectId>,
    /// Altitude au-dessus de la sphère d'exclusion la plus proche (amendement A-1).
    pub altitude_m: Option<f64>,
}

/// Position `UniversePos`, orientation `DQuat`, mode, animation.
#[derive(Debug, Clone)]
pub struct CameraRig {
    _private: (),
}

impl CameraRig {
    pub fn new(initial: CameraView) -> Self {
        unimplemented!("lot U1")
    }

    /// Retourne le nouvel état.
    pub fn update(
        &self,
        input: &NavInput,
        targets: &[NavTarget],
        stars: &[StarTarget],
        dt_s: f64,
    ) -> (Self, NavOutput) {
        unimplemented!("lot U1")
    }

    pub fn fly_to(&self, target: ObjectId) -> Self {
        unimplemented!("lot U1")
    }

    pub fn with_mode(&self, mode: CameraModeRequest) -> Self {
        unimplemented!("lot U1")
    }

    pub fn view(&self) -> CameraView {
        unimplemented!("lot U1")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
