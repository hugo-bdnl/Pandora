//! Conditions initiales à une date T0 (lot P2).
#![expect(unused_variables)]

use pandora_model::{FileDigest, Object, StateVector};

use crate::error::DataError;
use crate::root::{DataRoot, DataSet};

/// Première date de T0 : 1976-01-01 00:00:00 TDB, JD 2442778,5 (`docs/physics/validation.md` § Plage de T0).
pub const T0_MIN_TDB_S: f64 = -757_425_600.0;
/// Dernière date de T0, bornée incluse : 2076-12-31 00:00:00 TDB, JD 2479668,5 (`validation.md` § Plage de T0).
pub const T0_MAX_TDB_S: f64 = 2_429_870_400.0;
/// Les ids inférieurs sont réservés à `data` (corps, masses-tests). Valeur provisoire, P2 confirme.
pub const FIRST_RUNTIME_OBJECT_ID: u64 = 1 << 32;
const _: () = assert!(FIRST_RUNTIME_OBJECT_ID == 4_294_967_296);

#[derive(Debug, Clone)]
pub struct InitialConditions {
    pub t0_tdb_s: f64,
    pub grid_epoch_tdb_s: f64,
    pub objects: Vec<(Object, StateVector)>,
    pub digests: Vec<FileDigest>,
}

/// Charge l'année à la demande ; hors plage : erreur.
pub fn initial_conditions(
    root: &DataRoot,
    ds: &DataSet,
    t0_tdb_s: f64,
) -> Result<InitialConditions, DataError> {
    unimplemented!("lot P2")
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
}
