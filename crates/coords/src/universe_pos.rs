//! `UniversePos` : cellule `i64³` de 2^40 m + décalage `f64³` (lot R0, porté du prototype).
#![expect(unused_variables)]

use glam::DVec3;
use serde::{Deserialize, Serialize};

/// Côté d'une cellule : 2^40 m.
pub const CELL_SIZE_M: f64 = 1_099_511_627_776.0;

/// Position dans l'univers.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct UniversePos {
    pub cell: [i64; 3],
    pub offset_m: DVec3,
}

/// Erreur de construction ou d'addition d'une position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PositionError {
    NonFinite,
    CellOverflow,
}

impl std::fmt::Display for PositionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for PositionError {}

impl PositionError {
    /// Clé i18n du message (lot R0).
    pub fn message_key(&self) -> &'static str {
        unimplemented!("lot R0")
    }

    /// Arguments du message (lot R0).
    pub fn message_args(&self) -> Vec<(String, String)> {
        unimplemented!("lot R0")
    }
}

impl UniversePos {
    pub const ORIGIN: Self = Self {
        cell: [0; 3],
        offset_m: DVec3::ZERO,
    };

    /// Construit une position depuis des mètres (lot R0).
    pub fn try_from_meters(m: DVec3) -> Result<Self, PositionError> {
        unimplemented!("lot R0")
    }

    /// Ajoute un décalage en mètres (lot R0).
    pub fn try_add(self, delta_m: DVec3) -> Result<Self, PositionError> {
        unimplemented!("lot R0")
    }

    /// Soustraction entière des cellules puis `f64` (ex-`sub`, lot R0).
    pub fn delta_m(from: Self, to: Self) -> DVec3 {
        unimplemented!("lot R0")
    }

    /// Position relative à la caméra, en `f32` (lot R0).
    pub fn to_camera_relative_f32(self, camera: Self) -> glam::Vec3 {
        unimplemented!("lot R0")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
