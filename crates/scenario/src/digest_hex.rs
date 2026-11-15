//! Module serde des empreintes : `{ "path", "sha256": "<64 hex minuscules>" }` au lieu de 32 entiers (amendement A-14).
//! Encodage hexadécimal écrit à la main (aucune dépendance).

use pandora_model::FileDigest;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

const HEX: &[u8; 16] = b"0123456789abcdef";
const DIGEST_HEX_LEN: usize = 64;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Repr {
    path: String,
    sha256: String,
}

/// 32 octets -> 64 caractères hexadécimaux minuscules.
pub fn encode(bytes: &[u8; 32]) -> String {
    let mut out = String::with_capacity(DIGEST_HEX_LEN);
    for b in bytes {
        out.push(char::from(HEX[usize::from(b >> 4)]));
        out.push(char::from(HEX[usize::from(b & 0x0f)]));
    }
    out
}

fn nibble(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        _ => None,
    }
}

/// 64 caractères hexadécimaux minuscules -> 32 octets. Majuscules, autre longueur, autre caractère : `None`.
pub fn decode(text: &str) -> Option<[u8; 32]> {
    let raw = text.as_bytes();
    if raw.len() != DIGEST_HEX_LEN {
        return None;
    }
    let mut out = [0u8; 32];
    let (pairs, _) = raw.as_chunks::<2>();
    for (slot, [high, low]) in out.iter_mut().zip(pairs) {
        *slot = (nibble(*high)? << 4) | nibble(*low)?;
    }
    Some(out)
}

pub fn serialize<S: Serializer>(digests: &[FileDigest], s: S) -> Result<S::Ok, S::Error> {
    let repr: Vec<Repr> = digests
        .iter()
        .map(|d| Repr {
            path: d.path.clone(),
            sha256: encode(&d.sha256),
        })
        .collect();
    repr.serialize(s)
}

pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<FileDigest>, D::Error> {
    let repr = Vec::<Repr>::deserialize(d)?;
    repr.into_iter()
        .map(|r| {
            let sha256 = decode(&r.sha256).ok_or_else(|| {
                D::Error::custom(format!(
                    "empreinte « {} » : 64 caractères hexadécimaux minuscules attendus",
                    r.path
                ))
            })?;
            Ok(FileDigest {
                path: r.path,
                sha256,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_roundtrips_and_refuses_uppercase_and_bad_lengths() {
        let bytes: [u8; 32] = std::array::from_fn(|i| (i * 8 + 3) as u8);
        let text = encode(&bytes);
        assert_eq!(text.len(), 64);
        assert!(
            text.bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        );
        assert_eq!(decode(&text), Some(bytes));
        // Les octets 0x0b..0x0f et 0xab.. donnent des lettres : la forme majuscule est refusée.
        assert!(text.bytes().any(|c| c.is_ascii_lowercase()));
        assert_eq!(decode(&text.to_uppercase()), None);
        assert_eq!(decode(&text[..62]), None);
        assert_eq!(decode(&format!("{text}0")), None);
        assert_eq!(decode(&"g".repeat(64)), None);
        assert_eq!(decode(&"é".repeat(32)), None);
    }
}
