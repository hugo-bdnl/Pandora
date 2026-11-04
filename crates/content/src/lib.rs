//! Contenu livré : catégories d'objets, types d'événements, lois d'impact, étoiles. Sans GPU.
//!
//! Ajouter une catégorie ou un événement = un fichier ici + une ligne dans `builtin::builtin()` (CA-40, CA-54).
//!
//! Lot P5a : catégories du système solaire et masse-test, événements `modify-body` et `remove-body`. Restent
//! `unimplemented!` : la catégorie `spawned`, les événements `impact`, `spawn-body`, `set-fidelity`, les lois d'impact
//! (`impact/`) et les relations d'étoiles (`stellar`) : lots P6, P5c et P5d.
#![forbid(unsafe_code)]

pub mod bounds;
pub mod builtin;
pub mod categories;
pub mod events;
pub mod impact;
pub mod stellar;

pub use builtin::builtin;
