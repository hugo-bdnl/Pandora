//! Planète gazeuse (version 1) : ce qu'on voit est le sommet du gaz, sans sol ni relief. Bandes zonales parallèles à
//! l'équateur de rotation, turbulence étirée d'est en ouest et tourbillons ovales : Jupiter et Saturne ; géante de
//! glace presque unie, bleutée par le méthane, quand le gaz est minoritaire : Uranus et Neptune. La teinte selon la
//! température suit l'ordre des classes de Sudarsky et al. 2000 (crème à brun sous 160 K, blanchâtre vers 250 K, bleu
//! vers 500 K, sombre au-delà de 900 K) ; les couleurs exactes et les positions des bandes sont des tirages et des
//! conventions, aucune circulation n'est calculée.

use super::noise::{Draws, fbm, noise, smoothstep};
use super::{Detail, Texel, mix3, scale3};
use crate::surface::SurfaceParams;
use crate::surface::cube::{cross, dot, normalize, sub};

#[derive(Clone, Copy)]
struct Palette {
    zone: [f64; 3],
    belt: [f64; 3],
    accent: [f64; 3],
    polar: [f64; 3],
}

#[derive(Clone, Copy)]
struct Vortex {
    centre: [f64; 3],
    east: [f64; 3],
    north: [f64; 3],
    radius: f64,
    spin: f64,
    colour: [f64; 3],
}

pub struct Gas {
    seed: u64,
    detail: Detail,
    palette: Palette,
    /// Contraste des bandes et de la turbulence, 1 pour Jupiter.
    contrast: f64,
    offset: f64,
    vortices: Vec<Vortex>,
}

fn blend(a: Palette, b: Palette, t: f64) -> Palette {
    Palette {
        zone: mix3(a.zone, b.zone, t),
        belt: mix3(a.belt, b.belt, t),
        accent: mix3(a.accent, b.accent, t),
        polar: mix3(a.polar, b.polar, t),
    }
}

fn palette_of(temperature_k: f64, saturnian: f64) -> Palette {
    let jovian = blend(
        Palette {
            zone: [1.20, 1.12, 0.98],
            belt: [0.68, 0.43, 0.27],
            accent: [0.98, 0.45, 0.25],
            polar: [0.62, 0.60, 0.62],
        },
        Palette {
            zone: [1.20, 1.07, 0.78],
            belt: [0.98, 0.80, 0.52],
            accent: [1.20, 1.14, 0.95],
            polar: [0.66, 0.68, 0.62],
        },
        saturnian,
    );
    let water = Palette {
        zone: [1.12, 1.12, 1.13],
        belt: [0.82, 0.82, 0.86],
        accent: [1.25, 1.25, 1.25],
        polar: [0.80, 0.84, 0.92],
    };
    let clear = Palette {
        zone: [0.70, 0.98, 1.45],
        belt: [0.48, 0.72, 1.18],
        accent: [0.85, 1.12, 1.5],
        polar: [0.42, 0.58, 1.0],
    };
    let hot = Palette {
        zone: [1.22, 0.98, 0.86],
        belt: [0.66, 0.52, 0.56],
        accent: [1.35, 0.92, 0.70],
        polar: [0.56, 0.48, 0.56],
    };
    let a = blend(jovian, water, smoothstep(150.0, 220.0, temperature_k));
    let b = blend(a, clear, smoothstep(320.0, 420.0, temperature_k));
    blend(b, hot, smoothstep(850.0, 1000.0, temperature_k))
}

impl Gas {
    pub fn new(params: &SurfaceParams, detail: Detail) -> Self {
        let mut draws = Draws::new(params.seed, 0x06A5);
        let saturnian = smoothstep(0.3, 0.7, draws.unit());
        let mut palette = palette_of(params.temperature_k, saturnian);
        let mut contrast = 1.0 - 0.55 * saturnian;
        // Gaz minoritaire et froid : géante de glace.
        let ice_giant = (1.0 - smoothstep(0.35, 0.65, params.gas_fraction))
            * (1.0 - smoothstep(320.0, 420.0, params.temperature_k));
        let neptune = draws.unit();
        let cyan = Palette {
            zone: mix3([0.74, 1.08, 1.16], [0.56, 0.88, 1.55], neptune),
            belt: mix3([0.62, 0.95, 1.10], [0.40, 0.66, 1.34], neptune),
            accent: [1.35, 1.45, 1.55],
            polar: mix3([0.84, 1.10, 1.14], [0.44, 0.70, 1.32], neptune),
        };
        palette = blend(palette, cyan, ice_giant);
        contrast += (0.18 + 0.22 * neptune - contrast) * ice_giant;

        let count = 7 + (draws.unit() * 8.0) as usize;
        let mut vortices = Vec::with_capacity(count);
        for i in 0..count {
            let great = i == 0 && draws.unit() < 0.75;
            let y = draws.range(-0.62, 0.62);
            let around = draws.direction();
            let flat = normalize([around[0], 0.0, around[2]]);
            let k = (1.0 - y * y).sqrt();
            let centre = [flat[0] * k, y, flat[2] * k];
            let east = normalize(cross([0.0, 1.0, 0.0], centre));
            let dark = draws.unit();
            vortices.push(Vortex {
                centre,
                east,
                north: cross(centre, east),
                radius: if great {
                    draws.range(0.09, 0.14)
                } else {
                    draws.range(0.014, 0.045)
                },
                spin: if draws.unit() < 0.5 { -1.0 } else { 1.0 },
                colour: if great {
                    palette.accent
                } else if dark < 0.4 {
                    scale3(palette.belt, 0.75)
                } else {
                    scale3(palette.zone, 1.15)
                },
            });
        }
        Self {
            seed: params.seed,
            detail,
            palette,
            contrast,
            offset: draws.range(0.0, 64.0),
            vortices,
        }
    }

    /// Profil zonal à la latitude (sinus) `y` : des zones claires (positif) et des ceintures sombres.
    fn bands(&self, y: f64) -> f64 {
        let at = |frequency: f64, lane: f64| {
            if frequency > 2.0 * self.detail.max_frequency {
                return 0.0;
            }
            noise(
                [y * frequency + self.offset, lane + 0.37, 0.61],
                self.seed ^ 0xBA4D,
            )
        };
        1.0 * at(5.0, 1.0) + 0.75 * at(11.0, 2.0) + 0.45 * at(23.0, 3.0) + 0.22 * at(53.0, 4.0)
    }

    /// Enroule `dir` autour des tourbillons ; rend aussi la teinte et le poids du tourbillon traversé.
    fn swirl(&self, dir: [f64; 3]) -> ([f64; 3], [f64; 3], f64) {
        let mut q = dir;
        let (mut colour, mut weight) = ([0.0; 3], 0.0);
        for v in &self.vortices {
            let off = sub(q, v.centre);
            // Ovale allongé d'est en ouest.
            let (e, n) = (
                dot(off, v.east) / (1.7 * v.radius),
                dot(off, v.north) / v.radius,
            );
            let d2 = e * e + n * n;
            if d2 >= 4.0 || dot(q, v.centre) < 0.0 {
                continue;
            }
            let d = d2.sqrt();
            let pull = 1.0 - d / 2.0;
            // Rotation autour du centre, par la paramétrisation rationnelle du cercle : ni sinus ni cosinus.
            let half = v.spin * 1.6 * pull * pull;
            let (cos, sin) = (
                (1.0 - half * half) / (1.0 + half * half),
                2.0 * half / (1.0 + half * half),
            );
            let along = dot(q, v.centre);
            let turn = cross(v.centre, q);
            q = normalize(std::array::from_fn(|k| {
                q[k] * cos + turn[k] * sin + v.centre[k] * along * (1.0 - cos)
            }));
            let inside = 1.0 - smoothstep(0.75, 1.1, d);
            if inside > weight {
                // Collier clair autour d'un cœur plus soutenu.
                let collar = smoothstep(0.6, 0.95, d);
                colour = mix3(v.colour, self.palette.zone, 0.8 * collar);
                weight = inside;
            }
        }
        (q, colour, weight)
    }

    pub fn sample(&self, dir: [f64; 3]) -> Texel {
        let (limit, seed) = (self.detail.max_frequency, self.seed);
        let (q, vortex_colour, vortex) = self.swirl(dir);
        let stretched = [q[0], q[1] * 3.2, q[2]];
        // Turbulence : plus forte dans les ceintures.
        let rough = 0.6 + 0.8 * (1.0 - smoothstep(-0.3, 0.3, self.bands(q[1])));
        let large = fbm(stretched, 4.0, 4, limit, seed ^ 0x11);
        let small = fbm(stretched, 13.0, 7, limit, seed ^ 0x22);
        // Petits remous : la turbulence elle-même enroulée.
        let eddy_at: [f64; 3] = std::array::from_fn(|k| stretched[k] + 0.05 * large + 0.03 * small);
        let eddies = fbm(eddy_at, 46.0, 4, limit, seed ^ 0x23);
        let y =
            q[1] + self.contrast.sqrt() * rough * (0.045 * large + 0.022 * small + 0.009 * eddies);
        let band = self.bands(y);
        let zone = smoothstep(-0.28, 0.28, band);
        let p = &self.palette;
        let mut colour = mix3(
            p.belt,
            p.zone,
            0.5 + (zone - 0.5) * (0.35 + 0.65 * self.contrast),
        );
        // Ceintures soutenues et filets fins.
        let deep = smoothstep(0.25, 0.7, -band);
        colour = mix3(colour, scale3(p.belt, 0.72), deep * self.contrast);
        let threads = fbm([q[0], y * 14.0, q[2]], 6.0, 5, limit, seed ^ 0x33);
        colour = scale3(
            colour,
            1.0 + (0.34 * threads + 0.10 * band + 0.16 * eddies * rough)
                * (0.3 + 0.7 * self.contrast),
        );
        // Panaches clairs cisaillés.
        let plume = smoothstep(0.18, 0.5, fbm(stretched, 9.0, 4, limit, seed ^ 0x44));
        colour = mix3(
            colour,
            scale3(p.zone, 1.18),
            0.5 * plume * rough * self.contrast,
        );

        colour = mix3(
            colour,
            vortex_colour,
            0.88 * vortex * (0.45 + 0.55 * self.contrast),
        );
        // Pôles : les bandes s'effacent dans une calotte mouchetée.
        let polar = smoothstep(0.62, 0.94, dir[1].abs() + 0.05 * large);
        let mottled = fbm(dir, 22.0, 4, limit, seed ^ 0x55);
        colour = mix3(
            colour,
            scale3(p.polar, 1.0 + 0.5 * mottled * self.contrast),
            polar,
        );
        Texel {
            colour,
            height: 0.0,
        }
    }
}
