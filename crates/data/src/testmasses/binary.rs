//! Fichier binaire `<année>.bin` des masses-tests (ADR-0019 point 2), lecture sans `unsafe` (`from_le_bytes`).
//!
//! Disposition (little-endian, IEEE 754 binary64) : en-tête de 128 octets (magie `PANDTMSY`, version de format `u32` = 1,
//! marqueur d'ordre `0x01020304` écrit `04 03 02 01`, année `i32`, nombre d'objets `u32`, nombre d'états `u32`, version de
//! recette `u32`, SHA-256 de tout ce qui suit l'octet 127, 64 octets réservés à zéro), table de 16 octets par objet
//! (`id u64`, `count u32` >= 1, `source u32`), puis 56 octets par état (`t_tdb_s`, `x y z` en m, `vx vy vz` en m/s).
//! L'écriture est celle de `tools/data/tmformat.py` ; `tests/fixtures/testmasses-reference.bin` est lu des deux côtés.
//!
//! `decode_year_file` applique les validations propres au fichier ; celles qui exigent l'index (nom du fichier, ids,
//! sources, empreinte du fichier entier) sont dans `load_year`.

use sha2::{Digest, Sha256};

use super::StoredEpoch;
use crate::error::DataError;
use pandora_model::StateVector;

pub const MAGIC: [u8; 8] = *b"PANDTMSY";
pub const FORMAT_VERSION: u32 = 1;
pub const ENDIAN_MARK: u32 = 0x0102_0304;
pub const HEADER_SIZE: usize = 128;
pub const ENTRY_SIZE: usize = 16;
pub const STATE_SIZE: usize = 56;
const DAY_S: f64 = 86_400.0;
/// `t_tdb_s` (depuis J2000, 12:00 TDB) d'un 00:00 TDB vaut 43 200 modulo 86 400.
const MIDNIGHT_TDB_MOD_S: f64 = 43_200.0;

/// Les états d'un objet dans un fichier annuel.
#[derive(Debug, Clone, PartialEq)]
pub struct YearObject {
    pub id: u64,
    /// `SourceId` de la table.
    pub source: u32,
    pub epochs: Vec<StoredEpoch>,
}

/// Contenu validé d'un fichier annuel.
#[derive(Debug, Clone, PartialEq)]
pub struct YearFile {
    pub year: i32,
    pub recipe_version: u32,
    /// SHA-256 du contenu (après l'en-tête), tel qu'écrit dans l'en-tête et vérifié.
    pub payload_sha256: [u8; 32],
    pub objects: Vec<YearObject>,
}

fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    let mut b = [0u8; 4];
    b.copy_from_slice(&bytes[offset..offset + 4]);
    u32::from_le_bytes(b)
}

fn u64_at(bytes: &[u8], offset: usize) -> u64 {
    let mut b = [0u8; 8];
    b.copy_from_slice(&bytes[offset..offset + 8]);
    u64::from_le_bytes(b)
}

fn f64_at(bytes: &[u8], offset: usize) -> f64 {
    f64::from_bits(u64_at(bytes, offset))
}

/// Lit et valide un fichier annuel. `path` ne sert qu'aux messages d'erreur.
pub fn decode_year_file(path: &str, bytes: &[u8]) -> Result<YearFile, DataError> {
    let bad = |m: String| DataError::schema(path, m);
    if bytes.len() < HEADER_SIZE {
        return Err(bad(format!(
            "{} octets, en-tête de {HEADER_SIZE} octets attendu",
            bytes.len()
        )));
    }
    if bytes[0..8] != MAGIC {
        return Err(bad("magie PANDTMSY absente".into()));
    }
    if u32_at(bytes, 8) != FORMAT_VERSION {
        return Err(bad(format!(
            "version de format {} (seule {FORMAT_VERSION} est lue)",
            u32_at(bytes, 8)
        )));
    }
    if u32_at(bytes, 12) != ENDIAN_MARK {
        return Err(bad("marqueur d'ordre des octets incorrect".into()));
    }
    let year = i32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let n_objects = u32_at(bytes, 20);
    let n_states = u32_at(bytes, 24);
    let recipe_version = u32_at(bytes, 28);
    if bytes[64..HEADER_SIZE].iter().any(|&b| b != 0) {
        return Err(bad("zone réservée de l'en-tête non nulle".into()));
    }
    // Taille exacte, calculée en u64 avant toute allocation : un en-tête hostile ne provoque pas de grosse allocation.
    let expected = HEADER_SIZE as u64
        + u64::from(n_objects) * ENTRY_SIZE as u64
        + u64::from(n_states) * STATE_SIZE as u64;
    if bytes.len() as u64 != expected {
        return Err(bad(format!(
            "{} octets, {expected} attendus pour {n_objects} objets et {n_states} états",
            bytes.len()
        )));
    }
    let payload_sha256: [u8; 32] = Sha256::digest(&bytes[HEADER_SIZE..]).into();
    if payload_sha256[..] != bytes[32..64] {
        return Err(bad(
            "SHA-256 du contenu différent de celui de l'en-tête".into()
        ));
    }
    let table_end = HEADER_SIZE + n_objects as usize * ENTRY_SIZE;
    let mut objects = Vec::with_capacity(n_objects as usize);
    let (mut cursor, mut counted) = (table_end, 0u64);
    let mut previous_id = None;
    for i in 0..n_objects as usize {
        let entry = &bytes[HEADER_SIZE + i * ENTRY_SIZE..table_end];
        let (id, count, source) = (u64_at(entry, 0), u32_at(entry, 8), u32_at(entry, 12));
        if previous_id.is_some_and(|p| id <= p) {
            return Err(bad(format!("ids non strictement croissants (id {id})")));
        }
        previous_id = Some(id);
        if count == 0 {
            return Err(bad(format!("id {id} : aucun état")));
        }
        counted += u64::from(count);
        if counted > u64::from(n_states) {
            return Err(bad("la table compte plus d'états que l'en-tête".into()));
        }
        let epochs = read_states(bytes, cursor, count as usize)
            .map_err(|m| bad(format!("id {id} : {m}")))?;
        cursor += count as usize * STATE_SIZE;
        objects.push(YearObject { id, source, epochs });
    }
    if counted != u64::from(n_states) {
        return Err(bad(
            "nombre d'états de l'en-tête différent de la somme de la table".into(),
        ));
    }
    Ok(YearFile {
        year,
        recipe_version,
        payload_sha256,
        objects,
    })
}

/// `count` états consécutifs : finis, temps strictement croissants, chacun à 00:00 TDB.
fn read_states(bytes: &[u8], start: usize, count: usize) -> Result<Vec<StoredEpoch>, String> {
    let mut out = Vec::with_capacity(count);
    for k in 0..count {
        let at = start + k * STATE_SIZE;
        let v: [f64; 7] = std::array::from_fn(|i| f64_at(bytes, at + 8 * i));
        if !v.iter().all(|x| x.is_finite()) {
            return Err(format!("état {k} non fini"));
        }
        if v[0].rem_euclid(DAY_S) != MIDNIGHT_TDB_MOD_S {
            return Err(format!("état {k} : t = {} n'est pas un 00:00 TDB", v[0]));
        }
        if out.last().is_some_and(|p: &StoredEpoch| p.t_tdb_s >= v[0]) {
            return Err(format!("état {k} : temps non strictement croissants"));
        }
        out.push(StoredEpoch {
            t_tdb_s: v[0],
            state: StateVector {
                position_m: [v[1], v[2], v[3]],
                velocity_m_per_s: [v[4], v[5], v[6]],
            },
        });
    }
    Ok(out)
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;

    /// (id, source, états `[t, x, y, z, vx, vy, vz]`) -> octets d'un fichier annuel (écrivain de test, indépendant du lecteur).
    pub fn encode(year: i32, recipe: u32, objects: &[(u64, u32, Vec<[f64; 7]>)]) -> Vec<u8> {
        let mut body = Vec::new();
        for (id, source, states) in objects {
            body.extend(id.to_le_bytes());
            body.extend((states.len() as u32).to_le_bytes());
            body.extend(source.to_le_bytes());
        }
        for (_, _, states) in objects {
            for s in states {
                for v in s {
                    body.extend(v.to_le_bytes());
                }
            }
        }
        let mut out = Vec::new();
        out.extend(MAGIC);
        out.extend(FORMAT_VERSION.to_le_bytes());
        out.extend(ENDIAN_MARK.to_le_bytes());
        out.extend(year.to_le_bytes());
        out.extend((objects.len() as u32).to_le_bytes());
        let n_states: usize = objects.iter().map(|o| o.2.len()).sum();
        out.extend((n_states as u32).to_le_bytes());
        out.extend(recipe.to_le_bytes());
        out.extend(Sha256::digest(&body));
        out.extend([0u8; 64]);
        out.extend(body);
        out
    }

    /// Recalcule le SHA-256 de l'en-tête après une altération du contenu.
    pub fn reseal(bytes: &mut [u8]) {
        let digest = Sha256::digest(&bytes[HEADER_SIZE..]);
        bytes[32..64].copy_from_slice(&digest);
    }

    /// Un état valide à 00:00 TDB du jour `day` (jour 0 = 2000-01-01).
    pub fn state(day: i32, tag: f64) -> [f64; 7] {
        [
            f64::from(day) * DAY_S - 43_200.0,
            tag,
            tag + 1.0,
            tag + 2.0,
            -tag,
            0.5,
            0.25,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;

    fn sample() -> Vec<u8> {
        encode(
            2029,
            1,
            &[
                (10, 7, vec![state(0, 1.0), state(1, 2.0)]),
                (11, 7, vec![state(0, 3.0)]),
            ],
        )
    }

    fn message(r: Result<YearFile, DataError>) -> String {
        match r {
            Err(DataError::Schema { message, .. }) => message,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_valid_file_decodes_to_the_written_values() {
        let f = decode_year_file("2029.bin", &sample()).unwrap();
        assert_eq!((f.year, f.recipe_version, f.objects.len()), (2029, 1, 2));
        assert_eq!((f.objects[0].id, f.objects[0].source), (10, 7));
        assert_eq!(f.objects[0].epochs[1].t_tdb_s, 43_200.0);
        assert_eq!(f.objects[0].epochs[1].state.position_m, [2.0, 3.0, 4.0]);
        assert_eq!(
            f.objects[0].epochs[1].state.velocity_m_per_s,
            [-2.0, 0.5, 0.25]
        );
        assert_eq!(f.objects[1].epochs.len(), 1);
        assert_eq!(f.payload_sha256[..], sample()[32..64]);
    }

    #[test]
    fn the_header_is_laid_out_as_adr_0019_says() {
        let b = sample();
        assert_eq!(&b[0..8], b"PANDTMSY");
        assert_eq!(&b[8..16], &[1, 0, 0, 0, 4, 3, 2, 1]);
        assert_eq!(b.len(), 128 + 2 * 16 + 3 * 56);
    }

    #[test]
    fn every_header_corruption_is_refused_with_its_own_message() {
        type Corrupt = Box<dyn Fn(&mut Vec<u8>)>;
        let cases: Vec<(&str, Corrupt, &str)> = vec![
            ("magie", Box::new(|b| b[0] = b'X'), "magie"),
            ("version", Box::new(|b| b[8] = 2), "version"),
            (
                "ordre des octets",
                Box::new(|b| b[12..16].copy_from_slice(&0x0102_0304u32.to_be_bytes())),
                "ordre",
            ),
            ("réservé", Box::new(|b| b[100] = 1), "réservée"),
            (
                "tronqué",
                Box::new(|b| {
                    let _ = b.pop();
                }),
                "octets",
            ),
            ("trop long", Box::new(|b| b.push(0)), "octets"),
            ("en-tête court", Box::new(|b| b.truncate(100)), "en-tête"),
            ("sha", Box::new(|b| b[40] ^= 1), "SHA-256"),
            (
                "contenu",
                Box::new(|b| *b.last_mut().unwrap() ^= 1),
                "SHA-256",
            ),
            (
                "nombre d'objets",
                Box::new(|b| b[20..24].copy_from_slice(&3u32.to_le_bytes())),
                "octets",
            ),
        ];
        for (what, corrupt, expect) in cases {
            let mut b = sample();
            corrupt(&mut b);
            let m = message(decode_year_file("2029.bin", &b));
            assert!(m.contains(expect), "{what} : {m}");
        }
    }

    #[test]
    fn a_hostile_header_does_not_allocate_by_its_own_counts() {
        let mut b = sample();
        b[20..24].copy_from_slice(&u32::MAX.to_le_bytes());
        b[24..28].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(message(decode_year_file("x", &b)).contains("octets"));
    }

    #[test]
    fn content_rules_are_enforced_even_when_the_digest_is_valid() {
        let ok = |objects: Vec<(u64, u32, Vec<[f64; 7]>)>| encode(2029, 1, &objects);
        let mut nan = state(0, 1.0);
        nan[3] = f64::NAN;
        let mut inf = state(0, 1.0);
        inf[5] = f64::INFINITY;
        let mut off_midnight = state(0, 1.0);
        off_midnight[0] += 1.0;
        let cases = [
            (
                "ids égaux",
                ok(vec![
                    (5, 1, vec![state(0, 1.0)]),
                    (5, 1, vec![state(0, 1.0)]),
                ]),
                "ids",
            ),
            (
                "ids décroissants",
                ok(vec![
                    (6, 1, vec![state(0, 1.0)]),
                    (5, 1, vec![state(0, 1.0)]),
                ]),
                "ids",
            ),
            ("aucun état", ok(vec![(5, 1, vec![])]), "aucun état"),
            ("NaN", ok(vec![(5, 1, vec![nan])]), "non fini"),
            ("infini", ok(vec![(5, 1, vec![inf])]), "non fini"),
            (
                "temps égaux",
                ok(vec![(5, 1, vec![state(2, 1.0), state(2, 2.0)])]),
                "croissants",
            ),
            (
                "temps décroissants",
                ok(vec![(5, 1, vec![state(3, 1.0), state(2, 2.0)])]),
                "croissants",
            ),
            (
                "pas minuit",
                ok(vec![(5, 1, vec![off_midnight])]),
                "00:00 TDB",
            ),
        ];
        for (what, bytes, expect) in cases {
            let m = message(decode_year_file("2029.bin", &bytes));
            assert!(m.contains(expect), "{what} : {m}");
        }
    }

    #[test]
    fn inconsistent_counts_are_refused_even_when_the_digest_is_valid() {
        let mut b = sample();
        // en-tête : 4 états au lieu de 3 ; la taille attendue change donc aussi -> ajoute 56 octets de contenu valide
        b[24..28].copy_from_slice(&4u32.to_le_bytes());
        b.extend(state(5, 9.0).iter().flat_map(|v| v.to_le_bytes()));
        reseal(&mut b);
        assert!(message(decode_year_file("x", &b)).contains("somme de la table"));
        // table : le compte du premier objet passe de 2 à 3 pour 3 états au total -> le dernier objet n'a plus d'état
        let mut c = sample();
        c[136..140].copy_from_slice(&3u32.to_le_bytes());
        reseal(&mut c);
        assert!(decode_year_file("x", &c).is_err());
    }

    #[test]
    fn negative_years_and_subnormals_round_trip() {
        let mut s = state(0, 1.0);
        s[1] = 5e-324;
        s[2] = -0.0;
        let b = encode(-5, 9, &[(1, 0, vec![s])]);
        let f = decode_year_file("x", &b).unwrap();
        assert_eq!((f.year, f.recipe_version), (-5, 9));
        assert_eq!(
            f.objects[0].epochs[0].state.position_m[0].to_bits(),
            5e-324f64.to_bits()
        );
        assert_eq!(
            f.objects[0].epochs[0].state.position_m[1].to_bits(),
            (-0.0f64).to_bits()
        );
    }
}
