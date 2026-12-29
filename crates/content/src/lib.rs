//! Contenu livré : catégories d'objets, types d'événements, lois d'impact, étoiles. Sans GPU.
//!
//! Ajouter une catégorie ou un événement = un fichier ici + une ligne dans `builtin::builtin()` (CA-40, CA-54).
//!
//! Lot P5a : catégories du système solaire et masse-test, événements `modify-body` et `remove-body`. Lot P5c : lois de
//! rayon (EF-17) et relations d'étoiles (`stellar`, EF-18, EF-19) appliquées par `modify-body`. Lot P5d : événement
//! `set-fidelity`. Lot P6 : lois d'impact (`impact/`) et événement `spawn-body` ; la catégorie `spawned` est supprimée (un corps créé
//! prend une catégorie existante, plan-p6.md C2). Reste `unimplemented!` : l'événement `impact`. Lot 1b-1 d'E2.1 :
//! `creator`, les fonctions pures du créateur d'astres.
#![forbid(unsafe_code)]

pub mod bond_albedo;
pub mod bounds;
pub mod builtin;
pub mod categories;
pub mod creator;
pub mod end_of_life;
pub mod events;
pub mod impact;
pub mod stellar;
pub mod system_report;

pub use builtin::builtin;
