//! Nombres, unités, badges (lot U2).
#![expect(unused_variables)]

use pandora_i18n::{Catalog, Lang};
use pandora_model::{Provenance, SourceTable};

use crate::ui::UtcView;

/// Unité d'affichage d'une grandeur (A-6, EF-44).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayUnit {
    Kg,
    Km,
    Au,
    KmPerS,
}

/// Formate une valeur SI dans l'unité d'affichage `unit` (A-6, lot U2c).
pub fn format_value(value_si: f64, unit: DisplayUnit, lang: Lang) -> String {
    unimplemented!("lot U2c")
}

/// Clé du badge de provenance (A-6, EF-44).
pub fn badge(p: &Provenance) -> &'static str {
    unimplemented!("lot U2c")
}

/// Détail de l'origine d'une valeur (A-6, ENF-24).
pub fn badge_detail(
    p: &Provenance,
    sources: &SourceTable,
    catalog: &Catalog,
    utc_of: fn(f64) -> Option<UtcView>,
) -> String {
    unimplemented!("lot U2c")
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
