//! Sous-commande `run` (P2).

use crate::args::RunArgs;

pub fn execute(_args: &RunArgs) -> Result<(), String> {
    Err("`run` non implémentée (lot P2)".to_string())
}

#[cfg(test)]
mod tests {
    /// Test vide : le module est déclaré et compile (squelette L0).
    #[test]
    fn module_is_declared() {}
}
