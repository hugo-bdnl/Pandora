//! Cratères d'impact : PARTIE DE LA VERSION 1, gelée. Profil : cuvette parabolique, rempart, couverture d'éjecta
//! (profondeur / diamètre de 0,1 à 0,2 comme les cratères simples lunaires, plus plats quand ils sont grands). La
//! loi de taille suit une pente cumulée de -2 (population proche de la saturation) : chaque couche de cellules deux
//! fois plus petites porte quatre fois plus de cratères par unité de surface.

use super::noise::{bits, cell_hash, smoothstep};

/// Contribution d'un ou plusieurs cratères en un point.
#[derive(Debug, Clone, Copy, Default)]
pub struct Impact {
    /// Hauteur, en rayons de la planète.
    pub height: f64,
    /// Fraîcheur du matériau excavé : éclaircit l'albédo.
    pub bright: f64,
    /// Fond de cuvette (atténue le relief antérieur).
    pub floor: f64,
}

impl Impact {
    pub fn add(&mut self, other: Self) {
        self.height += other.height;
        self.bright += other.bright;
        self.floor = self.floor.max(other.floor);
    }
}

/// Profil à la distance relative `t = d / r` d'un cratère de rayon `r`, d'âge `age` (0 : très dégradé, 1 : frais).
pub fn profile(t: f64, r: f64, age: f64) -> Impact {
    if t >= 1.7 {
        return Impact::default();
    }
    // Les grands cratères sont relativement moins profonds et ont un fond plat.
    let depth = r * (0.34 - 0.9 * r).max(0.10) * (0.35 + 0.65 * age);
    let rim = 0.28 * depth;
    let fresh = smoothstep(0.86, 1.0, age);
    if t < 1.0 {
        let flat = smoothstep(0.03, 0.12, r) * 0.55;
        let bowl = (t * t).max(flat) - 1.0;
        Impact {
            height: depth * bowl + rim * t * t * t * t,
            bright: fresh * (0.55 - 0.2 * (1.0 - t)),
            floor: 1.0 - smoothstep(0.7, 1.0, t),
        }
    } else {
        let fall = (1.7 - t) / 0.7;
        Impact {
            height: rim * fall * fall,
            bright: fresh * 0.55 * fall,
            floor: 0.0,
        }
    }
}

/// Une couche de cratères : une cellule de côté `1 / frequency` porte au plus un cratère, avec la probabilité
/// `probability`. Rayon au plus 0,23 cellule, couverture comprise 0,39 : les huit cellules voisines suffisent.
pub fn layer(dir: [f64; 3], frequency: f64, probability: f64, salt: u64) -> Impact {
    let p = dir.map(|c| c * frequency);
    let base = p.map(|c| (c - 0.5).floor() as i64);
    let mut out = Impact::default();
    for corner in 0..8_i64 {
        let cell = [
            base[0] + (corner & 1),
            base[1] + ((corner >> 1) & 1),
            base[2] + (corner >> 2),
        ];
        let h = cell_hash(cell, salt);
        if bits(h, 3) >= probability {
            continue;
        }
        let centre = [
            cell[0] as f64 + bits(h, 0),
            cell[1] as f64 + bits(h, 1),
            cell[2] as f64 + bits(h, 2),
        ];
        let length2 = centre[0] * centre[0] + centre[1] * centre[1] + centre[2] * centre[2];
        let length = length2.sqrt();
        // Le centre doit être près de la sphère ; il y est ramené radialement.
        if (length - frequency).abs() > 0.25 {
            continue;
        }
        let k = frequency / length;
        let d = [
            p[0] - centre[0] * k,
            p[1] - centre[1] * k,
            p[2] - centre[2] * k,
        ];
        let distance = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let second = cell_hash(cell, salt ^ 0x5EED);
        // Loi de puissance : beaucoup de petits, peu de grands.
        let radius = (0.085 / (bits(second, 0) + 0.12).sqrt()).min(0.23);
        out.add(profile(
            distance / radius,
            radius / frequency,
            bits(second, 1),
        ));
    }
    out
}
