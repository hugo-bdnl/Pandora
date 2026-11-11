//! Grandeurs avec unité SI et provenance (lot P7).

use serde::{Deserialize, Serialize};

use crate::ids::{ObjectId, PropertyKey};
use crate::provenance::Provenance;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Unit {
    Kg,
    M,
    MPerS,
    M3PerS2,
    S,
    K,
    W,
    Dimensionless,
    /// Joule (énergies d'un rapport d'impact, EF-26).
    J,
    /// Mètre cube (volume du cratère transitoire, EF-27).
    M3,
    /// Joule par kilogramme (énergies spécifiques de L&S 2012, EF-28).
    JPerKg,
    /// Kilogramme mètre carré par seconde (moment cinétique transféré, EF-26).
    KgM2PerS,
    /// Radian (angle d'impact).
    Rad,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Quantity {
    pub value_si: f64,
    pub unit: Unit,
    pub provenance: Provenance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuantityRef {
    pub object: ObjectId,
    pub key: PropertyKey,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn impact_report_units_are_distinct() {
        let units = [Unit::J, Unit::M3, Unit::JPerKg, Unit::KgM2PerS, Unit::Rad];
        for (i, a) in units.iter().enumerate() {
            for b in &units[i + 1..] {
                assert_ne!(a, b);
            }
            assert_ne!(*a, Unit::Dimensionless);
        }
    }
}
