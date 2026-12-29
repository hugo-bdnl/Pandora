//! Teinte unie d'un corps créé (ADR-0032 point 4) : réflectance lambertienne dont la moyenne (luminance) est l'albédo de
//! Bond (G-4, CA-186), colorée par la classe de composition.
//!
//! **Convention de Pandora, sans source** : les trois couleurs ci-dessous sont choisies sobres (proches du gris) pour
//! distinguer les classes à l'œil. Elles ne disent rien de la composition réelle d'une surface.

use crate::stars::color::LUMA_WEIGHTS;

/// Réflectance lambertienne (linéaire, neutre) d'un amas de débris (D186 : corps gris et mat). **Choix d'aspect**, pas une
/// mesure : ni albédo ni couleur d'un nuage de débris ne sont calculés.
pub const DEBRIS_CLUSTER_GREY_REFLECTANCE: f32 = 0.2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TintClass {
    Rock,
    Ice,
    Gas,
    /// Amas de débris : gris neutre, jamais de surface générée.
    Debris,
    /// Trou noir : ne renvoie rien, jamais de surface générée (CA-244).
    BlackHole,
}

impl TintClass {
    /// Rapports RVB linéaires avant normalisation (convention).
    fn hue(self) -> [f32; 3] {
        match self {
            // Gris brun.
            Self::Rock => [1.12, 0.98, 0.84],
            // Blanc bleuté.
            Self::Ice => [0.93, 1.01, 1.10],
            // Beige.
            Self::Gas => [1.10, 0.99, 0.82],
            Self::Debris | Self::BlackHole => [1.0, 1.0, 1.0],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tint {
    pub class: TintClass,
    /// Albédo de Bond, dans [0 ; 1].
    pub bond_albedo: f32,
}

impl Tint {
    /// Teinte d'un amas de débris.
    pub fn debris_cluster() -> Self {
        Self {
            class: TintClass::Debris,
            bond_albedo: DEBRIS_CLUSTER_GREY_REFLECTANCE,
        }
    }

    /// Disque noir d'un trou noir : réflectance nulle. La lumière déviée n'est pas modélisée (E2.4).
    pub fn black_hole() -> Self {
        Self {
            class: TintClass::BlackHole,
            bond_albedo: 0.0,
        }
    }

    /// Réflectance linéaire RVB : luminance = albédo de Bond, aucun canal au-delà de 1 (près d'un albédo de 1 la couleur
    /// est ramenée vers le gris juste assez).
    pub fn reflectance(&self) -> [f32; 3] {
        let albedo = self.bond_albedo.clamp(0.0, 1.0);
        let hue = self.class.hue();
        let luma: f32 = (0..3).map(|i| LUMA_WEIGHTS[i] * hue[i]).sum();
        let unit = hue.map(|c| c / luma);
        let peak = unit[0].max(unit[1]).max(unit[2]);
        let saturation = if peak * albedo > 1.0 {
            (1.0 - albedo) / ((peak - 1.0) * albedo)
        } else {
            1.0
        };
        unit.map(|c| albedo * (1.0 + saturation * (c - 1.0)))
    }
}
