//! Ce que reçoit UN astre : sa source dominante (ombres, atmosphère, anneaux) et les autres sources en lumière directe
//! (ADR-0031 points 4 et 5). Sans mémoire d'une image à l'autre : même état, même image, quel que soit l'ordre des sources.

use bytemuck::{Pod, Zeroable};
use glam::{DQuat, DVec3, Vec3};
use pandora_coords::UniversePos;

use super::LightSource;
use crate::photometry;

/// Sources secondaires rendues une à une ; les suivantes sont fondues en une.
pub const MAX_EXACT_SECONDARIES: usize = 3;
/// Emplacements du tampon : les exactes plus la fondue.
pub const MAX_SECONDARY_SLOTS: usize = MAX_EXACT_SECONDARIES + 1;

/// Données de lumière d'une sphère, lues par le fragment par `instance_index` (144 octets, miroir de `BodyLights` de
/// `sphere.wgsl`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct BodyLights {
    /// x : nombre de sources secondaires ; yzw : réservés.
    pub info: [u32; 4],
    /// Couleur de la source dominante (luminance 1).
    pub dominant_rgb: [f32; 4],
    /// Direction unitaire vers chaque source secondaire (repère vue).
    pub direction: [[f32; 4]; MAX_SECONDARY_SLOTS],
    /// Couleur × `E P / pi` de chaque source secondaire.
    pub radiance: [[f32; 4]; MAX_SECONDARY_SLOTS],
}

impl BodyLights {
    /// Une source dominante blanche, aucune secondaire.
    pub const WHITE: Self = Self {
        info: [0; 4],
        dominant_rgb: [1.0, 1.0, 1.0, 0.0],
        direction: [[0.0; 4]; MAX_SECONDARY_SLOTS],
        radiance: [[0.0; 4]; MAX_SECONDARY_SLOTS],
    };
}

fn illuminance_at(light: &LightSource, receiver: UniversePos) -> f64 {
    let distance = UniversePos::delta_m(receiver, light.position).length();
    if distance > 0.0 {
        light.illuminance_lux(distance)
    } else {
        // Récepteur confondu avec la source (donnée aberrante) : valeur à 1 au, comme en E1.2.
        light.illuminance_lux(photometry::AU_M)
    }
}

/// Ordre des sources vues d'un astre : éclairement décroissant, puis clé croissante.
fn rank(a: &(f64, u64, usize), b: &(f64, u64, usize)) -> std::cmp::Ordering {
    b.0.total_cmp(&a.0).then(a.1.cmp(&b.1))
}

/// Indice de la source qui donne à `receiver` le plus grand éclairement V reçu ; à égalité la plus petite clé.
pub fn dominant(lights: &[LightSource], receiver: UniversePos) -> Option<usize> {
    lights
        .iter()
        .enumerate()
        .map(|(i, l)| (illuminance_at(l, receiver), l.key, i))
        .min_by(rank)
        .map(|(_, _, i)| i)
}

/// Tampon réutilisé d'une image à l'autre (aucune allocation au régime établi).
#[derive(Debug, Default)]
pub struct ReceivedLights {
    ranked: Vec<(f64, u64, usize)>,
}

impl ReceivedLights {
    /// Indice de la dominante de `receiver` et données de lumière de la sphère. `None` : aucune source.
    pub fn for_body(
        &mut self,
        lights: &[LightSource],
        receiver: UniversePos,
        to_view: DQuat,
    ) -> (Option<usize>, BodyLights) {
        let mut out = BodyLights::WHITE;
        if lights.len() <= 1 {
            let only = lights.first().map(|l| {
                out.dominant_rgb = [l.rgb[0], l.rgb[1], l.rgb[2], 0.0];
                0
            });
            return (only, out);
        }
        self.ranked.clear();
        self.ranked.extend(
            lights
                .iter()
                .enumerate()
                .map(|(i, l)| (illuminance_at(l, receiver), l.key, i)),
        );
        self.ranked.sort_unstable_by(rank);
        let first = self.ranked[0].2;
        let rgb = lights[first].rgb;
        out.dominant_rgb = [rgb[0], rgb[1], rgb[2], 0.0];
        // Fondue : direction moyenne pondérée par l'éclairement, lumière sommée (aucune étoile ignorée).
        let mut merged_direction = DVec3::ZERO;
        let mut merged_radiance = Vec3::ZERO;
        let mut merged_first = Vec3::ZERO;
        let mut count = 0;
        for (slot, &(lux, _, index)) in self.ranked[1..].iter().enumerate() {
            let light = &lights[index];
            let direction = (to_view
                * UniversePos::delta_m(receiver, light.position).normalize_or_zero())
            .normalize_or_zero();
            let scale = (lux * photometry::HDR_PRE_EXPOSURE / std::f64::consts::PI) as f32;
            let radiance = Vec3::from_array(light.rgb) * scale;
            let d = direction.as_vec3();
            if slot < MAX_EXACT_SECONDARIES {
                out.direction[slot] = [d.x, d.y, d.z, 0.0];
                out.radiance[slot] = [radiance.x, radiance.y, radiance.z, 0.0];
                count = slot + 1;
            } else {
                if slot == MAX_EXACT_SECONDARIES {
                    merged_first = d;
                }
                merged_direction += direction * lux;
                merged_radiance += radiance;
            }
        }
        if self.ranked.len() > MAX_EXACT_SECONDARIES + 1 {
            // Directions qui s'annulent : celle de la plus forte des fondues.
            let d = merged_direction
                .try_normalize()
                .map_or(merged_first, |v| v.as_vec3());
            out.direction[MAX_EXACT_SECONDARIES] = [d.x, d.y, d.z, 0.0];
            out.radiance[MAX_EXACT_SECONDARIES] =
                [merged_radiance.x, merged_radiance.y, merged_radiance.z, 0.0];
            count = MAX_SECONDARY_SLOTS;
        }
        out.info[0] = count as u32;
        (Some(first), out)
    }
}
