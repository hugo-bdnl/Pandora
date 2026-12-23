//! Scènes d'éclipses du lot 2a : géométrie réelle (JPL Horizons, `support/eclipse.rs`) et cadrages indicatifs. Les cadrages
//! officiels des cinq captures sont fixés au lot 4 (CA-123) ; ceux-ci servent aux tests CA-124, CA-125 et à la capture
//! indicative de l'éclipse de Lune du 2026-03-03.

#![allow(dead_code, clippy::disallowed_methods)]

use glam::{DQuat, DVec3};
use pandora_coords::{CameraView, UniversePos};
use pandora_render::frame::{BodyDraw, MaterialKey, RenderFrame};

use super::eclipse::{self, Window};
use super::pos;

pub const EARTH_RADIUS_M: f64 = 6_371_008.4;
pub const MOON_RADIUS_M: f64 = 1_737_400.0;
pub const SUN_RADIUS_M: f64 = 695_700_000.0;

/// Éléments IAU (pôle RA, Dec, W0, vitesse) : Terre et Lune (`crates/app/src/orientation.rs`, WGCCRE 2015), comme `scene.rs`.
const EARTH_EL: [f64; 4] = [0.0, 90.0, 190.147, 360.9856235];
const MOON_EL: [f64; 4] = [269.9949, 66.5392, 38.3213, 13.17635815];

fn orientation_at(el: [f64; 4], t_tdb_s: f64) -> DQuat {
    let days = t_tdb_s / 86_400.0;
    let w = (el[2] + el[3] * days).rem_euclid(360.0).to_radians();
    DQuat::from_rotation_z((el[0] + 90.0).to_radians())
        * DQuat::from_rotation_x((90.0 - el[1]).to_radians())
        * DQuat::from_rotation_z(w)
        * DQuat::from_rotation_x(std::f64::consts::FRAC_PI_2)
}

/// Soleil, Terre et Lune à un instant, avec leurs dessins.
pub struct Scene {
    pub t_tdb_s: f64,
    pub sun: DVec3,
    pub earth: DVec3,
    pub moon: DVec3,
}

impl Scene {
    pub fn at(window: &Window, t_tdb_s: f64) -> Self {
        let (sun, earth, moon) = window.at(t_tdb_s);
        Self {
            t_tdb_s,
            sun,
            earth,
            moon,
        }
    }

    pub fn lunar_eclipse_max() -> Self {
        Self::at(&eclipse::MARCH_3, eclipse::LUNAR_ECLIPSE_MAX_TDB_S)
    }

    pub fn solar_eclipse_max() -> Self {
        Self::at(&eclipse::AUGUST_12, eclipse::SOLAR_ECLIPSE_MAX_TDB_S)
    }

    pub fn bodies(&self) -> [BodyDraw; 3] {
        let make = |key, c, r, q, m: &str| BodyDraw {
            key,
            position: pos(c),
            radius_m: r,
            orientation: q,
            material: MaterialKey(m.to_owned()),
            shape: None,
            emission: (m == "sun").then(pandora_render::Emission::sun),
            tint: None,
        };
        [
            make(1, self.sun, SUN_RADIUS_M, DQuat::IDENTITY, "sun"),
            make(
                2,
                self.earth,
                EARTH_RADIUS_M,
                orientation_at(EARTH_EL, self.t_tdb_s),
                "earth",
            ),
            make(
                3,
                self.moon,
                MOON_RADIUS_M,
                orientation_at(MOON_EL, self.t_tdb_s),
                "moon",
            ),
        ]
    }

    pub fn frame<'a>(&self, camera: CameraView, bodies: &'a [BodyDraw]) -> RenderFrame<'a> {
        RenderFrame {
            camera,
            // Fuite bornée et assumée (outil de test) : la frame emprunte ses sources.
            lights: vec![pandora_render::LightSource::sun(pos(self.sun))].leak(),
            bodies,
            points: &[],
            markers: &[],
            radius_scale: 1.0,
            t_tdb_s: self.t_tdb_s,
            light_time: None,
        }
    }

    /// Axe de l'ombre de la Terre : direction Soleil -> Terre (unitaire).
    pub fn shadow_axis(&self) -> DVec3 {
        (self.earth - self.sun).normalize()
    }

    /// Distance de la Lune à l'axe de l'ombre (m) et position de la Lune le long de l'axe derrière la Terre (m).
    pub fn moon_axis_offset_and_depth(&self) -> (f64, f64) {
        let em = self.moon - self.earth;
        let depth = em.dot(self.shadow_axis());
        ((em - self.shadow_axis() * depth).length(), depth)
    }

    /// Capture (b), cadrage indicatif : caméra à 7 000 km du centre de la Terre, vers la Lune, champ vertical de 2,4°.
    pub fn lunar_camera(&self, fov_deg: f64) -> CameraView {
        let to_moon = (self.moon - self.earth).normalize();
        let eye = self.earth + to_moon * 7.0e6;
        CameraView::looking_along(pos(eye), self.moon - eye, DVec3::Z, fov_deg.to_radians())
    }

    /// Capture (a), cadrage indicatif : caméra sur la ligne Soleil-Terre côté Soleil à 1,5e6 km (géométrie de DSCOVR),
    /// champ vertical `fov_deg`.
    pub fn solar_camera(&self, fov_deg: f64) -> CameraView {
        let to_sun = (self.sun - self.earth).normalize();
        let eye = self.earth + to_sun * 1.5e9;
        CameraView::looking_along(pos(eye), self.earth - eye, DVec3::Z, fov_deg.to_radians())
    }
}

/// Rayon de vue du pixel `(x, y)` (centre du pixel) en repère monde, pour une image de `size`.
pub fn pixel_ray(camera: &CameraView, size: [u32; 2], x: u32, y: u32) -> DVec3 {
    let tan_y = (camera.fov_y_rad * 0.5).tan();
    let tan_x = tan_y * f64::from(size[0]) / f64::from(size[1]);
    let ndc_x = (f64::from(x) + 0.5) / f64::from(size[0]) * 2.0 - 1.0;
    let ndc_y = 1.0 - (f64::from(y) + 0.5) / f64::from(size[1]) * 2.0;
    (camera.orientation * DVec3::new(ndc_x * tan_x, ndc_y * tan_y, -1.0)).normalize()
}

/// Premier point où le rayon `origin + t dir` coupe la sphère (centre `centre`, rayon `radius`).
pub fn ray_sphere(origin: DVec3, dir: DVec3, centre: DVec3, radius: f64) -> Option<DVec3> {
    let oc = centre - origin;
    let along = oc.dot(dir);
    let h2 = radius * radius - (oc - dir * along).length_squared();
    if h2 < 0.0 || along <= 0.0 {
        return None;
    }
    let t = along - h2.sqrt();
    (t > 0.0).then(|| origin + dir * t)
}

/// Position monde d'une caméra (m).
pub fn camera_world_position(camera: &CameraView) -> DVec3 {
    UniversePos::delta_m(UniversePos::ORIGIN, camera.position)
}
