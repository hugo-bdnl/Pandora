//! Écriture PNG minimale (RGB 8 bits, blocs deflate « stockés », sans compression) pour les captures des scénarios :
//! aucune dépendance d'image dans le produit. Fichiers volumineux (3 octets par pixel) mais lisibles partout.

use std::io;
use std::path::Path;

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffff_u32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn adler32(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1_u32, 0_u32);
    for &x in bytes {
        a = (a + u32::from(x)) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// Encode `rgba` (RGBA8, lignes contiguës, `width * height * 4` octets) en PNG RGB (l'alpha est ignoré).
pub fn encode_rgba(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 || rgba.len() != width as usize * height as usize * 4 {
        return Err(format!(
            "image {width}x{height} incohérente avec {} octets",
            rgba.len()
        ));
    }
    let mut raw = Vec::with_capacity(height as usize * (width as usize * 3 + 1));
    for row in rgba.chunks_exact(width as usize * 4) {
        raw.push(0); // filtre « aucun »
        for px in row.as_chunks::<4>().0 {
            raw.extend_from_slice(&px[..3]);
        }
    }
    let mut zlib = vec![0x78, 0x01];
    let mut blocks = raw.chunks(65_535).peekable();
    while let Some(block) = blocks.next() {
        zlib.push(u8::from(blocks.peek().is_none()));
        zlib.extend_from_slice(&(block.len() as u16).to_le_bytes());
        zlib.extend_from_slice(&(!(block.len() as u16)).to_le_bytes());
        zlib.extend_from_slice(block);
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let mut header = Vec::new();
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[8, 2, 0, 0, 0]); // 8 bits, RGB, deflate, filtre 0, sans entrelacement
    chunk(&mut png, b"IHDR", &header);
    chunk(&mut png, b"IDAT", &zlib);
    chunk(&mut png, b"IEND", &[]);
    Ok(png)
}

/// Écrit `rgba` en PNG dans `path`.
pub fn write_rgba(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    let bytes = encode_rgba(width, height, rgba)?;
    std::fs::write(path, bytes)
        .map_err(|e: io::Error| format!("écriture de {} : {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_and_adler_match_known_values() {
        assert_eq!(crc32(b"IEND"), 0xae42_6082);
        assert_eq!(adler32(b"Wikipedia"), 0x11e6_0398);
    }

    #[test]
    fn png_has_signature_and_the_expected_chunks() {
        let png = encode_rgba(2, 1, &[255, 0, 0, 255, 0, 255, 0, 255]).expect("encodable");
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(&png[png.len() - 8..png.len() - 4], b"IEND");
        assert_eq!(&png[png.len() - 4..], &0xae42_6082_u32.to_be_bytes());
    }

    #[test]
    fn large_images_use_several_stored_blocks() {
        let png = encode_rgba(200, 200, &vec![7; 200 * 200 * 4]).expect("encodable");
        assert!(png.len() > 200 * 200 * 3);
    }

    #[test]
    fn inconsistent_sizes_are_rejected() {
        assert!(encode_rgba(2, 2, &[0; 4]).is_err());
        assert!(encode_rgba(0, 1, &[]).is_err());
    }
}
