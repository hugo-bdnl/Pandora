//! Corps de la scène de mesure `r1` (fixture du prototype, `fixtures/scene-r1.json`) et leur `FrameState`.
//!
//! RACCOURCI (R0) : `sim::runner` est porté en P1, après R0 ; en attendant, chaque corps décrit un cercle autour du
//! corps primaire (le Soleil, immobile) dans le plan de son état initial, à la vitesse angulaire `|r × v| / |r|²`.
//! Les positions traversent plusieurs cellules de `UniversePos` comme avec la physique réelle, ce qui suffit aux
//! mesures de rendu (`path`, `jitter`). À remplacer par `sim::runner::start` + `sample_into` dans ce seul fichier ;
//! `sim_clamped` vaut alors le bornage réel.

use std::f64::consts::TAU;

use pandora_app::{CategoryId, FrameState, ObjectId, ObjectSample, RenderHint};
use pandora_coords::UniversePos;
use pandora_coords::glam::{DQuat, DVec3};
use pandora_render::geometry::{MeshKind, test_material};

/// Année julienne en secondes (IAU).
pub const JULIAN_YEAR_S: f64 = 365.25 * 86_400.0;

const FIXTURE: &str = include_str!("../fixtures/scene-r1.json");

/// Couleurs d'affichage provisoires (aucune donnée physique) : le rendu texturé arrive en R1.
const COLORS: &[(&str, [u8; 3])] = &[
    ("sun", [255, 240, 200]),
    ("mercury", [150, 140, 130]),
    ("venus", [220, 190, 140]),
    ("earth", [60, 110, 190]),
    ("moon", [170, 170, 165]),
    ("mars", [190, 100, 70]),
    ("jupiter", [200, 170, 130]),
    ("saturn", [210, 190, 140]),
    ("uranus", [150, 200, 210]),
    ("neptune", [70, 100, 200]),
];

#[derive(Debug, Clone, PartialEq)]
pub struct SceneBody {
    pub id: String,
    pub radius_m: f64,
    position_m: DVec3,
    velocity_m_per_s: DVec3,
}

#[derive(Debug, Clone)]
pub struct Scene {
    epoch_tdb_s: f64,
    primary: usize,
    bodies: Vec<SceneBody>,
}

fn vec3(value: &serde_json::Value, what: &str) -> Result<DVec3, String> {
    let a = value
        .as_array()
        .filter(|a| a.len() == 3)
        .ok_or_else(|| format!("{what} : tableau de 3 nombres attendu"))?;
    let n = |i: usize| {
        a[i].as_f64()
            .ok_or_else(|| format!("{what} : nombre attendu"))
    };
    Ok(DVec3::new(n(0)?, n(1)?, n(2)?))
}

impl Scene {
    /// Scène `r1` embarquée dans le binaire.
    pub fn r1() -> Result<Self, String> {
        Self::parse(FIXTURE)
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let json: serde_json::Value =
            serde_json::from_str(text).map_err(|e| format!("scène : {e}"))?;
        let epoch_tdb_s = json["epochTdbS"]
            .as_f64()
            .ok_or("scène : epochTdbS absent")?;
        let primary = json["primaryIndex"]
            .as_u64()
            .ok_or("scène : primaryIndex absent")? as usize;
        let bodies = json["bodies"]
            .as_array()
            .ok_or("scène : bodies absent")?
            .iter()
            .map(|b| {
                Ok(SceneBody {
                    id: b["id"].as_str().ok_or("corps sans id")?.to_owned(),
                    radius_m: b["radiusM"]
                        .as_f64()
                        .filter(|r| *r > 0.0)
                        .ok_or("rayon invalide")?,
                    position_m: vec3(&b["positionM"], "positionM")?,
                    velocity_m_per_s: vec3(&b["velocityMPerS"], "velocityMPerS")?,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        if primary >= bodies.len() {
            return Err("scène : primaryIndex hors plage".to_owned());
        }
        Ok(Self {
            epoch_tdb_s,
            primary,
            bodies,
        })
    }

    pub fn epoch_tdb_s(&self) -> f64 {
        self.epoch_tdb_s
    }

    pub fn bodies(&self) -> &[SceneBody] {
        &self.bodies
    }

    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.bodies.iter().position(|b| b.id == id)
    }

    /// Position (m, barycentrique) du corps `index` à `dt_s` secondes après l'époque.
    pub fn position_m(&self, index: usize, dt_s: f64) -> DVec3 {
        let primary = self.bodies[self.primary].position_m;
        let body = &self.bodies[index];
        if index == self.primary {
            return primary;
        }
        let r0 = body.position_m - primary;
        let h = r0.cross(body.velocity_m_per_s);
        if h.length_squared() == 0.0 {
            return body.position_m;
        }
        let omega = h.length() / r0.length_squared();
        let angle = (omega * dt_s).rem_euclid(TAU);
        primary + DQuat::from_axis_angle(h.normalize(), angle) * r0
    }

    /// `FrameState` à `t_tdb_s`. Le Soleil a la catégorie `star`, les autres `planet`.
    pub fn frame_state(&self, t_tdb_s: f64) -> Result<FrameState, String> {
        let dt_s = t_tdb_s - self.epoch_tdb_s;
        let objects = self
            .bodies
            .iter()
            .enumerate()
            .map(|(index, body)| {
                let position = UniversePos::try_from_meters(self.position_m(index, dt_s))
                    .map_err(|e| format!("{} : {e}", body.id))?;
                let is_sun = index == self.primary;
                let rgb = COLORS
                    .iter()
                    .find(|(id, _)| *id == body.id)
                    .map_or([140, 140, 140], |c| c.1);
                Ok(ObjectSample {
                    id: ObjectId(index as u64),
                    position,
                    radius_m: body.radius_m,
                    orientation: pandora_app::orientation::body_orientation(&body.id, t_tdb_s),
                    category: CategoryId(if is_sun { "star" } else { "planet" }.to_owned()),
                    horizons_id: None,
                    hint: RenderHint::Sphere {
                        texture: Some(test_material(MeshKind::Sphere, rgb, is_sun).0),
                    },
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(FrameState {
            t_tdb_s,
            objects,
            test_mass_positions: Vec::new(),
            fidelity_by_region: Vec::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_embedded_fixture_has_the_r1_bodies() {
        let scene = Scene::r1().expect("fixture valide");
        assert_eq!(scene.bodies().len(), 14);
        assert_eq!(scene.index_of("earth"), Some(3));
        assert_eq!(scene.epoch_tdb_s(), 820_497_600.0);
    }

    #[test]
    fn circular_motion_keeps_the_heliocentric_distance_and_returns_after_a_period() {
        let scene = Scene::r1().expect("fixture valide");
        let earth = scene.index_of("earth").expect("terre");
        let sun = scene.position_m(0, 0.0);
        let r0 = (scene.position_m(earth, 0.0) - sun).length();
        for years in [0.1, 0.37, 12.0, 60.0] {
            let r = (scene.position_m(earth, years * JULIAN_YEAR_S) - sun).length();
            assert!((r / r0 - 1.0).abs() < 1.0e-9, "{years} an(s)");
        }
        assert!((scene.position_m(earth, 1.0) - scene.position_m(earth, 0.0)).length() > 0.0);
    }

    #[test]
    fn the_earth_moves_between_frames_and_the_sun_is_the_star() {
        let scene = Scene::r1().expect("fixture valide");
        let first = scene.frame_state(scene.epoch_tdb_s()).expect("état");
        let later = scene
            .frame_state(scene.epoch_tdb_s() + 0.25 * JULIAN_YEAR_S)
            .expect("état");
        let moved =
            UniversePos::delta_m(first.objects[3].position, later.objects[3].position).length();
        assert!(moved > 1.0e11, "{moved} m");
        assert_eq!(first.objects[0].category.0, "star");
        assert_eq!(first.objects[3].category.0, "planet");
    }

    #[test]
    fn malformed_scenes_are_rejected() {
        assert!(Scene::parse("{}").is_err());
        assert!(Scene::parse("pas du json").is_err());
    }
}
