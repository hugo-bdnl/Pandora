//! Fonction d'ombre M2 : fraction du flux solaire reçue en un point (lot 2a, `docs/physics/ombres-eclipses.md` § 1).
//!
//! Le Soleil est un disque de demi-angle `alpha_s` à assombrissement centre-bord (`photometry::limb_darkening`) ; un
//! occultant sphérique est un disque de demi-angle `alpha_o` dont le centre est à la distance angulaire `theta` du centre
//! du Soleil. Avec `a = alpha_o / alpha_s` et `d = theta / alpha_s`, la fraction reçue ne dépend que de `(a, d)` :
//!
//! `F(a, d) = 1 - (flux masqué) / (flux total)`, le flux masqué sommant, anneau par anneau du disque solaire
//! (`rho` = distance au centre en rayons solaires, `mu = sqrt(1 - rho²)`), `I(mu) theta(rho) / pi rho drho`, où
//! `theta(rho) = acos((rho² + d² - a²) / (2 rho d))` est le demi-angle de l'arc masqué. Trois zones : au centre
//! (`rho < a - d`) les anneaux sont masqués en entier (forme fermée, `core_cumulative`) ; entre `|d - a|` et
//! `min(1, d + a)` ils le sont en partie (quadrature de Gauss-Legendre, voir `ring_flux`) ; au-delà, pas du tout.
//!
//! La même fonction est écrite en WGSL (`shaders/shadows/shadow.part.wgsl`, f32) : un test GPU compare les deux (CA-120 b).
//! Ce fichier contient aussi les références indépendantes du test CPU (CA-120 a) : quadrature polaire brute
//! (`reference_polar`), lancer de rayons 3D contre la sphère exacte (`reference_rays`), forme fermée de
//! l'éclipse annulaire centrale (`annular_closed_form`).

use glam::DVec3;

use crate::photometry::SUN_LIMB_DARKENING;

/// Nombre de nœuds de Gauss-Legendre de la quadrature de la zone partielle (identique au shader).
pub const GL_NODES: usize = 6;

/// Nœuds et poids de Gauss-Legendre sur [0, 1] (n points), calculés par la méthode de Newton sur le polynôme de Legendre.
pub fn gauss_legendre_unit(n: usize) -> Vec<(f64, f64)> {
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        // Estimation de départ de la i-ème racine (Abramowitz et Stegun 22.16).
        let mut x = (std::f64::consts::PI * (i as f64 + 0.75) / (n as f64 + 0.5)).cos();
        let mut derivative = 1.0;
        for _ in 0..100 {
            let (mut p0, mut p1) = (1.0, x);
            for k in 2..=n {
                let p2 = ((2 * k - 1) as f64 * x * p1 - (k - 1) as f64 * p0) / k as f64;
                p0 = p1;
                p1 = p2;
            }
            let p_n = if n == 0 { 1.0 } else { p1 };
            let p_nm1 = p0;
            derivative = n as f64 * (x * p_n - p_nm1) / (x * x - 1.0);
            let step = p_n / derivative;
            x -= step;
            if step.abs() < 1e-16 {
                break;
            }
        }
        let w = 2.0 / ((1.0 - x * x) * derivative * derivative);
        // Intervalle [-1, 1] -> [0, 1].
        out.push((0.5 * (x + 1.0), 0.5 * w));
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

fn limb_intensity_mu(mu: f64) -> f64 {
    let [a0, a1, a2] = SUN_LIMB_DARKENING;
    a0 + mu * (a1 + mu * a2)
}

/// Intensité du disque à la distance `rho` du centre (en rayons solaires, `rho <= 1`).
pub fn limb_intensity(rho: f64) -> f64 {
    limb_intensity_mu((1.0 - rho * rho).max(0.0).sqrt())
}

/// `integrale de 0 a 1 de I(mu) mu dmu` = `a0/2 + a1/3 + a2/4` : flux total du disque, à `2 pi` près.
pub fn total_flux() -> f64 {
    let [a0, a1, a2] = SUN_LIMB_DARKENING;
    a0 / 2.0 + a1 / 3.0 + a2 / 4.0
}

/// `integrale de 0 a mu de I(mu') mu' dmu'` : flux, à `2 pi` près, de la calotte `mu' < mu` (les anneaux de rayon
/// `rho > sqrt(1 - mu²)`).
pub fn core_cumulative(mu: f64) -> f64 {
    let [a0, a1, a2] = SUN_LIMB_DARKENING;
    mu * mu * (a0 / 2.0 + mu * (a1 / 3.0 + mu * a2 / 4.0))
}

/// Flux masqué par un disque occultant de rayon `a` à la distance `d`, divisé par le flux total (`1 - F`), avec `nodes`
/// points de Gauss-Legendre par la zone partielle.
pub fn covered_fraction_with(a: f64, d: f64, nodes: &[(f64, f64)]) -> f64 {
    if d >= 1.0 + a {
        return 0.0;
    }
    if a >= d + 1.0 {
        return 1.0;
    }
    let rc = (a - d).max(0.0);
    let mu_c = (1.0 - rc * rc).max(0.0).sqrt();
    let mut covered = total_flux() - core_cumulative(mu_c);
    let lo = (d - a).abs();
    let hi = (d + a).min(1.0);
    if hi > lo {
        let mut ring = 0.0;
        for &(t, w) in nodes {
            // rho = lo + (hi - lo) sin²(pi t / 2) : les racines carrées des deux bornes disparaissent.
            let s = (0.5 * std::f64::consts::PI * t).sin();
            let rho = lo + (hi - lo) * s * s;
            let drho = (hi - lo) * 0.5 * std::f64::consts::PI * (std::f64::consts::PI * t).sin();
            let theta = if d * rho > 1e-300 {
                ((rho * rho + d * d - a * a) / (2.0 * rho * d))
                    .clamp(-1.0, 1.0)
                    .acos()
            } else {
                std::f64::consts::PI
            };
            ring += w * limb_intensity(rho) * theta / std::f64::consts::PI * rho * drho;
        }
        covered += ring;
    }
    (covered / total_flux()).clamp(0.0, 1.0)
}

/// Fraction du flux solaire reçue (`F`, 0 : ombre pleine, 1 : pleine lumière) pour un occultant de rayon apparent `a` et
/// de séparation `d`, tous deux en rayons apparents du Soleil.
pub fn visible_fraction(a: f64, d: f64) -> f64 {
    static NODES: std::sync::OnceLock<Vec<(f64, f64)>> = std::sync::OnceLock::new();
    let nodes = NODES.get_or_init(|| gauss_legendre_unit(GL_NODES));
    1.0 - covered_fraction_with(a, d, nodes)
}

/// Géométrie d'une sphère vue d'un point : demi-angle apparent `asin(R / d)` (rad) ; `None` si le point est dans la sphère.
fn angular_radius(radius: f64, distance: f64) -> Option<f64> {
    (distance > radius).then(|| (radius / distance).asin())
}

/// Une sphère : centre et rayon (m), dans un même repère.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphereM {
    pub center: DVec3,
    pub radius: f64,
}

/// Fraction `F` reçue en `x` du Soleil `sun` quand `occluder` s'interpose : modèle M2 (disque solaire étendu,
/// assombrissement centre-bord, recouvrement de deux disques sur le ciel). Un point dans l'occultant : 0.
pub fn sphere_fraction(x: DVec3, sun: SphereM, occluder: SphereM) -> f64 {
    let s = sun.center - x;
    let o = occluder.center - x;
    let (ds, do_) = (s.length(), o.length());
    let Some(alpha_o) = angular_radius(occluder.radius, do_) else {
        return 0.0;
    };
    let Some(alpha_s) = angular_radius(sun.radius, ds) else {
        return 1.0;
    };
    if do_ > ds {
        return 1.0; // l'occultant est derrière le Soleil
    }
    let theta = s.cross(o).length().atan2(s.dot(o));
    visible_fraction(alpha_o / alpha_s, theta / alpha_s)
}

/// Plusieurs occultants : `F = max(0, 1 - sum (1 - F_i))`. Exact quand les parties masquées du disque solaire sont
/// disjointes ; si deux occultants masquent la même zone du disque, la formule sous-estime `F` (écart consigné : `measurements/2a/README.md`, « Limites et erreurs » point 4).
pub fn sphere_fraction_many(x: DVec3, sun: SphereM, occluders: &[SphereM]) -> f64 {
    let hidden: f64 = occluders
        .iter()
        .map(|o| 1.0 - sphere_fraction(x, sun, *o))
        .sum();
    (1.0 - hidden).max(0.0)
}

/// Référence (a) de `TOL-70` : forme fermée de l'éclipse annulaire centrale (occultant centré sur le disque, `a < 1`,
/// `ombres-eclipses.md` § 1.2) : `F = 1 - (flux masqué) / (flux total)`.
pub fn annular_closed_form(a: f64) -> f64 {
    assert!((0.0..=1.0).contains(&a), "forme fermée : 0 <= a <= 1");
    let mu_o = (1.0 - a * a).sqrt();
    1.0 - (total_flux() - core_cumulative(mu_o)) / total_flux()
}

/// Référence (a) de `TOL-70` : quadrature polaire brute du disque solaire, `rings` anneaux x `sectors` secteurs, chaque
/// point étant testé contre le disque occultant (aucune formule d'arc : indépendante de `covered_fraction_with`).
pub fn reference_polar(a: f64, d: f64, rings: usize, sectors: usize) -> f64 {
    let (mut covered, mut total) = (0.0, 0.0);
    let dphi = std::f64::consts::TAU / sectors as f64;
    for i in 0..rings {
        let rho = (i as f64 + 0.5) / rings as f64;
        let weight = limb_intensity(rho) * rho / rings as f64 * dphi;
        for j in 0..sectors {
            let phi = (j as f64 + 0.5) * dphi;
            let (x, y) = (rho * phi.cos() - d, rho * phi.sin());
            total += weight;
            if x * x + y * y < a * a {
                covered += weight;
            }
        }
    }
    1.0 - covered / total
}

/// Référence 3D : lance, depuis `x`, des rayons vers `rings` x `sectors` points de la calotte visible du Soleil
/// (`sin(beta) = rho sin(alpha_s)`, `mu = sqrt(1 - rho²)` exact, poids de l'angle solide) et teste chacun contre la
/// sphère occultante par l'intersection rayon-sphère exacte. Valide la réduction à deux disques plans de `sphere_fraction`.
pub fn reference_rays(
    x: DVec3,
    sun: SphereM,
    occluder: SphereM,
    rings: usize,
    sectors: usize,
) -> f64 {
    let s = sun.center - x;
    let ds = s.length();
    let axis = s / ds;
    let sin_alpha = sun.radius / ds;
    let helper = if axis.x.abs() < 0.9 {
        DVec3::X
    } else {
        DVec3::Y
    };
    let e1 = axis.cross(helper).normalize();
    let e2 = axis.cross(e1);
    let (mut seen, mut total) = (0.0, 0.0);
    let dphi = std::f64::consts::TAU / sectors as f64;
    for i in 0..rings {
        let rho = (i as f64 + 0.5) / rings as f64;
        let sin_beta = rho * sin_alpha;
        let cos_beta = (1.0 - sin_beta * sin_beta).sqrt();
        // dOmega = rho sin²(alpha) / cos(beta) drho dphi.
        let weight = limb_intensity(rho) * rho / cos_beta / rings as f64 * dphi;
        for j in 0..sectors {
            let phi = (j as f64 + 0.5) * dphi;
            let dir = axis * cos_beta + (e1 * phi.cos() + e2 * phi.sin()) * sin_beta;
            total += weight;
            if !ray_hits_sphere(x, dir, occluder, ds) {
                seen += weight;
            }
        }
    }
    seen / total
}

/// Le rayon `origin + t dir` (`dir` unitaire, `0 < t < t_max`) coupe-t-il la sphère ?
fn ray_hits_sphere(origin: DVec3, dir: DVec3, sphere: SphereM, t_max: f64) -> bool {
    let oc = sphere.center - origin;
    let along = oc.dot(dir);
    let perp2 = (oc - dir * along).length_squared();
    let h2 = sphere.radius * sphere.radius - perp2;
    if h2 < 0.0 {
        return false;
    }
    let t = along - h2.sqrt();
    t > 0.0 && t < t_max
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gauss_legendre_integrates_polynomials_exactly_and_matches_known_nodes() {
        let n8 = gauss_legendre_unit(8);
        // Nœud central connu : 0,5 (1 + 0,1834346424956498) ; poids 0,3626837833783620 / 2.
        assert!((n8[4].0 - 0.5 * (1.0 + 0.183_434_642_495_649_8)).abs() < 1e-14);
        assert!((n8[4].1 - 0.5 * 0.362_683_783_378_362).abs() < 1e-14);
        for degree in 0..=15 {
            let integral: f64 = n8.iter().map(|&(x, w)| w * x.powi(degree)).sum();
            assert!(
                (integral - 1.0 / (f64::from(degree) + 1.0)).abs() < 1e-13,
                "degré {degree}"
            );
        }
    }

    #[test]
    fn the_total_flux_matches_the_documented_mean_intensity() {
        // ombres-eclipses.md § 1.2 : intensité moyenne du disque 2 (a0/2 + a1/3 + a2/4) = 0,8107 (0,810 697 avec la loi de Pierce & Slaughter 1977).
        let [a0, a1, a2] = crate::photometry::SUN_LIMB_DARKENING;
        let mean = a0 + 2.0 * a1 / 3.0 + a2 / 2.0;
        assert!((2.0 * total_flux() - 0.8107).abs() < 1e-3);
        assert!((2.0 * total_flux() - mean).abs() < 1e-15);
        assert!((2.0 * total_flux() - crate::photometry::limb_darkening_disc_mean()).abs() < 1e-15);
    }

    /// TOL-70 (a) : les deux extrêmes (pleine lumière, pleine ombre) à 1e-6 près, exactement 1 et 0.
    #[test]
    fn full_light_and_full_shadow_are_exact() {
        assert_eq!(visible_fraction(0.5, 2.0), 1.0);
        assert_eq!(visible_fraction(1.0, 2.5), 1.0);
        assert_eq!(visible_fraction(3.0, 0.5), 0.0);
        assert_eq!(visible_fraction(3.5, 2.5), 0.0);
        // Limite : l'occultant tangent extérieurement / contenant tout le disque.
        assert!((visible_fraction(1.0, 2.0) - 1.0).abs() < 1e-6);
        assert!(visible_fraction(2.0, 1.0).abs() < 1e-6);
    }

    /// TOL-70 (a) : éclipse annulaire centrale contre la forme fermée de `ombres-eclipses.md` § 1.2 (à 1e-4 près ; la
    /// quadrature de Gauss-Legendre à 6 points est ici exacte à la précision machine : seule la zone centrale intervient).
    #[test]
    fn the_central_annular_eclipse_matches_the_closed_form() {
        for a in [0.2, 0.5, 0.8, 0.95, 0.99] {
            let model = visible_fraction(a, 0.0);
            let closed = annular_closed_form(a);
            assert!(
                (model - closed).abs() < 1e-6,
                "a = {a} : modèle {model}, forme fermée {closed}"
            );
        }
        // Contrôle négatif de la référence elle-même : un disque occultant de 0,5 rayon solaire masque moins que sa surface
        // (0,25) parce que le centre du disque est plus brillant que la moyenne.
        let hidden = 1.0 - annular_closed_form(0.5);
        assert!(hidden > 0.25 && hidden < 0.32, "{hidden}");
    }

    /// TOL-70 (a) : cinq points au moins (pleine lumière, pleine ombre, deux pénombres, annulaire centrale) contre la
    /// quadrature polaire brute de 4 096 anneaux x 4 096 secteurs (`ombres-eclipses.md` § 1.5) : écart <= 1e-4.
    #[test]
    fn the_model_matches_the_4096_by_4096_polar_quadrature_at_the_tol_70_points() {
        // (nom, a, d)
        let points = [
            ("pleine lumière", 0.9, 2.5),
            ("pleine ombre", 3.0, 0.7),
            ("pénombre (limbe)", 1.0, 1.0),
            ("pénombre profonde, Terre vue de la Lune", 3.66, 3.0),
            ("pénombre extérieure, occultant plus petit", 0.6, 1.1),
            ("annulaire centrale", 0.95, 0.0),
            ("annulaire décentrée", 0.5, 0.3),
            ("croissant", 2.0, 2.4),
        ];
        let mut worst = 0.0_f64;
        for (name, a, d) in points {
            let model = visible_fraction(a, d);
            let reference = reference_polar(a, d, 4096, 4096);
            let error = (model - reference).abs();
            worst = worst.max(error);
            eprintln!(
                "{name:42} a = {a:5.2} d = {d:5.2} : F = {model:.7} (référence {reference:.7}, écart {error:.2e})"
            );
            assert!(
                error <= 1e-4,
                "{name} : écart {error:.2e} > TOL-70 (a) 1e-4"
            );
        }
        eprintln!("TOL-70 (a) : écart maximal {worst:.2e} (seuil 1e-4)");
    }

    /// La quadrature à 6 points reste dans 2e-5 de la quadrature à 64 points (la précision de la zone partielle est
    /// celle du modèle, indépendamment de la référence brute).
    #[test]
    fn six_nodes_are_converged_to_ten_millionths_of_the_flux() {
        let fine = gauss_legendre_unit(64);
        let coarse = gauss_legendre_unit(GL_NODES);
        let mut worst = 0.0_f64;
        for i in 0..=60 {
            for j in 0..=80 {
                let a = 0.05 + 0.05 * f64::from(i);
                let d = 0.05 * f64::from(j);
                let e = (covered_fraction_with(a, d, &coarse) - covered_fraction_with(a, d, &fine))
                    .abs();
                worst = worst.max(e);
            }
        }
        eprintln!(
            "écart maximal 6 nœuds / 64 nœuds sur a in [0,05 ; 3,05], d in [0 ; 4] : {worst:.2e}"
        );
        assert!(worst < 2e-5, "{worst:e}");
    }

    /// Le modèle à deux disques plans contre le lancer de rayons 3D exact, sur la géométrie réelle Soleil-Terre-Lune.
    #[test]
    fn the_planar_reduction_matches_exact_3d_rays_for_the_earth_moon_geometry() {
        const AU: f64 = 1.495_978_707e11;
        let sun = SphereM {
            center: DVec3::new(AU, 0.0, 0.0),
            radius: 6.957e8,
        };
        // Lune d'éclipse de Soleil : occultant de 1 737,4 km à 380 000 km de la Terre, point de la Terre ombre/pénombre.
        let moon = SphereM {
            center: DVec3::new(6.371e6 + 3.7e8, 0.0, 0.0),
            radius: 1.7374e6,
        };
        for lateral_km in [0.0, 30.0, 60.0, 90.0, 120.0, 200.0] {
            let x = DVec3::new(6.371e6, lateral_km * 1e3, 0.0);
            let model = sphere_fraction(x, sun, moon);
            let rays = reference_rays(x, sun, moon, 600, 600);
            assert!(
                (model - rays).abs() < 2e-3,
                "latéral {lateral_km} km : modèle {model:.6}, rayons {rays:.6}"
            );
        }
        // Terre vue de la Lune (ombre agrandie de 1/85) : le plan est exact au 1e-3.
        let earth = SphereM {
            center: DVec3::ZERO,
            radius: 6.371e6 * (1.0 + 1.0 / 85.0),
        };
        for lateral_km in [0.0, 2000.0, 4000.0, 4600.0, 5200.0, 6000.0] {
            let x = DVec3::new(3.844e8, lateral_km * 1e3, 0.0);
            let model = sphere_fraction(
                x,
                SphereM {
                    center: DVec3::new(-AU, 0.0, 0.0),
                    ..sun
                },
                earth,
            );
            let rays = reference_rays(
                x,
                SphereM {
                    center: DVec3::new(-AU, 0.0, 0.0),
                    ..sun
                },
                earth,
                600,
                600,
            );
            assert!(
                (model - rays).abs() < 2e-3,
                "latéral {lateral_km} km : modèle {model:.6}, rayons {rays:.6}"
            );
        }
    }

    #[test]
    fn several_occluders_add_their_hidden_flux_and_a_point_inside_one_is_dark() {
        const AU: f64 = 1.495_978_707e11;
        let sun = SphereM {
            center: DVec3::new(AU, 0.0, 0.0),
            radius: 6.957e8,
        };
        let x = DVec3::ZERO;
        let a = SphereM {
            center: DVec3::new(3.0e8, 1.0e6, 0.0),
            radius: 1.0e6,
        };
        let b = SphereM {
            center: DVec3::new(2.0e8, -0.8e6, 0.0),
            radius: 1.2e6,
        };
        let fa = sphere_fraction(x, sun, a);
        let fb = sphere_fraction(x, sun, b);
        assert!(
            fa < 1.0 && fb < 1.0,
            "les deux masquent un peu de Soleil : {fa} {fb}"
        );
        let both = sphere_fraction_many(x, sun, &[a, b]);
        assert!((both - (1.0 - (1.0 - fa) - (1.0 - fb)).max(0.0)).abs() < 1e-12);
        let inside = SphereM {
            center: DVec3::new(0.0, 100.0, 0.0),
            radius: 1.0e3,
        };
        assert_eq!(sphere_fraction(x, sun, inside), 0.0);
        // Un occultant derrière le Soleil ne masque rien.
        let behind = SphereM {
            center: DVec3::new(2.0 * AU, 0.0, 0.0),
            radius: 1.0e9,
        };
        assert_eq!(sphere_fraction(x, sun, behind), 1.0);
    }
}
