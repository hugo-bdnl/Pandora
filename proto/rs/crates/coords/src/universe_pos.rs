//! `UniversePos` : cellule `i64³` de côté 2^40 m + décalage `f64³` (|décalage| <= 2^39 m par axe, F3).
//!
//! Les opérations entières (cellules) sont exactes ; seules les parties fractionnaires passent par des f64 de
//! magnitude <= 2^40 m (pas de 0,12 mm au pire), d'où une précision millimétrique à toute distance de l'origine.
//! Les entrées invalides (non finies, ou dépassant la plage de cellules) donnent une erreur explicite (`try_*`) ou
//! une panique explicite (variantes sans `try_`, réservées aux valeurs connues finies).

use std::fmt;

use glam::{DVec3, Vec3};

/// Côté d'une cellule (2^40 m).
pub const CELL_SIZE_M: f64 = 1_099_511_627_776.0;
/// Inverse exact du côté d'une cellule (2^-40).
const INV_CELL_SIZE_M: f64 = 1.0 / CELL_SIZE_M;
/// Nombre maximal de cellules par axe (4·10^18 < i64::MAX / 2) : les sommes de deux positions restent sûres.
const MAX_CELLS: f64 = 4.0e18;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UniversePos {
    pub cell: [i64; 3],
    pub offset_m: [f64; 3],
}

/// Entrée invalide d'une opération sur `UniversePos`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PositionError {
    /// Un décalage ou une coordonnée n'est pas un nombre fini.
    NonFinite,
    /// Le nombre de cellules sortirait de la plage `i64` (marge conservée pour les sommes).
    CellOverflow,
}

impl fmt::Display for PositionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFinite => write!(f, "UniversePos : valeur non finie"),
            Self::CellOverflow => {
                write!(f, "UniversePos : dépassement de la plage i64 des cellules")
            }
        }
    }
}

impl std::error::Error for PositionError {}

/// Reporte `value` (mètres) en (cellules, reste dans [-2^39 ; 2^39]), exactement.
fn split_axis(value: f64) -> Result<(i64, f64), PositionError> {
    if !value.is_finite() {
        return Err(PositionError::NonFinite);
    }
    // La multiplication par 2^-40 est exacte ; `c * CELL_SIZE_M` l'est aussi ; la soustraction est exacte car
    // les deux opérandes sont multiples de l'ulp de `value` et le reste est de magnitude <= 2^39.
    // `round_ties_even` rend l'opération idempotente aux frontières ±2^39.
    let cells = (value * INV_CELL_SIZE_M).round_ties_even();
    if cells.abs() > MAX_CELLS {
        return Err(PositionError::CellOverflow);
    }
    Ok((cells as i64, value - cells * CELL_SIZE_M))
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
    pub fn try_from_meters(meters: DVec3) -> Result<Self, PositionError> {
        Self::ORIGIN.try_add(meters)
    }

    /// Comme `try_from_meters`, avec panique explicite sur entrée invalide (valeurs connues finies).
    pub fn from_meters(meters: DVec3) -> Self {
        Self::try_from_meters(meters).expect("UniversePos::from_meters")
    }

    /// Ajoute un déplacement en mètres. Les déplacements immenses sont convertis en cellules entières avant la
    /// somme, sans perte supplémentaire par rapport à `delta_m` lui-même. Erreur si `delta_m` n'est pas fini ou
    /// si le résultat dépasse la plage de cellules.
    pub fn try_add(self, delta_m: DVec3) -> Result<Self, PositionError> {
        let delta = delta_m.to_array();
        let mut cell = self.cell;
        let mut offset_m = self.offset_m;
        for axis in 0..3 {
            let (delta_cells, delta_rest) = split_axis(delta[axis])?;
            cell[axis] = cell[axis]
                .checked_add(delta_cells)
                .ok_or(PositionError::CellOverflow)?;
            offset_m[axis] += delta_rest;
        }
        Self { cell, offset_m }.try_normalize()
    }

    /// Comme `try_add`, avec panique explicite sur entrée invalide.
    pub fn add(self, delta_m: DVec3) -> Self {
        self.try_add(delta_m).expect("UniversePos::add")
    }

    /// Différence `a - b` en mètres : cellules soustraites en entiers (sans débordement), puis un seul passage en
    /// f64.
    pub fn sub(a: Self, b: Self) -> DVec3 {
        let axis = |i: usize| {
            (i128::from(a.cell[i]) - i128::from(b.cell[i])) as f64 * CELL_SIZE_M
                + (a.offset_m[i] - b.offset_m[i])
        };
        DVec3::new(axis(0), axis(1), axis(2))
    }

    /// Ramène le décalage dans `[-2^39 ; 2^39]` par axe ; erreur si une valeur n'est pas finie ou déborde.
    pub fn try_normalize(self) -> Result<Self, PositionError> {
        let mut cell = self.cell;
        let mut offset_m = self.offset_m;
        for axis in 0..3 {
            let (carry, rest) = split_axis(offset_m[axis])?;
            cell[axis] = cell[axis]
                .checked_add(carry)
                .ok_or(PositionError::CellOverflow)?;
            offset_m[axis] = rest;
        }
        Ok(Self { cell, offset_m })
    }

    /// Comme `try_normalize`, avec panique explicite sur entrée invalide.
    pub fn normalize(self) -> Self {
        self.try_normalize().expect("UniversePos::normalize")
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

    /// CA-22 (frontière de cellule) : deux objets à 10 km de part et d'autre d'une frontière de cellule, à 0, 10^21
    /// et 10^26 m : |d - 10 000 m| <= 1 mm, et les cellules diffèrent.
    #[test]
    fn ca22_ten_km_across_a_cell_boundary() {
        let half = CELL_SIZE_M / 2.0;
        for distance_m in [0.0_f64, 1.0e21, 1.0e26] {
            let cell = (distance_m * INV_CELL_SIZE_M).round_ties_even() as i64;
            let a = UniversePos {
                cell: [cell; 3],
                offset_m: [half - 5_000.0; 3],
            };
            check_normalized(a);
            for direction in [
                DVec3::X,
                DVec3::new(0.6, 0.8, 0.0),
                DVec3::new(0.36, 0.48, 0.8),
            ] {
                let b = a.add(direction * 10_000.0);
                check_normalized(b);
                assert_ne!(
                    b.cell, a.cell,
                    "pas de franchissement de cellule à {distance_m:e} m"
                );
                let d = UniversePos::sub(b, a).length();
                println!("CA-22 frontière à {distance_m:e} m : d = {d:.9} m");
                assert!(
                    (d - 10_000.0).abs() <= 1.0e-3,
                    "écart {} m",
                    (d - 10_000.0).abs()
                );
                // Même exigence en traversant dans l'autre sens, depuis le côté négatif.
                let c = UniversePos {
                    cell: [cell + 1; 3],
                    offset_m: [-half + 5_000.0; 3],
                };
                let e = c.add(-direction * 10_000.0);
                assert_ne!(e.cell, c.cell);
                assert!((UniversePos::sub(c, e).length() - 10_000.0).abs() <= 1.0e-3);
            }
        }
    }

    #[test]
    fn invalid_inputs_are_explicit_errors() {
        let p = UniversePos::ORIGIN;
        assert_eq!(
            p.try_add(DVec3::new(f64::NAN, 0.0, 0.0)),
            Err(PositionError::NonFinite)
        );
        assert_eq!(
            p.try_add(DVec3::new(0.0, f64::INFINITY, 0.0)),
            Err(PositionError::NonFinite)
        );
        assert_eq!(
            p.try_add(DVec3::new(0.0, 0.0, 1.0e40)),
            Err(PositionError::CellOverflow)
        );
        let near_max = UniversePos {
            cell: [i64::MAX - 1, 0, 0],
            offset_m: [0.0; 3],
        };
        assert_eq!(
            near_max.try_add(DVec3::new(CELL_SIZE_M * 10.0, 0.0, 0.0)),
            Err(PositionError::CellOverflow)
        );
        assert!(UniversePos::try_from_meters(DVec3::splat(1.0e26)).is_ok());
        let bad = UniversePos {
            cell: [0; 3],
            offset_m: [f64::NAN, 0.0, 0.0],
        };
        assert_eq!(bad.try_normalize(), Err(PositionError::NonFinite));
    }

    #[test]
    fn normalize_is_idempotent_on_the_half_cell_boundary() {
        let half = CELL_SIZE_M / 2.0;
        for offset in [half, -half, half - 1.0, -half + 1.0, 0.0] {
            let p = UniversePos {
                cell: [5, -5, 0],
                offset_m: [offset; 3],
            };
            let once = p.normalize();
            assert_eq!(once.normalize(), once, "offset {offset}");
            assert!(once.offset_m.iter().all(|o| o.abs() <= half));
        }
    }

    #[test]
    fn sub_does_not_overflow_on_extreme_cells() {
        let a = UniversePos {
            cell: [i64::MAX, 0, 0],
            offset_m: [0.0; 3],
        };
        let b = UniversePos {
            cell: [i64::MIN, 0, 0],
            offset_m: [0.0; 3],
        };
        assert!(UniversePos::sub(a, b).x.is_finite());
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
