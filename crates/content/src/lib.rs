//! Contenu livré : catégories d'objets, types d'événements, lois d'impact, étoiles. Sans GPU.
//!
//! Ajouter une catégorie ou un événement = un fichier ici + une ligne dans `builtin::builtin()` (CA-40, CA-54).
#![forbid(unsafe_code)]
#![allow(
    dead_code,
    unused_variables,
    unreachable_code,
    clippy::diverging_sub_expression
)] // squelette L0 : corps `unimplemented!()`, à retirer par le lot propriétaire

pub mod builtin;
pub mod categories;
pub mod events;
pub mod impact;
pub mod stellar;

pub use builtin::builtin;

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
