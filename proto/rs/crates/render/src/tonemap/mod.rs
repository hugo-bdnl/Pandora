//! Tonemapping (lot G3) : HDR RGBA16F vers la swapchain (format non sRGB : appliquer l'OETF sRGB), ACES.
//! Passe construite par `crate::planet::create_g3_passes` ; entrée `targets.hdr_view`, sortie
//! `targets.swapchain_view`. Seuls les fichiers de ce sous-dossier changent ; `lib.rs` est gelé.

/// Nom de l'emplacement dans le graphe de frame.
pub const PASS_NAME: &str = "tonemap";

#[cfg(test)]
mod tests {
    /// Test vide : le module est déclaré et compile (squelette L0).
    #[test]
    fn module_is_declared() {}
}
