//! Ordres de visite : `forward`, `reverse`, `shuffle:<graine>` (Fisher-Yates sur SplitMix64).

/// Ordre de visite des objets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisitOrder {
    Forward,
    Reverse,
    Shuffle(u64),
}

#[cfg(test)]
mod tests {
    /// Test vide : le module est déclaré et compile (squelette L0).
    #[test]
    fn module_is_declared() {}
}
