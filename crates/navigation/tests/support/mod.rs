//! Aides communes des tests de navigation (lot U1a ; seul U1a écrit ce fichier, U1b à U1d ajoutent leurs aides
//! dans leur propre fichier de test).
//!
//! Éphémérides synthétiques : orbites circulaires de période réelle dans le plan de l'écliptique (perpendiculaire
//! au nord de l'écliptique, `ECLIPTIC_NORTH_ICRF`), rayons recopiés de `data/bodies/bodies.json` (JPL DE440 / IAU
//! 2015 B3, source consignée dans ce fichier).
#![allow(dead_code)] // chaque binaire de test n'utilise qu'une partie des aides
#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests construisent des poses et des mesures

use glam::{DVec3, Vec3};
use pandora_coords::{CameraView, UniversePos};
use pandora_model::ObjectId;
use pandora_model::galactic::solar_system_origin;
use pandora_navigation::{CameraRig, KeyState, NavInput, NavTarget, min_altitude_m};

/// 1 au en mètres (IAU 2012 B2).
pub const AU_M: f64 = 149_597_870_700.0;
/// Jour en secondes.
pub const DAY_S: f64 = 86_400.0;
/// Année julienne en secondes (IAU).
pub const YEAR_S: f64 = 365.25 * DAY_S;
/// Écran de référence des tests (ENF-21).
pub const VIEWPORT_PX: [u32; 2] = [1920, 1080];
/// Obliquité moyenne J2000 : 84 381,406″ (IAU 2006, Capitaine et al. 2003), en radians.
pub const OBLIQUITY_RAD: f64 = 84_381.406 / 3600.0 * std::f64::consts::PI / 180.0;

pub const SUN: ObjectId = ObjectId(0);
pub const EARTH: ObjectId = ObjectId(3);
pub const MOON: ObjectId = ObjectId(4);
pub const SATURN: ObjectId = ObjectId(7);

pub fn ecliptic_north() -> DVec3 {
    DVec3::new(0.0, -OBLIQUITY_RAD.sin(), OBLIQUITY_RAD.cos())
}

/// Un corps sur orbite circulaire autour de son parent (ou fixe à l'origine s'il n'a pas de parent).
#[derive(Debug, Clone)]
pub struct Body {
    pub id: ObjectId,
    pub horizons_id: &'static str,
    pub radius_m: f64,
    pub parent: Option<usize>,
    pub orbit_radius_m: f64,
    pub period_s: f64,
    pub phase_rad: f64,
    pub is_light_source: bool,
}

#[derive(Debug, Clone)]
pub struct Sky {
    pub bodies: Vec<Body>,
}

impl Sky {
    /// Soleil, Terre (1 au, 1 an), Lune autour de la Terre (27,3 j), Saturne (9,58 au, 29,46 ans).
    /// Rayons : `data/bodies/bodies.json` (Soleil 695 700 km, Terre 6 371,0084 km, Lune 1 737,4 km, Saturne 58 232 km).
    pub fn solar_system() -> Self {
        let body = |id, hid, radius_m, parent, orbit_radius_m, period_s, phase_rad, star| Body {
            id,
            horizons_id: hid,
            radius_m,
            parent,
            orbit_radius_m,
            period_s,
            phase_rad,
            is_light_source: star,
        };
        Self {
            bodies: vec![
                body(SUN, "10", 695_700_000.0, None, 0.0, 1.0, 0.0, true),
                body(EARTH, "399", 6_371_008.4, Some(0), AU_M, YEAR_S, 0.3, false),
                body(
                    MOON,
                    "301",
                    1_737_400.0,
                    Some(1),
                    384_400_000.0,
                    27.3 * DAY_S,
                    1.1,
                    false,
                ),
                body(
                    SATURN,
                    "6",
                    58_232_000.0,
                    Some(0),
                    9.5826 * AU_M,
                    29.46 * YEAR_S,
                    2.0,
                    false,
                ),
            ],
        }
    }

    /// Position (m, relative à l'origine du système solaire) du corps `index` à l'instant `t_s`.
    fn offset_m(&self, index: usize, t_s: f64) -> DVec3 {
        let b = &self.bodies[index];
        let parent = b.parent.map_or(DVec3::ZERO, |p| self.offset_m(p, t_s));
        let angle = b.phase_rad + std::f64::consts::TAU * t_s / b.period_s;
        let n = ecliptic_north();
        let e2 = n.cross(DVec3::X);
        parent + b.orbit_radius_m * (angle.cos() * DVec3::X + angle.sin() * e2)
    }

    /// Les cibles de navigation à l'instant `t_s` (D39 par `min_altitude_m`).
    pub fn targets(&self, t_s: f64) -> Vec<NavTarget> {
        (0..self.bodies.len())
            .map(|i| {
                let b = &self.bodies[i];
                NavTarget {
                    id: b.id,
                    position: solar_system_origin()
                        .try_add(self.offset_m(i, t_s))
                        .expect("position finie"),
                    radius_m: b.radius_m,
                    min_altitude_m: min_altitude_m(Some(b.horizons_id), b.radius_m),
                    is_light_source: b.is_light_source,
                    shape: None,
                }
            })
            .collect()
    }
}

pub fn target_of(targets: &[NavTarget], id: ObjectId) -> NavTarget {
    *targets.iter().find(|t| t.id == id).expect("cible présente")
}

/// Distance (m) du centre de la cible à la caméra.
pub fn distance_m(view: &CameraView, target: &NavTarget) -> f64 {
    UniversePos::delta_m(target.position, view.position).length()
}

/// Entrée neutre : aucun geste.
pub fn neutral_input() -> NavInput {
    NavInput {
        drag_px: [0.0; 2],
        pan_px: [0.0; 2],
        scroll: 0.0,
        keys: KeyState::default(),
        click_px: None,
        viewport_px: VIEWPORT_PX,
        cancel: false,
    }
}

pub fn scroll_input(notches: f32) -> NavInput {
    NavInput {
        scroll: notches,
        ..neutral_input()
    }
}

/// Caméra libre à `distance_m` du centre de `target`, dans la direction `from_dir` (unitaire), regardant la cible.
pub fn camera_near(target: &NavTarget, from_dir: DVec3, distance_m: f64) -> CameraRig {
    let position = target
        .position
        .try_add(from_dir.normalize() * distance_m)
        .expect("position finie");
    let view = CameraView::looking_along(
        position,
        -from_dir,
        ecliptic_north(),
        std::f64::consts::FRAC_PI_3,
    );
    CameraRig::new(view)
}

/// Générateur congruentiel linéaire (graine fixe) : déterministe, sans dépendance.
#[derive(Debug, Clone)]
pub struct Lcg(pub u64);

impl Lcg {
    pub fn next_f64(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next_f64()
    }
}

/// Position en pixels du centre de `point` à l'écran, par la même projection que le rendu : position relative
/// caméra en f32 (`to_camera_relative_f32`), rotation inverse en f32. `None` si derrière la caméra.
pub fn project_px(
    view: &CameraView,
    point: UniversePos,
    viewport_px: [u32; 2],
) -> Option<[f64; 2]> {
    let rel: Vec3 = point.to_camera_relative_f32(view.position);
    let c = view.orientation.as_quat().inverse() * rel;
    if c.z >= 0.0 {
        return None;
    }
    let (w, h) = (f64::from(viewport_px[0]), f64::from(viewport_px[1]));
    let tan_half = (view.fov_y_rad * 0.5).tan();
    let ndc_x = f64::from(c.x) / f64::from(-c.z) / (tan_half * w / h);
    let ndc_y = f64::from(c.y) / f64::from(-c.z) / tan_half;
    Some([(ndc_x + 1.0) * 0.5 * w, (1.0 - ndc_y) * 0.5 * h])
}

/// Écart (px) entre le centre projeté de `target` et le centre de l'écran.
pub fn centre_error_px(view: &CameraView, target: &NavTarget) -> f64 {
    let p = project_px(view, target.position, VIEWPORT_PX).expect("cible devant la caméra");
    let (cx, cy) = (
        f64::from(VIEWPORT_PX[0]) * 0.5,
        f64::from(VIEWPORT_PX[1]) * 0.5,
    );
    ((p[0] - cx).powi(2) + (p[1] - cy).powi(2)).sqrt()
}

/// Altitude physique (m) au-dessus de la surface de `target`.
pub fn surface_altitude_m(view: &CameraView, target: &NavTarget) -> f64 {
    distance_m(view, target) - target.radius_m
}

/// Distance (m) de la caméra à l'origine du système solaire.
pub fn origin_distance_m(view: &CameraView) -> f64 {
    UniversePos::delta_m(solar_system_origin(), view.position).length()
}
