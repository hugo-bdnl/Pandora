//! Planète de glace sans atmosphère (version 1). Trois régimes selon la température figée, choisis d'après des corps
//! réels (les seuils sont des conventions) :
//! - sous 70 K : Pluton et Triton (givre d'azote : grandes plaines claires lisses à cellules de convection, régions
//!   sombres rougies par les tholins) ;
//! - de 70 à 170 K : Europe et Ganymède (réseau de fractures rougeâtres, terrains sombres striés, peu de cratères) ;
//! - au-delà de 170 K, limite approchée de la stabilité de la glace dans le vide : surface assombrie par le dépôt que
//!   laisse la sublimation, comme un noyau de comète, avec du givre aux pôles.

use super::craters::{self, Impact};
use super::noise::{Draws, bits, cell_hash, fbm, smoothstep};
use super::{Detail, Texel, mix3, scale3, warp};
use crate::surface::SurfaceParams;
use crate::surface::cube::{dot, normalize, sub};

/// Arc de grand cercle : distance au plan d'axe `axis`, limitée autour de `middle`.
#[derive(Clone, Copy)]
struct Fracture {
    axis: [f64; 3],
    middle: [f64; 3],
    /// Cosinus du demi-arc.
    extent: f64,
    width: f64,
    strength: f64,
}

pub struct Ice {
    seed: u64,
    detail: Detail,
    /// Poids des régimes froid (Pluton) et chaud (sublimation) ; le reste est le régime d'Europe.
    cold: f64,
    warm: f64,
    fractures: Vec<Fracture>,
    plain_centre: [f64; 3],
    plain_radius: f64,
    dark_threshold: f64,
    stain: [f64; 3],
}

const LAYERS: [f64; 6] = [5.0, 11.0, 24.0, 52.0, 112.0, 240.0];

impl Ice {
    pub fn new(params: &SurfaceParams, detail: Detail) -> Self {
        let mut draws = Draws::new(params.seed, 0x001C);
        let cold = 1.0 - smoothstep(60.0, 80.0, params.temperature_k);
        let warm = smoothstep(160.0, 190.0, params.temperature_k);
        let count = if cold > 0.5 { 16 } else { 150 };
        let fractures = (0..count)
            .map(|i| {
                let axis = draws.direction();
                let other = draws.direction();
                let k = dot(axis, other);
                let middle = normalize(sub(other, axis.map(|c| c * k)));
                let major = i < 12;
                Fracture {
                    axis,
                    middle,
                    extent: draws.range(if major { -0.4 } else { 0.55 }, 0.94),
                    width: if major {
                        draws.range(0.005, 0.015)
                    } else {
                        draws.range(0.001, 0.0045)
                    },
                    strength: draws.range(0.25, if major { 1.0 } else { 0.75 }),
                }
            })
            .collect();
        let brown = draws.range(0.0, 1.0);
        Self {
            seed: params.seed,
            detail,
            cold,
            warm,
            fractures,
            plain_centre: {
                // Plaine claire loin des pôles.
                let d = draws.direction();
                normalize([d[0], 0.5 * d[1], d[2]])
            },
            plain_radius: draws.range(0.35, 0.62),
            dark_threshold: draws.range(0.04, 0.2),
            stain: mix3([0.62, 0.40, 0.27], [0.55, 0.47, 0.40], brown),
        }
    }

    /// Fractures : (teinte sombre de 0 à 1, hauteur).
    fn lineae(&self, q: [f64; 3], uneven: f64) -> (f64, f64) {
        let (mut stain, mut height) = (0.0_f64, 0.0_f64);
        for f in &self.fractures {
            // Une fracture plus fine qu'un texel est élargie et affaiblie d'autant : même énergie, sans crénelage.
            // Largeur et teinte irrégulières le long de la fracture.
            let natural = f.width * (1.0 + 0.9 * uneven);
            let width = natural.max(1.1 * self.detail.texel);
            let d = dot(q, f.axis).abs();
            if d >= 2.0 * width {
                continue;
            }
            let along = smoothstep(f.extent, f.extent + 0.12, dot(q, f.middle));
            if along <= 0.0 {
                continue;
            }
            let t = d / width;
            let keep =
                (natural / width) * along * f.strength * (1.0 + 0.8 * uneven).clamp(0.2, 1.4);
            stain = stain.max((1.0 - smoothstep(0.55, 1.3, t)) * keep);
            // Double crête d'Europe : creux central, deux bourrelets.
            let ridge =
                (1.0 - (t - 0.9) * (t - 0.9) / 0.49).max(0.0) - 0.6 * (1.0 - t * t / 0.3).max(0.0);
            height += 0.11 * f.width * ridge * keep;
        }
        (stain, height)
    }

    /// Cellules polygonales de convection des plaines froides : 1 sur les bords.
    fn cells(&self, dir: [f64; 3]) -> f64 {
        let frequency = 16.0;
        if frequency > self.detail.max_frequency {
            return 0.0;
        }
        let p = warp(
            dir,
            8.0,
            0.02,
            3,
            self.detail.max_frequency,
            self.seed ^ 0xCE11,
        )
        .map(|c| c * frequency);
        let base = p.map(|c| (c - 0.5).floor() as i64);
        let (mut first, mut second) = (9.0_f64, 9.0_f64);
        for corner in 0..8_i64 {
            let cell = [
                base[0] + (corner & 1),
                base[1] + ((corner >> 1) & 1),
                base[2] + (corner >> 2),
            ];
            let h = cell_hash(cell, self.seed ^ 0xCE12);
            let d: [f64; 3] = std::array::from_fn(|k| p[k] - cell[k] as f64 - bits(h, k as u32));
            let distance = dot(d, d);
            if distance < first {
                second = first;
                first = distance;
            } else if distance < second {
                second = distance;
            }
        }
        1.0 - smoothstep(0.02, 0.16, second.sqrt() - first.sqrt())
    }

    pub fn sample(&self, dir: [f64; 3]) -> Texel {
        let (limit, seed) = (self.detail.max_frequency, self.seed);
        let europa = (1.0 - self.cold - self.warm).max(0.0);
        let warped = warp(dir, 2.2, 0.35, 4, limit, seed ^ 0x11);
        let unit = fbm(warped, 1.6, 5, limit, seed ^ 0x22);
        // Bords des unités sombres découpés à toutes les échelles, sans trait net.
        let edge_noise = 0.14 * fbm(warped, 7.0, 7, limit, seed ^ 0x23);
        let dark = smoothstep(
            self.dark_threshold - 0.03,
            self.dark_threshold + 0.16,
            unit + edge_noise,
        );
        let mottling = fbm(warped, 6.0, 6, limit, seed ^ 0x33);

        // Base claire et terrains sombres.
        let mut colour = scale3([0.99, 1.0, 1.02], 1.08 * (1.0 + 0.20 * mottling));
        let dark_colour = mix3(
            mix3([0.66, 0.62, 0.58], [0.52, 0.27, 0.16], self.cold),
            [0.45, 0.40, 0.36],
            self.warm,
        );
        let within = fbm(warped, 3.7, 6, limit, seed ^ 0x24);
        let tone = mix3(
            dark_colour,
            [0.86, 0.72, 0.52],
            self.cold * smoothstep(-0.1, 0.2, within),
        );
        colour = mix3(
            colour,
            scale3(tone, 1.0 + 0.45 * mottling + 0.6 * within),
            dark * (1.0 - 0.15 * europa),
        );
        // Teinte d'ensemble : la glace d'Europe et de Pluton tire sur l'ivoire.
        colour = mix3(
            colour,
            [colour[0] * 1.05, colour[1], colour[2] * 0.91],
            1.0 - self.warm,
        );

        // Stries parallèles des terrains sombres (Ganymède).
        let grooved = warp(dir, 5.0, 0.05, 3, limit, seed ^ 0x44);
        let region = fbm(dir, 2.5, 3, limit, seed ^ 0x45);
        let axis = [0.36, 0.48, 0.8];
        let stripes = if 40.0 <= limit {
            fbm(
                [dot(grooved, axis) * 40.0, region * 2.0, 0.0],
                1.0,
                2,
                limit,
                seed ^ 0x46,
            )
        } else {
            0.0
        };
        let groove_weight = dark * europa;
        colour = scale3(colour, 1.0 + 0.5 * stripes * groove_weight);
        let mut height = 0.004 * fbm(warped, 3.0, 5, limit, seed ^ 0x55)
            + 0.0014 * fbm(dir, 24.0, 5, limit, seed ^ 0x56)
            + 0.0025 * stripes * groove_weight;

        // Fractures : réseau dense à la Europe, rares failles sur les corps très froids.
        let bent = warp(
            warped_small(dir, limit, seed),
            9.0,
            0.015,
            3,
            limit,
            seed ^ 0x66,
        );
        let uneven = fbm(dir, 7.0, 5, limit, seed ^ 0x67);
        let (stain, ridge) = self.lineae(bent, uneven);
        // Larges bandes diffuses : matériau remonté, à peine plus sombre.
        let band = 1.0 - (5.0 * fbm(bent, 2.3, 3, limit, seed ^ 0x68)).abs().min(1.0);
        colour = mix3(colour, self.stain, 0.28 * band * band * europa);
        let weight = (europa + 0.35 * self.cold) * (1.0 - 0.5 * self.warm);
        colour = mix3(colour, self.stain, 0.92 * stain * weight);
        height += ridge * weight;

        // Terrain chaotique : taches brunes hachées (Europe).
        let chaos = smoothstep(0.17, 0.27, fbm(warped, 4.0, 4, limit, seed ^ 0x77)) * europa;
        let blocks = fbm(dir, 40.0, 4, limit, seed ^ 0x78);
        colour = mix3(
            colour,
            mix3(self.stain, [1.0, 0.98, 0.96], 0.35 + blocks),
            0.55 * chaos,
        );
        height += 0.006 * blocks * chaos;

        // Cratères : rares sur une surface renouvelée, nombreux sur une surface ancienne et froide.
        let mut impact = Impact::default();
        let density = 0.07 + 0.35 * self.cold + 0.25 * self.warm;
        for (i, &frequency) in LAYERS.iter().enumerate() {
            if 0.23 / frequency < 1.6 * self.detail.texel {
                break;
            }
            impact.add(craters::layer(
                dir,
                frequency,
                density,
                seed ^ (0x2000 + i as u64),
            ));
        }

        // Grande plaine d'azote gelé (Sputnik Planitia) : claire, lisse, sans cratère.
        let off = sub(warped, self.plain_centre);
        let reach = dot(off, off).sqrt() + 0.12 * fbm(dir, 7.0, 4, limit, seed ^ 0x88);
        let plain = (1.0 - smoothstep(self.plain_radius - 0.02, self.plain_radius + 0.02, reach))
            * self.cold;
        if plain > 0.0 {
            let edge = self.cells(dir);
            let ground = scale3([1.16, 1.14, 1.10], 1.0 - 0.2 * edge + 0.05 * mottling);
            colour = mix3(colour, ground, plain);
            height = height * (1.0 - plain) - 0.0016 * edge * plain;
        }
        let smooth = 1.0 - plain;
        height += impact.height * smooth;
        colour = scale3(colour, 1.0 + 0.45 * impact.bright.min(1.0) * smooth);

        // Givre des hautes latitudes, plus marqué quand le reste est assombri.
        let latitude = dir[1].abs() + 0.08 * fbm(dir, 6.0, 5, limit, seed ^ 0x99);
        let cap = smoothstep(0.74, 0.92, latitude);
        let frost = 0.35 + 0.45 * self.warm;
        colour = mix3(colour, [1.35, 1.37, 1.42], frost * cap);
        // Le dépôt sombre des glaces chaudes est taché et peu contrasté.
        let lag = self.warm * (1.0 - cap);
        let patches = fbm(warped, 3.0, 6, limit, seed ^ 0x9A);
        let crust = smoothstep(-0.1, 0.18, patches + edge_noise);
        let lag_colour = mix3([0.48, 0.42, 0.37], [0.98, 0.95, 0.90], crust);
        colour = mix3(colour, scale3(lag_colour, 1.0 + 0.8 * mottling), 0.8 * lag);
        Texel { colour, height }
    }
}

fn warped_small(dir: [f64; 3], limit: f64, seed: u64) -> [f64; 3] {
    warp(dir, 3.0, 0.07, 3, limit, seed ^ 0x65)
}
