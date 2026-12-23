//! Étalement des copies d'une surface sur plusieurs images, par bandes de lignes (carte, face, niveau, lignes).
//!
//! Le tampon de transfert range les six faces à la suite, chacune niveau par niveau, lignes alignées.

use super::{FACES, Upload, extent};

/// Avant la première copie partielle d'une face d'un niveau, wgpu la met à zéro : cela coûte au GPU autant que de copier
/// le neuvième de ses octets (RX 6700 : 0,13 ms pour une face de 2048), décomptés du plafond de l'image.
const CLEAR_COST_DIVISOR: u64 = 9;

pub(super) fn padded(row: u32) -> u32 {
    row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT
}

/// Octets des niveaux `0..levels` d'une face dans le tampon de transfert.
fn levels_bytes(face_size: u32, levels: u32) -> u64 {
    (0..levels)
        .map(|l| {
            let side = face_size >> l;
            u64::from(padded(side * 4)) * u64::from(side)
        })
        .sum()
}

/// Octets d'une face (tous niveaux) dans le tampon de transfert.
pub(super) fn face_stride(face_size: u32) -> u64 {
    levels_bytes(face_size, face_size.ilog2() + 1)
}

/// Lignes à copier d'un seul tenant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Band {
    pub map: usize,
    face: u32,
    level: u32,
    first_row: u32,
    rows: u32,
    /// Part du plafond consommée : octets copiés (lignes alignées) et mise à zéro éventuelle.
    pub cost: u64,
}

/// Prochaine ligne à copier, les cartes d'une surface ayant toutes le même côté.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Cursor {
    map: usize,
    face: u32,
    level: u32,
    row: u32,
}

impl Cursor {
    pub(super) fn done(&self, maps: usize) -> bool {
        self.map >= maps
    }

    /// Bande suivante tenant dans `room` (reste du plafond `cap` de l'image), et le curseur avance. `None` : tout est
    /// copié, ou rien de plus ne tient dans cette image.
    pub(super) fn take(
        &mut self,
        face_size: u32,
        maps: usize,
        room: u64,
        cap: u64,
    ) -> Option<Band> {
        if self.done(maps) {
            return None;
        }
        let side = face_size >> self.level;
        let pitch = u64::from(padded(side * 4));
        let whole = pitch * u64::from(side);
        // Une face copiée d'un seul tenant n'est pas mise à zéro. La charge laisse toujours place à une ligne.
        let clear = if self.row == 0 && whole > room {
            (whole / CLEAR_COST_DIVISOR).min(cap.saturating_sub(pitch))
        } else {
            0
        };
        let rows = u32::try_from(room.saturating_sub(clear) / pitch)
            .unwrap_or(u32::MAX)
            .min(side - self.row);
        if rows == 0 {
            return None;
        }
        let band = Band {
            map: self.map,
            face: self.face,
            level: self.level,
            first_row: self.row,
            rows,
            cost: clear + pitch * u64::from(rows),
        };
        self.row += rows;
        if self.row == side {
            self.row = 0;
            self.level += 1;
            if self.level > face_size.ilog2() {
                self.level = 0;
                self.face += 1;
                if self.face == FACES {
                    self.face = 0;
                    self.map += 1;
                }
            }
        }
        Some(band)
    }
}

/// Enregistre la copie de `band` depuis le tampon de transfert de `map`.
pub(super) fn copy_band(encoder: &mut wgpu::CommandEncoder, map: &Upload, band: &Band) {
    let side = map.face_size >> band.level;
    let pitch = padded(side * 4);
    let offset = face_stride(map.face_size) * u64::from(band.face)
        + levels_bytes(map.face_size, band.level)
        + u64::from(pitch) * u64::from(band.first_row);
    encoder.copy_buffer_to_texture(
        wgpu::TexelCopyBufferInfo {
            buffer: &map.staging,
            layout: wgpu::TexelCopyBufferLayout {
                offset,
                bytes_per_row: Some(pitch),
                rows_per_image: Some(band.rows),
            },
        },
        wgpu::TexelCopyTextureInfo {
            texture: &map.texture,
            mip_level: band.level,
            origin: wgpu::Origin3d {
                x: 0,
                y: band.first_row,
                z: band.face,
            },
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::Extent3d {
            height: band.rows,
            ..extent(side)
        },
    );
}

#[cfg(test)]
mod tests {
    use super::super::{SurfaceHub, SurfaceImage};
    use super::*;
    use crate::device::{GpuContext, create_instance};

    /// Texels tous distincts d'un voisin à l'autre : une ligne oubliée ou décalée se voit.
    fn noisy_levels(face_size: u32, salt: u32) -> Vec<Vec<u8>> {
        (0..=face_size.ilog2())
            .map(|l| {
                let side = face_size >> l;
                (0..side * side * 4 * FACES)
                    .map(|i| (i.wrapping_add(salt + l).wrapping_mul(2_654_435_761) >> 24) as u8)
                    .collect()
            })
            .collect()
    }

    /// Relit la face `face` du niveau `level`.
    fn read_back(gpu: &GpuContext, map: &Upload, face: u32, level: u32) -> Vec<u8> {
        let side = map.face_size >> level;
        let pitch = padded(side * 4);
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(pitch) * u64::from(side),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &map.texture,
                mip_level: level,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: 0,
                    z: face,
                },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(pitch),
                    rows_per_image: Some(side),
                },
            },
            extent(side),
        );
        gpu.queue.submit([encoder.finish()]);
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, |r| r.expect("lecture"));
        gpu.device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(crate::device::GPU_WAIT_TIMEOUT),
            })
            .expect("attente");
        let view = buffer.slice(..).get_mapped_range().expect("tampon");
        view.chunks(pitch as usize)
            .flat_map(|row| row[..side as usize * 4].to_vec())
            .collect()
    }

    /// Copiée par petites bandes (une soumission par « image »), la surface est identique à l'octet près, et aucune
    /// image ne dépasse le plafond.
    #[test]
    fn banded_copies_stay_under_the_cap_and_keep_every_byte() {
        let gpu = GpuContext::new(create_instance(true), None).expect("adaptateur Vulkan requis");
        let hub = SurfaceHub::new(&gpu.device);
        // Côté 128 : lignes de 512 octets aux grands niveaux, complétées à 256 aux petits.
        let image = SurfaceImage {
            face_size: 128,
            albedo: noisy_levels(128, 1),
            relief: noisy_levels(128, 91),
            encoding_max: 1.0,
            reflectance_scale: 1.0,
            reflectance_peak: 1.0,
        };
        hub.stage(1, &image).expect("surface");
        let command = hub.0.inbox.lock().expect("verrou").pop();
        let Some(super::super::Command::Upload(staged)) = command else {
            panic!("téléversement attendu");
        };
        // Plus petit qu'une face du niveau 0 (64 Kio), non multiple d'une ligne.
        let cap = 10_000;
        let (mut cursor, mut frames) = (Cursor::default(), 0);
        while !cursor.done(staged.maps.len()) {
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            let mut room = cap;
            while let Some(band) = cursor.take(128, staged.maps.len(), room, cap) {
                assert!(band.cost <= room, "plafond dépassé : {band:?}");
                copy_band(&mut encoder, &staged.maps[band.map], &band);
                room -= band.cost;
            }
            assert!(room < cap, "une image sans progrès");
            gpu.queue.submit([encoder.finish()]);
            frames += 1;
        }
        assert!(frames > 50, "{frames}");
        for (map, levels) in staged.maps.iter().zip([&image.albedo, &image.relief]) {
            for (level, data) in levels.iter().enumerate() {
                for (face, expected) in data.chunks(data.len() / FACES as usize).enumerate() {
                    let got = read_back(&gpu, map, face as u32, level as u32);
                    assert!(got == expected, "niveau {level}, face {face}");
                }
            }
        }
    }
}
