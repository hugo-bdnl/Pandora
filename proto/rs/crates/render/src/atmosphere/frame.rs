//! Données de frame partagées par l'atmosphère et les planètes : caméra, Soleil et position de la caméra relative au
//! centre de la Terre. Tout est calculé en f64 sur le CPU (soustractions de positions hiérarchiques) puis envoyé en
//! f32 : le rendu lit l'état, il ne le modifie pas.

use bytemuck::{Pod, Zeroable};
use glam::DVec3;
use pandora_coords::UniversePos;

use super::params::{ATMOSPHERE_THICKNESS_KM, EARTH_RADIUS_KM};
use crate::pass::{BodyInput, FrameInputs};

/// Unité astronomique (m), IAU 2012 résolution B2 (valeur exacte).
pub const ASTRONOMICAL_UNIT_M: f64 = 149_597_870_700.0;

/// Éclairement solaire à 1 UA dans les unités de la scène : pi, de sorte qu'une surface lambertienne d'albédo 1 au
/// zénith ait une luminance de 1.
pub const SOLAR_IRRADIANCE_AT_1_AU: f64 = std::f64::consts::PI;

/// Éclairement solaire (unités de la scène) à la distance `distance_m` du centre du Soleil.
pub fn solar_irradiance(distance_m: f64) -> f64 {
    let ratio = ASTRONOMICAL_UNIT_M / distance_m;
    SOLAR_IRRADIANCE_AT_1_AU * ratio * ratio
}

/// L'atmosphère n'est dessinée que si son rayon apparent dépasse ce nombre de pixels. Les shaders calculent
/// `b^2 - c` en f32 avec la position de la caméra en km (jusqu'à ~1e7 km) : à 4 px, l'erreur relative du
/// discriminant reste sous 0,5 % de R^2 ; en dessous, l'épaisseur de l'atmosphère (1,5 % du rayon) est de toute façon
/// inférieure à 0,1 px.
pub const MIN_APPARENT_RADIUS_PX: f64 = 4.0;
/// Hauteur minimale de la caméra au-dessus de l'ellipsoïde de référence pour les LUT (km) : la position f32 de la
/// caméra a une résolution de 0,5 m à ce rayon, un plancher de 1 m évite tout rayon « sous le sol ».
const MIN_CAMERA_HEIGHT_KM: f64 = 0.001;

/// Tampon uniforme de frame, identique pour les shaders d'atmosphère et de planètes (voir `common.part.wgsl`).
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct FrameUniform {
    pub view_to_world: [[f32; 4]; 3],
    pub cam_pos_km: [f32; 4],
    pub sun_dir: [f32; 4],
    pub proj: [f32; 4],
    pub misc: [f32; 4],
}

impl FrameUniform {
    /// Vrai si l'atmosphère est active pour cette frame.
    pub fn atmosphere_enabled(&self) -> bool {
        self.misc[0] > 0.5
    }
}

fn find<'a>(bodies: &'a [BodyInput<'a>], id: &str) -> Option<&'a BodyInput<'a>> {
    bodies.iter().find(|b| b.id == id)
}

/// Construit le tampon de frame pour une cible de `size` pixels.
pub fn frame_uniform(frame: &FrameInputs<'_>, size: [u32; 2]) -> FrameUniform {
    let view = frame.camera.view;
    let proj = frame.camera.proj;
    let rows = [view.row(0), view.row(1), view.row(2)];
    let view_to_world = [
        [rows[0].x, rows[0].y, rows[0].z, 0.0],
        [rows[1].x, rows[1].y, rows[1].z, 0.0],
        [rows[2].x, rows[2].y, rows[2].z, 0.0],
    ];
    let tan_x = 1.0 / proj.x_axis.x;
    let tan_y = 1.0 / proj.y_axis.y;
    let mut uniform = FrameUniform {
        view_to_world,
        cam_pos_km: [0.0, 0.0, 0.0, frame.camera.near_m],
        sun_dir: [0.0, 0.0, 1.0, 0.0],
        proj: [tan_x, tan_y, size[0] as f32, size[1] as f32],
        misc: [0.0; 4],
    };
    let (Some(earth), Some(sun)) = (find(frame.bodies, "earth"), find(frame.bodies, "sun")) else {
        return uniform;
    };
    if (earth.radius_m * 0.001 - f64::from(EARTH_RADIUS_KM)).abs() > 1.0e-3 {
        log::warn!(
            "rayon de la Terre {} m différent du rayon de l'atmosphère : atmosphère désactivée",
            earth.radius_m
        );
        return uniform;
    }
    let mut cam_km = UniversePos::sub(frame.camera.position, earth.position) * 0.001;
    let distance_km = cam_km.length();
    let to_sun = UniversePos::sub(sun.position, earth.position);
    let sun_distance_m = to_sun.length();
    if distance_km <= 0.0 || sun_distance_m <= 0.0 {
        return uniform;
    }
    let floor_km = f64::from(EARTH_RADIUS_KM) + MIN_CAMERA_HEIGHT_KM;
    if distance_km < floor_km {
        cam_km *= floor_km / distance_km;
    }
    let top_km = f64::from(EARTH_RADIUS_KM + ATMOSPHERE_THICKNESS_KM);
    let pixel_angle = 2.0 * f64::from(tan_y) / f64::from(size[1].max(1));
    let apparent_radius_px = top_km / distance_km / pixel_angle;
    let sun_dir = to_sun / sun_distance_m;
    uniform.cam_pos_km = [
        cam_km.x as f32,
        cam_km.y as f32,
        cam_km.z as f32,
        frame.camera.near_m,
    ];
    uniform.sun_dir = [
        sun_dir.x as f32,
        sun_dir.y as f32,
        sun_dir.z as f32,
        solar_irradiance(sun_distance_m) as f32,
    ];
    if apparent_radius_px >= MIN_APPARENT_RADIUS_PX {
        uniform.misc[0] = 1.0;
    }
    uniform
}

/// Direction unitaire et distance de `to` vue depuis `from` (m).
pub fn direction_and_distance(from: UniversePos, to: UniversePos) -> (DVec3, f64) {
    let delta = UniversePos::sub(to, from);
    let distance = delta.length();
    if distance > 0.0 {
        (delta / distance, distance)
    } else {
        (DVec3::Z, 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pass::CameraInput;
    use glam::{DQuat, Mat4, Vec3};

    fn camera_at(position: UniversePos) -> CameraInput {
        let proj = Mat4::from_cols(
            glam::Vec4::new(1.0 / 1.7, 0.0, 0.0, 0.0),
            glam::Vec4::new(0.0, 1.0, 0.0, 0.0),
            glam::Vec4::new(0.0, 0.0, 0.0, -1.0),
            glam::Vec4::new(0.0, 0.0, 0.05, 0.0),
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

    fn inputs<'a>(camera: CameraInput, bodies: &'a [BodyInput<'a>]) -> FrameInputs<'a> {
        FrameInputs {
            frame_index: 0,
            wall_time_s: 0.0,
            t_tdb_s: 0.0,
            camera,
            bodies,
            objects: &[],
        }
    }

    #[test]
    fn irradiance_follows_the_inverse_square_law() {
        assert!((solar_irradiance(ASTRONOMICAL_UNIT_M) - std::f64::consts::PI).abs() < 1.0e-12);
        let ratio =
            solar_irradiance(ASTRONOMICAL_UNIT_M) / solar_irradiance(2.0 * ASTRONOMICAL_UNIT_M);
        assert!((ratio - 4.0).abs() < 1.0e-12);
    }

    #[test]
    fn camera_two_metres_above_ground_gets_a_floor_and_atmosphere() {
        let earth = UniversePos::from_meters(DVec3::new(1.496e11, 0.0, 0.0));
        let sun = UniversePos::from_meters(DVec3::ZERO);
        let cam = earth.add(DVec3::new(6_371_008.4 + 2.0, 0.0, 0.0));
        let bodies = [body("earth", earth, 6_371_008.4), body("sun", sun, 6.957e8)];
        let uniform = frame_uniform(&inputs(camera_at(cam), &bodies), [1920, 1080]);
        assert!(uniform.atmosphere_enabled());
        let r = Vec3::from_slice(&uniform.cam_pos_km[..3]).length();
        assert!(r >= EARTH_RADIUS_KM + 0.0005, "r = {r}");
        assert!(uniform.sun_dir[3] > 3.0 && uniform.sun_dir[3] < 3.3, "E");
    }

    #[test]
    fn atmosphere_is_disabled_far_away_or_without_earth() {
        let earth = UniversePos::from_meters(DVec3::new(1.0e11, 0.0, 0.0));
        let sun = UniversePos::ORIGIN;
        let far = earth.add(DVec3::new(1.0e13, 0.0, 0.0));
        let bodies = [body("earth", earth, 6_371_008.4), body("sun", sun, 6.957e8)];
        assert!(
            !frame_uniform(&inputs(camera_at(far), &bodies), [1920, 1080]).atmosphere_enabled()
        );
        let no_earth = [body("sun", sun, 6.957e8)];
        assert!(
            !frame_uniform(&inputs(camera_at(far), &no_earth), [1920, 1080]).atmosphere_enabled()
        );
    }

    #[test]
    fn module_is_declared() {}

    #[test]
    fn atmosphere_needs_four_pixels_of_apparent_radius() {
        let earth = UniversePos::from_meters(DVec3::new(1.0e11, 0.0, 0.0));
        let bodies = [
            body("earth", earth, 6_371_008.4),
            body("sun", UniversePos::ORIGIN, 6.957e8),
        ];
        // tan_y = 1 sur 1080 px : 4 px de rayon apparent pour 6471 km <=> distance 8,7e5 km.
        let at = |distance_m: f64| {
            let cam = earth.add(DVec3::new(distance_m, 0.0, 0.0));
            frame_uniform(&inputs(camera_at(cam), &bodies), [1920, 1080]).atmosphere_enabled()
        };
        assert!(at(5.0e8));
        assert!(!at(2.0e9));
    }
}
