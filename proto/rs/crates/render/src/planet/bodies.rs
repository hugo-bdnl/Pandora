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
/// Demi-diamètre minimal apparent d'un corps (px) : en dessous, il est dessiné comme un disque de ce rayon dont
/// la luminance est réduite du rapport des aires (R / R_eff)^2, de sorte que le flux intégré sur l'image reste celui
/// du corps réel. La couverture de bord est analytique et la profondeur écrite dès qu'un pixel est couvert : le flux
/// total ne dépend du décalage sous le pixel qu'à ±10 % près (test GPU `subpixel_body_flux_is_stable`).
pub const MIN_RADIUS_PX: f64 = 0.75;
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

/// Normalisations des textures (rapport entre la cible et la moyenne de la texture).
#[derive(Debug, Clone, Copy)]
pub struct TextureNorms {
    pub moon: f64,
    pub sun: f64,
}

fn v4(v: DVec3, w: f64) -> [f32; 4] {
    [v.x as f32, v.y as f32, v.z as f32, w as f32]
}

/// Calcule les données d'un corps vu par la caméra ; `None` si le corps est inconnu ou si la caméra est dedans.
fn body_data(
    body: &BodyInput<'_>,
    style: BodyStyle,
    frame: &FrameInputs<'_>,
    sun: Option<&BodyInput<'_>>,
    pixel_angle: f64,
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
    let (radius, flux) = if body.radius_m < min_radius {
        (min_radius, (body.radius_m / min_radius).powi(2))
    } else {
        (body.radius_m, 1.0)
    };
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
    let rotation = DMat3::from_quat(body.orientation);
    let (albedo, tex_norm) = match style.kind {
        BodyKind::Sun => (sun_mean_radiance(body.radius_m), norms.sun),
        BodyKind::Moon => (style.albedo, norms.moon),
        _ => (style.albedo, 1.0),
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
        albedo_misc: [albedo as f32, tex_norm as f32, pixel_angle as f32, 0.0],
        reserved: [0.0; 4],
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
    let pixel_angle = 2.0 * tan_y / f64::from(size[1].max(1));
    let sun = frame.bodies.iter().find(|b| b.id == "sun");
    let mut unknown = Vec::new();
    let mut drawn: Vec<(f64, BodyData)> = Vec::new();
    for body in frame.bodies {
        let Some(style) = style_of(body.id) else {
            unknown.push(body.id.to_string());
            continue;
        };
        if let Some(entry) = body_data(body, style, frame, sun, pixel_angle, norms) {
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
