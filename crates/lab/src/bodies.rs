//! Corps de la scène de mesure `r1` (fixture du prototype, `fixtures/scene-r1.json`) et leur `FrameState`.
//!
//! Depuis le lot T-E1 (W-6, workspace-e1.1.md) les positions viennent de `sim::runner` : N-corps IAS15 avec 1PN
//! solaire sur le fil physique `pandora-physics`, échantillonné par sortie dense à l'instant présenté (`sample_into`).
//! Les mesures `path` et `jitter` sont donc comparables à la physique du produit (l'ancien raccourci, des cercles
//! autour du Soleil immobile, est supprimé). Le rendu lit le runner, il ne le modifie jamais ; seul l'instant CIBLE
//! (`set_target_tdb_s`) lui est donné, à chaque frame : `lab` possède l'horloge (D5 : le runner n'en lit aucune).
//!
//! Cible : `t + cadence mesurée × LEAD_S`, la cadence (s simulées par s murale) étant estimée entre le premier appel
//! et l'appel courant. Tant que moins de `MIN_RATE_WINDOW_S` s se sont écoulées la cadence est inconnue (cible = `t`) :
//! les toutes premières frames peuvent être bornées (`clamped`), jamais celles de la fenêtre mesurée (chauffe).

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use pandora_app::{CategoryId, FrameState, ObjectId, ObjectSample, RenderHint};
use pandora_coords::UniversePos;
use pandora_coords::glam::DVec3;
use pandora_render::geometry::{MeshKind, test_material};
use pandora_sim::runner::{self, Handle, LEAD_S};
use pandora_sim::{BodyState, ForceKernel, ForceModel, Ias15, Ias15Config, State};

/// Année julienne en secondes (IAU).
pub const JULIAN_YEAR_S: f64 = 365.25 * 86_400.0;

/// Durée murale minimale avant de se fier à la cadence mesurée (s).
const MIN_RATE_WINDOW_S: f64 = 0.02;
/// Attente maximale (s) que le fil physique ait produit l'instant demandé. Ne joue qu'au démarrage (cadence
/// inconnue) ou pour un saut en avant (tests de `jitter`) ; en régime, la cible a `LEAD_S` d'avance. Au-delà,
/// l'échantillon reste borné et `clamped` le dit.
const MAX_PRODUCTION_WAIT_S: f64 = 10.0;

/// Pas d'interrogation pendant cette attente.
const PRODUCTION_POLL: Duration = Duration::from_millis(1);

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
}

/// Dernier échantillon du runner (plusieurs lectures par frame au même instant : un seul `sample_into`).
#[derive(Debug)]
struct Cache {
    t_bits: Option<u64>,
    positions_m: Vec<[f64; 3]>,
    /// Instant simulé et date murale du premier appel (estimation de la cadence).
    first_call: Option<(f64, Instant)>,
    /// Échantillonnage borné signalé depuis le dernier `take_clamped`.
    clamped_pending: bool,
}

#[derive(Debug)]
pub struct Scene {
    epoch_tdb_s: f64,
    primary: usize,
    bodies: Vec<SceneBody>,
    runner: Handle,
    cache: Mutex<Cache>,
}

fn vec3(value: &serde_json::Value, what: &str) -> Result<[f64; 3], String> {
    let a = value
        .as_array()
        .filter(|a| a.len() == 3)
        .ok_or_else(|| format!("{what} : tableau de 3 nombres attendu"))?;
    let n = |i: usize| {
        a[i].as_f64()
            .ok_or_else(|| format!("{what} : nombre attendu"))
    };
    Ok([n(0)?, n(1)?, n(2)?])
}

fn parse_body(b: &serde_json::Value) -> Result<(SceneBody, BodyState), String> {
    let radius_m = b["radiusM"]
        .as_f64()
        .filter(|r| *r > 0.0)
        .ok_or("rayon invalide")?;
    let gm_m3_per_s2 = b["gmM3PerS2"]
        .as_f64()
        .filter(|g| g.is_finite() && *g >= 0.0)
        .ok_or("gmM3PerS2 invalide")?;
    Ok((
        SceneBody {
            id: b["id"].as_str().ok_or("corps sans id")?.to_owned(),
            radius_m,
        },
        BodyState {
            position_m: vec3(&b["positionM"], "positionM")?,
            velocity_m_per_s: vec3(&b["velocityMPerS"], "velocityMPerS")?,
            gm_m3_per_s2,
            radius_m,
        },
    ))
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
        let (bodies, states): (Vec<_>, Vec<_>) = json["bodies"]
            .as_array()
            .ok_or("scène : bodies absent")?
            .iter()
            .map(parse_body)
            .collect::<Result<Vec<_>, String>>()?
            .into_iter()
            .unzip();
        // Convention de `sim` : le corps 0 est l'étoile primaire (porteuse du 1PN).
        if primary != 0 || bodies.is_empty() {
            return Err("scène : le primaire doit être le corps 0".to_owned());
        }
        let initial = State {
            t_tdb_s: epoch_tdb_s,
            bodies: states,
        };
        let positions_m = initial.bodies.iter().map(|b| b.position_m).collect();
        let integrator = Ias15::new(Ias15Config::default()).map_err(|e| format!("IAS15 : {e}"))?;
        let model = ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn: true,
        };
        let runner =
            runner::start(integrator, initial, model).map_err(|e| format!("fil physique : {e}"))?;
        Ok(Self {
            epoch_tdb_s,
            primary,
            bodies,
            runner,
            cache: Mutex::new(Cache {
                t_bits: None,
                positions_m,
                first_call: None,
                clamped_pending: false,
            }),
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

    /// Vrai si un échantillonnage a été borné depuis le dernier appel (à traduire en `sim_clamped`).
    pub fn take_clamped(&self) -> bool {
        std::mem::take(&mut self.cache().clamped_pending)
    }

    fn cache(&self) -> MutexGuard<'_, Cache> {
        self.cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Cible donnée au runner pour une frame présentée à `t_tdb_s` (voir l'en-tête du module).
    fn target_for(cache: &mut Cache, t_tdb_s: f64) -> f64 {
        let now = Instant::now();
        let (t0, wall0) = *cache.first_call.get_or_insert((t_tdb_s, now));
        let elapsed_s = now.duration_since(wall0).as_secs_f64();
        let rate = if elapsed_s >= MIN_RATE_WINDOW_S {
            ((t_tdb_s - t0) / elapsed_s).max(0.0)
        } else {
            0.0
        };
        t_tdb_s + rate * LEAD_S
    }

    /// Positions de tous les corps à `t_tdb_s`, échantillonnées une seule fois par instant.
    fn positions_at(&self, t_tdb_s: f64) -> Result<Vec<[f64; 3]>, String> {
        let mut cache = self.cache();
        let target = Self::target_for(&mut cache, t_tdb_s);
        self.runner
            .set_target_tdb_s(target)
            .map_err(|e| format!("cible du runner : {e}"))?;
        if cache.t_bits != Some(t_tdb_s.to_bits()) {
            let wait_started = Instant::now();
            let sample = loop {
                // L'instant produit est lu AVANT l'échantillonnage : un instant demandé au-delà de ce qui était produit
                // à ce moment et borné est « pas encore produit » (on réessaie), même si le fil l'a atteint entre-temps.
                let produced_tdb_s = self.runner.stats().t_sim_tdb_s;
                let sample = self
                    .runner
                    .sample_into(t_tdb_s, &mut cache.positions_m)
                    .map_err(|e| format!("échantillon : {e}"))?;
                if !sample.clamped || t_tdb_s <= produced_tdb_s {
                    break sample;
                }
                if self.runner.is_finished() {
                    return Err("le fil physique s'est arrêté (échec d'intégration)".to_owned());
                }
                if wait_started.elapsed().as_secs_f64() > MAX_PRODUCTION_WAIT_S {
                    break sample;
                }
                std::thread::sleep(PRODUCTION_POLL);
            };
            cache.clamped_pending |= sample.clamped;
            // Un échantillon borné n'est jamais mis en cache : la lecture suivante au même instant le refait.
            cache.t_bits = (!sample.clamped).then_some(t_tdb_s.to_bits());
        }
        Ok(cache.positions_m.clone())
    }

    /// Position (m, barycentrique) du corps `index` à `dt_s` secondes après l'époque.
    ///
    /// # Panics
    /// `index` hors plage ou échec du runner (fil mort) : la mesure n'a plus de sens.
    pub fn position_m(&self, index: usize, dt_s: f64) -> DVec3 {
        let positions = self
            .positions_at(self.epoch_tdb_s + dt_s)
            .unwrap_or_else(|e| panic!("runner : {e}"));
        DVec3::from_array(positions[index])
    }

    /// `FrameState` à `t_tdb_s`. Le Soleil a la catégorie `star`, les autres `planet`.
    pub fn frame_state(&self, t_tdb_s: f64) -> Result<FrameState, String> {
        let positions = self.positions_at(t_tdb_s)?;
        let objects = self
            .bodies
            .iter()
            .zip(&positions)
            .enumerate()
            .map(|(index, (body, position_m))| {
                let position = UniversePos::try_from_meters(DVec3::from_array(*position_m))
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
    use std::time::Duration;

    /// Attend (borné) que le runner ait produit jusqu'à `t_tdb_s`.
    fn wait_produced(scene: &Scene, t_tdb_s: f64) {
        scene.runner.set_target_tdb_s(t_tdb_s).expect("cible");
        let start = Instant::now();
        while scene.runner.stats().t_sim_tdb_s < t_tdb_s {
            assert!(start.elapsed() < Duration::from_secs(20), "délai dépassé");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn the_embedded_fixture_has_the_r1_bodies() {
        let scene = Scene::r1().expect("fixture valide");
        assert_eq!(scene.bodies().len(), 14);
        assert_eq!(scene.index_of("earth"), Some(3));
        assert_eq!(scene.epoch_tdb_s(), 820_497_600.0);
    }

    #[test]
    fn the_earth_follows_the_nbody_orbit_and_the_moon_stays_near_it() {
        let scene = Scene::r1().expect("fixture valide");
        let earth = scene.index_of("earth").expect("terre");
        let moon = scene.index_of("moon").expect("lune");
        wait_produced(&scene, scene.epoch_tdb_s() + 0.6 * JULIAN_YEAR_S);
        for years in [0.0, 0.1, 0.37, 0.5] {
            let dt = years * JULIAN_YEAR_S;
            let sun = scene.position_m(0, dt);
            let r = (scene.position_m(earth, dt) - sun).length();
            // Périhélie 1,471e11 m, aphélie 1,521e11 m (NASA fact sheet).
            assert!((1.46e11..1.53e11).contains(&r), "{years} an : {r} m");
            // Contrairement aux cercles du raccourci R0, la Lune orbite la Terre (3,6e8 à 4,1e8 m).
            let d = (scene.position_m(moon, dt) - scene.position_m(earth, dt)).length();
            assert!((3.5e8..4.2e8).contains(&d), "{years} an : Terre-Lune {d} m");
        }
        assert!(!scene.take_clamped(), "rien de borné après attente");
    }

    #[test]
    fn the_earth_moves_between_frames_and_the_sun_is_the_star() {
        let scene = Scene::r1().expect("fixture valide");
        let later_t = scene.epoch_tdb_s() + 0.25 * JULIAN_YEAR_S;
        wait_produced(&scene, later_t + 1.0);
        let first = scene.frame_state(scene.epoch_tdb_s()).expect("état");
        let later = scene.frame_state(later_t).expect("état");
        let moved =
            UniversePos::delta_m(first.objects[3].position, later.objects[3].position).length();
        assert!(moved > 1.0e11, "{moved} m");
        assert_eq!(first.objects[0].category.0, "star");
        assert_eq!(first.objects[3].category.0, "planet");
    }

    #[test]
    fn a_jump_forward_waits_for_the_physics_and_is_not_clamped() {
        let scene = Scene::r1().expect("fixture valide");
        let earth = scene.index_of("earth").expect("terre");
        // Cadence inconnue au premier appel : la cible vaut l'instant demandé, le fil produit puis l'échantillon
        // est servi (pas de position figée à l'époque).
        let moved = scene.position_m(earth, 0.25 * JULIAN_YEAR_S) - scene.position_m(earth, 0.0);
        assert!(moved.length() > 1.0e10, "{} m", moved.length());
        assert!(!scene.take_clamped());
    }

    #[test]
    fn an_instant_before_the_epoch_is_reported_as_clamped() {
        let scene = Scene::r1().expect("fixture valide");
        let _ = scene.position_m(0, 0.0);
        let _ = scene.position_m(0, -1000.0);
        assert!(scene.take_clamped());
        assert!(!scene.take_clamped(), "le drapeau est consommé");
    }

    #[test]
    fn a_clamped_sample_is_never_cached() {
        let scene = Scene::r1().expect("fixture valide");
        let _ = scene.position_m(0, 0.0);
        let _ = scene.position_m(0, -1000.0);
        assert!(scene.take_clamped());
        // Même instant, relu : l'échantillon borné n'a pas été mis en cache, il est refait et signalé de nouveau.
        let _ = scene.position_m(0, -1000.0);
        assert!(scene.take_clamped());
    }

    #[test]
    fn malformed_scenes_are_rejected() {
        assert!(Scene::parse("{}").is_err());
        assert!(Scene::parse("pas du json").is_err());
    }
}
