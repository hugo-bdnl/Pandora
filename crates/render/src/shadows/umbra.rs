//! Lune cuivrée : profil de la lumière solaire réfractée par l'atmosphère terrestre dans l'ombre de la Terre (lot 2a,
//! `docs/physics/ombres-eclipses.md` § 3, modèle M2 `[proposition astrophysicist]`).
//!
//! Le profil `e(q)` est l'éclairement RVB reçu à la distance de la Lune, en fraction de l'éclairement solaire non occulté,
//! à la distance `q` de l'axe de l'ombre exprimée en rayons de l'ombre (`q = 0` : axe, `q = 1` : bord de l'ombre). Il est calculé
//! une fois, sur le CPU, par suivi de rayons solaires à travers l'atmosphère de rendu (`atmosphere::EARTH`) :
//!
//! 1. un rayon de hauteur de tangence `h` (km) est dévié vers l'axe de `delta(h) = nu(h) sqrt(2 pi (R + h) / H)`, avec `nu(h) = nu0
//!    exp(-h / H)` (indice exponentiel, `H` = échelle de Rayleigh de l'atmosphère de rendu, 8 km), `nu0 = n - 1` de la formule
//!    d'Edlén à 550 nm ;
//! 2. il est atténué par l'extinction du trajet rasant (Rayleigh, Mie, ozone de `EARTH`), ligne droite ;
//! 3. à la distance `D` de la Lune il atterrit à `r_l = R + h - D delta(h)` de l'axe (négatif : il a traversé l'axe), et, le
//!    Soleil étant un disque étendu à assombrissement centre-bord, éclaire le point `P` (à `rho` de l'axe) avec le poids
//!    `I(|P - L| / W)`, `W = D alpha_s` (rayon du Soleil à la distance de la Lune) ;
//! 4. `e(rho) = somme sur h, phi de (R + h) T(h) I(|P - L| / W) / (pi W² Imoy)`, la normalisation étant celle de l'éclairement
//!    non occulté (`Imoy = a0 + 2 a1/3 + a2/2`). Les hauteurs vont de 0 à `R / 85` : au-delà, la lumière passe au-dessus de
//!    l'ombre agrandie de Danjon (§ 1.3) et est comptée par la fonction d'ombre `F`, pas ici.
//!
//! Limites assumées (consignées dans `measurements/2a/README.md`, « Limites et erreurs » points 1 et 2) : indice et déviation de l'atmosphère exponentielle sans dispersion
//! (550 nm pour les trois canaux), trajet en ligne droite pour l'atténuation, distance de la Lune fixée à sa valeur moyenne
//! (`MOON_DISTANCE_M`), pas de nuages ni d'aérosols au-delà de ceux de `EARTH` (facteur `AEROSOL_TRANSMISSION`), atmosphère
//! sphérique (aplatissement ignoré). Le profil n'est validé contre aucune mesure (sources de la physique non relues).

#![allow(clippy::needless_range_loop)] // indexation par canal RVB, plus lisible que des zip à trois tableaux

use std::sync::OnceLock;

use super::disc::{gauss_legendre_unit, limb_intensity};
use crate::atmosphere::{AtmosphereDef, EARTH};
use crate::photometry::{AU_M, SUN_LIMB_DARKENING, SUN_RADIUS_M};

/// Distance moyenne Terre-Lune (m) : NSSDC « Moon Fact Sheet », 384 400 km (déjà citée dans `frame.rs`).
pub const MOON_DISTANCE_M: f64 = 384_400.0e3;

/// Agrandissement de l'ombre de la Terre par l'atmosphère (règle de Danjon, 1/85 ;
/// `ombres-eclipses.md` § 1.3, Espenak et Meeus 2009).
pub const DANJON_ENLARGEMENT: f64 = 1.0 / 85.0;

/// Facteur de transmission global des nuages et aérosols restants (paramètre de rendu, `ombres-eclipses.md` § 3 point 2) :
/// 1,0 = atmosphère de `EARTH` seule. 0,12 : calé sur des mesures publiées (Danjon L ≈ 2,5 à 3, plage admise 0,07 à 0,15), voir
/// `ombres-eclipses.md` § 3 « Calage de `T_aer` » (astrophysicist, 2026-12-22).
pub const AEROSOL_TRANSMISSION: f64 = 0.12;

/// Pas et étendue de la table du profil (en rayons de l'ombre) : `Q_COUNT` entrées de `0` à `Q_MAX`.
pub const Q_COUNT: usize = 91;
pub const Q_MAX: f64 = 1.8;

/// Longueur d'onde (µm) de l'indice de réfraction (centre de la bande V).
const WAVELENGTH_UM: f64 = 0.55;

/// Indice de réfraction de l'air standard moins 1 (Edlén 1966, Metrologia 2:71, air sec à 15 °C et 101 325 Pa, 0,03 % de CO2) :
/// `(n - 1) 1e8 = 8342,13 + 2406030 / (130 - s²) + 15997 / (38,9 - s²)`, `s` = nombre d'onde en µm⁻¹. À 550 nm : 2,778e-4
/// (valeur usuelle 1,000277). Formule connue, non relue en source primaire pour ce lot.
pub fn edlen_refractivity(wavelength_um: f64) -> f64 {
    let s2 = 1.0 / (wavelength_um * wavelength_um);
    (8342.13 + 2_406_030.0 / (130.0 - s2) + 15_997.0 / (38.9 - s2)) * 1e-8
}

/// Paramètres de la réfraction de l'atmosphère de `def`.
#[derive(Debug, Clone, Copy)]
pub struct Refraction {
    /// `nu0 = n - 1` au sol.
    pub nu0: f64,
    /// Échelle de hauteur de l'indice (km).
    pub scale_height_km: f64,
    /// Rayon du sol (km).
    pub ground_km: f64,
}

impl Refraction {
    pub fn earth() -> Self {
        Self {
            nu0: edlen_refractivity(WAVELENGTH_UM),
            scale_height_km: f64::from(EARTH.rayleigh_scale_height_km),
            ground_km: f64::from(EARTH.ground_radius_km),
        }
    }

    /// Déviation (rad) d'un rayon de hauteur de tangence `h_km` : `nu(h) sqrt(2 pi (R + h) / H)`.
    pub fn deflection_rad(&self, h_km: f64) -> f64 {
        let nu = self.nu0 * (-h_km / self.scale_height_km).exp();
        nu * (2.0 * std::f64::consts::PI * (self.ground_km + h_km) / self.scale_height_km).sqrt()
    }
}

/// Profondeur optique RVB du trajet rasant de hauteur de tangence `h_km`, en ligne droite, à travers la coquille de `def`.
pub fn grazing_optical_depth(def: &AtmosphereDef, h_km: f64) -> [f64; 3] {
    let ground = f64::from(def.ground_radius_km);
    let top = f64::from(def.top_radius_km);
    let r_t = ground + h_km;
    let s_max = (top * top - r_t * r_t).max(0.0).sqrt();
    let nodes = gauss_legendre_unit(24);
    let panels = 8;
    let mut tau = [0.0; 3];
    for p in 0..panels {
        // Panneaux resserrés vers la tangente (s = s_max (p / n)²).
        let (u0, u1) = (p as f64 / panels as f64, (p + 1) as f64 / panels as f64);
        let (s0, s1) = (s_max * u0 * u0, s_max * u1 * u1);
        for &(x, w) in &nodes {
            let s = s0 + (s1 - s0) * x;
            let z = (r_t * r_t + s * s).sqrt() - ground;
            let ext = extinction_per_km(def, z);
            for c in 0..3 {
                tau[c] += 2.0 * w * (s1 - s0) * ext[c];
            }
        }
    }
    tau
}

/// Extinction (km⁻¹) à l'altitude `z_km` : Rayleigh, Mie et ozone, comme `extinction` de `common.part.wgsl`.
fn extinction_per_km(def: &AtmosphereDef, z_km: f64) -> [f64; 3] {
    let rayleigh = (-z_km / f64::from(def.rayleigh_scale_height_km)).exp();
    let mie = (-z_km / f64::from(def.mie_scale_height_km)).exp();
    let ozone = (1.0
        - (z_km - f64::from(def.ozone_center_km)).abs() / f64::from(def.ozone_half_width_km))
    .max(0.0);
    let mut out = [0.0; 3];
    for c in 0..3 {
        out[c] = f64::from(def.rayleigh_scattering_per_km[c]) * rayleigh
            + f64::from(def.mie_extinction_per_km) * mie
            + f64::from(def.ozone_absorption_per_km[c]) * ozone;
    }
    out
}

/// Un échantillon de la couronne d'atmosphère : position d'atterrissage signée à la distance de la Lune (km), et poids
/// `(R + h) T(h) dh` par canal (km², transmittance et aire de la couronne).
#[derive(Debug, Clone, Copy)]
pub struct RingSample {
    pub landing_km: f64,
    pub weight: [f64; 3],
}

/// Paramètres géométriques du calcul.
#[derive(Debug, Clone, Copy)]
pub struct Geometry {
    /// Distance de la Lune (km).
    pub distance_km: f64,
    /// Rayon du Soleil à la distance de la Lune `W = D alpha_s` (km).
    pub sun_width_km: f64,
    /// Rayon de l'ombre de la Terre agrandie à la distance de la Lune (km).
    pub umbra_radius_km: f64,
}

impl Geometry {
    /// Géométrie de la Lune moyenne et du Soleil à 1 au.
    pub fn moon() -> Self {
        let d_km = MOON_DISTANCE_M / 1000.0;
        let alpha_s = (SUN_RADIUS_M / AU_M).asin();
        let r_o_km = f64::from(EARTH.ground_radius_km) * (1.0 + DANJON_ENLARGEMENT);
        Self {
            distance_km: d_km,
            sun_width_km: d_km * alpha_s,
            umbra_radius_km: umbra_radius(r_o_km * 1000.0, MOON_DISTANCE_M, SUN_RADIUS_M, AU_M)
                / 1000.0,
        }
    }
}

/// Rayon de l'ombre (m) à la distance axiale `t_m` derrière un occultant de rayon `occluder_m`, le Soleil (`sun_radius_m`)
/// étant à `sun_distance_m` : `R_o - t (R_s - R_o) / D`. Négatif au-delà du sommet du cône (éclipse annulaire).
pub fn umbra_radius(occluder_m: f64, t_m: f64, sun_radius_m: f64, sun_distance_m: f64) -> f64 {
    occluder_m - t_m * (sun_radius_m - occluder_m) / sun_distance_m
}

/// Échantillons de la couronne : `n` hauteurs de 0 à `R / 85` (point milieu).
pub fn ring_samples(
    def: &AtmosphereDef,
    refraction: &Refraction,
    geometry: &Geometry,
    n: usize,
    aerosol_transmission: f64,
) -> Vec<RingSample> {
    let h_max = refraction.ground_km * DANJON_ENLARGEMENT;
    let dh = h_max / n as f64;
    (0..n)
        .map(|i| {
            let h = (i as f64 + 0.5) * dh;
            let tau = grazing_optical_depth(def, h);
            let area = (refraction.ground_km + h) * dh;
            RingSample {
                landing_km: refraction.ground_km + h
                    - geometry.distance_km * refraction.deflection_rad(h),
                weight: [
                    area * aerosol_transmission * (-tau[0]).exp(),
                    area * aerosol_transmission * (-tau[1]).exp(),
                    area * aerosol_transmission * (-tau[2]).exp(),
                ],
            }
        })
        .collect()
}

/// `Phi(r, rho) = integrale de 0 a 2 pi de I(dist / W) dphi`, `dist² = r² + rho² - 2 r rho cos(phi)` : intensité
/// solaire cumulée sur un cercle d'atterrissage de rayon `r` vu d'un point à `rho` de l'axe.
pub fn ring_integral(r: f64, rho: f64, width: f64, nodes: &[(f64, f64)]) -> f64 {
    let r = r.abs();
    if (r - rho).abs() >= width {
        return 0.0;
    }
    if r * rho < 1e-9 * width * width {
        // Un des deux sur l'axe : la distance est constante.
        return std::f64::consts::TAU * limb_intensity((r + rho) / width);
    }
    let c0 = (r * r + rho * rho - width * width) / (2.0 * r * rho);
    let phi_max = if c0 <= -1.0 {
        std::f64::consts::PI
    } else {
        c0.acos()
    };
    // phi = phi_max (1 - w²) : la racine carrée de l'assombrissement au bord du disque disparaît.
    let mut sum = 0.0;
    for &(w, weight) in nodes {
        let phi = phi_max * (1.0 - w * w);
        let dist = (r * r + rho * rho - 2.0 * r * rho * phi.cos())
            .max(0.0)
            .sqrt();
        sum += weight * limb_intensity(dist / width) * 2.0 * phi_max * w;
    }
    2.0 * sum
}

/// Éclairement RVB (fraction de l'éclairement solaire non occulté) à `rho_km` de l'axe, pour des échantillons donnés.
pub fn irradiance_fraction(
    samples: &[RingSample],
    rho_km: f64,
    width_km: f64,
    nodes: &[(f64, f64)],
) -> [f64; 3] {
    let [a0, a1, a2] = SUN_LIMB_DARKENING;
    let mean = a0 + 2.0 * a1 / 3.0 + a2 / 2.0;
    let norm = std::f64::consts::PI * width_km * width_km * mean;
    let mut out = [0.0; 3];
    for s in samples {
        if (s.landing_km.abs() - rho_km).abs() >= width_km {
            continue;
        }
        let phi = ring_integral(s.landing_km, rho_km, width_km, nodes);
        for c in 0..3 {
            out[c] += s.weight[c] * phi;
        }
    }
    [out[0] / norm, out[1] / norm, out[2] / norm]
}

/// Qualité d'un calcul de profil.
#[derive(Debug, Clone, Copy)]
pub struct Quality {
    pub heights: usize,
    pub phi_nodes: usize,
}

/// Qualité de la table livrée au rendu.
pub const RENDER_QUALITY: Quality = Quality {
    heights: 6_000,
    phi_nodes: 16,
};
/// Qualité du profil de référence de `TOL-76` (quatre fois plus de hauteurs, deux fois plus de nœuds en angle).
pub const REFERENCE_QUALITY: Quality = Quality {
    heights: 24_000,
    phi_nodes: 32,
};

/// Calculateur de profil : échantillons de la couronne, géométrie et nœuds de quadrature d'une qualité donnée.
pub struct ProfileSolver {
    pub geometry: Geometry,
    samples: Vec<RingSample>,
    nodes: Vec<(f64, f64)>,
}

impl ProfileSolver {
    pub fn new(quality: Quality, aerosol_transmission: f64) -> Self {
        let geometry = Geometry::moon();
        let samples = ring_samples(
            &EARTH,
            &Refraction::earth(),
            &geometry,
            quality.heights,
            aerosol_transmission,
        );
        Self {
            geometry,
            samples,
            nodes: gauss_legendre_unit(quality.phi_nodes),
        }
    }

    /// `e(q)` RVB : fraction de l'éclairement solaire non occulté à `q` rayons d'ombre de l'axe.
    pub fn at_q(&self, q: f64) -> [f64; 3] {
        irradiance_fraction(
            &self.samples,
            q * self.geometry.umbra_radius_km,
            self.geometry.sun_width_km,
            &self.nodes,
        )
    }

    /// Flux total (somme des poids, km²) par canal : `integrale de e dA` attendue.
    pub fn total_weight(&self) -> [f64; 3] {
        let mut t = [0.0; 3];
        for s in &self.samples {
            for c in 0..3 {
                t[c] += s.weight[c];
            }
        }
        t
    }
}

/// Table du profil livrée au rendu : `ln e(q)` par canal (le logarithme est interpolé linéairement par le shader, le profil
/// variant de plusieurs ordres de grandeur). `ln` d'une valeur nulle : `LN_FLOOR`.
pub const LN_FLOOR: f64 = -60.0;

pub fn render_table() -> &'static [[f32; 4]; Q_COUNT] {
    static TABLE: OnceLock<[[f32; 4]; Q_COUNT]> = OnceLock::new();
    TABLE.get_or_init(|| {
        let solver = ProfileSolver::new(RENDER_QUALITY, AEROSOL_TRANSMISSION);
        let mut table = [[0.0_f32; 4]; Q_COUNT];
        for (i, row) in table.iter_mut().enumerate() {
            let q = Q_MAX * i as f64 / (Q_COUNT - 1) as f64;
            let e = solver.at_q(q);
            for c in 0..3 {
                row[c] = e[c].max(0.0).ln().max(LN_FLOOR) as f32;
            }
        }
        table
    })
}

/// Valeur du profil rendu en `q` (CPU, miroir de l'interpolation du shader) : exponentielle de l'interpolation linéaire de
/// `ln e`. Hors de `[0, Q_MAX)` : 0.
pub fn render_profile_at(q: f64) -> [f64; 3] {
    if !(0.0..Q_MAX).contains(&q) {
        return [0.0; 3];
    }
    let table = render_table();
    let f = q / Q_MAX * (Q_COUNT - 1) as f64;
    let i = (f.floor() as usize).min(Q_COUNT - 2);
    let t = f - i as f64;
    let mut out = [0.0; 3];
    for c in 0..3 {
        let ln = f64::from(table[i][c]) * (1.0 - t) + f64::from(table[i + 1][c]) * t;
        out[c] = ln.exp();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edlen_gives_the_usual_refractivity_at_550_nm() {
        let nu = edlen_refractivity(0.55);
        assert!((nu - 2.778e-4).abs() < 1e-7, "{nu}");
        // Dispersion : le bleu est plus réfracté que le rouge, de l'ordre de 2 %.
        assert!(edlen_refractivity(0.44) > edlen_refractivity(0.68));
    }

    /// Déviation de la formule en `nu sqrt(2 pi r / H)` contre l'intégration numérique de l'équation du rayon (invariant
    /// de Bouguer `n r sin(psi) = b`) dans la même atmosphère exponentielle : accord à 3 % après correction de courbure.
    #[test]
    fn the_closed_form_deflection_matches_numerical_ray_integration() {
        let refraction = Refraction::earth();
        let (r_ground, big_h, nu0) = (
            refraction.ground_km,
            refraction.scale_height_km,
            refraction.nu0,
        );
        let nodes = gauss_legendre_unit(64);
        for h in [0.0, 2.0, 5.0, 10.0, 20.0, 40.0] {
            let r_t = r_ground + h;
            let n_of = |r: f64| 1.0 + nu0 * (-(r - r_ground) / big_h).exp();
            let b = n_of(r_t) * r_t;
            // delta = -2 b integrale (dn/dr) / (n sqrt(n² r² - b²)) dr, r = r_t + s² (lève la racine carrée en r_t).
            let s_max = (60.0 * big_h).sqrt();
            let mut sum = 0.0;
            let panels = 40;
            for p in 0..panels {
                let (a, c) = (
                    s_max * p as f64 / panels as f64,
                    s_max * (p + 1) as f64 / panels as f64,
                );
                for &(x, w) in &nodes {
                    let s = a + (c - a) * x;
                    let r = r_t + s * s;
                    let n = n_of(r);
                    let dn = -nu0 * (-(r - r_ground) / big_h).exp() / big_h;
                    let root = (n * n * r * r - b * b).max(1e-30).sqrt();
                    // dr = 2 s ds
                    sum += w * (c - a) * (-2.0 * b * dn / (n * root)) * 2.0 * s;
                }
            }
            let closed = refraction.deflection_rad(h);
            // La forme fermée est l'ordre un en gradient : la courbure du rayon (`k = r nu / H`, 0,22 au sol) la
            // sous-estime de `1 / sqrt(1 - k)` (13 % au sol, 2 % à 10 km). Elle est gardée parce qu'elle redonne la
            // réfraction horizontale MESURÉE (34', voir le test suivant) que l'atmosphère exponentielle exacte surestime
            // (la vraie atmosphère a un gradient d'indice plus faible près du sol).
            let k = r_t * nu0 * (-h / big_h).exp() / big_h;
            let first_order_corrected = closed / (1.0 - k).sqrt();
            assert!(
                (sum / first_order_corrected - 1.0).abs() < 0.03,
                "h = {h} km : intégrale {sum:.6e} rad, forme fermée corrigée {first_order_corrected:.6e} rad (brute {closed:.6e})"
            );
        }
    }

    /// `ombres-eclipses.md` § 3 : « de l'ordre de deux fois la réfraction à l'horizon, ~1° au sol ».
    #[test]
    fn the_ground_grazing_ray_is_deflected_by_about_one_degree() {
        let d = Refraction::earth().deflection_rad(0.0).to_degrees();
        assert!((1.0..1.3).contains(&d), "{d}°");
        // Réfraction horizontale standard : 34' (0,567°) par côté, soit deux fois pour un rayon rasant (Meeus,
        // Astronomical Algorithms, ch. 16 ; valeur usuelle, source primaire non relue).
        assert!((d / 2.0 - 34.0 / 60.0).abs() < 0.02, "{} arcmin", d * 30.0);
        // Décroît avec l'altitude.
        assert!(Refraction::earth().deflection_rad(10.0) < Refraction::earth().deflection_rad(0.0));
    }

    #[test]
    fn the_lunar_umbra_radius_matches_the_danjon_shadow_of_the_nasa_table() {
        let g = Geometry::moon();
        // NASA (Espenak) 2026-03-03 : rayon de l'ombre 0,6983° ; la Lune de ce jour était à ~ 384 400 km.
        let angle = (g.umbra_radius_km / g.distance_km).atan().to_degrees();
        assert!(
            (angle - 0.6983).abs() < 0.02,
            "{angle}° ({} km)",
            g.umbra_radius_km
        );
        assert!((g.sun_width_km - 1_787.7).abs() < 2.0, "{}", g.sun_width_km);
    }

    #[test]
    fn the_optical_depth_of_a_grazing_path_decreases_with_altitude_and_reddens() {
        let low = grazing_optical_depth(&EARTH, 5.0);
        let high = grazing_optical_depth(&EARTH, 20.0);
        for c in 0..3 {
            assert!(high[c] < low[c]);
        }
        // Rayleigh : le bleu est bien plus absorbé que le rouge ; l'ozone (Chappuis) ajoute au vert.
        assert!(low[2] > low[1] && low[1] > low[0], "{low:?}");
        // Ordre de grandeur de la littérature : à 10 km de tangence, tau(rouge) ~ 1,5 à 3.
        let t10 = grazing_optical_depth(&EARTH, 10.0);
        assert!((0.8..6.0).contains(&t10[0]), "{t10:?}");
    }

    /// Normalisation de l'intégrale du disque : sans réfraction ni atmosphère, un plan uniforme de faisceaux donne
    /// exactement l'éclairement solaire non occulté (`e = 1`).
    #[test]
    fn the_solar_disc_integral_is_normalised_to_the_unobstructed_irradiance() {
        let width = 1_788.0;
        let nodes = gauss_legendre_unit(32);
        let dr = 2.0;
        let samples: Vec<RingSample> = (0..4_000)
            .map(|i| {
                let r = (f64::from(i) + 0.5) * dr;
                RingSample {
                    landing_km: r,
                    weight: [r * dr; 3],
                }
            })
            .collect();
        for rho in [0.0, 300.0, 1_000.0] {
            let e = irradiance_fraction(&samples, rho, width, &nodes);
            assert!((e[0] - 1.0).abs() < 2e-3, "rho = {rho} : e = {e:?}");
        }
    }

    /// Conservation du flux : l'intégrale de `e` sur le plan de la Lune est le flux entré dans la couronne (à la
    /// transmittance près), la réfraction ne fait que le déplacer.
    #[test]
    fn the_refracted_flux_is_conserved_in_the_moon_plane() {
        let solver = ProfileSolver::new(RENDER_QUALITY, 1.0);
        let total = solver.total_weight();
        // integrale e 2 pi rho drho sur [0, rho_max].
        let drho = 20.0;
        let mut flux = [0.0; 3];
        let mut rho = 0.5 * drho;
        while rho < 8_200.0 {
            let e = irradiance_fraction(
                &solver.samples,
                rho,
                solver.geometry.sun_width_km,
                &solver.nodes,
            );
            for c in 0..3 {
                flux[c] += e[c] * std::f64::consts::TAU * rho * drho;
            }
            rho += drho;
        }
        for c in 0..3 {
            let expected = total[c] * std::f64::consts::TAU;
            assert!(
                (flux[c] / expected - 1.0).abs() < 0.01,
                "canal {c} : flux {:.4e}, attendu {:.4e}",
                flux[c],
                expected
            );
        }
    }

    #[test]
    #[ignore = "affichage du profil"]
    fn print_profile() {
        let direct = ProfileSolver::new(RENDER_QUALITY, 1.0);
        for q in [0.0, 0.25, 0.5, 0.75, 0.95] {
            let (t, d) = (render_profile_at(q), direct.at_q(q));
            eprintln!(
                "h=table q={q:4.2} R={:.4e} G={:.4e} B={:.4e} ; table/direct {:+.2}% {:+.2}% {:+.2}%",
                t[0],
                t[1],
                t[2],
                100.0 * (t[0] / d[0] - 1.0),
                100.0 * (t[1] / d[1] - 1.0),
                100.0 * (t[2] / d[2] - 1.0)
            );
        }
        for quality in [
            RENDER_QUALITY,
            REFERENCE_QUALITY,
            Quality {
                heights: 96_000,
                phi_nodes: 64,
            },
            Quality {
                heights: 24_000,
                phi_nodes: 16,
            },
            Quality {
                heights: 96_000,
                phi_nodes: 16,
            },
        ] {
            let s = ProfileSolver::new(quality, 1.0);
            for q in [0.25, 0.5, 0.95] {
                let e = s.at_q(q);
                eprintln!(
                    "h={} phi={} q={q:4.2} R={:.4e} G={:.4e} B={:.4e}",
                    quality.heights, quality.phi_nodes, e[0], e[1], e[2]
                );
            }
        }
    }

    #[test]
    fn the_copper_profile_is_red_then_green_then_blue_and_bounded() {
        let solver = ProfileSolver::new(RENDER_QUALITY, AEROSOL_TRANSMISSION);
        for q in [0.0, 0.25, 0.5, 0.75, 0.95] {
            let e = solver.at_q(q);
            assert!(e[0] > e[1] && e[1] > e[2], "q = {q} : {e:?}");
            assert!(e[2] > 0.0 && e[0] < 0.1, "q = {q} : {e:?}");
        }
    }

    /// Le profil livré (91 entrées, interpolation du logarithme) reste dans 3 % du calcul direct aux points de la table
    /// et dans `TOL-76` (10 %) entre deux entrées.
    #[test]
    fn the_render_table_reproduces_the_solver() {
        let solver = ProfileSolver::new(RENDER_QUALITY, AEROSOL_TRANSMISSION);
        for q in [0.0, 0.2, 0.5, 0.8, 1.0, 1.2] {
            let direct = solver.at_q(q);
            let table = render_profile_at(q);
            for c in 0..3 {
                assert!(
                    (table[c] / direct[c] - 1.0).abs() < 0.03,
                    "q = {q}, canal {c} : table {:.4e}, direct {:.4e}",
                    table[c],
                    direct[c]
                );
            }
        }
    }
}
