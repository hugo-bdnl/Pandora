//! `UniversePos` : cellule `i64³` de côté 2^40 m + décalage `f64³` (|décalage| <= 2^39 m par axe, ENF-21), porté du
//! prototype `proto-departage-final`.
//!
//! Les opérations entières (cellules) sont exactes ; seules les parties fractionnaires passent par des f64 de
//! magnitude <= 2^40 m (pas de 0,12 mm au pire), d'où une précision millimétrique à toute distance de l'origine.
//! Les entrées invalides (non finies, ou dépassant la plage de cellules) donnent une erreur explicite, jamais un
//! comportement indéfini.

use std::fmt;

use glam::{DVec3, Vec3};
use serde::{Deserialize, Serialize};

/// Côté d'une cellule : 2^40 m.
pub const CELL_SIZE_M: f64 = 1_099_511_627_776.0;
/// Inverse exact du côté d'une cellule (2^-40).
const INV_CELL_SIZE_M: f64 = 1.0 / CELL_SIZE_M;
/// Nombre maximal de cellules par axe (4·10^18 < i64::MAX / 2) : les sommes de deux positions restent sûres.
const MAX_CELLS: f64 = 4.0e18;

/// Position dans l'univers.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UniversePos {
    pub cell: [i64; 3],
    pub offset_m: DVec3,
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

impl PositionError {
    /// Clé i18n du message (`errors-coords.ftl`).
    pub fn message_key(&self) -> &'static str {
        match self {
            Self::NonFinite => "coords-non-finite",
            Self::CellOverflow => "coords-cell-overflow",
        }
    }

    /// Arguments du message : aucun.
    pub fn message_args(&self) -> Vec<(String, String)> {
        Vec::new()
    }
}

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

impl UniversePos {
    /// Origine de l'univers : Sgr A*, axes ICRS (ADR-0013, `docs/physics/constantes.md`) ; le système solaire est à ≈ 2,55e20 m.
    pub const ORIGIN: Self = Self {
        cell: [0; 3],
        offset_m: DVec3::ZERO,
    };

    /// Position à partir de coordonnées métriques absolues en f64 (précision limitée à celle de `m`).
    pub fn try_from_meters(m: DVec3) -> Result<Self, PositionError> {
        Self::ORIGIN.try_add(m)
    }

    /// Ajoute un déplacement en mètres. Les déplacements immenses sont convertis en cellules entières avant la
    /// somme, sans perte supplémentaire par rapport à `delta_m` lui-même. Erreur si `delta_m` n'est pas fini ou
    /// si le résultat dépasse la plage de cellules.
    pub fn try_add(self, delta_m: DVec3) -> Result<Self, PositionError> {
        let delta = delta_m.to_array();
        let mut cell = self.cell;
        let mut offset = self.offset_m.to_array();
        for axis in 0..3 {
            let (delta_cells, delta_rest) = split_axis(delta[axis])?;
            cell[axis] = cell[axis]
                .checked_add(delta_cells)
                .ok_or(PositionError::CellOverflow)?;
            offset[axis] += delta_rest;
        }
        Self {
            cell,
            offset_m: DVec3::from_array(offset),
        }
        .try_normalize()
    }

    /// Différence `to - from` en mètres : cellules soustraites en entiers (sans débordement), puis un seul passage
    /// en f64.
    pub fn delta_m(from: Self, to: Self) -> DVec3 {
        let axis = |i: usize| {
            (i128::from(to.cell[i]) - i128::from(from.cell[i])) as f64 * CELL_SIZE_M
                + (to.offset_m[i] - from.offset_m[i])
        };
        DVec3::new(axis(0), axis(1), axis(2))
    }

    /// Ramène le décalage dans `[-2^39 ; 2^39]` par axe ; erreur si une valeur n'est pas finie ou déborde.
    pub fn try_normalize(self) -> Result<Self, PositionError> {
        let mut cell = self.cell;
        let mut offset = self.offset_m.to_array();
        for axis in 0..3 {
            let (carry, rest) = split_axis(offset[axis])?;
            cell[axis] = cell[axis]
                .checked_add(carry)
                .ok_or(PositionError::CellOverflow)?;
            offset[axis] = rest;
        }
        Ok(Self {
            cell,
            offset_m: DVec3::from_array(offset),
        })
    }

    /// Position relative à la caméra, convertie en f32 (rendu relatif caméra).
    pub fn to_camera_relative_f32(self, camera: Self) -> Vec3 {
        Self::delta_m(camera, self).as_vec3()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Position construite depuis une valeur connue finie.
    fn at(m: DVec3) -> UniversePos {
        UniversePos::try_from_meters(m).expect("valeur finie")
    }

    fn moved(p: UniversePos, delta_m: DVec3) -> UniversePos {
        p.try_add(delta_m).expect("déplacement valide")
    }

    #[test]
    fn cell_size_is_two_pow_40() {
        assert_eq!(CELL_SIZE_M, (1u64 << 40) as f64);
        assert_eq!(INV_CELL_SIZE_M, 1.0 / (1u64 << 40) as f64);
    }

    fn check_normalized(p: UniversePos) {
        let half = CELL_SIZE_M / 2.0;
        assert!(
            p.offset_m.to_array().iter().all(|o| o.abs() <= half),
            "{p:?}"
        );
    }

    #[test]
    fn normalize_keeps_offsets_within_half_a_cell() {
        let p = UniversePos {
            cell: [3, -2, 0],
            offset_m: DVec3::new(1.3e12, -9.9e11, 5.0e11),
        }
        .try_normalize()
        .expect("normalisable");
        check_normalized(p);
        assert_eq!(p.cell, [4, -3, 0]);
        let origin = UniversePos {
            cell: [3, -2, 0],
            offset_m: DVec3::ZERO,
        };
        assert_eq!(UniversePos::delta_m(origin, p).x, 1.3e12);
    }

    #[test]
    fn add_then_delta_roundtrips() {
        let base = UniversePos {
            cell: [10, -4, 7],
            offset_m: DVec3::new(1.0e11, -2.0e11, 3.0e11),
        };
        let delta = DVec3::new(123.456, -78.9, 0.001);
        let back = UniversePos::delta_m(base, moved(base, delta));
        assert!((back - delta).abs().max_element() < 1.0e-3);
    }

    /// CA-50 (volet `coords`, ENF-21) : deux objets distants de 10 km placés à 0, 10^21 et 10^26 m :
    /// |d - 10 000 m| <= 1 mm.
    #[test]
    fn ca50_ten_km_separation_is_accurate_at_any_distance() {
        for distance_m in [0.0, 1.0e21, 1.0e26] {
            let a = at(DVec3::new(distance_m, -0.5 * distance_m, 0.25 * distance_m));
            check_normalized(a);
            for direction in [
                DVec3::X,
                DVec3::new(0.6, 0.8, 0.0),
                DVec3::new(-0.36, 0.48, 0.8),
            ] {
                let b = moved(a, direction * 10_000.0);
                check_normalized(b);
                let d = UniversePos::delta_m(a, b).length();
                println!(
                    "CA-50 distance {distance_m:e} m : d = {d:.9} m, écart {:.3e} m",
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

    /// CA-50 (frontière de cellule) : deux objets à 10 km de part et d'autre d'une frontière de cellule, à 0, 10^21
    /// et 10^26 m : |d - 10 000 m| <= 1 mm, et les cellules diffèrent.
    #[test]
    fn ca50_ten_km_across_a_cell_boundary() {
        let half = CELL_SIZE_M / 2.0;
        for distance_m in [0.0_f64, 1.0e21, 1.0e26] {
            let cell = (distance_m * INV_CELL_SIZE_M).round_ties_even() as i64;
            let a = UniversePos {
                cell: [cell; 3],
                offset_m: DVec3::splat(half - 5_000.0),
            };
            check_normalized(a);
            for direction in [
                DVec3::X,
                DVec3::new(0.6, 0.8, 0.0),
                DVec3::new(0.36, 0.48, 0.8),
            ] {
                let b = moved(a, direction * 10_000.0);
                check_normalized(b);
                assert_ne!(
                    b.cell, a.cell,
                    "pas de franchissement de cellule à {distance_m:e} m"
                );
                let d = UniversePos::delta_m(a, b).length();
                println!("CA-50 frontière à {distance_m:e} m : d = {d:.9} m");
                assert!(
                    (d - 10_000.0).abs() <= 1.0e-3,
                    "écart {} m",
                    (d - 10_000.0).abs()
                );
                // Même exigence en traversant dans l'autre sens, depuis le côté négatif.
                let c = UniversePos {
                    cell: [cell + 1; 3],
                    offset_m: DVec3::splat(-half + 5_000.0),
                };
                let e = moved(c, -direction * 10_000.0);
                assert_ne!(e.cell, c.cell);
                assert!((UniversePos::delta_m(e, c).length() - 10_000.0).abs() <= 1.0e-3);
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
            offset_m: DVec3::ZERO,
        };
        assert_eq!(
            near_max.try_add(DVec3::new(CELL_SIZE_M * 10.0, 0.0, 0.0)),
            Err(PositionError::CellOverflow)
        );
        assert!(UniversePos::try_from_meters(DVec3::splat(1.0e26)).is_ok());
        let bad = UniversePos {
            cell: [0; 3],
            offset_m: DVec3::new(f64::NAN, 0.0, 0.0),
        };
        assert_eq!(bad.try_normalize(), Err(PositionError::NonFinite));
    }

    #[test]
    fn normalize_is_idempotent_on_the_half_cell_boundary() {
        let half = CELL_SIZE_M / 2.0;
        for offset in [half, -half, half - 1.0, -half + 1.0, 0.0] {
            let p = UniversePos {
                cell: [5, -5, 0],
                offset_m: DVec3::splat(offset),
            };
            let once = p.try_normalize().expect("normalisable");
            assert_eq!(once.try_normalize(), Ok(once), "offset {offset}");
            assert!(once.offset_m.to_array().iter().all(|o| o.abs() <= half));
        }
    }

    #[test]
    fn delta_does_not_overflow_on_extreme_cells() {
        let a = UniversePos {
            cell: [i64::MAX, 0, 0],
            offset_m: DVec3::ZERO,
        };
        let b = UniversePos {
            cell: [i64::MIN, 0, 0],
            offset_m: DVec3::ZERO,
        };
        assert!(UniversePos::delta_m(b, a).x.is_finite());
    }

    #[test]
    fn huge_deltas_are_split_into_whole_cells() {
        let p = moved(UniversePos::ORIGIN, DVec3::new(1.0e26, 0.0, 0.0));
        check_normalized(p);
        assert!(p.cell[0] > 0);
        assert_eq!(UniversePos::delta_m(UniversePos::ORIGIN, p).x, 1.0e26);
    }

    #[test]
    fn camera_relative_f32_is_accurate_for_nearby_objects_far_from_the_origin() {
        let cam = moved(UniversePos::ORIGIN, DVec3::new(1.0e26, 2.0e25, -3.0e24));
        let object = moved(cam, DVec3::new(1.0, 2.0, -3.0));
        let relative = object.to_camera_relative_f32(cam);
        assert!((relative - Vec3::new(1.0, 2.0, -3.0)).abs().max_element() < 1.0e-3);
    }

    #[test]
    fn error_keys_are_stable() {
        assert_eq!(PositionError::NonFinite.message_key(), "coords-non-finite");
        assert_eq!(
            PositionError::CellOverflow.message_key(),
            "coords-cell-overflow"
        );
        assert!(PositionError::NonFinite.message_args().is_empty());
    }
}
