//! `UniversePos` : cellule `i64³` de côté 2^40 m + décalage `f64³` (|décalage| <= 2^39 m par axe, F3).
//!
//! Les opérations entières (cellules) sont exactes ; seules les parties fractionnaires passent par des f64 de
//! magnitude <= 2^40 m (pas de 0,12 mm au pire), d'où une précision millimétrique à toute distance de l'origine.

use glam::{DVec3, Vec3};

/// Côté d'une cellule (2^40 m).
pub const CELL_SIZE_M: f64 = 1_099_511_627_776.0;
/// Inverse exact du côté d'une cellule (2^-40).
const INV_CELL_SIZE_M: f64 = 1.0 / CELL_SIZE_M;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UniversePos {
    pub cell: [i64; 3],
    pub offset_m: [f64; 3],
}

/// Reporte `value` (mètres) en (cellules, reste dans [-2^39 ; 2^39]), exactement.
fn split_axis(value: f64) -> (i64, f64) {
    // La multiplication par 2^-40 est exacte ; `c * CELL_SIZE_M` l'est aussi ; la soustraction est exacte car
    // les deux opérandes sont multiples de l'ulp de `value` et le reste est de magnitude <= 2^39.
    let cells = (value * INV_CELL_SIZE_M).round();
    (cells as i64, value - cells * CELL_SIZE_M)
}

// Les noms `add` et `sub` sont imposés par l'API figée du § 4.1 (identiques en C++).
#[allow(clippy::should_implement_trait)]
impl UniversePos {
    /// Origine de l'univers (barycentre du système solaire).
    pub const ORIGIN: Self = Self {
        cell: [0; 3],
        offset_m: [0.0; 3],
    };

    /// Position à partir de coordonnées métriques absolues en f64 (précision limitée à celle de `meters`).
    pub fn from_meters(meters: DVec3) -> Self {
        Self::ORIGIN.add(meters)
    }

    /// Ajoute un déplacement en mètres. Les déplacements immenses sont convertis en cellules entières avant la
    /// somme, sans perte supplémentaire par rapport à `delta_m` lui-même.
    pub fn add(self, delta_m: DVec3) -> Self {
        let delta = delta_m.to_array();
        let mut cell = self.cell;
        let mut offset_m = self.offset_m;
        for axis in 0..3 {
            let (delta_cells, delta_rest) = split_axis(delta[axis]);
            cell[axis] += delta_cells;
            offset_m[axis] += delta_rest;
        }
        Self { cell, offset_m }.normalize()
    }

    /// Différence `a - b` en mètres : cellules soustraites en entiers, puis un seul passage en f64.
    pub fn sub(a: Self, b: Self) -> DVec3 {
        let axis = |i: usize| {
            (a.cell[i] - b.cell[i]) as f64 * CELL_SIZE_M + (a.offset_m[i] - b.offset_m[i])
        };
        DVec3::new(axis(0), axis(1), axis(2))
    }

    /// Ramène le décalage dans `[-2^39 ; 2^39]` par axe.
    pub fn normalize(self) -> Self {
        let mut cell = self.cell;
        let mut offset_m = self.offset_m;
        for axis in 0..3 {
            let (carry, rest) = split_axis(offset_m[axis]);
            cell[axis] += carry;
            offset_m[axis] = rest;
        }
        Self { cell, offset_m }
    }

    /// Position relative à la caméra, convertie en f32 (rendu relatif caméra).
    pub fn to_camera_relative_f32(self, cam: Self) -> Vec3 {
        Self::sub(self, cam).as_vec3()
    }

    /// Valeur métrique absolue approchée (perd la précision au-delà de 2^53 m ; pour affichage uniquement).
    pub fn to_meters_approx(self) -> DVec3 {
        Self::sub(self, Self::ORIGIN)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_is_declared() {}

    #[test]
    fn cell_size_is_two_pow_40() {
        assert_eq!(CELL_SIZE_M, (1u64 << 40) as f64);
        assert_eq!(INV_CELL_SIZE_M, 1.0 / (1u64 << 40) as f64);
    }

    fn check_normalized(p: UniversePos) {
        let half = CELL_SIZE_M / 2.0;
        assert!(p.offset_m.iter().all(|o| o.abs() <= half), "{p:?}");
    }

    #[test]
    fn normalize_keeps_offsets_within_half_a_cell() {
        let p = UniversePos {
            cell: [3, -2, 0],
            offset_m: [1.3e12, -9.9e11, 5.0e11],
        }
        .normalize();
        check_normalized(p);
        assert_eq!(p.cell, [4, -3, 0]);
        let exact = UniversePos::sub(
            p,
            UniversePos {
                cell: [3, -2, 0],
                offset_m: [0.0; 3],
            },
        );
        assert_eq!(exact.x, 1.3e12);
    }

    #[test]
    fn add_then_sub_roundtrips() {
        let base = UniversePos {
            cell: [10, -4, 7],
            offset_m: [1.0e11, -2.0e11, 3.0e11],
        };
        let moved = base.add(DVec3::new(123.456, -78.9, 0.001));
        let back = UniversePos::sub(moved, base);
        assert!(
            (back - DVec3::new(123.456, -78.9, 0.001))
                .abs()
                .max_element()
                < 1.0e-3
        );
    }

    /// CA-22 : deux objets distants de 10 km placés à 0, 10^21 et 10^26 m : |d - 10 000 m| <= 1 mm.
    #[test]
    fn ca22_ten_km_separation_is_accurate_at_any_distance() {
        for distance_m in [0.0, 1.0e21, 1.0e26] {
            let a = UniversePos::from_meters(DVec3::new(
                distance_m,
                -0.5 * distance_m,
                0.25 * distance_m,
            ));
            check_normalized(a);
            for direction in [
                DVec3::X,
                DVec3::new(0.6, 0.8, 0.0),
                DVec3::new(-0.36, 0.48, 0.8),
            ] {
                let b = a.add(direction * 10_000.0);
                check_normalized(b);
                let d = UniversePos::sub(b, a).length();
                println!(
                    "CA-22 distance {distance_m:e} m : d = {d:.9} m, écart {:.3e} m",
                    (d - 10_000.0).abs()
                );
                assert!(
                    (d - 10_000.0).abs() <= 1.0e-3,
                    "écart {} m à {distance_m:e} m",
                    (d - 10_000.0).abs()
                );
            }
        }
    }

    #[test]
    fn huge_deltas_are_split_into_whole_cells() {
        let p = UniversePos::ORIGIN.add(DVec3::new(1.0e26, 0.0, 0.0));
        check_normalized(p);
        assert!(p.cell[0] > 0);
        assert_eq!(UniversePos::sub(p, UniversePos::ORIGIN).x, 1.0e26);
    }

    #[test]
    fn camera_relative_f32_is_accurate_for_nearby_objects_far_from_the_origin() {
        let cam = UniversePos::ORIGIN.add(DVec3::new(1.0e26, 2.0e25, -3.0e24));
        let object = cam.add(DVec3::new(1.0, 2.0, -3.0));
        let relative = object.to_camera_relative_f32(cam);
        assert!((relative - Vec3::new(1.0, 2.0, -3.0)).abs().max_element() < 1.0e-3);
    }
}
