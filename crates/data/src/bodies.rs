//! Les 14 corps d'EF-02 : GM, rayon, catégorie, source (lot P2).

use pandora_model::{CategoryId, Quantity};

#[derive(Debug, Clone, PartialEq)]
pub struct BodyRecord {
    pub name: String,
    pub category: CategoryId,
    pub horizons_id: String,
    pub gm_m3_per_s2: Quantity,
    pub radius_m: Quantity,
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
