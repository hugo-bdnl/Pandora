//! Graphe de frame à emplacements : un emplacement par passe, appelant une fonction de chaque sous-dossier (G1).

/// Ordre d'exécution des passes (spec § 3.1).
pub const PASS_NAMES: [&str; 7] = [
    "atmosphere_lut",
    "planets",
    "atmosphere",
    "stars",
    "galaxy",
    "tonemap",
    "ui",
];

#[cfg(test)]
mod tests {
    /// Test vide : le module est déclaré et compile (squelette L0).
    #[test]
    fn module_is_declared() {}
}
