//! Atmosphère (lot G3, Hillaire 2020) : sous-modules des passes `atmosphere_lut` et `atmosphere`, construites par
//! `crate::planet::create_g3_passes`. Seuls les fichiers de ce sous-dossier changent ; `lib.rs` est gelé.

/// Nom de l'emplacement dans le graphe de frame (rendu de l'atmosphère).
pub const PASS_NAME: &str = "atmosphere";
/// Nom de l'emplacement des LUT.
pub const LUT_PASS_NAME: &str = "atmosphere_lut";

#[cfg(test)]
mod tests {
    /// Test vide : le module est déclaré et compile (squelette L0).
    #[test]
    fn module_is_declared() {}
}
