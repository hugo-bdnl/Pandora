//! Planète rocheuse sans atmosphère (version 1). Références d'aspect : Lune et Mercure (cratères, plaines basaltiques
//! sombres d'albédo proche de la moitié des hautes terres, rayons clairs des cratères jeunes), Mars (teinte des oxydes
//! de fer, calottes de givre quand un peu de glace est présente et qu'il fait froid). La teinte et la proportion de
//! plaines sont des tirages : aucune loi de Pandora ne les prédit.

use super::craters::{self, Impact};
use super::noise::{Draws, fbm, noise, smoothstep};
use super::{Detail, Texel, mix3, scale3, warp};
use crate::surface::SurfaceParams;
use crate::surface::cube::{dot, sub};

/// Grand cratère ou bassin placé un à un ; `rays` : longueur des rayons clairs, en rayons du cratère.
#[derive(Clone, Copy)]
struct Feature {
    centre: [f64; 3],
    radius: f64,
    age: f64,
    rays: f64,
    salt: u64,
}

pub struct Rock {
    seed: u64,
    detail: Detail,
    hue: [f64; 3],
    plains_hue: [f64; 3],
    plains_threshold: f64,
    features: Vec<Feature>,
    /// Latitude (sinus) au-delà de laquelle le givre couvre le sol ; plus de 1 : pas de calotte.
    frost: f64,
}

/// Fréquences des couches de cratères (cellules par rayon).
const LAYERS: [f64; 8] = [3.0, 6.0, 12.0, 24.0, 48.0, 96.0, 192.0, 384.0];
/// Sous ce rayon en texels, un cratère n'est pas dessiné.
const SMALLEST_TEXELS: f64 = 1.1;

impl Rock {
    pub fn new(params: &SurfaceParams, detail: Detail) -> Self {
        let mut draws = Draws::new(params.seed, 0x0B0C);
        // Du gris lunaire au rouge martien ; au-delà de 900 K la teinte s'éteint (convention).
        let rust = draws.unit();
        let cold = 1.0 - smoothstep(700.0, 1100.0, params.temperature_k);
        let hue = mix3([1.0, 0.975, 0.945], [1.32, 0.93, 0.66], rust * rust * cold);
        let plains_hue = mix3(hue, [hue[0] * 0.94, hue[1] * 0.97, hue[2] * 1.05], 0.8);
        let mut features = Vec::new();
        for i in 0..7_u64 {
            let big = i < 2;
            features.push(Feature {
                centre: draws.direction(),
                radius: if big {
                    draws.range(0.14, 0.30)
                } else {
                    draws.range(0.05, 0.13)
                },
                age: draws.range(0.05, 0.6),
                rays: 0.0,
                salt: i,
            });
        }
        for i in 0..8_u64 {
            features.push(Feature {
                centre: draws.direction(),
                radius: draws.range(0.014, 0.045),
                age: draws.range(0.93, 1.0),
                rays: draws.range(6.0, 16.0),
                salt: 100 + i,
            });
        }
        // Un reste de glace (moins de 5 % : au-delà la planète est de glace) fait des calottes quand il fait froid.
        let ice = (params.ice_fraction / 0.05).clamp(0.0, 1.0);
        let chill = 1.0 - smoothstep(170.0, 250.0, params.temperature_k);
        let frost = 1.02 - ice.sqrt() * chill * 0.24;
        Self {
            seed: params.seed,
            detail,
            hue,
            plains_hue,
            plains_threshold: draws.range(-0.02, 0.22),
            features,
            frost,
        }
    }

    fn feature(&self, dir: [f64; 3], f: &Feature) -> Impact {
        let d = sub(dir, f.centre);
        let distance = dot(d, d).sqrt();
        let reach = f.radius * f.rays.max(1.7);
        if distance >= reach {
            return Impact::default();
        }
        let t = distance / f.radius;
        let mut out = craters::profile(t, f.radius, f.age);
        // Contour irrégulier des grands bassins anciens.
        if f.rays == 0.0 {
            return out;
        }
        if t > 1.0 {
            // Traînées radiales : bruit de la seule direction autour du centre.
            let outward = d.map(|c| c / distance);
            let streak = noise(outward.map(|c| c * 7.0), self.seed ^ f.salt);
            let fine = noise(outward.map(|c| c * 19.0), self.seed ^ f.salt ^ 0xF1);
            let fall = 1.0 - (t - 1.0) / (f.rays - 1.0);
            out.bright += smoothstep(-0.05, 0.4, streak + 0.5 * fine) * fall * 1.1;
        }
        out
    }

    pub fn sample(&self, dir: [f64; 3]) -> Texel {
        let (limit, seed) = (self.detail.max_frequency, self.seed);
        let warped = warp(dir, 2.6, 0.32, 4, limit, seed ^ 0x11);
        // Plaines de lave : elles remplissent les grands bassins et débordent en langues irrégulières. Le bord est
        // découpé à toutes les échelles (jamais un trait net).
        let ragged_edge = 0.16 * fbm(warped, 6.0, 7, limit, seed ^ 0x23);
        let mut basin: f64 = 0.0;
        for f in self.features.iter().take(4) {
            let d = sub(warped, f.centre);
            basin = basin.max(1.0 - smoothstep(0.55, 1.25, dot(d, d).sqrt() / f.radius));
        }
        let province = fbm(warped, 1.35, 5, limit, seed ^ 0x22) + 0.42 * basin + ragged_edge;
        let plains = smoothstep(
            self.plains_threshold,
            self.plains_threshold + 0.17,
            province,
        );
        let mottling = fbm(warped, 5.0, 5, limit, seed ^ 0x33);
        let grain = fbm(dir, 32.0, 5, limit, seed ^ 0x44);

        let mut impact = Impact::default();
        for feature in &self.features {
            impact.add(self.feature(dir, feature));
        }
        // Les plaines, plus jeunes, ont moins de cratères.
        let density = 0.95 - 0.68 * plains;
        let ragged = warp(dir, 14.0, 0.012, 3, limit, seed ^ 0x55);
        for (i, &frequency) in LAYERS.iter().enumerate() {
            // Cratère le plus grand d'une couche : 0,23 cellule ; sous 2 texels il n'est pas dessiné.
            if 0.23 / frequency < SMALLEST_TEXELS * self.detail.texel {
                break;
            }
            impact.add(craters::layer(
                ragged,
                frequency,
                density,
                seed ^ (0x1000 + i as u64),
            ));
        }

        let relief = fbm(warped, 2.0, 4, limit, seed ^ 0x66);
        let rough = fbm(dir, 14.0, 6, limit, seed ^ 0x77);
        // Rides des plaines : ondulations basses et étroites.
        let wrinkle = 1.0
            - (6.0 * fbm(warped, 9.0, 4, limit, seed ^ 0x67))
                .abs()
                .min(1.0);
        let height = 0.010 * relief * (1.0 - 0.8 * plains) - 0.0015 * plains
            + 0.0009 * wrinkle * wrinkle * plains
            + 0.0055 * rough * (1.0 - 0.75 * plains) * (1.0 - 0.6 * impact.floor)
            + impact.height;

        let base = 1.12 - 0.50 * plains;
        // Les coulées successives des plaines n'ont pas toutes le même ton.
        let flows = 0.55 * plains * fbm(warped, 3.3, 6, limit, seed ^ 0x34);
        let albedo = base
            * (1.0 + 0.42 * mottling + 0.22 * grain + flows)
            * (1.0 + 0.55 * impact.bright.min(1.2));
        let mut colour = scale3(mix3(self.hue, self.plains_hue, plains), albedo.max(0.08));

        let cap = smoothstep(
            self.frost - 0.015,
            self.frost + 0.015,
            dir[1].abs() + 0.06 * fbm(dir, 9.0, 5, limit, seed ^ 0x88),
        );
        colour = mix3(
            colour,
            scale3([2.05, 2.08, 2.12], 1.0 + 0.3 * grain + 0.2 * mottling),
            cap,
        );
        Texel { colour, height }
    }
}
