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
    #[test]
    fn module_placeholder() {}
}
