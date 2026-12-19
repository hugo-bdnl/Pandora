//! Conditions initiales à une date T0 (lots P2 et 1a d'E1.2).
//!
//! L'état de chaque corps est celui de la grille journalière au dernier nœud (00:00 TDB) ≤ T0. Quand T0 n'est pas un
//! nœud, `grid_epoch_tdb_s < t0_tdb_s` et l'appelant intègre de `grid_epoch_tdb_s` à `t0_tdb_s` (EF-07, ADR-0004).
//!
//! Deux origines, jamais mélangées (`docs/physics/lunes-et-aplatissement.md` § 4.1) :
//! - les 8 corps lus tels quels de `data/ephemeris/` (Soleil, Mercure, Vénus, Terre, Lune, Cérès, Pallas, Vesta), **sans
//!   aucune transformation** : les `f64` du fichier JSON (TOL-31, égalité float64) ;
//! - les 6 planètes au corps et les 12 lunes : `état = B + ρ`, où `B` est l'état DE441 du barycentre du système lu dans
//!   `data/ephemeris/` (ID 4 à 9, **jamais** modifié, `TOL-60` (a)) et `ρ` l'état relatif au centroïde du système simulé lu
//!   dans `data/ephemeris-subsystems/`. Une addition `f64` par composante, sans autre arrondi. **Mars** (499) n'a pas de lune
//!   simulée : Phobos et Déimos sont repliés, la planète effective est à l'état DE441 de `4` lui-même (`w_P' = 0`, § 2 et § 4.1),
//!   `ρ = 0` et aucun état n'est lu ni stocké (le vecteur `w` de Horizons porte le reflet de Phobos : revue du lot 1d).
//!
//! `objects` suit l'ordre des `ObjectId` de [`crate::DataSet::bodies`] : **`objects[0]` est le Soleil, primaire massif** de
//! GM > 0 (règle 1 du primaire, `modele-dynamique.md`) ; les 25 autres sont massifs. Les barycentres de système ne sont
//! **pas des objets** : leur état et leur GM sont dans [`InitialConditions::systems`] (ADR-0029 § 1). Les masses-tests ne
//! sont pas incluses : leurs états partent d'une époque de référence puis se propagent (voir `testmasses`).

use pandora_model::{
    DerivedInput, FileDigest, ModelId, Object, ObjectId, PropertyKey, Provenance, Quantity,
    RegionId, SourceId, StateVector, Unit, keys,
};
use std::collections::BTreeMap;

use crate::calendar;
use crate::ephemeris::{self, EphemerisYear};
use crate::error::DataError;
use crate::root::{DataRoot, DataSet};
use crate::solar_bodies::SystemBarycentre;
use crate::subsystems::{self, SubsystemYear};

/// Première date de T0 : 1976-01-01 00:00:00 TDB, JD 2442778,5 (`docs/physics/validation.md` § Plage de T0).
pub const T0_MIN_TDB_S: f64 = -757_425_600.0;
/// Dernière date de T0, bornée incluse : 2076-12-31 00:00:00 TDB, JD 2479668,5 (`validation.md` § Plage de T0).
pub const T0_MAX_TDB_S: f64 = 2_429_870_400.0;
/// Les ids inférieurs sont réservés à `data` : corps massifs (0 à 25), puis masses-tests
/// (`testmasses::FIRST_TESTMASS_OBJECT_ID` et suivants).
pub const FIRST_RUNTIME_OBJECT_ID: u64 = 1 << 32;
const _: () = assert!(FIRST_RUNTIME_OBJECT_ID == 4_294_967_296);

/// Région du système solaire (`world::SOLAR_SYSTEM_REGION`).
const SOLAR_SYSTEM_REGION: RegionId = RegionId(0);
const STEP_S: f64 = 86_400.0;
/// Modèle de la provenance de l'état d'une planète ou d'une lune : `B + ρ` (`lunes-et-aplatissement.md` § 4.1).
pub const SUBSYSTEM_STATE_MODEL: &str = "subsystem-initial-state";

/// État nul : le `ρ` d'une planète effective à l'état de son barycentre.
const ZERO_STATE: StateVector = StateVector {
    position_m: [0.0; 3],
    velocity_m_per_s: [0.0; 3],
};

/// Un système à T0 : le barycentre DE441 (corps du global sans objet) et les états relatifs de ses membres.
#[derive(Debug, Clone, PartialEq)]
pub struct SystemInitial {
    /// Numéro Horizons du barycentre (`4` à `9`).
    pub barycentre_horizons_id: String,
    /// État DE441 du barycentre : celui de la grille de `data/ephemeris/`, sans transformation (`TOL-60` (a)).
    pub barycentre: StateVector,
    /// Source de l'état du barycentre (`data/ephemeris/`, DE441).
    pub barycentre_source: SourceId,
    /// `μ_S` : GM du sous-système (somme des GM simulés, `Derived`).
    pub gm_m3_per_s2: Quantity,
    /// `GM_B^glob` : GM du point B dans le global = GM système de DE440 (lunes-et-aplatissement.md § 4.2).
    pub global_gm_m3_per_s2: Quantity,
    /// `δ_B = GM_B^glob - μ_S` (peut être négatif), m³ s⁻².
    pub residual_gm_m3_per_s2: f64,
    /// Planète effective d'abord, puis les lunes membres : état `ρ` relatif au centroïde du système simulé (m, m/s, axes
    /// ICRF) ; Mars : `ρ = 0` (état de la planète effective = `B`, `state_is_barycentre`). L'état absolu d'un membre est `B + ρ`.
    pub rho: Vec<(ObjectId, StateVector)>,
    /// La planète effective est à l'état DE441 du barycentre (Mars : Phobos et Déimos repliés, `w_P' = 0`) : son état est celui
    /// de `B` bit à bit, sans addition.
    pub state_is_barycentre: bool,
}

#[derive(Debug, Clone)]
pub struct InitialConditions {
    pub t0_tdb_s: f64,
    /// Nœud de la grille (00:00 TDB) dont viennent les états : le dernier ≤ `t0_tdb_s`.
    pub grid_epoch_tdb_s: f64,
    pub objects: Vec<(Object, StateVector)>,
    /// Les 6 barycentres de système, dans l'ordre de [`crate::DataSet::systems`] (E1.2, ADR-0029).
    pub systems: Vec<SystemInitial>,
    /// Corps aplatis (J2 / J4, lot 1b d'E1.2) : vide dans la scène d'E1.1, où aucun terme zonal n'agit.
    pub oblate: Vec<crate::oblate::OblateBody>,
    /// Empreintes des fichiers lus : sources, corps, sous-systèmes, années d'éphémérides.
    pub digests: Vec<FileDigest>,
}

fn grid_node(t0_tdb_s: f64) -> f64 {
    let node = ((t0_tdb_s - T0_MIN_TDB_S) / STEP_S).floor();
    let grid = T0_MIN_TDB_S + node * STEP_S;
    if grid > t0_tdb_s {
        // t0 = nœud - 1 ulp : la division arrondie rend le nœud suivant ; le nœud utilisé reste le dernier <= t0.
        grid - STEP_S
    } else {
        grid
    }
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn norm(v: &[f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// État absolu d'un membre : `B + ρ`, une addition par composante.
fn absolute(barycentre: &StateVector, rho: &StateVector) -> StateVector {
    StateVector {
        position_m: add(barycentre.position_m, rho.position_m),
        velocity_m_per_s: add(barycentre.velocity_m_per_s, rho.velocity_m_per_s),
    }
}

/// Les années lues pour le nœud et l'indice du nœud. `subsystem` : absent dans la scène d'E1.1 (aucun système).
struct Grid {
    legacy: EphemerisYear,
    subsystem: Option<SubsystemYear>,
    node: usize,
}

impl Grid {
    fn load(root: &DataRoot, ds: &DataSet, grid_epoch_tdb_s: f64) -> Result<Self, DataError> {
        let year = calendar::year_of_tdb_s(grid_epoch_tdb_s);
        let legacy = ephemeris::load_year(root, year, &ds.sources)?;
        let path = ephemeris::year_path(year);
        let node = legacy.node_of(grid_epoch_tdb_s).ok_or_else(|| {
            DataError::schema(
                &path,
                "le nœud demandé n'est pas dans le fichier de son année",
            )
        })?;
        let subsystem = if ds.systems.is_empty() {
            None
        } else {
            let y = subsystems::load_subsystem_year(root, year, &ds.sources)?;
            if y.first_epoch_tdb_s != legacy.first_epoch_tdb_s || y.count != legacy.count {
                return Err(DataError::schema(
                    &subsystems::subsystem_year_path(year),
                    "grille différente de celle de data/ephemeris/ (fichiers de deux générations)",
                ));
            }
            Some(y)
        };
        Ok(Self {
            legacy,
            subsystem,
            node,
        })
    }

    fn legacy_state(
        &self,
        horizons_id: &str,
    ) -> Result<(StateVector, &ephemeris::EphemerisBody), DataError> {
        let path = ephemeris::year_path(self.legacy.year);
        self.legacy
            .bodies
            .iter()
            .find(|b| b.horizons_id == horizons_id)
            .map(|b| (b.states[self.node], b))
            .ok_or_else(|| DataError::schema(&path, format!("corps {horizons_id} absent")))
    }

    /// L'année des sous-systèmes : toujours présente quand `ds.systems` ne l'est pas (même condition que `load`).
    fn subsystem_year(&self) -> Result<&SubsystemYear, DataError> {
        self.subsystem.as_ref().ok_or_else(|| {
            DataError::schema(
                "data/ephemeris-subsystems",
                "année des sous-systèmes non chargée (scène d'E1.1 sans système)",
            )
        })
    }

    /// L'en-tête de l'année déclare que la planète effective du système est à l'état du barycentre (Mars).
    fn state_is_barycentre(&self, system: &SystemBarycentre) -> Result<bool, DataError> {
        Ok(self
            .subsystem_year()?
            .systems
            .iter()
            .find(|h| h.barycentre_horizons_id == system.barycentre_horizons_id)
            .is_some_and(|h| h.barycentre_state))
    }

    fn rho(
        &self,
        horizons_id: &str,
    ) -> Result<(StateVector, &subsystems::SubsystemBody), DataError> {
        let year = self.subsystem_year()?;
        let path = subsystems::subsystem_year_path(year.year);
        year.bodies
            .iter()
            .find(|b| b.horizons_id == horizons_id)
            .map(|b| (b.states[self.node], b))
            .ok_or_else(|| DataError::schema(&path, format!("corps {horizons_id} absent")))
    }

    /// Contrôle que l'en-tête du système de l'année est celui des données chargées : mêmes membres, mêmes GM (bit à bit :
    /// les `ρ` ont été calculés avec eux).
    fn check_header(&self, ds: &DataSet, system: &SystemBarycentre) -> Result<(), DataError> {
        let year = self.subsystem_year()?;
        let path = subsystems::subsystem_year_path(year.year);
        let header = year
            .systems
            .iter()
            .find(|h| h.barycentre_horizons_id == system.barycentre_horizons_id)
            .ok_or_else(|| {
                DataError::schema(
                    &path,
                    format!("système {} absent", system.barycentre_horizons_id),
                )
            })?;
        let record = ds
            .subsystems
            .as_ref()
            .ok_or_else(|| DataError::schema(&path, "subsystems.json non chargé"))?
            .systems
            .iter()
            .find(|s| s.barycentre_horizons_id == system.barycentre_horizons_id)
            .ok_or_else(|| DataError::schema(&path, "système absent de subsystems.json"))?;
        let same = header.planet_horizons_id == record.planet_horizons_id
            && header.member_horizons_ids == record.member_horizons_ids
            && header.planet_effective_gm_m3_per_s2.to_bits()
                == record.planet_effective_gm_m3_per_s2.value_si.to_bits()
            && header.system_gm_m3_per_s2.to_bits()
                == record.system_gm_m3_per_s2.value_si.to_bits();
        if same {
            Ok(())
        } else {
            Err(DataError::schema(
                &path,
                format!(
                    "système {} : membres ou GM différents de subsystems.json (fichiers de deux générations)",
                    system.barycentre_horizons_id
                ),
            ))
        }
    }
}

fn object(
    record: &crate::BodyRecord,
    provenance: Provenance,
    state_provenance: Provenance,
) -> Object {
    let mut properties = BTreeMap::new();
    properties.insert(PropertyKey::new(keys::GM), record.gm_m3_per_s2.clone());
    properties.insert(PropertyKey::new(keys::RADIUS), record.radius_m.clone());
    Object {
        id: record.id,
        category: record.category.clone(),
        name: record.name.clone(),
        horizons_id: Some(record.horizons_id.clone()),
        region: SOLAR_SYSTEM_REGION,
        provenance,
        state_provenance,
        properties,
    }
}

/// Charge les années à la demande ; hors plage (ou date non finie) : `OutOfRange`.
pub fn initial_conditions(
    root: &DataRoot,
    ds: &DataSet,
    t0_tdb_s: f64,
) -> Result<InitialConditions, DataError> {
    if !(T0_MIN_TDB_S..=T0_MAX_TDB_S).contains(&t0_tdb_s) {
        return Err(DataError::OutOfRange { t_tdb_s: t0_tdb_s });
    }
    let grid_epoch_tdb_s = grid_node(t0_tdb_s);
    let grid = Grid::load(root, ds, grid_epoch_tdb_s)?;
    let mut systems = Vec::with_capacity(ds.systems.len());
    for system in &ds.systems {
        grid.check_header(ds, system)?;
        let (barycentre, barycentre_body) = grid.legacy_state(&system.barycentre_horizons_id)?;
        let state_is_barycentre = grid.state_is_barycentre(system)?;
        let mut rho = Vec::with_capacity(1 + system.members.len());
        for id in std::iter::once(&system.planet).chain(&system.members) {
            let record = ds.bodies.iter().find(|b| b.id == *id).ok_or_else(|| {
                DataError::schema(crate::bodies::BODIES_PATH, format!("objet {} absent", id.0))
            })?;
            if state_is_barycentre && *id == system.planet {
                rho.push((*id, ZERO_STATE));
                continue;
            }
            rho.push((*id, grid.rho(&record.horizons_id)?.0));
        }
        systems.push(SystemInitial {
            barycentre_horizons_id: system.barycentre_horizons_id.clone(),
            barycentre,
            barycentre_source: barycentre_body.source,
            gm_m3_per_s2: system.gm_m3_per_s2.clone(),
            global_gm_m3_per_s2: system.gm_de440_m3_per_s2.clone(),
            residual_gm_m3_per_s2: system.residual_gm_m3_per_s2,
            rho,
            state_is_barycentre,
        });
    }
    let mut objects = Vec::with_capacity(ds.bodies.len());
    for record in &ds.bodies {
        let member = systems.iter().find_map(|s| {
            s.rho
                .iter()
                .find(|(id, _)| *id == record.id)
                .map(|(_, rho)| (s, rho))
        });
        let (state, provenance, state_provenance) = match member {
            // Mars : l'état est celui du barycentre DE441 de `4`, sans addition ; la provenance est cet état (`Real`).
            Some((system, _)) if system.state_is_barycentre => {
                let provenance = Provenance::Real {
                    source: system.barycentre_source,
                };
                (system.barycentre, provenance.clone(), provenance)
            }
            Some((system, rho)) => {
                let (_, body) = grid.rho(&record.horizons_id)?;
                let derived = Provenance::Derived {
                    model: ModelId(SUBSYSTEM_STATE_MODEL.to_owned()),
                    inputs: vec![
                        DerivedInput::SourceState {
                            object: record.id,
                            epoch_tdb_s: grid_epoch_tdb_s,
                            source: body.source,
                        },
                        // `B` : le barycentre DE441 du système, sans objet ; l'entrée porte sa distance au barycentre du
                        // système solaire (m) et la source de `data/ephemeris/`.
                        DerivedInput::SourceValue {
                            name: format!("barycentre:{}", system.barycentre_horizons_id),
                            value_si: norm(&system.barycentre.position_m),
                            unit: Unit::M,
                            source: system.barycentre_source,
                        },
                    ],
                };
                (
                    absolute(&system.barycentre, rho),
                    Provenance::Real {
                        source: body.source,
                    },
                    derived,
                )
            }
            None => {
                let (state, body) = grid.legacy_state(&record.horizons_id)?;
                let provenance = Provenance::Real {
                    source: body.source,
                };
                (state, provenance.clone(), provenance)
            }
        };
        objects.push((object(record, provenance, state_provenance), state));
    }
    let mut digests = ds.digests.clone();
    // Le fichier de l'année d'E1.1 reste le DERNIER : les appelants le lisent par `digests.last()`.
    if let Some(year) = grid.subsystem {
        digests.push(year.digest);
    }
    digests.push(grid.legacy.digest);
    Ok(InitialConditions {
        t0_tdb_s,
        grid_epoch_tdb_s,
        objects,
        systems,
        oblate: crate::oblate::oblate_bodies(ds)?,
        digests,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Secondes TDB depuis J2000 (JD 2451545,0 TDB) pour un jour julien.
    fn tdb_s_from_jd(jd: f64) -> f64 {
        (jd - 2_451_545.0) * 86_400.0
    }

    #[test]
    fn t0_bounds_match_the_julian_days_of_validation_md() {
        assert_eq!(T0_MIN_TDB_S, tdb_s_from_jd(2_442_778.5));
        assert_eq!(T0_MAX_TDB_S, tdb_s_from_jd(2_479_668.5));
    }

    #[test]
    fn t0_bounds_are_the_first_and_last_grid_nodes() {
        assert_eq!(T0_MIN_TDB_S, calendar::jan_1_tdb_s(1976));
        assert_eq!(T0_MAX_TDB_S, calendar::jan_1_tdb_s(2077) - 86_400.0);
        assert_eq!((T0_MAX_TDB_S - T0_MIN_TDB_S) / STEP_S + 1.0, 36_891.0);
    }

    #[test]
    fn an_absolute_member_state_is_one_addition_per_component() {
        let b = StateVector {
            position_m: [1.0e12, -2.0e12, 3.0e11],
            velocity_m_per_s: [1.0e4, -2.0e3, 5.0],
        };
        let rho = StateVector {
            position_m: [1.0e8 + 0.1, 2.5, -3.0e7],
            velocity_m_per_s: [3.0, 1.0e4 + 0.3, 0.5],
        };
        let s = absolute(&b, &rho);
        assert_eq!(s.position_m[0], 1.0e12 + (1.0e8 + 0.1));
        assert_eq!(s.velocity_m_per_s[1], -2.0e3 + (1.0e4 + 0.3));
    }

    #[test]
    fn the_grid_node_is_the_last_one_not_after_t0() {
        let node = T0_MIN_TDB_S + 10.0 * STEP_S;
        assert_eq!(grid_node(node), node);
        assert_eq!(grid_node(node + 0.5 * STEP_S), node);
        assert_eq!(grid_node(node.next_down()), node - STEP_S);
    }
}
