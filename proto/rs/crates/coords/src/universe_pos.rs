//! `UniversePos` : cellule `i64³` de côté 2^40 m + décalage `f64³` (|décalage| <= 2^39 m par axe).

use glam::{DVec3, Vec3};

/// Côté d'une cellule (2^40 m).
pub const CELL_SIZE_M: f64 = 1_099_511_627_776.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UniversePos {
    pub cell: [i64; 3],
    pub offset_m: [f64; 3],
}

// Les noms `add` et `sub` sont imposés par l'API figée du § 4.1 (identiques en C++).
#[allow(clippy::should_implement_trait)]
impl UniversePos {
    /// Ajoute un déplacement en mètres.
    pub fn add(self, _delta_m: DVec3) -> Self {
        todo!("G2")
    }

    /// Différence `a - b` en mètres (soustraction entière des cellules puis f64).
    pub fn sub(_a: Self, _b: Self) -> DVec3 {
        todo!("G2")
    }

    /// Ramène le décalage dans `[-2^39 ; 2^39]` par axe.
    pub fn normalize(self) -> Self {
        todo!("G2")
    }

    /// Position relative à la caméra, convertie en f32.
    pub fn to_camera_relative_f32(self, _cam: Self) -> Vec3 {
        todo!("G2")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_is_declared() {}

    #[test]
    fn cell_size_is_two_pow_40() {
        assert_eq!(super::CELL_SIZE_M, (1u64 << 40) as f64);
    }
}
