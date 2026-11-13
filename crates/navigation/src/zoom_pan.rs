//! Chemin optimal zoom + déplacement de van Wijk et Nuij (lot U1c ; bouchon posé par U1a).
#![allow(dead_code)] // bouchon : U1c l'implémente et retire cet attribut

/// Chemin de zoom et déplacement entre deux vues (calcul pur, sans `UniversePos`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ZoomPanPath {
    /// Longueur `S` du chemin (sans unité, en unités de la métrique de l'article).
    pub length: f64,
}

impl ZoomPanPath {
    /// Chemin entre une vue de largeur `w0_m` et une vue de largeur `w1_m` dont les centres sont distants de
    /// `d1_m`. Bouchon : longueur nulle.
    pub(crate) fn new(_w0_m: f64, _w1_m: f64, _d1_m: f64) -> Self {
        Self { length: 0.0 }
    }

    /// `(u, w_m)` à la fraction `s` (0 à 1) de la longueur : avancement du centre (0 à 1) et largeur de la vue.
    /// Bouchon : `(0, 0)`.
    pub(crate) fn at(&self, _s: f64) -> (f64, f64) {
        (0.0, 0.0)
    }
}
