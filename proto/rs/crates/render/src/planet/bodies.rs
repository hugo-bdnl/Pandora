//! Données par corps envoyées au shader des planètes (calculées en f64 sur le CPU, lecture seule de l'état).
//!
//! Albédos : albédo de BOND (fraction de l'énergie incidente réfléchie, toutes longueurs d'onde et angles), NASA NSSDC
//! Planetary Fact Sheets (<https://nssdc.gsfc.nasa.gov/planetary/factsheet/>) : Mercure 0,068 ; Vénus 0,77 ;
//! Mars 0,250 ; Jupiter 0,343 ; Saturne 0,342 ; Uranus 0,300 ; Neptune 0,290 ; Pluton 0,72 ; Terre 0,294 ; Lune 0,11.
//! Les trois astéroïdes n'ont pas d'albédo de Bond publié dans cette source : on utilise l'albédo GÉOMÉTRIQUE
//! (JPL SBDB) Cérès 0,090 ; Pallas 0,159 ; Vesta 0,423 (écart signalé dans le rapport).

use bytemuck::{Pod, Zeroable};
use glam::{DMat3, DVec3};
use pandora_coords::UniversePos;

use crate::atmosphere::frame::{ASTRONOMICAL_UNIT_M, SOLAR_IRRADIANCE_AT_1_AU, solar_irradiance};
use crate::pass::{BodyInput, FrameInputs};

/// Nombre maximal de corps (taille du tableau uniforme du shader).
pub const MAX_BODIES: usize = 32;
/// Rayon minimal apparent d'un corps (px) : en dessous, il est dessiné comme un disque de ce rayon (« gonflé ») dont la
/// luminance est réduite du rapport des aires (R / R_eff)^2, de sorte que le flux intégré reste celui du corps réel. La
/// couverture de bord est analytique ; le biais de cette couverture est corrigé par `coverage_area_factor`. Le flux
/// total ne dépend du décalage sous le pixel qu'à ±10 % près (test GPU `subpixel_body_flux_is_stable`).
///
/// Éclairement, par taille apparente r du corps :
/// - r < 0,75 px (gonflé) : le terme de Lambert est remplacé par sa moyenne sur le disque, calculée sur le CPU
///   (`mean_lambert_cosine`), car quelques pixels ne représentent pas la phase ; mélange additif, alpha 0, sans écriture
///   de profondeur (voir `pass.rs`) ;
/// - 0,75 <= r < `AVERAGED_LIGHT_BELOW_PX` : même éclairement moyen, disque résolu (mélange alpha, profondeur écrite) ;
/// - r >= `AVERAGED_LIGHT_BELOW_PX` : éclairement par pixel (terminateur visible), flux renormalisé par le CPU sur la
///   grille de pixels réelle (`lit_flux_normalisation`) pour suivre la loi de phase de Lambert.
pub const MIN_RADIUS_PX: f64 = 0.75;
/// Au-delà de ce rayon apparent (px), le rapport de normalisation de l'éclairement n'est plus calculé (il vaut 1 à
/// mieux que 0,3 %) : le coût CPU de l'échantillonnage de la grille de pixels reste borné.
const NORMALISATION_MAX_PX: f64 = 24.0;
/// Rayon apparent (px) sous lequel l'éclairement moyen reste utilisé même pour un disque résolu : un disque de moins de
/// 3 px de diamètre n'a pas de terminateur lisible, et la grille de pixels ne l'échantillonne pas (un croissant de 150
/// degrés peut ne couvrir aucun centre de pixel).
pub const AVERAGED_LIGHT_BELOW_PX: f64 = 1.5;
/// Bornes du rapport de normalisation (un croissant que la grille de pixels échantillonne à peine ne doit pas produire
/// un facteur démesuré).
const NORMALISATION_RANGE: (f64, f64) = (0.1, 10.0);

/// Rapport entre l'aire d'un disque de rayon `r_px` (px) et la somme des couvertures de bord analytiques (rampe linéaire
/// de 1 px de large centrée sur le bord, saturée à 1, aire = pi (r^2 + 1/12)) : r^2 / (r^2 + 1/12). Appliqué à tous les
/// disques (0,871 à 0,75 px, 0,992 à 3 px, > 0,999 à 10 px), il rend le flux continu au passage du rayon minimal. Sans lui, le flux
/// serait trop fort de 15 % à 0,75 px (+10 % à +23 % selon la position sous le pixel).
pub fn coverage_area_factor(r_px: f64) -> f64 {
    r_px * r_px / (r_px * r_px + 1.0 / 12.0)
}

/// Albédo de Bond de la Lune, cible de la normalisation de la texture (NASA NSSDC).
pub const MOON_BOND_ALBEDO: f64 = 0.11;

/// Type de rendu d'un corps (valeurs lues par le shader).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyKind {
    Generic = 0,
    Earth = 1,
    Moon = 2,
    Sun = 3,
}

/// Aspect d'un corps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodyStyle {
    pub kind: BodyKind,
    pub albedo: f64,
}

/// Aspect du corps `id`, `None` s'il est inconnu.
pub fn style_of(id: &str) -> Option<BodyStyle> {
    let (kind, albedo) = match id {
        "sun" => (BodyKind::Sun, 0.0),
        "earth" => (BodyKind::Earth, 0.294),
        "moon" => (BodyKind::Moon, MOON_BOND_ALBEDO),
        "mercury" => (BodyKind::Generic, 0.068),
        "venus" => (BodyKind::Generic, 0.77),
        "mars" => (BodyKind::Generic, 0.250),
        "jupiter" => (BodyKind::Generic, 0.343),
        "saturn" => (BodyKind::Generic, 0.342),
        "uranus" => (BodyKind::Generic, 0.300),
        "neptune" => (BodyKind::Generic, 0.290),
        "pluto" => (BodyKind::Generic, 0.72),
        "ceres" => (BodyKind::Generic, 0.090),
        "pallas" => (BodyKind::Generic, 0.159),
        "vesta" => (BodyKind::Generic, 0.423),
        _ => return None,
    };
    Some(BodyStyle { kind, albedo })
}

/// Intégrale de phase de Lambert normalisée à 1 en opposition : (sin a + (pi - a) cos a) / pi, `a` = angle de phase
/// (angle Soleil - corps - observateur, rad). Référence : Russell 1916 ; Sobolev, « Light scattering in planetary
/// atmospheres », 1975 (sphère lambertienne).
pub fn lambert_phase_integral(phase_rad: f64) -> f64 {
    (phase_rad.sin() + (std::f64::consts::PI - phase_rad) * phase_rad.cos()) / std::f64::consts::PI
}

/// Cosinus d'incidence moyen sur le disque projeté d'une sphère lambertienne vue sous l'angle de phase `phase_rad` :
/// (2/3) * phi(a). À a = 0, l'intégrale de mu^2 sur le disque (2 pi R^2 / 3) divisée par l'aire pi R^2 vaut 2/3.
pub fn mean_lambert_cosine(phase_rad: f64) -> f64 {
    2.0 / 3.0 * lambert_phase_integral(phase_rad)
}

/// Luminance moyenne du disque solaire (unités de la scène), avec E(1 UA) = pi : L = E d^2 / (pi R^2).
pub fn sun_mean_radiance(sun_radius_m: f64) -> f64 {
    let ratio = ASTRONOMICAL_UNIT_M / sun_radius_m;
    SOLAR_IRRADIANCE_AT_1_AU / std::f64::consts::PI * ratio * ratio
}

/// Structure uniforme d'un corps (8 vecteurs de 16 octets) : voir `planets.part.wgsl`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct BodyData {
    pub center_dist: [f32; 4],
    pub sphere: [f32; 4],
    pub sun_dir_e: [f32; 4],
    pub rot0: [f32; 4],
    pub rot1: [f32; 4],
    pub rot2: [f32; 4],
    pub albedo_misc: [f32; 4],
    pub reserved: [f32; 4],
}

impl BodyData {
    /// Vrai si le disque est gonflé au rayon minimal (corps sub-pixel : mélange additif, sans profondeur).
    pub fn is_inflated(&self) -> bool {
        self.reserved[0] > 0.5
    }
}

/// Normalisations des textures (rapport entre la cible et la moyenne de la texture).
#[derive(Debug, Clone, Copy)]
pub struct TextureNorms {
    pub moon: f64,
    pub sun: f64,
}

fn v4(v: DVec3, w: f64) -> [f32; 4] {
    [v.x as f32, v.y as f32, v.z as f32, w as f32]
}

/// Rapport entre le flux de Lambert attendu, (2/3) phi(a) pi r^2 (r en px), et la somme `couverture * max(mu, 0)` sur la
/// grille de pixels réelle du disque (même décalage sous le pixel, mêmes couvertures de bord, `mu` calculé comme dans le
/// shader). Absorbe le biais de couverture de bord et l'erreur d'échantillonnage du terminateur. 1 si le disque est trop
/// grand, hors champ arrière ou sans lumière échantillonnée.
fn lit_flux_normalisation(
    frame: &FrameInputs<'_>,
    size: [u32; 2],
    c_hat: DVec3,
    dist: f64,
    radius_m: f64,
    sun_dir: DVec3,
    pixel_angle: f64,
) -> f64 {
    let alpha = (radius_m / dist).min(1.0).asin();
    let r_px = alpha / pixel_angle;
    if r_px > NORMALISATION_MAX_PX {
        return 1.0;
    }
    let view = frame.camera.view;
    let rows = [view.row(0), view.row(1), view.row(2)]
        .map(|r| DVec3::new(r.x.into(), r.y.into(), r.z.into()));
    let (tan_x, tan_y) = (
        1.0 / f64::from(frame.camera.proj.x_axis.x),
        1.0 / f64::from(frame.camera.proj.y_axis.y),
    );
    let (w, h) = (f64::from(size[0].max(1)), f64::from(size[1].max(1)));
    // Projection du centre : v = R c (rotation de la vue).
    let v = DVec3::new(rows[0].dot(c_hat), rows[1].dot(c_hat), rows[2].dot(c_hat));
    if v.z >= 0.0 {
        return 1.0;
    }
    let centre = (
        (v.x / -v.z / tan_x * 0.5 + 0.5) * w,
        (0.5 - v.y / -v.z / tan_y * 0.5) * h,
    );
    let sphere_h = (dist - radius_m) * (dist + radius_m) / (dist * dist);
    let reach = (r_px + 2.0).ceil();
    let (mut sampled, mut extent) = (0.0, 0);
    for iy in -(reach as i64)..=(reach as i64) {
        for ix in -(reach as i64)..=(reach as i64) {
            let (x, y) = (
                centre.0.floor() + ix as f64 + 0.5,
                centre.1.floor() + iy as f64 + 0.5,
            );
            let ndc = (x / w * 2.0 - 1.0, 1.0 - y / h * 2.0);
            let raw = DVec3::new(ndc.0 * tan_x, ndc.1 * tan_y, -1.0);
            let d = (rows[0] * raw.x + rows[1] * raw.y + rows[2] * raw.z).normalize();
            let cos_t = c_hat.dot(d);
            if cos_t <= 0.0 {
                continue;
            }
            let theta = c_hat.cross(d).length().atan2(cos_t);
            let coverage = (0.5 - (theta - alpha) / pixel_angle).clamp(0.0, 1.0);
            if coverage <= 0.0 {
                continue;
            }
            extent += 1;
            let tc = cos_t.max(1.0e-4);
            let tau = sphere_h / (tc + (tc * tc - sphere_h).max(0.0).sqrt());
            let n = (d * tau - c_hat).normalize();
            // Angle solide du pixel relatif à celui du centre : cos^3 de l'angle hors axe = 1 / |raw|^3. Sans ce poids, un
            // disque hors axe (plus de pixels, plus petits) verrait son flux sous-estimé de ~cos^3.
            let solid_angle = raw.length().powi(-3);
            sampled += coverage * solid_angle * n.dot(sun_dir).max(0.0);
        }
    }
    let phase = sun_dir.dot(-c_hat).clamp(-1.0, 1.0).acos();
    let expected = mean_lambert_cosine(phase) * std::f64::consts::PI * r_px * r_px;
    if extent == 0 || sampled < 1.0e-6 || expected < 1.0e-9 {
        return 1.0;
    }
    (expected / sampled).clamp(NORMALISATION_RANGE.0, NORMALISATION_RANGE.1)
}

/// Calcule les données d'un corps vu par la caméra ; `None` si le corps est inconnu ou si la caméra est dedans.
fn body_data(
    body: &BodyInput<'_>,
    style: BodyStyle,
    frame: &FrameInputs<'_>,
    sun: Option<&BodyInput<'_>>,
    pixel_angle: f64,
    size: [u32; 2],
    norms: TextureNorms,
) -> Option<(f64, BodyData)> {
    let to_body = UniversePos::sub(body.position, frame.camera.position);
    let dist = to_body.length();
    if dist <= body.radius_m * (1.0 + 1.0e-9) {
        return None;
    }
    let c_hat = to_body / dist;
    // Rayon effectif : disque minimal de 0,75 px, flux conservé.
    let min_radius = MIN_RADIUS_PX * pixel_angle * dist;
    let inflated = body.radius_m < min_radius;
    let real_px = (body.radius_m / dist).min(1.0).asin() / pixel_angle;
    let radius = if inflated { min_radius } else { body.radius_m };
    let averaged = inflated || real_px < AVERAGED_LIGHT_BELOW_PX;
    let tangent = ((dist - radius) * (dist + radius)).max(0.0).sqrt();
    let h = (dist - radius) * (dist + radius) / (dist * dist);
    let alpha = radius.atan2(tangent);

    let (sun_dir, irradiance) = match sun {
        Some(s) if style.kind != BodyKind::Sun => {
            let to_sun = UniversePos::sub(s.position, body.position);
            let d = to_sun.length();
            if d > 0.0 {
                (to_sun / d, solar_irradiance(d))
            } else {
                (DVec3::Z, 0.0)
            }
        }
        _ => (DVec3::Z, 0.0),
    };
    // Facteur de flux : disque gonflé = rapport des aires (luminance réduite) avec le biais de couverture à 0,75 px ;
    // disque résolu = biais de couverture de bord seul. Renormalisation de l'éclairement par pixel (disque résolu éclairé,
    // hors Soleil et hors éclairement moyen) : `lit_scale`, appliqué aux seuls termes éclairés (pas aux lumières de villes).
    let flux = if inflated {
        (body.radius_m / min_radius).powi(2) * coverage_area_factor(MIN_RADIUS_PX)
    } else {
        coverage_area_factor(real_px)
    };
    let lit_scale = if inflated || averaged || style.kind == BodyKind::Sun {
        1.0
    } else {
        lit_flux_normalisation(
            frame,
            size,
            c_hat,
            dist,
            body.radius_m,
            sun_dir,
            pixel_angle,
        )
    };
    // Fraction nocturne du disque vu (loi de phase) : poids moyen des lumières de villes quand l'éclairement est moyen.
    let night_fraction = 0.5 * (1.0 - sun_dir.dot(-c_hat).clamp(-1.0, 1.0));
    let rotation = DMat3::from_quat(body.orientation);
    let (albedo, tex_norm) = match style.kind {
        BodyKind::Sun => (sun_mean_radiance(body.radius_m), norms.sun),
        BodyKind::Moon => (style.albedo, norms.moon),
        _ => (style.albedo, 1.0),
    };
    // Disque petit : cosinus d'incidence moyen (loi de phase de Lambert) au lieu d'un échantillon par pixel. Le Soleil
    // n'a pas de phase : sa moyenne sur le disque vaut 2/3 (assombrissement centre-bord normalisé à 1).
    let mean_cosine = if style.kind == BodyKind::Sun {
        2.0 / 3.0
    } else {
        mean_lambert_cosine((sun_dir.dot(-c_hat)).clamp(-1.0, 1.0).acos())
    };
    let data = BodyData {
        center_dist: v4(c_hat, dist),
        sphere: [
            h as f32,
            alpha as f32,
            style.kind as u32 as f32,
            flux as f32,
        ],
        sun_dir_e: v4(sun_dir, irradiance),
        rot0: v4(rotation.x_axis, 0.0),
        rot1: v4(rotation.y_axis, 0.0),
        rot2: v4(rotation.z_axis, 0.0),
        albedo_misc: [
            albedo as f32,
            tex_norm as f32,
            pixel_angle as f32,
            night_fraction as f32,
        ],
        reserved: [
            f32::from(u8::from(inflated)),
            mean_cosine as f32,
            f32::from(u8::from(averaged)),
            lit_scale as f32,
        ],
    };
    Some((dist, data))
}

/// Données des corps de la frame, du plus lointain au plus proche (ordre de dessin), au plus `MAX_BODIES`.
/// Les identifiants inconnus sont ignorés et retournés pour être signalés.
pub fn build_body_data(
    frame: &FrameInputs<'_>,
    size: [u32; 2],
    norms: TextureNorms,
) -> (Vec<BodyData>, Vec<String>) {
    let tan_y = 1.0 / f64::from(frame.camera.proj.y_axis.y);
    // shortcut: angle d'un pixel pris au centre de l'écran. Hors axe, un pixel couvre un angle plus petit (cos^2) : le
    // rayon minimal de 0,75 px et la rampe de couverture de bord s'y élargissent (de 1 / cos^2 pixels). La luminance est
    // réduite du rapport des angles (R / R_eff)^2, donc le flux reste conservé ; seule la netteté du bord s'en ressent.
    // À corriger avec une projection par pixel si les bords du champ doivent être exacts.
    let pixel_angle = 2.0 * tan_y / f64::from(size[1].max(1));
    let sun = frame.bodies.iter().find(|b| b.id == "sun");
    let mut unknown = Vec::new();
    let mut drawn: Vec<(f64, BodyData)> = Vec::new();
    for body in frame.bodies {
        let Some(style) = style_of(body.id) else {
            unknown.push(body.id.to_string());
            continue;
        };
        if let Some(entry) = body_data(body, style, frame, sun, pixel_angle, size, norms) {
            drawn.push(entry);
        }
    }
    drawn.sort_by(|a, b| b.0.total_cmp(&a.0));
    drawn.truncate(MAX_BODIES);
    (drawn.into_iter().map(|(_, d)| d).collect(), unknown)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pass::CameraInput;
    use glam::{DQuat, Mat4, Vec3, Vec4};

    fn camera(position: UniversePos) -> CameraInput {
        let proj = Mat4::from_cols(
            Vec4::new(1.0 / 1.7, 0.0, 0.0, 0.0),
            Vec4::new(0.0, 1.0, 0.0, 0.0),
            Vec4::new(0.0, 0.0, 0.0, -1.0),
            Vec4::new(0.0, 0.0, 0.05, 0.0),
        );
        CameraInput::new(position, Mat4::IDENTITY, proj, Vec3::NEG_Z, 1.0, 0.05)
    }

    fn body(id: &'static str, position: UniversePos, radius_m: f64) -> BodyInput<'static> {
        BodyInput {
            id,
            position,
            radius_m,
            orientation: DQuat::IDENTITY,
        }
    }

    const NORMS: TextureNorms = TextureNorms {
        moon: 1.0,
        sun: 1.0,
    };

    fn frame<'a>(cam: UniversePos, bodies: &'a [BodyInput<'a>]) -> FrameInputs<'a> {
        FrameInputs {
            frame_index: 0,
            wall_time_s: 0.0,
            t_tdb_s: 0.0,
            camera: camera(cam),
            bodies,
            objects: &[],
        }
    }

    #[test]
    fn module_is_declared() {}

    #[test]
    fn every_scene_body_has_a_style() {
        for id in [
            "sun", "mercury", "venus", "earth", "moon", "mars", "jupiter", "saturn", "uranus",
            "neptune", "pluto", "ceres", "pallas", "vesta",
        ] {
            assert!(style_of(id).is_some(), "{id}");
        }
        assert!(style_of("inconnu").is_none());
    }

    #[test]
    fn sun_radiance_matches_the_irradiance_at_one_au() {
        // E = pi L (R/d)^2 pour un petit disque : on retrouve pi.
        let r = 6.957e8;
        let e = std::f64::consts::PI * sun_mean_radiance(r) * (r / ASTRONOMICAL_UNIT_M).powi(2);
        assert!((e - std::f64::consts::PI).abs() < 1.0e-12);
        let l = sun_mean_radiance(r);
        assert!(l > 4.5e4 && l < 4.7e4, "{l}");
    }

    #[test]
    fn two_metres_above_ground_h_is_exact() {
        let earth = UniversePos::from_meters(DVec3::new(1.0e11, 0.0, 0.0));
        let cam = earth.add(DVec3::new(0.0, 6_371_008.4 + 2.0, 0.0));
        let bodies = [body("earth", earth, 6_371_008.4)];
        let (data, _) = build_body_data(&frame(cam, &bodies), [1920, 1080], NORMS);
        assert_eq!(data.len(), 1);
        let d = 6_371_010.4_f64;
        let expected = (2.0 * (2.0 * 6_371_008.4 + 2.0)) / (d * d);
        assert!((f64::from(data[0].sphere[0]) / expected - 1.0).abs() < 1.0e-6);
    }

    #[test]
    fn distant_bodies_are_inflated_with_conserved_flux() {
        let cam = UniversePos::from_meters(DVec3::ZERO);
        let jupiter = UniversePos::from_meters(DVec3::new(0.0, 0.0, -7.0e11));
        let bodies = [body("jupiter", jupiter, 69_911_000.0)];
        let (data, _) = build_body_data(&frame(cam, &bodies), [1920, 1080], NORMS);
        let flux = data[0].sphere[3];
        assert!(flux < 1.0 && flux > 0.0);
        // Rayon effectif 0,75 px.
        let pixel = 2.0 / 1080.0;
        let alpha = f64::from(data[0].sphere[1]);
        assert!((alpha / (0.75 * pixel) - 1.0).abs() < 1.0e-3, "{alpha}");
    }

    #[test]
    fn lambert_phase_integral_matches_known_values() {
        use std::f64::consts::PI;
        assert!((lambert_phase_integral(0.0) - 1.0).abs() < 1.0e-15);
        assert!((lambert_phase_integral(PI / 2.0) - 1.0 / PI).abs() < 1.0e-15);
        assert!(lambert_phase_integral(PI).abs() < 1.0e-15);
        assert!((mean_lambert_cosine(0.0) - 2.0 / 3.0).abs() < 1.0e-15);
        // Décroissance monotone avec la phase.
        let values: Vec<f64> = (0..=18)
            .map(|i| lambert_phase_integral(f64::from(i) * PI / 18.0))
            .collect();
        assert!(values.windows(2).all(|w| w[1] < w[0]));
    }

    #[test]
    fn inflated_body_carries_the_cpu_phase_cosine() {
        // Mars à 1e12 m (sub-pixel), Soleil à 1 UA de Mars, angle de phase 60 degrés.
        let cam = UniversePos::from_meters(DVec3::ZERO);
        let mars = DVec3::new(0.0, 0.0, -1.0e12);
        let phase = 60.0_f64.to_radians();
        let sun = mars + ASTRONOMICAL_UNIT_M * DVec3::new(0.0, phase.sin(), phase.cos());
        let bodies = [
            body("mars", UniversePos::from_meters(mars), 3_389_500.0),
            body("sun", UniversePos::from_meters(sun), 6.957e8),
        ];
        let (data, _) = build_body_data(&frame(cam, &bodies), [1920, 1080], NORMS);
        let mars_data = data
            .iter()
            .find(|d| d.sphere[2] as u32 == BodyKind::Generic as u32)
            .expect("Mars");
        assert!(mars_data.is_inflated());
        let expected = mean_lambert_cosine(phase);
        assert!(
            (f64::from(mars_data.reserved[1]) / expected - 1.0).abs() < 1.0e-5,
            "{} contre {expected}",
            mars_data.reserved[1]
        );
        // Un corps résolu n'est pas gonflé.
        let near = [body(
            "mars",
            UniversePos::from_meters(DVec3::new(0.0, 0.0, -2.0e7)),
            3_389_500.0,
        )];
        let (data, _) = build_body_data(&frame(cam, &near), [1920, 1080], NORMS);
        assert!(!data[0].is_inflated());
    }

    #[test]
    fn bodies_are_sorted_far_to_near_and_cameras_inside_are_skipped() {
        let cam = UniversePos::from_meters(DVec3::ZERO);
        let near = UniversePos::from_meters(DVec3::new(0.0, 0.0, -1.0e9));
        let far = UniversePos::from_meters(DVec3::new(0.0, 0.0, -1.0e11));
        let bodies = [
            body("mars", near, 3.0e6),
            body("venus", far, 6.0e6),
            body("moon", cam, 1.0e6),
            body("zzz", near, 1.0),
        ];
        let (data, unknown) = build_body_data(&frame(cam, &bodies), [1920, 1080], NORMS);
        assert_eq!(data.len(), 2);
        assert!(data[0].center_dist[3] > data[1].center_dist[3]);
        assert_eq!(unknown, vec!["zzz".to_string()]);
    }
}
