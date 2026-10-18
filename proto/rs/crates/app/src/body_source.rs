//! Interface `BodySource { positions_at(t, out) }` (spec § 4.1) : source provisoire à mouvement rectiligne uniforme
//! jusqu'à G5, puis adaptateur `sim::runner`.

use std::path::Path;

use crate::sim_clock::find_scene_file;

/// Source de positions des corps (m, repère barycentrique), échantillonnée à un instant TDB.
pub trait BodySource {
    fn positions_at(&mut self, t_tdb_s: f64, out: &mut [[f64; 3]]);
}

/// Un corps de la scène.
#[derive(Debug, Clone, PartialEq)]
pub struct LinearBody {
    pub id: String,
    pub radius_m: f64,
    pub position_m: [f64; 3],
    pub velocity_m_per_s: [f64; 3],
}

/// Source provisoire (jusqu'à G5) : chaque corps part de sa position à T0 et suit un mouvement rectiligne uniforme
/// à sa vitesse initiale. Ce n'est PAS de la physique : les positions changent à chaque instant présenté, ce qui
/// exerce le rendu relatif caméra comme le fera `sim::runner` (§ 4.5), sans en reproduire les trajectoires.
#[derive(Debug, Clone, Default)]
pub struct LinearSource {
    epoch_tdb_s: f64,
    bodies: Vec<LinearBody>,
}

fn vec3(value: &serde_json::Value, what: &str) -> Result<[f64; 3], String> {
    let array = value
        .as_array()
        .filter(|a| a.len() == 3)
        .ok_or(format!("{what} : 3 nombres attendus"))?;
    let mut out = [0.0; 3];
    for (slot, item) in out.iter_mut().zip(array) {
        *slot = item
            .as_f64()
            .filter(|v| v.is_finite())
            .ok_or(format!("{what} : nombre fini attendu"))?;
    }
    Ok(out)
}

impl LinearSource {
    /// Lit `epochTdbS` et `bodies[] {id, radiusM, positionM, velocityMPerS}` d'un fichier de scène.
    pub fn from_scene_file(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("lecture de {} : {e}", path.display()))?;
        let json: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("JSON de {} : {e}", path.display()))?;
        let epoch_tdb_s = json
            .get("epochTdbS")
            .and_then(serde_json::Value::as_f64)
            .filter(|v| v.is_finite())
            .ok_or_else(|| format!("`epochTdbS` absent de {}", path.display()))?;
        let list = json
            .get("bodies")
            .and_then(serde_json::Value::as_array)
            .ok_or_else(|| format!("`bodies` absent de {}", path.display()))?;
        let mut bodies = Vec::with_capacity(list.len());
        for body in list {
            let id = body
                .get("id")
                .and_then(serde_json::Value::as_str)
                .ok_or("corps sans `id`")?
                .to_string();
            let radius_m = body
                .get("radiusM")
                .and_then(serde_json::Value::as_f64)
                .filter(|r| r.is_finite() && *r > 0.0)
                .ok_or_else(|| format!("{id} : `radiusM` invalide"))?;
            let position_m = vec3(
                body.get("positionM")
                    .ok_or_else(|| format!("{id} : `positionM` absent"))?,
                &id,
            )?;
            let velocity_m_per_s = vec3(
                body.get("velocityMPerS")
                    .ok_or_else(|| format!("{id} : `velocityMPerS` absent"))?,
                &id,
            )?;
            bodies.push(LinearBody {
                id,
                radius_m,
                position_m,
                velocity_m_per_s,
            });
        }
        Ok(Self {
            epoch_tdb_s,
            bodies,
        })
    }

    /// Charge la scène nommée (`r1`) en la cherchant depuis le répertoire courant puis l'exécutable.
    pub fn load(scene: &str) -> Result<Self, String> {
        let mut last = String::from("aucun point de départ de recherche");
        let mut starts = Vec::new();
        if let Ok(cwd) = std::env::current_dir() {
            starts.push(cwd);
        }
        if let Ok(exe) = std::env::current_exe() {
            starts.push(exe);
        }
        for start in starts {
            match find_scene_file(&start, scene) {
                Ok(path) => return Self::from_scene_file(&path),
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    pub fn bodies(&self) -> &[LinearBody] {
        &self.bodies
    }

    pub fn body(&self, id: &str) -> Option<&LinearBody> {
        self.bodies.iter().find(|b| b.id == id)
    }

    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.bodies.iter().position(|b| b.id == id)
    }

    pub fn epoch_tdb_s(&self) -> f64 {
        self.epoch_tdb_s
    }

    /// Position d'un corps à `t_tdb_s`.
    pub fn position_of(&self, index: usize, t_tdb_s: f64) -> [f64; 3] {
        let body = &self.bodies[index];
        let dt = t_tdb_s - self.epoch_tdb_s;
        let mut out = body.position_m;
        for (axis, value) in out.iter_mut().enumerate() {
            *value += body.velocity_m_per_s[axis] * dt;
        }
        out
    }
}

impl BodySource for LinearSource {
    fn positions_at(&mut self, t_tdb_s: f64, out: &mut [[f64; 3]]) {
        for (index, slot) in out.iter_mut().enumerate().take(self.bodies.len()) {
            *slot = self.position_of(index, t_tdb_s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_is_declared() {}

    #[test]
    fn r1_scene_has_the_earth() {
        let source = LinearSource::load("r1").expect("scène r1");
        assert_eq!(source.bodies().len(), 14);
        let earth = source.body("earth").expect("terre");
        assert!((earth.radius_m - 6_371_008.4).abs() < 1.0);
    }

    #[test]
    fn positions_start_at_t0_and_move_linearly() {
        let mut source = LinearSource::load("r1").expect("scène r1");
        let t0 = source.epoch_tdb_s();
        let mut a = vec![[0.0; 3]; 14];
        let mut b = vec![[0.0; 3]; 14];
        source.positions_at(t0, &mut a);
        source.positions_at(t0 + 1000.0, &mut b);
        let earth = source.index_of("earth").expect("terre");
        assert_eq!(a[earth], source.bodies()[earth].position_m);
        let v = source.bodies()[earth].velocity_m_per_s;
        for axis in 0..3 {
            assert!((b[earth][axis] - a[earth][axis] - v[axis] * 1000.0).abs() < 1.0e-3);
        }
        // La Terre se déplace d'environ 30 km/s.
        let speed = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        assert!(speed > 2.5e4 && speed < 3.5e4);
    }
}
