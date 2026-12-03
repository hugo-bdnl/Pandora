//! Fonction d'ombre M2 pour un occultant ELLIPSOÏDAL (lot 2b d'E1.2 : Saturne sur ses anneaux, D104,
//! `docs/physics/ombres-eclipses.md` § 1.3, CA-120 volet ellipsoïde). Modèle CPU en f64 ; miroir WGSL dans
//! `shaders/shadows/shadow.part.wgsl` (`shadow_ellipsoid_fraction`).
//!
//! # Géométrie
//!
//! Ellipsoïde de révolution de demi-axes `a` (équatorial) et `c` (polaire), d'axe `k` (pôle IAU). Vu d'un point `x`, la
//! dilatation `A v = v + (a/c - 1)(v . k) k` le ramène à la sphère de rayon `a` : le rayon de direction `u` le coupe si
//! `|E' x w|² < a² |w|²` et `E' . w > 0`, avec `w = A u`, `E' = A (centre - x)`. La silhouette n'est donc PAS un cercle (le
//! texte de § 1.3 refuse l'approximation par un cercle de rayon moyen pour Saturne).
//!
//! Le disque solaire est ramené au plan tangent à la direction du Soleil `s` (projection gnomonique, exacte pour le cône du
//! Soleil), en coordonnées `p = (xi, eta)` en rayons apparents du Soleil : `u = s + tan(alpha_s) (xi e1 + eta e2)`. La région
//! masquée est alors `q(p) = q0 + g . p + (1/2) p^T H p > 0`, une conique dont les coefficients se calculent par des produits
//! vectoriels et scalaires bien conditionnés (pas de différence de deux grands carrés autres que `a²|v0|² - |E' x v0|²`).
//!
//! # Évaluation (`TOL-70`)
//!
//! - **Pleine lumière / pleine ombre** : bornes exactes de `q` sur le disque (`|p| <= 1`), `F = 1` ou `F = 0` (écart nul).
//! - **Occultant de grande taille apparente (pénombre de Saturne sur les anneaux, `R_o` de 10² à 10³ rayons solaires)** : la
//!   frontière de la conique dans le disque est remplacée par son CERCLE OSCULATEUR au point le plus proche du centre du
//!   Soleil ; `F` est la fonction de deux disques de [`super::disc`] pour ce cercle. Écart de la frontière au cercle sur le
//!   disque : `~ 5e-3 / R_o²` du flux (`R_o` en rayons solaires), soit moins de `5e-5` dès `R_o >= 10`.
//! - **Silhouette dont le centre est dans le disque (éclipse annulaire de Saturne, ellipse de quelques rayons solaires au
//!   plus)** : intégrale du flux sur l'ellipse, en polaire autour du centre de l'ellipse (périodique, trapèze à
//!   [`ELLIPSE_SECTORS`] secteurs), intégrale radiale EXACTE (forme fermée, assombrissement quadratique en `mu`).
//!
//! **Domaine non couvert à `10⁻⁴`** : silhouette de `1` à `~10` rayons solaires dont le centre est HORS du disque solaire
//! (recouvrement partiel par un bord) : le cercle osculateur y est utilisé, écart mesuré dans `measurements/e12-2b/README.md`.
//! Aucun corps du système solaire n'y est (ombre de Saturne entre 10⁷ et 10⁸ km derrière lui).

use glam::{DVec2, DVec3};

use super::disc::{SphereM, limb_intensity, total_flux};
use crate::photometry::SUN_LIMB_DARKENING;

/// Secteurs de la quadrature angulaire du cas « centre de l'ellipse dans le disque » (identique au shader).
pub const ELLIPSE_SECTORS: usize = 64;

/// Un ellipsoïde de révolution : centre, pôle (unitaire) et demi-axes, dans le même repère et les mêmes unités que le Soleil.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EllipsoidM {
    pub center: DVec3,
    pub pole: DVec3,
    pub equatorial_m: f64,
    pub polar_m: f64,
}

impl EllipsoidM {
    /// Dilatation `A v = v + (a/c - 1)(v . k) k` : ellipsoïde -> sphère de rayon `a`.
    fn stretch(&self, v: DVec3) -> DVec3 {
        v + (self.equatorial_m / self.polar_m - 1.0) * v.dot(self.pole) * self.pole
    }

    /// Le point `x` est-il dans l'ellipsoïde ?
    pub fn contains(&self, x: DVec3) -> bool {
        self.stretch(x - self.center).length_squared() < self.equatorial_m * self.equatorial_m
    }
}

/// Conique `q(p) = q0 + g . p + (1/2) p^T H p` de la région masquée du disque solaire.
#[derive(Debug, Clone, Copy)]
struct Conic {
    q0: f64,
    g: DVec2,
    /// `[hxx, hxy, hyy]`.
    h: [f64; 3],
}

impl Conic {
    fn value(&self, p: DVec2) -> f64 {
        self.q0
            + self.g.dot(p)
            + 0.5 * (self.h[0] * p.x * p.x + 2.0 * self.h[1] * p.x * p.y + self.h[2] * p.y * p.y)
    }

    fn gradient(&self, p: DVec2) -> DVec2 {
        DVec2::new(
            self.g.x + self.h[0] * p.x + self.h[1] * p.y,
            self.g.y + self.h[1] * p.x + self.h[2] * p.y,
        )
    }

    fn hess_quad(&self, u: DVec2) -> f64 {
        self.h[0] * u.x * u.x + 2.0 * self.h[1] * u.x * u.y + self.h[2] * u.y * u.y
    }

    /// Valeurs propres de `H` : `(min, max)`.
    fn eigenvalues(&self) -> (f64, f64) {
        let mean = 0.5 * (self.h[0] + self.h[2]);
        let radius = (0.25 * (self.h[0] - self.h[2]).powi(2) + self.h[1] * self.h[1]).sqrt();
        (mean - radius, mean + radius)
    }
}

/// Issue du pré-calcul : fraction déjà connue, ou conique à intégrer.
enum Setup {
    Known(f64),
    Conic(Conic),
}

fn setup(x: DVec3, sun: SphereM, ell: EllipsoidM) -> Setup {
    let s = sun.center - x;
    let ds = s.length();
    if ds <= sun.radius {
        return Setup::Known(1.0);
    }
    if ell.contains(x) {
        return Setup::Known(0.0);
    }
    let e = ell.center - x;
    let s_hat = s / ds;
    // Occultant derrière le Soleil : rien ne s'interpose.
    if e.dot(s_hat) - ell.equatorial_m > ds {
        return Setup::Known(1.0);
    }
    let alpha_s = (sun.radius / ds).asin();
    let t_s = alpha_s.tan();
    let helper = if s_hat.x.abs() < 0.9 {
        DVec3::X
    } else {
        DVec3::Y
    };
    let e1 = s_hat.cross(helper).normalize();
    let e2 = s_hat.cross(e1);
    let a = ell.equatorial_m;
    let a2 = a * a;
    let (ep, v0, f1, f2) = (
        ell.stretch(e),
        ell.stretch(s_hat),
        ell.stretch(e1),
        ell.stretch(e2),
    );
    if ep.dot(v0) <= 0.0 {
        return Setup::Known(1.0); // l'ellipsoïde est du côté opposé au Soleil
    }
    let (c0, k1, k2) = (ep.cross(v0), ep.cross(f1), ep.cross(f2));
    let conic = Conic {
        q0: a2 * v0.length_squared() - c0.length_squared(),
        g: DVec2::new(
            2.0 * t_s * (a2 * v0.dot(f1) - c0.dot(k1)),
            2.0 * t_s * (a2 * v0.dot(f2) - c0.dot(k2)),
        ),
        h: [
            2.0 * t_s * t_s * (a2 * f1.dot(f1) - k1.dot(k1)),
            2.0 * t_s * t_s * (a2 * f1.dot(f2) - k1.dot(k2)),
            2.0 * t_s * t_s * (a2 * f2.dot(f2) - k2.dot(k2)),
        ],
    };
    // Bornes de `q` sur le disque unité : `|p| <= 1`.
    let (lmin, lmax) = conic.eigenvalues();
    let (gn, upper, lower) = (
        conic.g.length(),
        conic.q0 + conic.g.length() + 0.5 * lmax.max(0.0),
        conic.q0 - conic.g.length() + 0.5 * lmin.min(0.0),
    );
    let _ = gn;
    if upper < 0.0 {
        return Setup::Known(1.0);
    }
    if lower > 0.0 {
        return Setup::Known(0.0);
    }
    Setup::Conic(conic)
}

/// Fraction `F` du flux solaire reçue en `x` (relatif au même repère que `sun` et `ell`) : Soleil étendu à assombrissement
/// centre-bord occulté par l'ellipsoïde `ell`. Un point dans l'ellipsoïde : 0.
pub fn ellipsoid_fraction(x: DVec3, sun: SphereM, ell: EllipsoidM) -> f64 {
    let conic = match setup(x, sun, ell) {
        Setup::Known(f) => return f,
        Setup::Conic(c) => c,
    };
    let (lmin, lmax) = conic.eigenvalues();
    let _ = lmin;
    if lmax < 0.0 {
        // Conique bornée : ellipse. Centre `c_e = - H^-1 g`.
        let det = conic.h[0] * conic.h[2] - conic.h[1] * conic.h[1];
        let centre = DVec2::new(
            -(conic.h[2] * conic.g.x - conic.h[1] * conic.g.y) / det,
            -(-conic.h[1] * conic.g.x + conic.h[0] * conic.g.y) / det,
        );
        if centre.length() < 1.0 {
            return 1.0 - ellipse_covered(&conic, centre) / (std::f64::consts::TAU * total_flux());
        }
    }
    osculating_fraction(&conic)
}

/// Flux (à `1` près, intégrale de `I dA`) masqué par l'ellipse `q > 0` de centre `centre` (dans le disque unité).
fn ellipse_covered(conic: &Conic, centre: DVec2) -> f64 {
    let qc = conic.value(centre);
    if qc <= 0.0 {
        return 0.0;
    }
    let dphi = std::f64::consts::TAU / ELLIPSE_SECTORS as f64;
    let mut sum = 0.0;
    for j in 0..ELLIPSE_SECTORS {
        let phi = (j as f64 + 0.5) * dphi;
        let u = DVec2::new(phi.cos(), phi.sin());
        let r_ellipse = (-2.0 * qc / conic.hess_quad(u)).sqrt();
        sum += radial_flux(centre, u, r_ellipse);
    }
    sum * dphi
}

/// `integrale de 0 a min(r_max, sortie du disque) de I(rho) r dr` le long du rayon `centre + r u` (`|centre| < 1`).
fn radial_flux(centre: DVec2, u: DVec2, r_max: f64) -> f64 {
    let [a0, a1, a2] = SUN_LIMB_DARKENING;
    let b = centre.dot(u);
    let c2 = centre.length_squared();
    // Sortie du disque unité : r² + 2 b r + c2 - 1 = 0, racine positive.
    let big_r2 = 1.0 - (c2 - b * b);
    let r_out = -b + big_r2.sqrt();
    let rm = r_max.min(r_out);
    let big_r = big_r2.sqrt();
    // mu² = (1 - c2) - 2 b r - r² ; mu = sqrt(R² - x²), x = r + b.
    let mu_part = |r: f64| {
        let x = r + b;
        let root = (big_r2 - x * x).max(0.0).sqrt();
        -root.powi(3) / 3.0
            - b * (0.5 * x * root + 0.5 * big_r2 * (x / big_r).clamp(-1.0, 1.0).asin())
    };
    let flux_mu = mu_part(rm) - mu_part(0.0);
    a0 * rm * rm * 0.5
        + a1 * flux_mu
        + a2 * ((1.0 - c2) * rm * rm * 0.5 - 2.0 * b * rm.powi(3) / 3.0 - rm.powi(4) * 0.25)
}

/// `F` par le cercle osculateur de la frontière de la conique au point le plus proche du centre du Soleil.
fn osculating_fraction(conic: &Conic) -> f64 {
    // Deux projections successives sur `q = 0` depuis l'origine : le point le plus proche, à `O(kappa delta²)` près.
    let mut p = DVec2::ZERO;
    for _ in 0..2 {
        let grad = conic.gradient(p);
        let n2 = grad.length_squared();
        if n2 < 1e-300 {
            break;
        }
        p -= grad * (conic.value(p) / n2);
    }
    let grad = conic.gradient(p);
    let gn = grad.length();
    if gn < 1e-150 {
        return if conic.q0 > 0.0 { 0.0 } else { 1.0 };
    }
    let n = grad / gn; // vers la région masquée
    let t = DVec2::new(-n.y, n.x);
    let kappa = (-conic.hess_quad(t) / gn).max(1e-12);
    let a = 1.0 / kappa;
    // Cercle de centre `p + a n` et de rayon `a` : `d² - a²` calculé sans différence de grands carrés.
    let d2ma = p.length_squared() + 2.0 * a * p.dot(n);
    let d = (a * a + d2ma).max(0.0).sqrt();
    1.0 - covered_fraction_offset(a, d, d2ma)
}

/// Comme `disc::covered_fraction_with` avec `d² - a²` donné (pas de soustraction de deux grands rayons).
pub fn covered_fraction_offset(a: f64, d: f64, d2ma: f64) -> f64 {
    let diff = d2ma / (d + a); // d - a, signé
    if diff >= 1.0 {
        return 0.0;
    }
    if -diff >= 1.0 {
        return 1.0;
    }
    let rc = (-diff).max(0.0);
    let mu_c = (1.0 - rc * rc).max(0.0).sqrt();
    let mut covered = total_flux() - super::disc::core_cumulative(mu_c);
    let lo = diff.abs();
    let hi = (d + a).min(1.0);
    if hi > lo {
        static NODES: std::sync::OnceLock<Vec<(f64, f64)>> = std::sync::OnceLock::new();
        let nodes = NODES.get_or_init(|| super::disc::gauss_legendre_unit(super::disc::GL_NODES));
        let mut ring = 0.0;
        for &(t, w) in nodes {
            let s = (0.5 * std::f64::consts::PI * t).sin();
            let rho = lo + (hi - lo) * s * s;
            let drho = (hi - lo) * 0.5 * std::f64::consts::PI * (std::f64::consts::PI * t).sin();
            let theta = if d * rho > 1e-300 {
                ((rho * rho + d2ma) / (2.0 * rho * d))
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

/// Le rayon `origin + t dir` (`dir` unitaire, `0 < t < t_max`) coupe-t-il l'ellipsoïde ? Intersection exacte après dilatation.
fn ray_hits_ellipsoid(origin: DVec3, dir: DVec3, ell: EllipsoidM, t_max: f64) -> bool {
    let oc = ell.stretch(ell.center - origin);
    let d = ell.stretch(dir);
    let dd = d.dot(d);
    let along = oc.dot(d) / dd;
    let perp2 = (oc - d * along).length_squared();
    let h2 = (ell.equatorial_m * ell.equatorial_m - perp2) / dd;
    if h2 < 0.0 {
        return false;
    }
    let t = along - h2.sqrt();
    t > 0.0 && t < t_max
}

/// Référence indépendante (`TOL-70` (a)) : rayons lancés vers `rings` x `sectors` points du disque solaire (poids de l'angle
/// solide et de l'assombrissement centre-bord), chacun testé contre l'ellipsoïde exact. Même quadrature que
/// [`super::disc::reference_rays`] pour la sphère.
pub fn reference_rays_ellipsoid(
    x: DVec3,
    sun: SphereM,
    ell: EllipsoidM,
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
        let weight = limb_intensity(rho) * rho / cos_beta / rings as f64 * dphi;
        for j in 0..sectors {
            let phi = (j as f64 + 0.5) * dphi;
            let dir = axis * cos_beta + (e1 * phi.cos() + e2 * phi.sin()) * sin_beta;
            total += weight;
            if !ray_hits_ellipsoid(x, dir, ell, ds) {
                seen += weight;
            }
        }
    }
    seen / total
}

#[cfg(test)]
#[path = "ellipsoid_tests.rs"]
pub(super) mod tests;
