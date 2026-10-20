//! Interface `BodySource { positions_at(t, out) }` (spec § 4.1) et son adaptateur sur `sim::runner` (G5).
//!
//! Le rendu LIT l'état : la source n'accepte que des lectures d'instants (`sample_into`) et ne pilote jamais
//! l'intégration (le fil physique du runner suit l'horloge murale de présentation, sans retour du rendu).

use std::path::Path;

use pandora_sim::runner::{self, Handle, RunnerStats};
use pandora_sim::{Ias15Config, Scene, load_scene};

use crate::sim_clock::find_scene_file;

/// Source de positions des corps (m, repère barycentrique), échantillonnée à un instant TDB.
pub trait BodySource {
    /// Nombre de corps dont `positions_at` remplit `out`.
    fn body_count(&self) -> usize;

    /// Démarre la physique (appelé juste avant la première frame ; rend la main quand un premier pas est produit).
    fn start(&mut self) -> Result<(), String> {
        Ok(())
    }

    /// Positions à `t_tdb_s`. Retourne `true` si l'instant a été borné à la production disponible.
    fn positions_at(&mut self, t_tdb_s: f64, out: &mut [[f64; 3]]) -> Result<bool, String>;

    /// Statistiques instantanées du fil physique, s'il y en a un.
    fn stats(&self) -> Option<RunnerStats> {
        None
    }

    /// Arrête la physique et rend son bilan.
    fn stop(&mut self) -> Result<Option<RunnerSummary>, String> {
        Ok(None)
    }
}

/// Bilan du fil physique en fin de run (`run.json`, clé `runner`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RunnerSummary {
    pub stats: RunnerStats,
    pub threads: usize,
    pub warp_years_per_s: f64,
}

impl RunnerSummary {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "tSimTdbS": self.stats.t_sim,
            "steps": self.stats.steps,
            "clampCount": self.stats.clamp_count,
            "busyRatio": self.stats.busy_ratio,
            "threads": self.threads,
            "warpYearsPerS": self.warp_years_per_s,
        })
    }
}

/// Scénarios sans corps (quadrilatères, cubes de mesure) : aucune physique.
pub struct NoBodies;

impl BodySource for NoBodies {
    fn body_count(&self) -> usize {
        0
    }

    fn positions_at(&mut self, _t_tdb_s: f64, _out: &mut [[f64; 3]]) -> Result<bool, String> {
        Ok(false)
    }
}

/// Un corps de la scène : identité, rayon et état à T0.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneBody {
    pub id: String,
    pub radius_m: f64,
    pub position_m: [f64; 3],
    pub velocity_m_per_s: [f64; 3],
}

/// Description statique de la scène (métadonnées et état à T0). Les positions COURANTES viennent de la source.
#[derive(Debug, Clone, Default)]
pub struct SceneBodies {
    epoch_tdb_s: f64,
    bodies: Vec<SceneBody>,
}

/// Charge la scène nommée (`r1`) en la cherchant depuis le répertoire courant puis l'exécutable.
pub fn load_scene_named(scene: &str) -> Result<Scene, String> {
    let mut last = String::from("aucun point de départ de recherche");
    let starts = std::env::current_dir()
        .into_iter()
        .chain(std::env::current_exe());
    for start in starts {
        match find_scene_file(&start, scene) {
            Ok(path) => return load_scene_file(&path),
            Err(e) => last = e,
        }
    }
    Err(last)
}

fn load_scene_file(path: &Path) -> Result<Scene, String> {
    load_scene(path).map_err(|e| format!("scène {} : {e}", path.display()))
}

impl SceneBodies {
    pub fn from_scene(scene: &Scene) -> Self {
        Self {
            epoch_tdb_s: scene.epoch_tdb_s,
            bodies: scene
                .bodies
                .iter()
                .map(|b| SceneBody {
                    id: b.id.clone(),
                    radius_m: b.radius_m,
                    position_m: b.position_m,
                    velocity_m_per_s: b.velocity_m_per_s,
                })
                .collect(),
        }
    }

    /// Charge la scène nommée (voir [`load_scene_named`]).
    pub fn load(scene: &str) -> Result<Self, String> {
        Ok(Self::from_scene(&load_scene_named(scene)?))
    }

    pub fn bodies(&self) -> &[SceneBody] {
        &self.bodies
    }

    pub fn body(&self, id: &str) -> Option<&SceneBody> {
        self.bodies.iter().find(|b| b.id == id)
    }

    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.bodies.iter().position(|b| b.id == id)
    }

    pub fn epoch_tdb_s(&self) -> f64 {
        self.epoch_tdb_s
    }

    /// Position du corps à T0 (celle que le runner sert à l'époque).
    pub fn initial_position_m(&self, index: usize) -> [f64; 3] {
        self.bodies[index].position_m
    }

    /// Mouvement rectiligne uniforme depuis T0 : sert UNIQUEMENT aux tests de géométrie (cellules de `UniversePos`
    /// traversées), jamais au rendu.
    #[cfg(test)]
    pub fn kinematic_position_for_tests(&self, index: usize, t_tdb_s: f64) -> [f64; 3] {
        let body = &self.bodies[index];
        let dt = t_tdb_s - self.epoch_tdb_s;
        std::array::from_fn(|axis| body.position_m[axis] + body.velocity_m_per_s[axis] * dt)
    }
}

/// Délai maximal d'attente du premier pas du fil physique.
const FIRST_STEP_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// Adaptateur de `sim::runner` : démarre le fil physique à `start`, échantillonne ses polynômes.
pub struct RunnerSource {
    scene: Option<Scene>,
    bodies: usize,
    warp_years_per_s: f64,
    handle: Option<Handle>,
}

impl RunnerSource {
    /// `warp_years_per_s` = 0 fige le temps (un seul pas est produit : positions de T0).
    pub fn new(scene: Scene, warp_years_per_s: f64) -> Self {
        Self {
            bodies: scene.bodies.len(),
            scene: Some(scene),
            warp_years_per_s,
            handle: None,
        }
    }
}

impl BodySource for RunnerSource {
    fn body_count(&self) -> usize {
        self.bodies
    }

    fn start(&mut self) -> Result<(), String> {
        let scene = self.scene.take().ok_or("runner déjà démarré")?;
        let handle = runner::start(scene, Ias15Config::default(), self.warp_years_per_s)
            .map_err(|e| format!("démarrage du runner : {e}"))?;
        let waited = std::time::Instant::now();
        while handle.stats().steps == 0 {
            if handle.is_finished() || waited.elapsed() > FIRST_STEP_TIMEOUT {
                return Err("le fil physique n'a produit aucun pas".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        self.handle = Some(handle);
        Ok(())
    }

    fn positions_at(&mut self, t_tdb_s: f64, out: &mut [[f64; 3]]) -> Result<bool, String> {
        if self
            .handle
            .as_ref()
            .ok_or("runner non démarré")?
            .is_finished()
        {
            // Le fil s'est arrêté (échec d'intégration) : on remonte son vrai diagnostic.
            let cause = self
                .handle
                .take()
                .map_or_else(String::new, |h| match h.stop() {
                    Err(e) => e.to_string(),
                    Ok(_) => "arrêt sans erreur".into(),
                });
            return Err(format!(
                "le fil physique s'est arrêté en cours de run : {cause}"
            ));
        }
        let handle = self.handle.as_ref().ok_or("runner non démarré")?;
        handle
            .sample_into(t_tdb_s, out)
            .map(|sample| sample.clamped)
            .map_err(|e| format!("échantillonnage du runner : {e}"))
    }

    fn stats(&self) -> Option<RunnerStats> {
        self.handle.as_ref().map(Handle::stats)
    }

    fn stop(&mut self) -> Result<Option<RunnerSummary>, String> {
        let Some(handle) = self.handle.take() else {
            return Ok(None);
        };
        let stats = handle.stats();
        let threads = handle
            .stop()
            .map_err(|e| format!("arrêt du runner : {e}"))?
            .threads;
        Ok(Some(RunnerSummary {
            stats,
            threads,
            warp_years_per_s: self.warp_years_per_s,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_is_declared() {}

    #[test]
    fn r1_scene_has_the_earth() {
        let scene = SceneBodies::load("r1").expect("scène r1");
        assert_eq!(scene.bodies().len(), 14);
        let earth = scene.body("earth").expect("terre");
        assert!((earth.radius_m - 6_371_008.4).abs() < 1.0);
    }

    /// Le runner sert exactement l'état de T0 à l'époque, puis des positions qui évoluent selon la vraie dynamique.
    #[test]
    fn the_runner_serves_t0_then_integrated_positions() {
        let scene = load_scene_named("r1").expect("scène r1");
        let info = SceneBodies::from_scene(&scene);
        let earth = info.index_of("earth").expect("terre");
        let mut source = RunnerSource::new(scene, 1.0);
        assert!(source.positions_at(info.epoch_tdb_s(), &mut []).is_err());
        source.start().expect("démarrage");
        let mut out = vec![[0.0; 3]; source.body_count()];
        let clamped = source
            .positions_at(info.epoch_tdb_s(), &mut out)
            .expect("T0");
        assert!(!clamped);
        assert_eq!(out[earth], info.initial_position_m(earth));
        // 0,1 s mural à 1 an/s : le fil physique est en avance de LEAD_S (0,25 s) sur l'horloge.
        let later = info.epoch_tdb_s() + 0.1 * 365.25 * 86_400.0;
        // Le fil physique est en avance sur l'horloge dans l'application ; ici on attend qu'il ait produit l'instant.
        let waited = std::time::Instant::now();
        while source.stats().is_some_and(|s| s.t_sim < later) {
            assert!(waited.elapsed().as_secs() < 20, "{:?}", source.stats());
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let clamped = source.positions_at(later, &mut out).expect("T0 + 0,1 an");
        assert!(!clamped, "{:?}", source.stats());
        let moved = (0..3)
            .map(|a| (out[earth][a] - info.initial_position_m(earth)[a]).powi(2))
            .sum::<f64>()
            .sqrt();
        // La Terre parcourt ~ 30 km/s pendant 0,1 an : ~ 9,4e10 m.
        assert!(moved > 5.0e10 && moved < 1.5e11, "{moved}");
        let summary = source.stop().expect("arrêt").expect("bilan");
        assert!(summary.stats.steps > 0);
        assert_eq!(summary.stats.clamp_count, 0);
    }

    #[test]
    fn frozen_time_serves_the_initial_state_without_clamping() {
        let scene = load_scene_named("r1").expect("scène r1");
        let info = SceneBodies::from_scene(&scene);
        let mut source = RunnerSource::new(scene, 0.0);
        source.start().expect("démarrage");
        let mut out = vec![[0.0; 3]; source.body_count()];
        for _ in 0..3 {
            assert!(!source.positions_at(info.epoch_tdb_s(), &mut out).unwrap());
        }
        let sun = info.index_of("sun").expect("soleil");
        assert_eq!(out[sun], info.initial_position_m(sun));
        let summary = source.stop().expect("arrêt").expect("bilan");
        assert_eq!(summary.stats.steps, 1);
    }

    /// Deux corps superposés : l'intégration échoue (force non finie) ; l'erreur réelle remonte, pas un message générique.
    #[test]
    fn a_dead_physics_thread_reports_its_real_error() {
        let text = r#"{"formatVersion":1,"name":"bad","epochTdbS":1000,"primaryIndex":0,"bodies":[
            {"id":"a","name":"A","gmM3PerS2":1e20,"radiusM":7e8,"positionM":[0,0,0],"velocityMPerS":[0,0,0]},
            {"id":"b","name":"B","gmM3PerS2":4e14,"radiusM":6e6,"positionM":[0,0,0],"velocityMPerS":[0,0,0]}]}"#;
        let scene = pandora_sim::parse_scene(text).expect("scène");
        let mut source = RunnerSource::new(scene, 1.0);
        // Le démarrage peut déjà échouer (aucun pas produit) ou réussir avant l'arrêt du fil.
        if source.start().is_err() {
            return;
        }
        let mut out = vec![[0.0; 3]; 2];
        let waited = std::time::Instant::now();
        loop {
            match source.positions_at(1000.0, &mut out) {
                Err(e) => {
                    assert!(e.contains("s'est arrêté") && e.len() > 45, "{e}");
                    break;
                }
                Ok(_) => assert!(waited.elapsed().as_secs() < 10, "le fil ne s'arrête pas"),
            }
        }
    }

    #[test]
    fn no_bodies_source_is_empty() {
        let mut none = NoBodies;
        assert_eq!(none.body_count(), 0);
        assert!(!none.positions_at(0.0, &mut []).unwrap());
    }
}
