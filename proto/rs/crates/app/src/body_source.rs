//! Interface `BodySource { positions_at(t, out) }` (spec § 4.1) : faux source (positions figées de la scène) jusqu'à
//! G5, puis adaptateur `sim::runner`.

use std::path::Path;

use crate::sim_clock::find_scene_file;

/// Source de positions des corps (m, repère barycentrique), échantillonnée à un instant TDB.
pub trait BodySource {
    fn positions_at(&mut self, t_tdb_s: f64, out: &mut [[f64; 3]]);
}

/// Un corps de la scène figée.
#[derive(Debug, Clone, PartialEq)]
pub struct FrozenBody {
    pub id: String,
    pub radius_m: f64,
    pub position_m: [f64; 3],
}

/// Faux source : positions de la scène à T0, indépendantes du temps (jusqu'à G5).
#[derive(Debug, Clone, Default)]
pub struct FrozenSource {
    bodies: Vec<FrozenBody>,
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

impl FrozenSource {
    /// Lit `bodies[] {id, radiusM, positionM}` d'un fichier de scène.
    pub fn from_scene_file(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("lecture de {} : {e}", path.display()))?;
        let json: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("JSON de {} : {e}", path.display()))?;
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
            bodies.push(FrozenBody {
                id,
                radius_m,
                position_m,
            });
        }
        Ok(Self { bodies })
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

    pub fn bodies(&self) -> &[FrozenBody] {
        &self.bodies
    }

    pub fn body(&self, id: &str) -> Option<&FrozenBody> {
        self.bodies.iter().find(|b| b.id == id)
    }
}

impl BodySource for FrozenSource {
    fn positions_at(&mut self, _t_tdb_s: f64, out: &mut [[f64; 3]]) {
        for (slot, body) in out.iter_mut().zip(&self.bodies) {
            *slot = body.position_m;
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
        let source = FrozenSource::load("r1").expect("scène r1");
        assert_eq!(source.bodies().len(), 14);
        let earth = source.body("earth").expect("terre");
        assert!((earth.radius_m - 6_371_008.4).abs() < 1.0);
    }

    #[test]
    fn positions_are_time_independent() {
        let mut source = FrozenSource::load("r1").expect("scène r1");
        let mut a = vec![[0.0; 3]; 14];
        let mut b = vec![[0.0; 3]; 14];
        source.positions_at(0.0, &mut a);
        source.positions_at(1.0e9, &mut b);
        assert_eq!(a, b);
    }
}
