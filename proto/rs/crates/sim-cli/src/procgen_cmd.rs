//! Sous-commande `procgen` (P1).

use crate::args::ProcgenArgs;

pub fn execute(_args: &ProcgenArgs) -> Result<(), String> {
    Err("`procgen` non implémentée (lot P1)".to_string())
}

#[cfg(test)]
mod tests {
    /// Test vide : le module est déclaré et compile (squelette L0).
    #[test]
    fn module_is_declared() {}
}
