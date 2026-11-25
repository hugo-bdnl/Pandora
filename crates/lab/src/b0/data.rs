//! Données du banc B0 : scène globale d'E1.1 (états DE441 à T0, GM de DE440 : `data/ephemeris/2026.json`,
//! `data/bodies/bodies.json`) et états Horizons `500@b` des sous-systèmes (`measurements/b0/data/horizons-500b.json`,
//! extraits par `measurements/b0/extract_horizons.py` selon `docs/physics/validation.md`).
//!
//! Ce n'est pas le pipeline du lot 0c (données régénérables) : lecture directe, jetable, de ce qui est déjà dans le dépôt.

use std::collections::BTreeMap;
use std::path::Path;

use pandora_sim::{BodyState, State};
use serde_json::Value;

/// Horizons des sous-systèmes, embarqué dans le binaire (extraction du 2026-11-23, voir l'en-tête du fichier).
const HORIZONS_JSON: &str = include_str!("../../../../measurements/b0/data/horizons-500b.json");

/// Nombre de corps du global d'E1.1 (Soleil, Mercure, Vénus, Terre, Lune, Mars, Jupiter à Pluton, Cérès, Pallas, Vesta).
pub const GLOBAL_BODIES: usize = 14;
/// Instant de départ du banc : 2026-01-01 00:00 TDB, secondes depuis J2000 (première époque de `2026.json`).
pub const T0_TDB_S: f64 = 820_497_600.0;
/// Jour julien TDB de T0 (celui de la requête Horizons).
pub const T0_JD_TDB: f64 = 2_461_041.5;

/// Un corps du global à T0.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneBody {
    pub name: String,
    pub gm_m3_per_s2: f64,
    pub radius_m: f64,
    pub position_m: [f64; 3],
    pub velocity_m_per_s: [f64; 3],
}

/// Le global d'E1.1 à T0.
#[derive(Debug, Clone)]
pub struct Scene {
    pub bodies: Vec<SceneBody>,
}

impl Scene {
    /// État de l'intégrateur global (le Soleil en tête), `gm_override` remplaçant des GM par indice.
    pub fn state(&self, gm_override: &[(usize, f64)]) -> State {
        State {
            t_tdb_s: T0_TDB_S,
            bodies: self
                .bodies
                .iter()
                .enumerate()
                .map(|(i, b)| BodyState {
                    position_m: b.position_m,
                    velocity_m_per_s: b.velocity_m_per_s,
                    gm_m3_per_s2: gm_override
                        .iter()
                        .find(|(k, _)| *k == i)
                        .map_or(b.gm_m3_per_s2, |(_, g)| *g),
                    radius_m: b.radius_m,
                })
                .collect(),
        }
    }
}

fn num(v: &Value, what: &str) -> Result<f64, String> {
    v.as_f64().ok_or_else(|| format!("{what} : nombre attendu"))
}

fn vec6(v: &Value, what: &str) -> Result<[f64; 6], String> {
    let a = v
        .as_array()
        .ok_or_else(|| format!("{what} : tableau attendu"))?;
    if a.len() != 6 {
        return Err(format!("{what} : 6 composantes attendues"));
    }
    let mut out = [0.0; 6];
    for (o, x) in out.iter_mut().zip(a) {
        *o = num(x, what)?;
    }
    Ok(out)
}

/// Lit la scène d'E1.1 sous `data_root` (dossier `data/` du dépôt).
///
/// # Errors
/// Fichier absent ou mal formé, époque différente de T0, corps manquant.
pub fn load_scene(data_root: &Path) -> Result<Scene, String> {
    let read = |rel: &str| -> Result<Value, String> {
        let path = data_root.join(rel);
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{} : {e}", path.display()))?;
        serde_json::from_str(&text).map_err(|e| format!("{} : {e}", path.display()))
    };
    let bodies_json = read("bodies/bodies.json")?;
    let ephemeris = read("ephemeris/2026.json")?;
    if num(&ephemeris["first_epoch_tdb_s"], "first_epoch_tdb_s")? != T0_TDB_S {
        return Err("2026.json : première époque différente de T0".into());
    }
    let list = bodies_json["bodies"]
        .as_array()
        .ok_or("bodies.json : `bodies` attendu")?;
    let states = ephemeris["bodies"]
        .as_array()
        .ok_or("2026.json : `bodies` attendu")?;
    if list.len() != GLOBAL_BODIES || states.len() != GLOBAL_BODIES {
        return Err(format!(
            "{GLOBAL_BODIES} corps attendus dans le global d'E1.1"
        ));
    }
    let mut bodies = Vec::new();
    for (b, e) in list.iter().zip(states) {
        let id = b["horizons_id"].as_str().unwrap_or("");
        if e["horizons_id"].as_str() != Some(id) {
            return Err(format!(
                "corps {id} : ordre différent entre bodies.json et 2026.json"
            ));
        }
        let first = vec6(&e["states"][0], "états")?;
        bodies.push(SceneBody {
            name: b["name"].as_str().unwrap_or("?").to_owned(),
            gm_m3_per_s2: num(&b["gm_m3_per_s2"]["value"], "gm")?,
            radius_m: num(&b["radius_m"]["value"], "rayon")?,
            position_m: [first[0], first[1], first[2]],
            velocity_m_per_s: [first[3], first[4], first[5]],
        });
    }
    Ok(Scene { bodies })
}

/// Dossier `data/` du dépôt, déduit de l'emplacement du crate à la compilation.
pub fn default_data_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

/// États Horizons `500@b` d'un corps : un état (m, m/s) par époque (T0, T0 + 1 an, T0 + 10 ans).
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub source: String,
    pub states: Vec<[f64; 6]>,
}

/// Horizons des sous-systèmes : pour chaque barycentre `b` (5 à 9), les membres et les repliées par numéro NAIF.
#[derive(Debug, Clone)]
pub struct Horizons {
    #[allow(dead_code)] // lu par les tests
    pub epochs_jd_tdb: Vec<f64>,
    pub members: BTreeMap<u32, BTreeMap<u32, Target>>,
    pub folded: BTreeMap<u32, BTreeMap<u32, Target>>,
}

fn parse_group(v: &Value) -> Result<BTreeMap<u32, Target>, String> {
    let mut out = BTreeMap::new();
    for (naif, t) in v.as_object().ok_or("groupe attendu")? {
        let id: u32 = naif.parse().map_err(|_| format!("NAIF {naif}"))?;
        let rows = t["rows"].as_array().ok_or("rows attendu")?;
        let states = rows
            .iter()
            .map(|r| vec6(&r["state_m"], "state_m"))
            .collect::<Result<Vec<_>, _>>()?;
        out.insert(
            id,
            Target {
                source: t["source"].as_str().unwrap_or("").to_owned(),
                states,
            },
        );
    }
    Ok(out)
}

/// Lit les états Horizons embarqués.
///
/// # Errors
/// Fichier mal formé (ne peut arriver que si le fichier embarqué est corrompu).
pub fn load_horizons() -> Result<Horizons, String> {
    let root: Value = serde_json::from_str(HORIZONS_JSON).map_err(|e| e.to_string())?;
    let epochs = root["request"]["tlist_jd_tdb"]
        .as_array()
        .ok_or("tlist_jd_tdb attendu")?
        .iter()
        .map(|v| num(v, "époque"))
        .collect::<Result<Vec<_>, _>>()?;
    if epochs.first() != Some(&T0_JD_TDB) {
        return Err("Horizons : la première époque n'est pas T0".into());
    }
    let (mut members, mut folded) = (BTreeMap::new(), BTreeMap::new());
    for (b, entry) in root["systems"].as_object().ok_or("systems attendu")? {
        let b: u32 = b.parse().map_err(|_| format!("barycentre {b}"))?;
        members.insert(b, parse_group(&entry["members"])?);
        folded.insert(b, parse_group(&entry["folded"])?);
    }
    Ok(Horizons {
        epochs_jd_tdb: epochs,
        members,
        folded,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_horizons_cover_every_system_at_three_epochs() {
        let h = load_horizons().unwrap();
        assert_eq!(h.epochs_jd_tdb.len(), 3);
        let counts: Vec<(u32, usize, usize)> = h
            .members
            .iter()
            .map(|(b, m)| (*b, m.len(), h.folded[b].len()))
            .collect();
        assert_eq!(
            counts,
            [(5, 5, 4), (6, 2, 6), (7, 6, 1), (8, 2, 6), (9, 2, 0)]
        );
        for group in h.members.values().chain(h.folded.values()) {
            for t in group.values() {
                assert_eq!(t.states.len(), 3);
            }
        }
        // Source déclarée attendue (validation.md, tableau du 2026-11-23).
        assert_eq!(h.members[&5][&501].source, "jup365_merged");
        assert_eq!(h.members[&6][&606].source, "sat441l");
        assert_eq!(h.members[&7][&705].source, "ura184_merged");
    }

    #[test]
    fn e1_1_scene_has_the_fourteen_bodies_and_the_sun_first() {
        let scene = load_scene(&default_data_root()).unwrap();
        assert_eq!(scene.bodies.len(), GLOBAL_BODIES);
        assert_eq!(scene.bodies[0].name, "Sun");
        assert_eq!(scene.bodies[6].name, "Jupiter");
        // GM de DE440 (barycentre de Jupiter).
        assert!((scene.bodies[6].gm_m3_per_s2 / 1.267127641e17 - 1.0).abs() < 1e-9);
        let state = scene.state(&[(6, 1.0)]);
        assert_eq!(state.bodies[6].gm_m3_per_s2, 1.0);
        assert_eq!(state.bodies[5].gm_m3_per_s2, scene.bodies[5].gm_m3_per_s2);
        assert_eq!(state.t_tdb_s, T0_TDB_S);
    }
}
