//! Corps aplati (lot 3c d'E1.2, § 4.2, `TOL-78` (b)) : ellipsoïde de révolution de demi-axes `a` (équatorial) et `c`
//! (polaire), pôle unitaire en ICRF. La zone d'exclusion d'un corps aplati est l'ensemble des points dont la distance à
//! l'ELLIPSOÏDE est inférieure à l'altitude minimale (D39) : l'altitude minimale est mesurée depuis la surface, pas depuis
//! une sphère.
//!
//! `navigation` ne dépend pas de `sim` (graphe du dépôt) : la distance point-ellipse recopie `sim::ellipsoid::signed_distance`
//! (Eberly, bissection à nombre fixe d'itérations) ; un test d'`app` vérifie l'égalité des deux sur une grille.

use glam::DVec3;

/// Itérations de la bissection (l'intervalle initial est de largeur au plus ~2 : au-delà de 60, la mantisse est épuisée).
const BISECTION_ITERATIONS: usize = 64;
/// Itérations du raffinement de la limite radiale (point fixe de pente ~1 : l'erreur est divisée par ~100 à chaque pas).
const RADIAL_ITERATIONS: usize = 8;

/// Forme aplatie d'un corps, telle que le rendu la dessine (rayons AFFICHÉS, échelle d'affichage comprise).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Oblate {
    pub equatorial_m: f64,
    pub polar_m: f64,
    /// Axe polaire unitaire (ICRF) : `orientation * Y`, comme la passe `planets`.
    pub pole: DVec3,
}

impl Oblate {
    /// Forme valide : demi-axes finis, `0 < c <= a`, pôle fini non nul (rendu normalisé).
    pub(crate) fn normalized(&self) -> Option<Self> {
        let pole = self.pole.try_normalize()?;
        let ok = self.equatorial_m.is_finite()
            && self.polar_m.is_finite()
            && self.polar_m > 0.0
            && self.equatorial_m >= self.polar_m;
        ok.then_some(Self { pole, ..*self })
    }

    /// Distance signée (m) de `rel` (centre du corps -> point, ICRF) à la surface : positive dehors.
    pub(crate) fn signed_distance_m(&self, rel: DVec3) -> f64 {
        let z = rel.dot(self.pole);
        let rho = (rel - self.pole * z).length();
        signed_distance(self.equatorial_m, self.polar_m, rho, z)
    }

    /// Distance (m) du centre au point de la demi-droite `dir` (unitaire) où l'altitude vaut `altitude_m`. Départ : ellipsoïde
    /// de demi-axes `a + h` et `c + h`, solution exacte quand `a = c` ; puis point fixe sur la distance exacte.
    pub(crate) fn radial_limit_m(&self, dir: DVec3, altitude_m: f64) -> f64 {
        let (a, c) = (self.equatorial_m + altitude_m, self.polar_m + altitude_m);
        let uz = dir.dot(self.pole);
        let mut r = 1.0 / ((1.0 - uz * uz) / (a * a) + uz * uz / (c * c)).sqrt();
        for _ in 0..RADIAL_ITERATIONS {
            r -= self.signed_distance_m(dir * r) - altitude_m;
        }
        r
    }
}

fn norm2(a: f64, b: f64) -> f64 {
    a.hypot(b)
}

/// Distance signée du point `(rho, z)` du plan méridien à l'ellipse de demi-axes `(e0, e1)` (recopie de `sim`).
pub(crate) fn signed_distance(e0: f64, e1: f64, rho_m: f64, z_m: f64) -> f64 {
    let (y0, y1) = (rho_m.abs(), z_m.abs());
    if y1 > 0.0 && y0 > 0.0 {
        let (z0, z1) = (y0 / e0, y1 / e1);
        let g = z0 * z0 + z1 * z1 - 1.0;
        if g == 0.0 {
            return 0.0;
        }
        let r0 = (e0 / e1) * (e0 / e1);
        let u = root(r0, z0, z1, g);
        let x0 = r0 * y0 / (u + (r0 - 1.0));
        let x1 = y1 / u;
        let d = norm2(x0 - y0, x1 - y1);
        return if g < 0.0 { -d } else { d };
    }
    if y1 > 0.0 {
        return y1 - e1;
    }
    let numerator = e0 * y0;
    let denominator = e0 * e0 - e1 * e1;
    if numerator < denominator {
        let xde0 = numerator / denominator;
        let x0 = e0 * xde0;
        let x1 = e1 * (1.0 - xde0 * xde0).sqrt();
        return -norm2(x0 - y0, x1);
    }
    y0 - e0
}

/// Racine `u = s + 1` d'Eberly, bissection sur `u` (garde la précision relative près du plan équatorial).
fn root(r0: f64, z0: f64, z1: f64, g: f64) -> f64 {
    let n0 = r0 * z0;
    let r0_minus_1 = r0 - 1.0;
    let mut u0 = z1;
    let mut u1 = if g < 0.0 { 1.0 } else { norm2(n0, z1) };
    let mut u = 1.0;
    for _ in 0..BISECTION_ITERATIONS {
        u = 0.5 * (u0 + u1);
        let t0 = n0 / (u + r0_minus_1);
        let t1 = z1 / u;
        let value = t0 * t0 + t1 * t1 - 1.0;
        if value > 0.0 {
            u0 = u;
        } else if value < 0.0 {
            u1 = u;
        } else {
            break;
        }
    }
    u
}

#[cfg(test)]
mod tests {
    use super::*;

    const SATURN: (f64, f64) = (60_268.0e3, 54_364.0e3);

    /// Distance au point `(rho, z)` par échantillonnage fin de l'ellipse (référence indépendante, lente).
    fn brute_force(e0: f64, e1: f64, rho: f64, z: f64) -> f64 {
        let n = 400_000;
        let best = (0..=n)
            .map(|k| {
                let t = std::f64::consts::FRAC_PI_2 * k as f64 / n as f64;
                (e0 * t.cos() - rho.abs()).hypot(e1 * t.sin() - z.abs())
            })
            .fold(f64::INFINITY, f64::min);
        let outside = (rho / e0).powi(2) + (z / e1).powi(2) > 1.0;
        if outside { best } else { -best }
    }

    #[test]
    fn the_distance_matches_a_brute_force_search_everywhere() {
        for (rho, z) in [
            (70.0e6, 10.0e6),
            (70.0e6, 0.0),
            (0.0, 70.0e6),
            (50.0e6, 60.0e6),
            (66.0e6, 40.0e6),
            (30.0e6, 20.0e6),
            (10.0e6, 5.0e6),
        ] {
            let exact = signed_distance(SATURN.0, SATURN.1, rho, z);
            let reference = brute_force(SATURN.0, SATURN.1, rho, z);
            assert!(
                (exact - reference).abs() < 5.0,
                "({rho}, {z}) : {exact} contre {reference}"
            );
        }
    }

    #[test]
    fn the_radial_limit_is_at_the_requested_altitude_in_every_direction() {
        let shape = Oblate {
            equatorial_m: SATURN.0,
            polar_m: SATURN.1,
            pole: DVec3::new(0.2, 0.9, -0.3).normalize(),
        };
        let h = 0.1 * SATURN.0;
        for i in 0..=90 {
            let lat = (f64::from(i) * 2.0 - 90.0).to_radians();
            let east = shape.pole.any_orthonormal_vector();
            let dir = shape.pole * lat.sin() + east * lat.cos();
            let r = shape.radial_limit_m(dir, h);
            let altitude = shape.signed_distance_m(dir * r);
            assert!(
                (altitude - h).abs() < 1.0e-3,
                "latitude {lat} : {altitude} contre {h}"
            );
        }
        // Pôle et équateur : demi-axe + altitude, exactement.
        let pole_r = shape.radial_limit_m(shape.pole, h);
        assert!((pole_r - (SATURN.1 + h)).abs() < 1.0e-3);
        let equator_r = shape.radial_limit_m(shape.pole.any_orthonormal_vector(), h);
        assert!((equator_r - (SATURN.0 + h)).abs() < 1.0e-3);
    }

    #[test]
    fn an_invalid_shape_is_refused() {
        let ok = Oblate {
            equatorial_m: 2.0,
            polar_m: 1.0,
            pole: DVec3::Y * 3.0,
        };
        assert!((ok.normalized().expect("valide").pole.length() - 1.0).abs() < 1.0e-15);
        for bad in [
            Oblate { polar_m: 3.0, ..ok },
            Oblate {
                polar_m: f64::NAN,
                ..ok
            },
            Oblate {
                equatorial_m: f64::INFINITY,
                ..ok
            },
            Oblate {
                pole: DVec3::ZERO,
                ..ok
            },
            Oblate { polar_m: 0.0, ..ok },
        ] {
            assert!(bad.normalized().is_none(), "{bad:?}");
        }
    }
}
