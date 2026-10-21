//! Seul endroit où l'on enregistre : une ligne par catégorie / type d'événement (lots P7, P5, P6 en chaîne).

use pandora_events::{EventError, Registries};

/// Registres livrés.
pub fn builtin() -> Result<Registries, EventError> {
    unimplemented!("lots P7, P5, P6")
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
