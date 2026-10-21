//! Ordres de visite : `forward`, `reverse`, `shuffle:<graine>` (lot P1, porté).
#![expect(unused_variables)]

/// Ordre de visite des objets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisitOrder {
    Forward,
    Reverse,
    Shuffle(u64),
}

impl VisitOrder {
    /// Permutation des `n` emplacements dans l'ordre de visite (lot P1).
    pub fn indices(self, n: u64) -> Vec<u64> {
        unimplemented!("lot P1")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
