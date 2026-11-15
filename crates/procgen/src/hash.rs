//! `params_hash(objects)` : SHA-256 des octets little-endian dans l'ordre canonique. Lot P1, porté.

use sha2::{Digest, Sha256};

use crate::generator::GalaxyObject;

/// Hachage des paramètres (§ 2.3) : pour chaque objet, dans l'ordre de la tranche, les octets little-endian de
/// `cell` (3 × i64), `offset_m` (3 × f64), `luminosity_rel`, `color_u` (f64) ; 64 octets par objet.
/// L'appelant fournit les objets dans l'ordre canonique (région, puis index croissants).
pub fn params_hash(objects: &[GalaxyObject]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    for object in objects {
        for c in object.cell {
            hasher.update(c.to_le_bytes());
        }
        for v in object
            .offset_m
            .into_iter()
            .chain([object.luminosity_rel, object.color_u])
        {
            hasher.update(v.to_le_bytes());
        }
    }
    hasher.finalize().into()
}

/// Nombre d'objets `regions × per_region` en `usize`, ou panique en cas de dépassement.
pub(crate) fn params_hash_len_check(regions: u64, per_region: u64) -> usize {
    regions
        .checked_mul(per_region)
        .and_then(|n| usize::try_from(n).ok())
        .expect("regions × per_region dépasse la capacité")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_input_is_sha256_of_empty_string() {
        let digest = params_hash(&[]);
        assert_eq!(digest[..4], [0xe3, 0xb0, 0xc4, 0x42]);
    }

    #[test]
    fn one_object_hashes_64_little_endian_bytes() {
        let o = GalaxyObject {
            cell: [1, -2, 3],
            offset_m: [0.5, 1.5, 2.5],
            luminosity_rel: 0.25,
            color_u: 0.75,
        };
        let mut bytes = Vec::new();
        for c in o.cell {
            bytes.extend(c.to_le_bytes());
        }
        for v in [0.5_f64, 1.5, 2.5, 0.25, 0.75] {
            bytes.extend(v.to_le_bytes());
        }
        assert_eq!(bytes.len(), 64);
        assert_eq!(params_hash(&[o]), <[u8; 32]>::from(Sha256::digest(&bytes)));
    }
}
