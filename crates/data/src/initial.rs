//! Conditions initiales à une date T0 (lot P2).
//!
//! L'état de chaque corps est celui de la grille journalière Horizons au dernier nœud (00:00 TDB) ≤ T0, **sans aucune
//! transformation** : position et vitesse sont les `f64` du fichier JSON (TOL-31, égalité float64). Quand T0 n'est pas un
//! nœud, `grid_epoch_tdb_s < t0_tdb_s` et l'appelant intègre de `grid_epoch_tdb_s` à `t0_tdb_s` (EF-07, ADR-0004).
//!
//! `objects` suit l'ordre de `bodies.json` : **`objects[0]` est le Soleil, primaire massif** de GM > 0 (règle 1 du
//! primaire, `modele-dynamique.md`) ; les 13 autres sont massifs. Les masses-tests ne sont pas incluses : leurs états
//! partent d'une époque de référence puis se propagent (voir `testmasses`).

use pandora_model::{FileDigest, Object, PropertyKey, Provenance, RegionId, StateVector, keys};
use std::collections::BTreeMap;

use crate::calendar;
use crate::ephemeris;
use crate::error::DataError;
use crate::root::{DataRoot, DataSet};

/// Première date de T0 : 1976-01-01 00:00:00 TDB, JD 2442778,5 (`docs/physics/validation.md` § Plage de T0).
pub const T0_MIN_TDB_S: f64 = -757_425_600.0;
/// Dernière date de T0, bornée incluse : 2076-12-31 00:00:00 TDB, JD 2479668,5 (`validation.md` § Plage de T0).
pub const T0_MAX_TDB_S: f64 = 2_429_870_400.0;
/// Les ids inférieurs sont réservés à `data` : corps massifs (0 à 13), puis masses-tests
/// (`testmasses::FIRST_TESTMASS_OBJECT_ID` et suivants).
pub const FIRST_RUNTIME_OBJECT_ID: u64 = 1 << 32;
const _: () = assert!(FIRST_RUNTIME_OBJECT_ID == 4_294_967_296);

/// Région du système solaire (`world::SOLAR_SYSTEM_REGION`).
const SOLAR_SYSTEM_REGION: RegionId = RegionId(0);
const STEP_S: f64 = 86_400.0;

#[derive(Debug, Clone)]
pub struct InitialConditions {
    pub t0_tdb_s: f64,
    /// Nœud de la grille (00:00 TDB) dont viennent les états : le dernier ≤ `t0_tdb_s`.
    pub grid_epoch_tdb_s: f64,
    pub objects: Vec<(Object, StateVector)>,
    /// Empreintes des fichiers lus : sources, corps, année d'éphéméride.
    pub digests: Vec<FileDigest>,
}

/// Charge l'année à la demande ; hors plage (ou date non finie) : `OutOfRange`.
pub fn initial_conditions(
    root: &DataRoot,
    ds: &DataSet,
    t0_tdb_s: f64,
) -> Result<InitialConditions, DataError> {
    if !(T0_MIN_TDB_S..=T0_MAX_TDB_S).contains(&t0_tdb_s) {
        return Err(DataError::OutOfRange { t_tdb_s: t0_tdb_s });
    }
    let node = ((t0_tdb_s - T0_MIN_TDB_S) / STEP_S).floor();
    let mut grid_epoch_tdb_s = T0_MIN_TDB_S + node * STEP_S;
    if grid_epoch_tdb_s > t0_tdb_s {
        // t0 = nœud - 1 ulp : la division arrondie rend le nœud suivant ; le nœud utilisé reste le dernier <= t0.
        grid_epoch_tdb_s -= STEP_S;
    }
    let year = ephemeris::load_year(root, calendar::year_of_tdb_s(grid_epoch_tdb_s), &ds.sources)?;
    let path = ephemeris::year_path(year.year);
    let index = year.node_of(grid_epoch_tdb_s).ok_or_else(|| {
        DataError::schema(
            &path,
            "le nœud demandé n'est pas dans le fichier de son année",
        )
    })?;
    if year.bodies.len() != ds.bodies.len() {
        return Err(DataError::schema(
            &path,
            format!("{} corps, {} attendus", year.bodies.len(), ds.bodies.len()),
        ));
    }
    let mut objects = Vec::with_capacity(ds.bodies.len());
    for (record, eph) in ds.bodies.iter().zip(&year.bodies) {
        if eph.horizons_id != record.horizons_id {
            return Err(DataError::schema(
                &path,
                format!(
                    "corps « {} » à la place de « {} » (l'ordre est celui de bodies.json)",
                    eph.horizons_id, record.horizons_id
                ),
            ));
        }
        let mut properties = BTreeMap::new();
        properties.insert(PropertyKey::new(keys::GM), record.gm_m3_per_s2.clone());
        properties.insert(PropertyKey::new(keys::RADIUS), record.radius_m.clone());
        let provenance = Provenance::Real { source: eph.source };
        let object = Object {
            id: record.id,
            category: record.category.clone(),
            name: record.name.clone(),
            horizons_id: Some(record.horizons_id.clone()),
            region: SOLAR_SYSTEM_REGION,
            provenance: provenance.clone(),
            state_provenance: provenance,
            properties,
        };
        objects.push((object, eph.states[index]));
    }
    let mut digests = ds.digests.clone();
    digests.push(year.digest);
    Ok(InitialConditions {
        t0_tdb_s,
        grid_epoch_tdb_s,
        objects,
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
}
