//! Contenu livré : catégories d'objets, types d'événements, lois d'impact, étoiles. Sans GPU.
//!
//! Ajouter une catégorie ou un événement = un fichier ici + une ligne dans `builtin::builtin()` (CA-40, CA-54).
//!
//! Lot P5a : catégories du système solaire et masse-test, événements `modify-body` et `remove-body`. Lot P5c : lois de
//! rayon (EF-17) et relations d'étoiles (`stellar`, EF-18, EF-19) appliquées par `modify-body`. Restent
//! `unimplemented!` : la catégorie `spawned`, les événements `impact`, `spawn-body`, `set-fidelity` et les lois d'impact
//! (`impact/`) : lots P6 et P5d.
#![forbid(unsafe_code)]

pub mod bounds;
pub mod builtin;
pub mod categories;
pub mod events;
pub mod impact;
pub mod stellar;

pub use builtin::builtin;
