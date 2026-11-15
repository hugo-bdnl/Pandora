//! Fichier binaire `stars.bin` (ADR-0025 points 2 et 3), lecture sans `unsafe` (`from_le_bytes`).
//!
//! Disposition (little-endian) : en-tête de 128 octets (magie `PANDSTAR`, version de format `u32` = 1, marqueur d'ordre
//! `0x01020304` écrit `04 03 02 01`, nombre d'étoiles `u32`, version de recette `u32`, époque `f64`, SHA-256 de tout ce
//! qui suit l'octet 127, G limite `f32`, nombres d'étoiles Gaia et Hipparcos `u32`, 52 octets à zéro), puis 56 octets par
//! étoile (voir `RawStar`). L'écriture est celle de `tools/data/starformat.py`, dont `decode` applique les mêmes règles ;
//! `tests/fixtures/stars-reference.bin` est lu des deux côtés. Les validations qui exigent `stars.json` ou la table des
//! sources (empreinte du fichier entier, comptes, clés) sont dans `stars::load`.

use sha2::{Digest, Sha256};

use super::STAR_EPOCH_TDB_S;
use crate::error::DataError;

pub const MAGIC: [u8; 8] = *b"PANDSTAR";
pub const FORMAT_VERSION: u32 = 1;
pub const ENDIAN_MARK: u32 = 0x0102_0304;
pub const HEADER_SIZE: usize = 128;
pub const RECORD_SIZE: usize = 56;

/// Codes du champ « catalogue » (octet 12 d'un enregistrement).
pub const CATALOGUE_GAIA: u8 = 1;
pub const CATALOGUE_HIPPARCOS: u8 = 2;
/// Bits du champ « drapeaux » (octet 13).
pub const FLAG_COLOUR_ABSENT: u8 = 1;
pub const FLAG_COLOUR_OUT_OF_DOMAIN: u8 = 2;
pub const FLAG_DISTANCE_ESTIMATED: u8 = 4;
pub const FLAG_PM_ABSENT: u8 = 8;
const FLAGS_MASK: u8 = 15;
/// Types de couleur (octet 14).
pub const COLOUR_NONE: u8 = 0;
pub const COLOUR_BP_RP: u8 = 1;
pub const COLOUR_B_V: u8 = 2;

/// Un enregistrement tel qu'écrit dans le fichier (unités du fichier : mas par an julien, pc).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RawStar {
    /// 0 = aucun.
    pub gaia_dr3_id: u64,
    /// 0 = aucun.
    pub hip_id: u32,
    pub catalogue: u8,
    pub flags: u8,
    pub colour_type: u8,
    pub ra_rad: f64,
    pub dec_rad: f64,
    pub pm_ra_cosdec_mas_per_yr: f32,
    pub pm_dec_mas_per_yr: f32,
    pub distance_pc: f32,
    pub v_mag: f32,
    /// NaN = absente.
    pub g_mag: f32,
    /// NaN = absent.
    pub colour: f32,
}

/// Contenu validé du fichier.
#[derive(Debug, Clone, PartialEq)]
pub struct StarsFile {
    pub recipe_version: u32,
    pub epoch_tdb_s: f64,
    pub g_limit: f32,
    pub gaia_count: u32,
    pub hip_count: u32,
    pub payload_sha256: [u8; 32],
    pub stars: Vec<RawStar>,
}

/// Lecteur d'octets little-endian à position croissante (les longueurs sont vérifiées avant : pas d'indice hors borne).
struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Cursor<'_> {
    fn take<const N: usize>(&mut self) -> [u8; N] {
        let mut out = [0_u8; N];
        out.copy_from_slice(&self.bytes[self.at..self.at + N]);
        self.at += N;
        out
    }
    fn u8(&mut self) -> u8 {
        self.take::<1>()[0]
    }
    fn u32(&mut self) -> u32 {
        u32::from_le_bytes(self.take())
    }
    fn u64(&mut self) -> u64 {
        u64::from_le_bytes(self.take())
    }
    fn f32(&mut self) -> f32 {
        f32::from_le_bytes(self.take())
    }
    fn f64(&mut self) -> f64 {
        f64::from_le_bytes(self.take())
    }
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Lecture avec toutes les validations propres au fichier (mêmes règles que `starformat.decode`).
pub fn decode(path: &str, bytes: &[u8]) -> Result<StarsFile, DataError> {
    let bad = |message: String| DataError::schema(path, message);
    if bytes.len() < HEADER_SIZE {
        return Err(bad(format!(
            "{} octets, en-tête de {HEADER_SIZE} attendu",
            bytes.len()
        )));
    }
    let mut c = Cursor { bytes, at: 0 };
    let magic = c.take::<8>();
    let version = c.u32();
    let mark = c.u32();
    let count = c.u32();
    let recipe_version = c.u32();
    let epoch_tdb_s = c.f64();
    let header_digest = c.take::<32>();
    let g_limit = c.f32();
    let gaia_count = c.u32();
    let hip_count = c.u32();
    let reserved = c.take::<52>();
    if magic != MAGIC {
        return Err(bad("magie incorrecte".to_owned()));
    }
    if version != FORMAT_VERSION {
        return Err(bad(format!("version de format {version}")));
    }
    if mark != ENDIAN_MARK {
        return Err(bad("ordre des octets".to_owned()));
    }
    if epoch_tdb_s != STAR_EPOCH_TDB_S {
        return Err(bad(format!(
            "époque {epoch_tdb_s}, {STAR_EPOCH_TDB_S} attendue"
        )));
    }
    if reserved.iter().any(|b| *b != 0) {
        return Err(bad("zone réservée non nulle".to_owned()));
    }
    let count_usize = usize::try_from(count).map_err(|e| bad(e.to_string()))?;
    let expected_len = count_usize
        .checked_mul(RECORD_SIZE)
        .and_then(|n| n.checked_add(HEADER_SIZE))
        .ok_or_else(|| bad("nombre d'étoiles hors domaine".to_owned()))?;
    if bytes.len() != expected_len {
        return Err(bad(format!(
            "{} octets, {expected_len} attendus",
            bytes.len()
        )));
    }
    let payload_sha256: [u8; 32] = Sha256::digest(&bytes[HEADER_SIZE..]).into();
    if payload_sha256 != header_digest {
        return Err(DataError::DigestMismatch {
            path: path.to_owned(),
            expected: hex(&header_digest),
            actual: hex(&payload_sha256),
        });
    }
    let mut stars = Vec::with_capacity(count_usize);
    for index in 0..count_usize {
        let star = read_star(&mut c);
        check_star(index, &star).map_err(bad)?;
        if let Some(previous) = stars.last()
            && !sorts_before(previous, &star)
        {
            return Err(bad(format!(
                "étoile {index} : tri par (v_mag, catalogue, identifiant) non respecté"
            )));
        }
        stars.push(star);
    }
    let gaia = stars
        .iter()
        .filter(|s| s.catalogue == CATALOGUE_GAIA)
        .count();
    if usize::try_from(gaia_count) != Ok(gaia)
        || u64::from(gaia_count) + u64::from(hip_count) != u64::from(count)
    {
        return Err(bad(
            "comptes Gaia / Hipparcos de l'en-tête différents du contenu".to_owned(),
        ));
    }
    Ok(StarsFile {
        recipe_version,
        epoch_tdb_s,
        g_limit,
        gaia_count,
        hip_count,
        payload_sha256,
        stars,
    })
}

fn read_star(c: &mut Cursor<'_>) -> RawStar {
    let gaia_dr3_id = c.u64();
    let hip_id = c.u32();
    let catalogue = c.u8();
    let flags = c.u8();
    let colour_type = c.u8();
    let _reserved = c.u8();
    RawStar {
        gaia_dr3_id,
        hip_id,
        catalogue,
        flags,
        colour_type,
        ra_rad: c.f64(),
        dec_rad: c.f64(),
        pm_ra_cosdec_mas_per_yr: c.f32(),
        pm_dec_mas_per_yr: c.f32(),
        distance_pc: c.f32(),
        v_mag: c.f32(),
        g_mag: c.f32(),
        colour: c.f32(),
    }
}

fn identifier(s: &RawStar) -> u64 {
    if s.catalogue == CATALOGUE_GAIA {
        s.gaia_dr3_id
    } else {
        u64::from(s.hip_id)
    }
}

/// Tri strict : V croissante (valeurs finies), puis catalogue, puis identifiant.
fn sorts_before(a: &RawStar, b: &RawStar) -> bool {
    (a.v_mag, a.catalogue, identifier(a)) < (b.v_mag, b.catalogue, identifier(b))
}

/// Mêmes contrôles que `starformat._check_star`.
fn check_star(index: usize, s: &RawStar) -> Result<(), String> {
    let at = format!("étoile {index}");
    if s.catalogue != CATALOGUE_GAIA && s.catalogue != CATALOGUE_HIPPARCOS {
        return Err(format!("{at} : catalogue {} inconnu", s.catalogue));
    }
    if identifier(s) == 0 {
        return Err(format!("{at} : identifiant du catalogue d'origine absent"));
    }
    if s.flags > FLAGS_MASK {
        return Err(format!("{at} : drapeaux {}", s.flags));
    }
    if ![COLOUR_NONE, COLOUR_BP_RP, COLOUR_B_V].contains(&s.colour_type) {
        return Err(format!("{at} : type de couleur {}", s.colour_type));
    }
    let finite = s.ra_rad.is_finite() && s.dec_rad.is_finite();
    if !finite {
        return Err(format!("{at} : ra ou dec non fini"));
    }
    let single = [
        s.pm_ra_cosdec_mas_per_yr,
        s.pm_dec_mas_per_yr,
        s.distance_pc,
        s.v_mag,
    ];
    if !single.iter().all(|v| v.is_finite()) {
        return Err(format!(
            "{at} : valeur non finie (mouvement propre, distance ou magnitude)"
        ));
    }
    let half_pi = std::f64::consts::FRAC_PI_2;
    if !((0.0..std::f64::consts::TAU).contains(&s.ra_rad)
        && (-half_pi..=half_pi).contains(&s.dec_rad))
    {
        return Err(format!("{at} : ra/dec hors domaine"));
    }
    if s.distance_pc <= 0.0 {
        return Err(format!("{at} : distance non positive"));
    }
    if s.g_mag.is_infinite() || s.colour.is_infinite() {
        return Err(format!("{at} : magnitude G ou couleur infinie"));
    }
    if (s.colour_type == COLOUR_NONE) != s.colour.is_nan() {
        return Err(format!("{at} : type de couleur et indice incohérents"));
    }
    Ok(())
}
