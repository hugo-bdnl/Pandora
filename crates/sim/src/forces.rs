//! Noyaux de force et terme 1PN solaire (lot P1, porté).

/// Noyau de force.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForceKernel {
    /// Paires i < j.
    Pairwise,
    /// Somme par corps cible sur j croissant, parallélisable (D4).
    PerTarget,
}

/// Modèle de forces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ForceModel {
    pub kernel: ForceKernel,
    pub solar_1pn: bool,
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
