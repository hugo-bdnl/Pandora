//! Nombres, unités, badges (lot U2).
#![expect(unused_variables)]

use pandora_i18n::Lang;
use pandora_model::{MessageKey, Provenance, Quantity, Unit};

/// Formate une grandeur dans l'unité d'affichage `unit` (EF-44).
pub fn format_quantity(q: &Quantity, unit: Unit, lang: Lang) -> String {
    unimplemented!("lot U2")
}

/// Clé du badge de provenance (EF-44).
pub fn badge(p: &Provenance) -> MessageKey {
    unimplemented!("lot U2")
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
