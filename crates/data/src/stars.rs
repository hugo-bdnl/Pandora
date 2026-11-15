//! Catalogue d'étoiles (EF-43, EF-44), table statique hors magasin d'objets (lot R3).
//! Photométrie et astrométrie : `docs/physics/catalogue-etoiles.md` ; format du fichier : ADR-0025 et `binary`.
//!
//! Calculs déterministes (D3) : sinus et cosinus par `libm`, aucun FMA explicite. Le catalogue n'entre ni dans
//! `state_hash` ni dans les empreintes des conditions initiales (ADR-0025 point 6).

pub mod binary;
mod colour;

use pandora_model::{SourceId, SourceTable, StarId};
use serde::Deserialize;

use crate::error::DataError;
use crate::root::{DataRoot, parse_json};
use crate::sources::SOURCES_PATH;
use binary::{RawStar, StarsFile};

/// Fichiers du catalogue, relatifs à la racine des données.
pub const STARS_BIN_PATH: &str = "data/stars/stars.bin";
pub const STARS_JSON_PATH: &str = "data/stars/stars.json";
/// Clés de `data/sources.json` des deux catalogues d'origine (réservées aux outils et à ce chargeur).
const GAIA_SOURCE_KEY: &str = "gaia-dr3";
const HIPPARCOS_SOURCE_KEY: &str = "hipparcos-1997";

/// Année julienne en secondes (IAU).
const JULIAN_YEAR_S: f64 = 31_557_600.0;
/// 1 mas en radians : pi / (180 × 3600 × 1000).
const MAS_TO_RAD: f64 = std::f64::consts::PI / 648_000_000.0;
/// Parsec en mètres : 648 000 / pi au (IAU 2015 B2), au = 149 597 870 700 m (IAU 2012 B2).
const PARSEC_M: f64 = 648_000.0 / std::f64::consts::PI * 149_597_870_700.0;

/// Indice de couleur avec sa bande (Gaia : BP - RP ; Hipparcos : B - V).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StarColor {
    BpRp(f32),
    BV(f32),
}

/// Distance au barycentre du système solaire, avec sa nature (`catalogue-etoiles.md` § 5).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StarDistance {
    /// `1/ϖ`, parallaxe mesurée.
    Parallax { m: f64 },
    /// Distance estimée (drapeau « distance estimée » du fichier) : médiane des distances mesurées (ϖ/σ ≥ 5) des étoiles
    /// de la même tranche de 1 mag en V, sur l'union des deux catalogues (`catalogue-etoiles.md` § 5.1). Ce n'est pas une
    /// mesure de l'étoile mais une valeur statistique de placement ; sûre pour V ≥ 3, biaisée vers le proche en dessous
    /// (tranches V < 2 : étoiles Hipparcos seules).
    BinMedian { m: f64 },
}

impl StarDistance {
    pub fn metres(self) -> f64 {
        match self {
            Self::Parallax { m } | Self::BinMedian { m } => m,
        }
    }

    pub fn is_estimated(self) -> bool {
        matches!(self, Self::BinMedian { .. })
    }
}

/// Drapeaux du fichier (ADR-0025 point 3), pour le futur inspecteur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StarFlags {
    pub colour_absent: bool,
    /// L'indice de couleur stocké a été ramené au domaine [-0,5 ; 5,0] (Gaia).
    pub colour_out_of_domain: bool,
    pub distance_estimated: bool,
    pub proper_motion_absent: bool,
}

/// Les `SourceId` des deux catalogues d'origine, dans la table des sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatalogueSources {
    pub gaia: SourceId,
    pub hipparcos: SourceId,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StarRecord {
    pub id: StarId,
    pub name: Option<String>,
    pub gaia_dr3_id: Option<u64>,
    pub hip_id: Option<u32>,
    /// ICRS, à l'époque de référence commune `STAR_EPOCH_TDB_S` (J2016,0).
    pub ra_rad: f64,
    pub dec_rad: f64,
    /// Mouvement propre (0 si absent).
    pub pm_ra_cosdec_rad_per_s: f64,
    pub pm_dec_rad_per_s: f64,
    pub distance: StarDistance,
    /// V de Johnson calculée au build (§ 4 bis) : seule magnitude de la chaîne photométrique.
    pub v_mag: f32,
    /// Conservée pour traçabilité ; `None` pour le complément Hipparcos.
    pub g_mag: Option<f32>,
    pub color: Option<StarColor>,
    /// Un `SourceId` par catalogue (« gaia-dr3 », « hipparcos-1997 »), partagé.
    pub source: SourceId,
    pub flags: StarFlags,
}

/// J2016,0 = JD 2457389,0, en secondes TDB depuis J2000 (`docs/physics/catalogue-etoiles.md` § 8).
pub const STAR_EPOCH_TDB_S: f64 = 504_921_600.0;

type Vec3 = [f64; 3];

fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale(a: Vec3, k: f64) -> Vec3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

impl StarRecord {
    /// `û₀`, `ê_α`, `ê_δ` à l'époque (`plan-r3.md` § 2.2).
    fn epoch_basis(&self) -> (Vec3, Vec3, Vec3) {
        let (sin_a, cos_a) = (libm::sin(self.ra_rad), libm::cos(self.ra_rad));
        let (sin_d, cos_d) = (libm::sin(self.dec_rad), libm::cos(self.dec_rad));
        (
            [cos_d * cos_a, cos_d * sin_a, sin_d],
            [-sin_a, cos_a, 0.0],
            [-sin_d * cos_a, -sin_d * sin_a, cos_d],
        )
    }

    /// `μ⃗ = μα* ê_α + μδ ê_δ` en rad/s.
    fn motion_rad_per_s(&self, e_alpha: Vec3, e_delta: Vec3) -> Vec3 {
        add(
            scale(e_alpha, self.pm_ra_cosdec_rad_per_s),
            scale(e_delta, self.pm_dec_rad_per_s),
        )
    }

    /// Propagation à `t_tdb_s` (§ 5, amendement A-1) : mouvement d'espace à vitesse radiale nulle,
    /// `û(t) = normalise(û₀ + μ⃗ Δt)`. Sans singularité aux pôles. Faite à l'exécution car T0 change (EF-07).
    pub fn direction_icrf_at(&self, t_tdb_s: f64) -> [f64; 3] {
        let (u0, e_alpha, e_delta) = self.epoch_basis();
        let dt_s = t_tdb_s - STAR_EPOCH_TDB_S;
        let v = add(u0, scale(self.motion_rad_per_s(e_alpha, e_delta), dt_s));
        let norm = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        scale(v, 1.0 / norm)
    }

    /// `μ⃗` en rad par an julien (ICRF), pour la passe GPU (`plan-r3.md` § 2.3).
    pub fn proper_motion_vector_rad_per_yr(&self) -> [f64; 3] {
        let (_, e_alpha, e_delta) = self.epoch_basis();
        scale(self.motion_rad_per_s(e_alpha, e_delta), JULIAN_YEAR_S)
    }

    /// Température de couleur d'affichage, en K : table de Pecaut & Mamajek (2013, version 2022.04.16) pour B - V
    /// (Hipparcos) comme pour BP - RP (Gaia), interpolation linéaire, valeur de bord hors table
    /// (`catalogue-etoiles.md` § 6.1). `None` sans indice de couleur : la passe de rendu affiche alors du blanc D65
    /// (§ 6.2). Le fichier ne contient pas `teff_gspphot`.
    pub fn color_temperature_k(&self) -> Option<f32> {
        let t = match self.color? {
            StarColor::BV(bv) => colour::temperature_from_bv(f64::from(bv)),
            StarColor::BpRp(bp_rp) => colour::temperature_from_bp_rp(f64::from(bp_rp)),
        };
        Some(t as f32)
    }

    pub fn flags(&self) -> StarFlags {
        self.flags
    }

    fn from_raw(rank: usize, raw: &RawStar, sources: CatalogueSources) -> Result<Self, String> {
        let id = u32::try_from(rank + 1).map_err(|e| e.to_string())?;
        let mas_per_yr_to_rad_per_s = MAS_TO_RAD / JULIAN_YEAR_S;
        let flags = StarFlags {
            colour_absent: raw.flags & binary::FLAG_COLOUR_ABSENT != 0,
            colour_out_of_domain: raw.flags & binary::FLAG_COLOUR_OUT_OF_DOMAIN != 0,
            distance_estimated: raw.flags & binary::FLAG_DISTANCE_ESTIMATED != 0,
            proper_motion_absent: raw.flags & binary::FLAG_PM_ABSENT != 0,
        };
        let m = f64::from(raw.distance_pc) * PARSEC_M;
        Ok(Self {
            id: StarId(id),
            name: None,
            gaia_dr3_id: (raw.gaia_dr3_id != 0).then_some(raw.gaia_dr3_id),
            hip_id: (raw.hip_id != 0).then_some(raw.hip_id),
            ra_rad: raw.ra_rad,
            dec_rad: raw.dec_rad,
            pm_ra_cosdec_rad_per_s: f64::from(raw.pm_ra_cosdec_mas_per_yr)
                * mas_per_yr_to_rad_per_s,
            pm_dec_rad_per_s: f64::from(raw.pm_dec_mas_per_yr) * mas_per_yr_to_rad_per_s,
            distance: if flags.distance_estimated {
                StarDistance::BinMedian { m }
            } else {
                StarDistance::Parallax { m }
            },
            v_mag: raw.v_mag,
            g_mag: (!raw.g_mag.is_nan()).then_some(raw.g_mag),
            color: match raw.colour_type {
                binary::COLOUR_BP_RP => Some(StarColor::BpRp(raw.colour)),
                binary::COLOUR_B_V => Some(StarColor::BV(raw.colour)),
                _ => None,
            },
            source: if raw.catalogue == binary::CATALOGUE_GAIA {
                sources.gaia
            } else {
                sources.hipparcos
            },
            flags,
        })
    }
}

/// `Vec<StarRecord>` trié par `StarId` (= rang + 1 dans le fichier, donc par V croissante).
#[derive(Debug, Clone, Default)]
pub struct StarCatalog {
    records: Vec<StarRecord>,
}

impl StarCatalog {
    pub fn get(&self, id: StarId) -> Option<&StarRecord> {
        let index = usize::try_from(id.0.checked_sub(1)?).ok()?;
        self.records.get(index)
    }

    pub fn iter(&self) -> impl Iterator<Item = &StarRecord> {
        self.records.iter()
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}

/// Catalogue décodé et validé depuis les octets d'un `stars.bin` (sans `stars.json`). `path` nomme le fichier dans les
/// erreurs.
pub fn catalog_from_bytes(
    path: &str,
    bytes: &[u8],
    sources: CatalogueSources,
) -> Result<StarCatalog, DataError> {
    catalog_from_file(path, &binary::decode(path, bytes)?, sources)
}

fn catalog_from_file(
    path: &str,
    file: &StarsFile,
    sources: CatalogueSources,
) -> Result<StarCatalog, DataError> {
    let records = file
        .stars
        .iter()
        .enumerate()
        .map(|(rank, raw)| {
            StarRecord::from_raw(rank, raw, sources).map_err(|m| DataError::schema(path, m))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(StarCatalog { records })
}

#[derive(Deserialize)]
struct Manifest {
    stars_bin: ManifestBin,
}

#[derive(Deserialize)]
struct ManifestBin {
    stars: u64,
    gaia: u64,
    hipparcos: u64,
    file_sha256: String,
    payload_sha256: String,
}

#[derive(Deserialize)]
struct SourceKey {
    id: u32,
    key: String,
}

/// `SourceId` des deux catalogues, trouvés par leur clé dans `data/sources.json` et vérifiés dans la table (ENF-12).
fn catalogue_sources(
    root: &DataRoot,
    sources: &SourceTable,
) -> Result<CatalogueSources, DataError> {
    let (bytes, _) = root.read(SOURCES_PATH)?;
    let entries: Vec<SourceKey> = parse_json(SOURCES_PATH, &bytes)?;
    let find = |key: &str| {
        entries
            .iter()
            .find(|e| e.key == key)
            .map(|e| SourceId(e.id))
            .filter(|id| sources.get(*id).is_some())
            .ok_or_else(|| DataError::MissingSource {
                path: STARS_BIN_PATH.to_owned(),
            })
    };
    Ok(CatalogueSources {
        gaia: find(GAIA_SOURCE_KEY)?,
        hipparcos: find(HIPPARCOS_SOURCE_KEY)?,
    })
}

fn mismatch(path: &str, expected: &str, actual: &str) -> DataError {
    DataError::DigestMismatch {
        path: path.to_owned(),
        expected: expected.to_owned(),
        actual: actual.to_owned(),
    }
}

/// Charge `data/stars/stars.bin` (ADR-0025 point 5). Refus : format invalide (magie, version, époque, tri, catalogue,
/// valeur non finie), empreinte du contenu différente de l'en-tête ou de `stars.json`, empreinte du fichier différente de
/// `stars.json`, comptes différents, source absente de la table (ENF-12). Pas de repli : le fichier est versionné.
pub fn load(root: &DataRoot, sources: &SourceTable) -> Result<StarCatalog, DataError> {
    let (bin, bin_digest) = root.read(STARS_BIN_PATH)?;
    let (json, _) = root.read(STARS_JSON_PATH)?;
    let manifest: Manifest = parse_json(STARS_JSON_PATH, &json)?;
    let file = binary::decode(STARS_BIN_PATH, &bin)?;
    let m = manifest.stars_bin;
    let file_sha256 = binary::hex(&bin_digest.sha256);
    if file_sha256 != m.file_sha256 {
        return Err(mismatch(STARS_BIN_PATH, &m.file_sha256, &file_sha256));
    }
    let payload_sha256 = binary::hex(&file.payload_sha256);
    if payload_sha256 != m.payload_sha256 {
        return Err(mismatch(STARS_BIN_PATH, &m.payload_sha256, &payload_sha256));
    }
    let counts = (
        file.stars.len() as u64,
        u64::from(file.gaia_count),
        u64::from(file.hip_count),
    );
    let declared = (m.stars, m.gaia, m.hipparcos);
    if counts != declared {
        return Err(DataError::schema(
            STARS_JSON_PATH,
            format!(
                "comptes (étoiles, Gaia, Hipparcos) {counts:?} du fichier, {declared:?} du manifeste"
            ),
        ));
    }
    catalog_from_file(STARS_BIN_PATH, &file, catalogue_sources(root, sources)?)
}

#[cfg(test)]
mod tests {
    #[test]
    fn star_epoch_matches_jd_2457389() {
        assert_eq!(
            super::STAR_EPOCH_TDB_S,
            (2_457_389.0 - 2_451_545.0) * 86_400.0
        );
    }
}
