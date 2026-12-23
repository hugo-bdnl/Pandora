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

use pandora_app::{
    CategoryId, Emission, FrameState, ObjectId, ObjectSample, RenderHint,
    TEMPERATURE_SUN_NOMINAL_K, luminosity_w,
};
use pandora_coords::UniversePos;
use pandora_coords::glam::DVec3;
use pandora_render::geometry::{MeshKind, test_material};
use pandora_render::shadows::{ShadowPlan, ShadowSources};
use pandora_render::shape::BodyShape;
use pandora_render::{BodyDraw, MaterialKey, RenderFrame};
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
/// Lunes et aplatissements d'E1.2 ajoutés à `r1` (généré par `fixtures/gen_e12.py` depuis `data/`).
const FIXTURE_E12: &str = include_str!("../fixtures/scene-e12.json");

/// Noms de scène acceptés par `--scene`.
pub const SCENE_NAMES: [&str; 2] = ["r1", "e12"];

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

/// Lune de la scène `e12` : propagée par rotation uniforme de son état relatif à la planète à l'époque (orbite circulaire de
/// substitution, vitesse angulaire de l'époque). Les positions des planètes restent celles du fil physique ; les lunes ne
/// l'influencent pas (leur GM est déjà dans celui du système). Suffisant pour mesurer le coût de rendu, pas une éphéméride.
#[derive(Debug, Clone, PartialEq)]
struct Moon {
    /// Indice du corps parent dans `bodies`.
    parent: usize,
    rel_position_m: DVec3,
    /// Axe unitaire du moment cinétique relatif.
    axis: DVec3,
    /// Vitesse angulaire (rad/s) à l'époque.
    rate_rad_per_s: f64,
}

impl Moon {
    fn new(
        parent: usize,
        rel_position_m: DVec3,
        rel_velocity_m_per_s: DVec3,
    ) -> Result<Self, String> {
        let h = rel_position_m.cross(rel_velocity_m_per_s);
        let r2 = rel_position_m.length_squared();
        if !(h.length() > 0.0 && r2 > 0.0) {
            return Err("lune : état relatif dégénéré".to_owned());
        }
        Ok(Self {
            parent,
            rel_position_m,
            axis: h.normalize(),
            rate_rad_per_s: h.length() / r2,
        })
    }

    /// Position relative à la planète `dt_s` secondes après l'époque (rotation de Rodrigues autour de l'axe orbital).
    fn relative_at(&self, dt_s: f64) -> DVec3 {
        let (sin, cos) = (self.rate_rad_per_s * dt_s).sin_cos();
        let r = self.rel_position_m;
        r * cos + self.axis.cross(r) * sin + self.axis * (self.axis.dot(r) * (1.0 - cos))
    }
}

#[derive(Debug)]
pub struct Scene {
    epoch_tdb_s: f64,
    primary: usize,
    bodies: Vec<SceneBody>,
    /// Nombre de corps du fil physique (les `r1` : 14) ; les corps suivants sont des lunes.
    physics_len: usize,
    moons: Vec<Moon>,
    /// Aplatissement pck00011 par corps (même indice que `bodies`) ; vide pour `r1` (toutes sphères).
    shapes: Vec<Option<BodyShape>>,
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

    /// Scène du contenu d'E1.2 : les 14 corps de `r1` (fil physique), les 12 lunes (26 corps) et les aplatissements pck00011.
    pub fn e12() -> Result<Self, String> {
        let mut scene = Self::parse(FIXTURE)?;
        scene.add_e12_content(FIXTURE_E12)?;
        Ok(scene)
    }

    /// Scène par nom (`--scene`).
    pub fn named(name: &str) -> Result<Self, String> {
        match name {
            "r1" => Self::r1(),
            "e12" => Self::e12(),
            other => Err(format!(
                "scène inconnue : `{other}` (parmi {SCENE_NAMES:?})"
            )),
        }
    }

    fn add_e12_content(&mut self, text: &str) -> Result<(), String> {
        let json: serde_json::Value =
            serde_json::from_str(text).map_err(|e| format!("scène e12 : {e}"))?;
        if json["epochTdbS"].as_f64() != Some(self.epoch_tdb_s) {
            return Err("scène e12 : époque différente de r1".to_owned());
        }
        let mut moons = Vec::new();
        for m in json["moons"].as_array().ok_or("scène e12 : moons absent")? {
            let parent_id = m["parent"].as_str().ok_or("lune sans parent")?;
            let parent = self
                .index_of(parent_id)
                .ok_or_else(|| format!("lune : parent `{parent_id}` absent de r1"))?;
            let (body, _) = parse_body(&serde_json::json!({
                "id": m["id"], "radiusM": m["radiusM"], "gmM3PerS2": m["gmM3PerS2"],
                "positionM": [0.0, 0.0, 0.0], "velocityMPerS": [0.0, 0.0, 0.0],
            }))?;
            let rel = |key: &str| vec3(&m[key], key).map(DVec3::from_array);
            moons.push((
                body,
                Moon::new(parent, rel("relPositionM")?, rel("relVelocityMPerS")?)?,
            ));
        }
        let mut shapes = vec![None; self.bodies.len() + moons.len()];
        for s in json["shapes"]
            .as_array()
            .ok_or("scène e12 : shapes absent")?
        {
            let id = s["id"].as_str().ok_or("forme sans id")?;
            let index = self
                .index_of(id)
                .ok_or_else(|| format!("forme : `{id}` absent de r1"))?;
            let num = |k: &str| {
                s[k].as_f64()
                    .ok_or_else(|| format!("forme {id} : {k} absent"))
            };
            shapes[index] = BodyShape::from_pck(
                num("equatorialM")?,
                num("polarM")?,
                num("referenceRadiusM")?,
                self.bodies[index].radius_m,
            );
        }
        self.physics_len = self.bodies.len();
        for (body, moon) in moons {
            self.bodies.push(body);
            self.moons.push(moon);
        }
        self.shapes = shapes;
        Ok(())
    }

    /// Nombre de lunes de la scène (0 pour `r1`, 12 pour `e12`).
    pub fn moon_count(&self) -> usize {
        self.moons.len()
    }

    /// Nombre de corps aplatis (dessinés en ellipsoïde).
    pub fn flattened_count(&self) -> usize {
        self.shapes.iter().flatten().count()
    }

    /// Contenu de la scène, écrit dans `scene.json` : nombre de corps, de lunes et de corps aplatis.
    pub fn summary_json(&self) -> serde_json::Value {
        serde_json::json!({
            "scene": if self.moons.is_empty() { "r1" } else { "e12" },
            "bodies": self.bodies.len(),
            "moons": self.moon_count(),
            "flattened": self.flattened_count(),
            "rings": self.ring_body_count(),
        })
    }

    /// Vrai pour la scène `e12` : ses corps portent les clés de matériau du produit.
    fn is_e12(&self) -> bool {
        !self.moons.is_empty()
    }

    /// Clé de matériau du corps `id`. `r1` : clé de test (couleur unie, hors ombres), inchangée bit à bit : c'est la référence B de
    /// CA-151. `e12` : la clé du produit, le nom du corps en minuscules (`content::categories::sphere_named`) : texture d'albédo
    /// du corps, ombres (`shadows::takes_part`), anneaux de Saturne (`rings::spec_for`) et atmosphère de la Terre.
    fn material_of(&self, id: &str, is_sun: bool) -> MaterialKey {
        if self.is_e12() {
            MaterialKey(id.to_lowercase())
        } else {
            test_material(MeshKind::Sphere, Self::rgb_of(id), is_sun)
        }
    }

    /// Distance du centre du corps `index` à sa surface dans la direction unitaire `direction` (repère monde) à `t_tdb_s` : le
    /// rayon pour une sphère, le rayon de l'ellipsoïde de révolution de pck00011 (pôle IAU du corps) pour un corps aplati.
    pub fn surface_radius_toward_m(&self, index: usize, t_tdb_s: f64, direction: DVec3) -> f64 {
        let Some(Some(shape)) = self.shapes.get(index) else {
            return self.bodies[index].radius_m;
        };
        let pole =
            pandora_app::orientation::body_orientation(&self.bodies[index].id, t_tdb_s) * DVec3::Y;
        let k = direction.dot(pole);
        let (a, c) = (shape.equatorial_m, shape.polar_m());
        1.0 / ((1.0 - k * k) / (a * a) + k * k / (c * c)).sqrt()
    }

    /// Forme aplatie du corps `index`, `None` pour une sphère.
    #[cfg(test)]
    pub fn shapes_of(&self, index: usize) -> Option<BodyShape> {
        self.shapes.get(index).copied().flatten()
    }

    /// Corps de la scène dessinés avec des anneaux (clé reconnue par `rings::spec_for`).
    pub fn ring_body_count(&self) -> usize {
        self.bodies
            .iter()
            .filter(|b| {
                self.is_e12()
                    && pandora_render::rings::spec_for(&self.material_of(&b.id, false).0).is_some()
            })
            .count()
    }

    /// Participants du plan d'ombres de la scène à `t_tdb_s` : `ShadowPlan::build` (celui de la passe `planets`) sur les corps
    /// dessinés par le pilote, à l'échelle réelle (`radius_scale` 1). Le Soleil, les clés de test et les repères au sol n'y sont
    /// pas.
    pub fn shadow_participants(&self, t_tdb_s: f64) -> Result<usize, String> {
        let state = self.frame_state(t_tdb_s)?;
        let bridged =
            pandora_app::bridge::bridge(&state, &pandora_app::bridge::ShapeTable::default());
        let mut bodies = bridged.bodies;
        bodies.extend(self.shaped_draws(t_tdb_s)?);
        let frame = RenderFrame {
            camera: pandora_coords::CameraView::looking_along(
                bridged.sun.unwrap_or(UniversePos::ORIGIN),
                DVec3::X,
                DVec3::Z,
                pandora_coords::DEFAULT_FOV_Y_RAD,
            ),
            lights: &bridged.lights,
            bodies: &bodies,
            points: &[],
            markers: &[],
            radius_scale: 1.0,
            t_tdb_s,
            light_time: None,
        };
        let mut plan = ShadowPlan::default();
        plan.build(&ShadowSources { frame: &frame });
        Ok(plan.participants())
    }

    /// Couleur d'affichage provisoire du corps `id`.
    fn rgb_of(id: &str) -> [u8; 3] {
        COLORS
            .iter()
            .find(|(c, _)| *c == id)
            .map_or([140, 140, 140], |c| c.1)
    }

    /// Corps aplatis à `t_tdb_s`, prêts à dessiner (`BodyDraw::shape`). Le pont du produit (`bridge`) ne donne des formes qu'à
    /// ses propres objets : en lab elles passent par les corps supplémentaires du pilote, et `frame_state` les omet pour ne pas
    /// les dessiner deux fois. Vide pour `r1`.
    pub fn shaped_draws(&self, t_tdb_s: f64) -> Result<Vec<BodyDraw>, String> {
        if self.shapes.iter().all(Option::is_none) {
            return Ok(Vec::new());
        }
        let positions = self.positions_at(t_tdb_s)?;
        let mut out = Vec::new();
        for (index, shape) in self.shapes.iter().enumerate() {
            let Some(shape) = shape else { continue };
            let body = &self.bodies[index];
            out.push(BodyDraw {
                key: index as u64,
                position: UniversePos::try_from_meters(DVec3::from_array(positions[index]))
                    .map_err(|e| format!("{} : {e}", body.id))?,
                radius_m: body.radius_m,
                orientation: pandora_app::orientation::body_orientation(&body.id, t_tdb_s),
                material: self.material_of(&body.id, false),
                shape: Some(*shape),
                emission: None,
                tint: None,
            });
        }
        Ok(out)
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
        let physics_len = bodies.len();
        Ok(Self {
            epoch_tdb_s,
            primary,
            bodies,
            physics_len,
            moons: Vec::new(),
            shapes: Vec::new(),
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

    #[cfg(test)]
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
        let mut positions = cache.positions_m.clone();
        let dt_s = t_tdb_s - self.epoch_tdb_s;
        for moon in &self.moons {
            let parent = DVec3::from_array(positions[moon.parent]);
            positions.push((parent + moon.relative_at(dt_s)).to_array());
        }
        Ok(positions)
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
            .filter(|(index, _)| self.shapes.get(*index).is_none_or(Option::is_none))
            .map(|(index, (body, position_m))| {
                let position = UniversePos::try_from_meters(DVec3::from_array(*position_m))
                    .map_err(|e| format!("{} : {e}", body.id))?;
                let is_sun = index == self.primary;
                Ok(ObjectSample {
                    id: ObjectId(index as u64),
                    position,
                    radius_m: body.radius_m,
                    orientation: pandora_app::orientation::body_orientation(&body.id, t_tdb_s),
                    category: CategoryId(
                        if is_sun {
                            "star"
                        } else if index >= self.physics_len {
                            "moon"
                        } else {
                            "planet"
                        }
                        .to_owned(),
                    ),
                    horizons_id: None,
                    hint: RenderHint::Sphere {
                        texture: Some(self.material_of(&body.id, is_sun).0),
                    },
                    // Seul le Soleil émet (ADR-0031), aux valeurs nominales comme dans le produit.
                    emission: is_sun.then_some(Emission {
                        radius_m: body.radius_m,
                        effective_temperature_k: TEMPERATURE_SUN_NOMINAL_K,
                        luminosity_w: luminosity_w(body.radius_m, TEMPERATURE_SUN_NOMINAL_K),
                    }),
                    tint: None,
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
    fn the_e12_scene_has_26_bodies_12_moons_flattening_and_active_shadows() {
        let scene = Scene::e12().expect("scène e12");
        assert_eq!(scene.bodies().len(), 26);
        assert_eq!(scene.moon_count(), 12);
        // Aplatissement pck00011 : Terre, Mercure, Mars, Jupiter, Saturne, Uranus, Neptune.
        assert_eq!(scene.flattened_count(), 7);
        assert_eq!(
            scene.bodies().len() - scene.moon_count(),
            14,
            "les 14 de r1"
        );
        // Ombres : le réglage du produit est actif par défaut, le lab ne le touche pas ; la preuve mesurée est `shadows.enabled`
        // de `run.json` (valeur lue sur le rendu). Ici : une étoile éclaire et chaque lune est un corps dessiné.
        assert!(pandora_render::tonemap::PostSettings::default().shadows_enabled());
        let t = scene.epoch_tdb_s() + 0.1 * JULIAN_YEAR_S;
        wait_produced(&scene, t + 1.0);
        let state = scene.frame_state(t).expect("état");
        assert_eq!(
            state
                .objects
                .iter()
                .filter(|o| o.category.0 == "star")
                .count(),
            1
        );
        assert_eq!(
            state
                .objects
                .iter()
                .filter(|o| o.category.0 == "moon")
                .count(),
            12
        );
        let shaped = scene.shaped_draws(t).expect("formes");
        assert_eq!(shaped.len(), 7);
        assert!(shaped.iter().all(|d| d.shape.is_some()));
        // Chaque corps est dessiné une fois : état + formes = 26 clés distinctes.
        let mut keys: Vec<u64> = state
            .objects
            .iter()
            .map(|o| o.id.0)
            .chain(shaped.iter().map(|d| d.key))
            .collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), 26);
        assert_eq!(
            scene.index_of("earth"),
            Some(3),
            "la Terre garde son indice (path)"
        );
    }

    /// Ombres de la scène `e12` : le plan du produit retient les 25 corps non solaires (planètes, naines, astéroïdes, Lune et 12
    /// lunes), le Soleil n'y est pas ; les anneaux de Saturne sont reconnus. `r1` (clés de test) : aucun participant.
    #[test]
    fn the_e12_scene_has_shadow_participants_and_the_saturn_rings_r1_has_none() {
        let e12 = Scene::e12().expect("scène e12");
        let t = e12.epoch_tdb_s() + 0.1 * JULIAN_YEAR_S;
        wait_produced(&e12, t + 1.0);
        assert_eq!(e12.shadow_participants(t).expect("plan"), 25);
        assert_eq!(e12.ring_body_count(), 1);
        let saturn = e12.index_of("saturn").expect("Saturne");
        assert!(pandora_render::rings::spec_for(&e12.material_of("saturn", false).0).is_some());
        assert!(e12.shapes_of(saturn).is_some(), "Saturne aplati");
        // Terre, Lune, Jupiter et une lune : clés du produit (aucune clé de test).
        for id in ["earth", "moon", "jupiter", "io", "saturn", "neptune"] {
            let key = e12.material_of(id, false);
            assert_eq!(key.0, id);
            assert!(pandora_render::shadows::takes_part(&key.0), "{id}");
        }
        let r1 = Scene::r1().expect("scène r1");
        wait_produced(&r1, t + 1.0);
        assert_eq!(r1.shadow_participants(t).expect("plan"), 0);
        assert_eq!(r1.ring_body_count(), 0);
        // r1 : mêmes clés de test qu'avant (référence B de CA-151).
        let state = r1.frame_state(t).expect("état");
        for (o, b) in state.objects.iter().zip(r1.bodies()) {
            let RenderHint::Sphere { texture } = &o.hint else {
                panic!("sphère attendue")
            };
            let expected = test_material(MeshKind::Sphere, Scene::rgb_of(&b.id), o.id.0 == 0);
            assert_eq!(texture.as_deref(), Some(expected.0.as_str()), "{}", b.id);
        }
        // Les anneaux sont livrés avec les textures du produit.
        let rings = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/textures/saturn_rings.ktx2");
        assert!(rings.is_file(), "{}", rings.display());
    }

    #[test]
    fn the_moons_orbit_their_planet_at_their_real_distance() {
        let scene = Scene::e12().expect("scène e12");
        let io = scene.index_of("io").expect("Io");
        let jupiter = scene.index_of("jupiter").expect("Jupiter");
        let europa = scene.index_of("europa").expect("Europe");
        for years in [0.0, 0.003, 0.2, 0.9] {
            let dt = years * JULIAN_YEAR_S;
            wait_produced(&scene, scene.epoch_tdb_s() + dt + 1.0);
            let d = (scene.position_m(io, dt) - scene.position_m(jupiter, dt)).length();
            // Io : demi-grand axe 4,217e8 m (e = 0,004).
            assert!((4.1e8..4.3e8).contains(&d), "{years} an : Jupiter-Io {d} m");
        }
        let a = scene.position_m(europa, 0.0) - scene.position_m(jupiter, 0.0);
        let b = scene.position_m(europa, 86_400.0) - scene.position_m(jupiter, 86_400.0);
        assert!((a - b).length() > 1.0e8, "Europe se déplace en un jour");
    }

    #[test]
    fn named_scenes_and_unknown_names() {
        assert_eq!(Scene::named("r1").expect("r1").bodies().len(), 14);
        assert_eq!(Scene::named("e12").expect("e12").bodies().len(), 26);
        assert!(Scene::named("r2").is_err());
    }

    #[test]
    fn malformed_scenes_are_rejected() {
        assert!(Scene::parse("{}").is_err());
        assert!(Scene::parse("pas du json").is_err());
    }
}
