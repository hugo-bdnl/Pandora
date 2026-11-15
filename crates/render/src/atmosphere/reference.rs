//! Référence du banc B6 : transfert radiatif de l'atmosphère résolu par Monte Carlo (suivi de Woodcock avec estimation
//! de l'événement suivant vers le Soleil), tous ordres de diffusion, mêmes coefficients, mêmes fonctions de phase et même albédo
//! du sol que le rendu. C'est la solution exacte de l'équation que le modèle de Bruneton et Neyret (2008, 2017) discrétise par
//! ordres successifs dans des tables 4D ; elle remplace ici la réimplémentation de Bruneton (non portée : voir le
//! rapport R2, option ouverte). Sol lambertien d'albédo `AtmosphereDef::ground_albedo`. Code de banc, non utilisé par le rendu.

use glam::DVec3;

use super::AtmosphereDef;

struct Rng(u64);

impl Rng {
    /// SplitMix64.
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniforme dans [0, 1).
    fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn ozone(def: &AtmosphereDef, h: f64) -> f64 {
    (1.0 - (h - f64::from(def.ozone_center_km)).abs() / f64::from(def.ozone_half_width_km)).max(0.0)
}

/// (Rayleigh diffusion, Mie diffusion, extinction totale) en 1/km, canal `c`, altitude `h` km.
fn coefficients(def: &AtmosphereDef, c: usize, h: f64) -> (f64, f64, f64) {
    let r = f64::from(def.rayleigh_scattering_per_km[c])
        * (-h / f64::from(def.rayleigh_scale_height_km)).exp();
    let m_density = (-h / f64::from(def.mie_scale_height_km)).exp();
    let m = f64::from(def.mie_scattering_per_km) * m_density;
    let m_ext = f64::from(def.mie_extinction_per_km) * m_density;
    let o = f64::from(def.ozone_absorption_per_km[c]) * ozone(def, h);
    (r, m, r + m_ext + o)
}

fn rayleigh_phase(c: f64) -> f64 {
    3.0 / (16.0 * std::f64::consts::PI) * (1.0 + c * c)
}

fn mie_phase(g: f64, c: f64) -> f64 {
    3.0 / (8.0 * std::f64::consts::PI) * (1.0 - g * g) / (2.0 + g * g) * (1.0 + c * c)
        / (1.0 + g * g - 2.0 * g * c).powf(1.5)
}

/// Distance du premier point de la demi-droite sur la sphère de rayon `radius` (`None` : pas de point devant `o`).
fn sphere_entry(o: DVec3, d: DVec3, radius: f64) -> Option<f64> {
    let b = o.dot(d);
    let p = o - d * b;
    let h2 = radius * radius - p.length_squared();
    if h2 < 0.0 {
        return None;
    }
    let t = -b - h2.sqrt();
    (t >= 0.0).then_some(t)
}

/// Distance de sortie de la sphère de rayon `radius` depuis un point intérieur.
fn sphere_exit(o: DVec3, d: DVec3, radius: f64) -> f64 {
    let b = o.dot(d);
    let p = o - d * b;
    (-b + (radius * radius - p.length_squared()).max(0.0).sqrt()).max(0.0)
}

fn sun_transmittance(def: &AtmosphereDef, c: usize, pos: DVec3, sun: DVec3) -> f64 {
    let ground = f64::from(def.ground_radius_km);
    if sphere_entry(pos, sun, ground).is_some() {
        return 0.0;
    }
    let length = sphere_exit(pos, sun, f64::from(def.top_radius_km));
    let steps = 48;
    let dt = length / f64::from(steps);
    let mut tau = 0.0;
    for i in 0..steps {
        let p = pos + sun * ((f64::from(i) + 0.5) * dt);
        tau += coefficients(def, c, p.length() - ground).2 * dt;
    }
    (-tau).exp()
}

/// Direction de diffusion d'angle `cos_theta` autour de `d`, azimut uniforme.
fn rotate_about(d: DVec3, cos_theta: f64, rng: &mut Rng) -> DVec3 {
    let sin_theta = (1.0 - cos_theta * cos_theta).max(0.0).sqrt();
    let phi = 2.0 * std::f64::consts::PI * rng.unit();
    let helper = if d.x.abs() < 0.9 { DVec3::X } else { DVec3::Y };
    let u = d.cross(helper).normalize();
    let v = d.cross(u);
    d * cos_theta + u * (sin_theta * phi.cos()) + v * (sin_theta * phi.sin())
}

fn sample_rayleigh_cos(rng: &mut Rng) -> f64 {
    loop {
        let c = 2.0 * rng.unit() - 1.0;
        if 2.0 * rng.unit() < 1.0 + c * c {
            return c;
        }
    }
}

/// Cornette-Shanks : proposition Henyey-Greenstein, acceptation `(1 + c²) / 2`.
fn sample_mie_cos(g: f64, rng: &mut Rng) -> f64 {
    loop {
        let u = rng.unit();
        let c = (1.0 + g * g - ((1.0 - g * g) / (1.0 - g + 2.0 * g * u)).powi(2)) / (2.0 * g);
        if rng.unit() < 0.5 * (1.0 + c * c) {
            return c;
        }
    }
}

fn one_path(
    def: &AtmosphereDef,
    c: usize,
    origin: DVec3,
    dir: DVec3,
    sun: DVec3,
    majorant: f64,
    rng: &mut Rng,
) -> f64 {
    let (ground, top) = (
        f64::from(def.ground_radius_km),
        f64::from(def.top_radius_km),
    );
    let g = f64::from(def.mie_g);
    let mut pos = origin;
    let mut d = dir;
    if pos.length() > top {
        match sphere_entry(pos, d, top) {
            Some(t) => pos += d * t,
            None => return 0.0,
        }
    }
    let mut contribution = 0.0;
    loop {
        let t = -(1.0 - rng.unit()).ln() / majorant;
        let to_top = sphere_exit(pos, d, top);
        let to_ground = sphere_entry(pos, d, ground);
        if let Some(tg) = to_ground.filter(|&tg| t >= tg) {
            // Sol lambertien : réflexion directe de l'éclairement solaire (estimation vers le Soleil), puis rebond de
            // probabilité égale à l'albédo, direction pondérée par le cosinus.
            if tg >= to_top {
                return contribution;
            }
            let normal = (pos + d * tg).normalize();
            let surface = normal * (ground + 1.0e-6);
            let albedo = f64::from(def.ground_albedo);
            let cos_sun = normal.dot(sun);
            if cos_sun > 0.0 {
                contribution += albedo * cos_sun / std::f64::consts::PI
                    * sun_transmittance(def, c, surface, sun);
            }
            if rng.unit() >= albedo {
                return contribution;
            }
            let u = rng.unit();
            let phi = 2.0 * std::f64::consts::PI * rng.unit();
            let (sin_t, cos_t) = (u.sqrt(), (1.0 - u).sqrt());
            let helper = if normal.x.abs() < 0.9 {
                DVec3::X
            } else {
                DVec3::Y
            };
            let a = normal.cross(helper).normalize();
            let b = normal.cross(a);
            d = normal * cos_t + a * (sin_t * phi.cos()) + b * (sin_t * phi.sin());
            pos = surface;
            continue;
        }
        if t >= to_top {
            return contribution;
        }
        pos += d * t;
        let h = pos.length() - ground;
        let (rs, ms, ext) = coefficients(def, c, h);
        if rng.unit() * majorant >= ext {
            continue; // collision nulle
        }
        let cos_view_sun = d.dot(sun);
        let sun_t = sun_transmittance(def, c, pos, sun);
        contribution +=
            (rs * rayleigh_phase(cos_view_sun) + ms * mie_phase(g, cos_view_sun)) / ext * sun_t;
        if rng.unit() * ext >= rs + ms {
            return contribution; // absorption
        }
        let cos_theta = if rng.unit() * (rs + ms) < rs {
            sample_rayleigh_cos(rng)
        } else {
            sample_mie_cos(g, rng)
        };
        d = rotate_about(d, cos_theta, rng);
    }
}

/// Luminance (par unité d'éclairement solaire, sr⁻¹) reçue en `origin` (km, centre de la planète à l'origine) dans la
/// direction `dir` (unitaire), Soleil dans la direction `sun` (unitaire), RVB. `paths` chemins par canal.
pub fn radiance(
    def: &AtmosphereDef,
    origin: DVec3,
    dir: DVec3,
    sun: DVec3,
    paths: u32,
    seed: u64,
) -> [f64; 3] {
    radiance_with_error(def, origin, dir, sun, paths, seed).0
}

/// Comme `radiance`, avec l'ERREUR-TYPE de la moyenne par canal (écart-type des chemins / racine de `paths`, mêmes unités) :
/// le banc B6 refuse un cas dont le bruit de la référence masque l'écart mesuré.
pub fn radiance_with_error(
    def: &AtmosphereDef,
    origin: DVec3,
    dir: DVec3,
    sun: DVec3,
    paths: u32,
    seed: u64,
) -> ([f64; 3], [f64; 3]) {
    let mut mean = [0.0; 3];
    let mut sigma = [0.0; 3];
    for c in 0..3 {
        let majorant = (0..=100)
            .map(|h| coefficients(def, c, f64::from(h)).2)
            .fold(0.0, f64::max)
            * 1.05;
        let mut rng = Rng(seed.wrapping_add(0x1234_5678 * (c as u64 + 1)));
        let (mut sum, mut sum_sq) = (0.0, 0.0);
        for _ in 0..paths {
            let x = one_path(def, c, origin, dir, sun, majorant, &mut rng);
            sum += x;
            sum_sq += x * x;
        }
        let n = f64::from(paths);
        mean[c] = sum / n;
        let variance = (sum_sq / n - mean[c] * mean[c]).max(0.0);
        sigma[c] = (variance / n).sqrt();
    }
    (mean, sigma)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atmosphere::EARTH;

    #[test]
    fn the_reference_gives_a_blue_sky_brighter_near_the_sun_and_black_without_atmosphere_on_the_path()
     {
        let origin = DVec3::new(0.0, f64::from(EARTH.ground_radius_km) + 0.5, 0.0);
        let sun = DVec3::new(0.5, 0.866, 0.0).normalize();
        let zenith = radiance(&EARTH, origin, DVec3::Y, sun, 4000, 1);
        // Ciel de midi : le bleu domine le rouge (diffusion de Rayleigh en lambda^-4).
        assert!(zenith[2] > 1.5 * zenith[0], "{zenith:?}");
        // Une direction qui rase le sol vers l'espace sans atmosphère à traverser est noire : caméra au-dessus du sommet.
        let space = DVec3::new(0.0, f64::from(EARTH.top_radius_km) + 50.0, 0.0);
        assert_eq!(radiance(&EARTH, space, DVec3::Y, sun, 100, 2), [0.0; 3]);
    }

    #[test]
    fn the_standard_error_shrinks_as_one_over_the_square_root_of_the_paths() {
        let origin = DVec3::new(0.0, f64::from(EARTH.ground_radius_km) + 0.5, 0.0);
        let sun = DVec3::new(0.5, 0.866, 0.0).normalize();
        let dir = DVec3::new(1.0, 0.3, 0.0).normalize();
        let (m1, s1) = radiance_with_error(&EARTH, origin, dir, sun, 4_000, 3);
        let (m4, s4) = radiance_with_error(&EARTH, origin, dir, sun, 64_000, 3);
        for c in 0..3 {
            assert!(s1[c] > 0.0 && s4[c] > 0.0);
            let ratio = s1[c] / s4[c];
            assert!((3.0..5.5).contains(&ratio), "canal {c} : {ratio}");
            // Les deux moyennes sont compatibles à 4 erreurs-types.
            assert!((m1[c] - m4[c]).abs() < 4.0 * s1[c], "canal {c}");
        }
    }

    #[test]
    fn mie_and_rayleigh_samplers_follow_their_phase_functions() {
        let mut rng = Rng(7);
        let n = 200_000;
        let mean_r: f64 = (0..n).map(|_| sample_rayleigh_cos(&mut rng)).sum::<f64>() / f64::from(n);
        assert!(mean_r.abs() < 0.01, "{mean_r}");
        // <cos> de Cornette-Shanks : intégrale numérique de c p(c).
        let g = 0.8;
        let steps = 200_000;
        let (mut num, mut den) = (0.0, 0.0);
        for i in 0..steps {
            let c = -1.0 + 2.0 * (f64::from(i) + 0.5) / f64::from(steps);
            let p = mie_phase(g, c);
            num += c * p;
            den += p;
        }
        let expected = num / den;
        let mean_m: f64 = (0..n).map(|_| sample_mie_cos(g, &mut rng)).sum::<f64>() / f64::from(n);
        assert!(
            (mean_m - expected).abs() < 0.01,
            "{mean_m} contre {expected}"
        );
    }
}
