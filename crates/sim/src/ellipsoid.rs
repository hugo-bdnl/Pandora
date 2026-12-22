//! Ellipsoïde de révolution aplati des planètes : contact d'un point ou d'un corps de rayon `R_s` avec la surface (EF-04 (4),
//! D104, lot 1f d'E1.2 ; lunes-et-aplatissement.md § 10, tolérance `TOL-78`).
//!
//! Le corps est un ellipsoïde de révolution d'axe `k̂` (le pôle), de rayon équatorial `a` et de rayon polaire `c <= a`
//! (`pck00011`, `docs/physics/constantes.md`, « Formes et rayons »). Ce n'est PAS le rayon de référence `R_ref` des harmoniques.
//!
//! - Un point contacte si `(x² + y²)/a² + z²/c² <= 1` en coordonnées du pôle ([`Ellipsoid::implicit`]).
//! - Un corps de rayon `R_s` contacte si la distance de son centre à la SURFACE est `<= R_s` : [`Ellipsoid::signed_distance`].
//!   L'ellipsoïde gonflé `(a + R_s, c + R_s)` n'est pas la surface parallèle et n'est pas utilisé.
//!
//! # Distance point–ellipsoïde
//!
//! Par symétrie de révolution, le point de la surface le plus proche est dans le plan méridien du point : le problème est celui
//! d'un point et d'une ellipse de demi-axes `(a, c)`, dans le plan `(rho, z)` avec `rho = sqrt(x² + y²)`. Méthode de Eberly
//! (« Distance from a point to an ellipse, an ellipsoid, or a hyperellipsoid », Geometric Tools, 2013 : **NON VÉRIFIÉ**, référence
//! non relue ; l'algorithme est reconstruit ici et contrôlé contre une précision étendue, voir `TOL-78` (b)) : le point est ramené
//! au premier quadrant, la distance s'écrit avec l'unique racine `s` d'une fonction strictement monotone, trouvée par bissection
//! à nombre d'itérations FIXE ([`BISECTION_ITERATIONS`]) : le résultat est une fonction déterministe de l'entrée, jamais de
//! l'horloge ni d'un critère d'arrêt qui dépendrait de la machine.
//!
//! Signe : négatif à l'intérieur (la distance à la surface, changée de signe), positif à l'extérieur. Fonctions pures,
//! `+ - * /` et `sqrt` IEEE seulement (pas de FMA, pas de `hypot`).

use crate::iau_pole::IauPole;

/// À quel corps appartient une forme aplatie : un corps massif du global, ou un membre d'un système de la règle P-B.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeBody {
    /// Indice du corps dans l'état massif (anneau).
    Global(usize),
    /// Membre `member` (0 : la planète) du système de rang `system` dans `PbConfig::systems`.
    Member { system: usize, member: usize },
}

/// Forme aplatie d'un corps pour la détection de contact des masses-tests : ellipsoïde et pôle cinématique (IAU).
#[derive(Debug, Clone, PartialEq)]
pub struct BodyShape {
    pub body: ShapeBody,
    pub ellipsoid: Ellipsoid,
    pub pole: IauPole,
}

impl BodyShape {
    /// Distance « de contact » du point `rel` (du centre du corps au point, ICRF) à l'instant `t_tdb_s`, comparable au rayon
    /// de contact `R_nominal + R_p` du chemin sphérique : `distance signée à la surface + R_nominal`. Elle vaut `<= R_nominal + R_p`
    /// exactement quand la distance signée à la surface est `<= R_p` (un point : dans l'ellipsoïde ; un corps de rayon `R_p` :
    /// distance du centre à la surface `<= R_p`, lunes-et-aplatissement.md § 10).
    pub fn contact_distance_m(&self, rel: [f64; 3], t_tdb_s: f64, nominal_radius_m: f64) -> f64 {
        self.ellipsoid
            .signed_distance_icrf(rel, self.pole.direction_at(t_tdb_s))
            + nominal_radius_m
    }
}

/// Nombre FIXE d'itérations de la bissection : l'intervalle initial (de largeur au plus `~ 2 max(rho / a, z / c) + 1`) est
/// divisé par `2^BISECTION_ITERATIONS` ; 200 dépasse largement les 53 bits de la mantisse (le point fixe est atteint vers 60).
pub const BISECTION_ITERATIONS: usize = 200;

/// Ellipsoïde de révolution de demi-axes `a` (équatorial) et `c` (polaire).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ellipsoid {
    a_m: f64,
    c_m: f64,
}

impl Ellipsoid {
    /// # Errors
    /// Demi-axe non fini ou `<= 0`, ou `c > a` (aplatissement négatif).
    pub fn new(equatorial_m: f64, polar_m: f64) -> Result<Self, crate::SimError> {
        let ok = equatorial_m.is_finite() && polar_m.is_finite() && polar_m > 0.0;
        if ok && equatorial_m >= polar_m {
            Ok(Self {
                a_m: equatorial_m,
                c_m: polar_m,
            })
        } else {
            Err(crate::SimError::Invalid(format!(
                "ellipsoïde : demi-axes finis, > 0 et équatorial >= polaire exigés ({equatorial_m}, {polar_m})"
            )))
        }
    }

    pub fn equatorial_m(&self) -> f64 {
        self.a_m
    }

    pub fn polar_m(&self) -> f64 {
        self.c_m
    }

    /// `(x² + y²)/a² + z²/c²` du point `p` donné dans le repère du corps, `z` selon le pôle (`TOL-78` (a) : `|implicit - 1|`).
    pub fn implicit(&self, p: [f64; 3]) -> f64 {
        let (ex, ez) = (p[0] / self.a_m, p[2] / self.c_m);
        let ey = p[1] / self.a_m;
        ex * ex + ey * ey + ez * ez
    }

    /// Coordonnées `(x, y, z)` dans le repère du corps (pôle `k̂` unitaire) de la position relative `rel` (ICRF) : `z = rel . k̂`,
    /// `rho = |rel - z k̂|`. Rend `(rho, z)`.
    pub fn meridian_coordinates(rel: [f64; 3], pole: [f64; 3]) -> (f64, f64) {
        let z = rel[0] * pole[0] + rel[1] * pole[1] + rel[2] * pole[2];
        let perp = [
            rel[0] - z * pole[0],
            rel[1] - z * pole[1],
            rel[2] - z * pole[2],
        ];
        (
            (perp[0] * perp[0] + perp[1] * perp[1] + perp[2] * perp[2]).sqrt(),
            z,
        )
    }

    /// Distance du centre à la surface le long de la direction unitaire `direction` (ICRF), pôle `pole` unitaire :
    /// `1 / sqrt((1 - u_z^2)/a^2 + u_z^2/c^2)`, `u_z = direction . pole`.
    pub fn radius_along(&self, direction: [f64; 3], pole: [f64; 3]) -> f64 {
        let uz = direction[0] * pole[0] + direction[1] * pole[1] + direction[2] * pole[2];
        let (ea, ec) = (1.0 / self.a_m, 1.0 / self.c_m);
        1.0 / ((1.0 - uz * uz) * ea * ea + uz * uz * ec * ec).sqrt()
    }

    /// Distance signée de la position relative `rel` (ICRF, du centre du corps au point) à la surface, pôle `pole` unitaire :
    /// positive dehors, négative dedans.
    pub fn signed_distance_icrf(&self, rel: [f64; 3], pole: [f64; 3]) -> f64 {
        let (rho, z) = Self::meridian_coordinates(rel, pole);
        self.signed_distance(rho, z)
    }

    /// Distance signée du point `(rho, z)` du plan méridien (`rho >= 0`) à l'ellipse de demi-axes `(a, c)`.
    pub fn signed_distance(&self, rho_m: f64, z_m: f64) -> f64 {
        let (e0, e1) = (self.a_m, self.c_m);
        let (y0, y1) = (rho_m.abs(), z_m.abs());
        if y1 > 0.0 && y0 > 0.0 {
            let (z0, z1) = (y0 / e0, y1 / e1);
            let g = z0 * z0 + z1 * z1 - 1.0;
            if g == 0.0 {
                return 0.0;
            }
            let r0 = (e0 / e1) * (e0 / e1);
            // `u = s + 1` (jamais `s` seul) : près du plan équatorial la racine est `s ~ -1 + z1/x1`, et `s + 1` perdrait tous
            // ses chiffres (m1 de la revue du lot 1f).
            let u = root(r0, z0, z1, g);
            let x0 = r0 * y0 / (u + (r0 - 1.0));
            let x1 = y1 / u;
            let d = norm2(x0 - y0, x1 - y1);
            return if g < 0.0 { -d } else { d };
        }
        if y1 > 0.0 {
            // Sur l'axe polaire : le pied est le pôle (le centre de courbure du pôle est sous le centre pour `c <= a`).
            return y1 - e1;
        }
        // Dans le plan équatorial : un pied hors de l'équateur pour un point proche du centre, sinon le sommet équatorial.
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
}

fn norm2(a: f64, b: f64) -> f64 {
    (a * a + b * b).sqrt()
}

/// Racine `u = s + 1` de `G(s) = (r0 z0 / (s + r0))² + (z1 / (s + 1))² - 1` (Eberly), `g = G(0)` : bissection à nombre fixe
/// d'itérations sur `u` dans `[z1, borne]`, `G` étant strictement décroissante sur `s > -1` (`u > 0`) ; `s + r0 = u + (r0 - 1)`.
/// Bissecter sur `u` plutôt que sur `s` garde la précision relative de `u` quand il est petit (point proche du plan équatorial).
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
        let before = (u0, u1);
        if value > 0.0 {
            u0 = u;
        } else if value < 0.0 {
            u1 = u;
        } else {
            break;
        }
        // Point fixe : l'itération suivante repartirait des mêmes `(u0, u1)`, donc recalculerait le même `u`, la même valeur et la
        // même mise à jour, jusqu'à la 200e : le résultat est déjà celui des 200 itérations (atteint vers la 60e, bits identiques,
        // voir `the_early_exit_gives_the_bits_of_the_fixed_200_iterations`).
        if (u0, u1) == before {
            break;
        }
    }
    u
}

#[cfg(test)]
mod tests {
    use super::*;

    const SATURN: (f64, f64) = (60_268.0e3, 54_364.0e3);

    fn saturn() -> Ellipsoid {
        Ellipsoid::new(SATURN.0, SATURN.1).expect("ellipsoïde")
    }

    #[test]
    fn the_axes_give_the_exact_distance() {
        let e = saturn();
        // Sur l'axe polaire, dans le plan équatorial : écart aux demi-axes.
        assert_eq!(e.signed_distance(0.0, 55_000.0e3), 55_000.0e3 - SATURN.1);
        assert_eq!(e.signed_distance(0.0, 50_000.0e3), 50_000.0e3 - SATURN.1);
        assert_eq!(e.signed_distance(61_000.0e3, 0.0), 61_000.0e3 - SATURN.0);
        let inside = e.signed_distance(59_000.0e3, 0.0);
        assert!(inside < 0.0 && (inside + 1_268.0e3).abs() < 1.0, "{inside}");
    }

    #[test]
    fn the_surface_has_zero_distance_and_unit_implicit_value() {
        let e = saturn();
        for k in 0..32 {
            let theta = std::f64::consts::FRAC_PI_2 * f64::from(k) / 31.0;
            let (rho, z) = (
                SATURN.0 * crate::det_math::cos(theta),
                SATURN.1 * crate::det_math::sin(theta),
            );
            assert!(e.signed_distance(rho, z).abs() < 1.0e-6, "k = {k}");
            assert!((e.implicit([rho, 0.0, z]) - 1.0).abs() < 1.0e-15);
        }
    }

    #[test]
    fn the_sign_follows_the_implicit_function() {
        let e = saturn();
        for (rho, z) in [
            (1.0e7, 1.0e7),
            (5.0e7, 3.0e7),
            (6.0e7, 0.0),
            (7.0e7, 2.0e7),
            (1.0, 6.0e7),
        ] {
            let outside = e.implicit([rho, 0.0, z]) > 1.0;
            assert_eq!(e.signed_distance(rho, z) > 0.0, outside, "({rho}, {z})");
        }
    }

    #[test]
    fn a_rotated_pole_gives_the_same_distance() {
        let e = saturn();
        let pole = [0.6, 0.0, 0.8];
        // Un point à 100 000 km sur l'axe : distance `100 000 km - c`, quel que soit le pôle.
        let rel = [pole[0] * 1.0e8, pole[1] * 1.0e8, pole[2] * 1.0e8];
        let d = e.signed_distance_icrf(rel, pole);
        assert!((d - (1.0e8 - SATURN.1)).abs() < 1.0e-6, "{d}");
    }

    /// `root` tel qu'avant la sortie au point fixe : les 200 itérations, sans sortie anticipée (référence des bits).
    fn root_200_iterations(r0: f64, z0: f64, z1: f64, g: f64) -> f64 {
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

    /// La sortie au point fixe de `root` rend les bits des 200 itérations, sur des ellipsoïdes de la scène (Terre, Jupiter, Saturne,
    /// Uranus, Neptune, un très aplati) et des points dehors, dedans, près de l'équateur, de l'axe et de la surface.
    #[test]
    fn the_early_exit_gives_the_bits_of_the_fixed_200_iterations() {
        let shapes = [
            (6_378_137.0, 6_356_752.3),
            (71_492.0e3, 66_854.0e3),
            (60_268.0e3, 54_364.0e3),
            (25_559.0e3, 24_973.0e3),
            (24_764.0e3, 24_341.0e3),
            (1.0e6, 2.0e5),
        ];
        let mut state = 0x9E37_79B9_7F4A_7C15_u64;
        let mut next = || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 11) as f64 / (1_u64 << 53) as f64
        };
        let mut checked = 0;
        for (a, c) in shapes {
            for k in 0..4_000 {
                // Rayon `0,01 a` à `30 a` (échelle logarithmique) ; latitude de l'équateur à l'axe, avec des cas rasants.
                let radius = a * crate::det_math::pow(10.0, -2.0 + 3.5 * next());
                let lat = match k % 4 {
                    0 => 1.0e-9 * next(),
                    1 => std::f64::consts::FRAC_PI_2 - 1.0e-9 * next(),
                    _ => std::f64::consts::FRAC_PI_2 * next(),
                };
                let (rho, z) = (
                    radius * crate::det_math::cos(lat),
                    radius * crate::det_math::sin(lat),
                );
                let (z0, z1) = (rho / a, z / c);
                let g = z0 * z0 + z1 * z1 - 1.0;
                if g == 0.0 || z0 <= 0.0 || z1 <= 0.0 {
                    continue;
                }
                let r0 = (a / c) * (a / c);
                assert_eq!(
                    root(r0, z0, z1, g).to_bits(),
                    root_200_iterations(r0, z0, z1, g).to_bits(),
                    "a = {a}, c = {c}, rho = {rho}, z = {z}"
                );
                checked += 1;
            }
        }
        assert!(checked > 20_000, "{checked}");
    }

    #[test]
    fn a_spherical_ellipsoid_is_the_sphere_distance() {
        let e = Ellipsoid::new(1.0e6, 1.0e6).expect("sphère");
        let d = e.signed_distance(3.0e6, 4.0e6);
        assert!((d - 4.0e6).abs() < 1.0e-6, "{d}");
        assert!(Ellipsoid::new(1.0e6, 2.0e6).is_err());
        assert!(Ellipsoid::new(f64::NAN, 1.0).is_err());
    }
}
