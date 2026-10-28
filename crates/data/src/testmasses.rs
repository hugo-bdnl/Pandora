//! Chargement des masses-tests `data/testmasses/` (ADR-0019, lot P2b). Politique d'époques :
//! `docs/physics/masses-tests-donnees.md` § 3 (décision owner D43, option B).
//!
//! Deux jeux, même format (D47) : l'échantillon versionné `data/testmasses/` (`TestMassSet::Sample`) et le jeu complet
//! de 10 000 objets `data/testmasses/full/` (`TestMassSet::Full`), ignoré par git. Chaque jeu = `index.json` + un
//! `<année>.bin` par année, générés par `tools/data/cli.py testmasses`.
//!
//! - `index.json` : `{ format, version = 2, set, recipe_version, horizons_api_version, list, extraction, epochs, files,
//!   objects }`. `list` fige la liste (`queried_utc`, `sbq_signature_version`, `source`, `total`). `files` : année ->
//!   SHA-256 du `.bin` (refus d'un fichier d'une autre génération). `objects` : un objet par masse-test avec `id`,
//!   `designation`, `name`, `population`, `kind` (`asteroid` ou `comet`), `h_mag`, `horizons_command`, `horizons_source`
//!   (« JPL#… » exigé), `extracted_utc`, `source` (`SourceId`), `nongravitational` (A1, A2, A3 ou AMRAT non nuls dans
//!   l'en-tête Horizons : mention EF-44), `solution_epoch_jd_tdb` (`E_sol`, JD TDB), `windows` (fenêtres de rencontre
//!   `[début, fin]` en s TDB, états journaliers) et `gm_m3_per_s2` (`{ value, source, origin }` ou `null` : jamais estimé
//!   ici, point ouvert O-3).
//! - `<année>.bin` : voir `binary` (états Horizons en m et m/s, ICRF barycentrique, TDB, 00:00 TDB strictement
//!   croissants). Le fichier de l'année Y contient tout ce qu'un T0 de Y peut demander (époque de l'année, fenêtres,
//!   époques de bord).
//!
//! Choix du jeu : `load_index` lit `full/` s'il existe et se replie sur l'échantillon, avec avertissement
//! (`TestMassIndex::fallback`), **seulement** si `full/index.json` est absent ; un jeu complet présent mais invalide est
//! une `DataError`, sans repli. `load_index_of` choisit explicitement (les tests lisent `Sample`, jamais `full/`).
//!
//! Aucune propagation ici : `start_epoch` choisit l'époque de départ, la propagation à T0 est celle du lot P3.

pub mod binary;

use std::collections::BTreeMap;

use pandora_model::{
    FileDigest, ObjectId, Provenance, Quantity, SourceId, SourceTable, StateVector, Unit,
};
use serde::Deserialize;

use crate::error::DataError;
use crate::initial::FIRST_RUNTIME_OBJECT_ID;
use crate::root::{DataRoot, parse_json};

pub const SAMPLE_INDEX_PATH: &str = "data/testmasses/index.json";
pub const FULL_INDEX_PATH: &str = "data/testmasses/full/index.json";
/// Les ids des masses-tests commencent ici (les corps massifs occupent 0 à 13) et restent sous
/// `FIRST_RUNTIME_OBJECT_ID`.
pub const FIRST_TESTMASS_OBJECT_ID: u64 = 1 << 20;
const INDEX_FORMAT: &str = "pandora-testmasses-index";
const INDEX_VERSION: u32 = 2;
/// Clé i18n (`i18n::keys::data::TESTMASSES_SAMPLE_FALLBACK`) de l'avertissement de repli.
pub const SAMPLE_FALLBACK_MESSAGE_KEY: &str = "data-testmasses-sample-fallback";

/// Le jeu de masses-tests chargé (D47) : exposé pour être journalisé et affiché, consigné par les mesures officielles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestMassSet {
    /// Les 10 000 objets de `data/testmasses/full/`.
    Full,
    /// L'échantillon versionné de `data/testmasses/` (18 objets).
    Sample,
}

impl TestMassSet {
    /// Valeur du champ `set` de l'index.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Sample => "sample",
        }
    }

    pub const fn index_path(self) -> &'static str {
        match self {
            Self::Full => FULL_INDEX_PATH,
            Self::Sample => SAMPLE_INDEX_PATH,
        }
    }

    /// Chemin relatif du fichier d'une année.
    pub fn year_path(self, year: i32) -> String {
        match self {
            Self::Full => format!("data/testmasses/full/{year}.bin"),
            Self::Sample => format!("data/testmasses/{year}.bin"),
        }
    }
}

/// Avertissement : le jeu complet est absent, l'échantillon a été chargé à sa place.
///
/// **L'application doit le journaliser et afficher le bandeau FR/EN** (clé `message_key`, argument `message_args`) ;
/// les mesures officielles consignent le jeu et le harnais refuse `Sample` (ADR-0019 point 4).
#[must_use = "le repli sur l'échantillon doit être journalisé et affiché (bandeau)"]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampleFallback {
    /// L'index du jeu complet qui manque (relatif à la racine).
    pub missing_path: String,
}

impl SampleFallback {
    pub fn message_key(&self) -> &'static str {
        SAMPLE_FALLBACK_MESSAGE_KEY
    }

    /// Argument du message : `path`.
    pub fn message_args(&self) -> Vec<(String, String)> {
        vec![("path".to_owned(), self.missing_path.clone())]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestMassKind {
    Asteroid,
    Comet,
}

/// Une masse-test de la liste figée.
#[derive(Debug, Clone, PartialEq)]
pub struct TestMassEntry {
    pub id: ObjectId,
    pub designation: String,
    pub name: String,
    pub population: String,
    pub kind: TestMassKind,
    pub h_mag: Option<f64>,
    pub horizons_command: String,
    /// Source déclarée par Horizons (« JPL#220 »), contrôle au build § 3.4 point 1.
    pub horizons_source: String,
    pub extracted_utc: String,
    pub source: SourceId,
    /// Forces non gravitationnelles non modélisées (mention EF-44).
    pub nongravitational: bool,
    /// Époque `E_sol` de la solution d'orbite utilisée par Horizons (JD TDB, § 3.6).
    pub solution_epoch_jd_tdb: f64,
    /// Fenêtres de rencontre `(début, fin)` en s TDB, bornes incluses.
    pub windows: Vec<(f64, f64)>,
    /// GM publié par SBDB, sinon `None` (la masse estimée relève de l'impact, O-3).
    pub gm_m3_per_s2: Option<Quantity>,
}

#[derive(Debug, Clone)]
pub struct TestMassIndex {
    /// Le jeu dont vient cet index.
    pub set: TestMassSet,
    /// `Some` si le jeu complet était absent et que l'échantillon a été chargé à sa place (à journaliser et afficher).
    pub fallback: Option<SampleFallback>,
    pub recipe_version: u32,
    pub horizons_api_version: String,
    pub queried_utc: String,
    pub sbq_signature_version: String,
    pub entries: Vec<TestMassEntry>,
    /// SHA-256 attendu de chaque `<année>.bin` (champ `files`).
    pub files: BTreeMap<i32, [u8; 32]>,
    pub digest: FileDigest,
}

impl TestMassIndex {
    pub fn get(&self, id: ObjectId) -> Option<&TestMassEntry> {
        self.entries
            .binary_search_by_key(&id, |e| e.id)
            .ok()
            .map(|i| &self.entries[i])
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawList {
    queried_utc: String,
    sbq_signature_version: String,
    source: u32,
    total: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawExtraction {
    extracted_utc: String,
    source: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawEpochs {
    asteroid_rule: String,
    comet_origin_tdb_s: f64,
    comet_step_s: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawGm {
    value: f64,
    source: u32,
    origin: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawEntry {
    id: u64,
    designation: String,
    name: String,
    population: String,
    kind: String,
    h_mag: Option<f64>,
    horizons_command: String,
    horizons_source: String,
    extracted_utc: String,
    source: u32,
    nongravitational: bool,
    solution_epoch_jd_tdb: f64,
    windows: Vec<[f64; 2]>,
    gm_m3_per_s2: Option<RawGm>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawIndex {
    format: String,
    version: u32,
    set: String,
    recipe_version: u32,
    horizons_api_version: String,
    list: RawList,
    extraction: RawExtraction,
    epochs: RawEpochs,
    files: BTreeMap<String, String>,
    objects: Vec<RawEntry>,
}

fn entry_from(
    raw: RawEntry,
    sources: &SourceTable,
    path: &str,
) -> Result<TestMassEntry, DataError> {
    let bad = |m: &str| DataError::schema(path, format!("objet {} : {m}", raw.designation));
    let missing = || DataError::MissingSource {
        path: path.to_owned(),
    };
    if !(FIRST_TESTMASS_OBJECT_ID..FIRST_RUNTIME_OBJECT_ID).contains(&raw.id) {
        return Err(bad("id hors de la plage des masses-tests"));
    }
    let kind = match raw.kind.as_str() {
        "asteroid" => TestMassKind::Asteroid,
        "comet" => TestMassKind::Comet,
        _ => return Err(bad("kind inconnu")),
    };
    if raw.designation.is_empty()
        || raw.name.is_empty()
        || raw.population.is_empty()
        || raw.horizons_command.is_empty()
    {
        return Err(bad("champ vide"));
    }
    if !raw.horizons_source.starts_with("JPL#") {
        return Err(bad(
            "source Horizons autre que « JPL#… » (masses-tests-donnees.md § 3.4, point 1)",
        ));
    }
    if !crate::sources::is_iso_date(&raw.extracted_utc) {
        return Err(bad("date d'extraction invalide"));
    }
    if raw.h_mag.is_some_and(|h| !h.is_finite()) {
        return Err(bad("H non finie"));
    }
    if !raw.solution_epoch_jd_tdb.is_finite() {
        return Err(bad("époque de la solution E_sol non finie"));
    }
    let source = SourceId(raw.source);
    if sources.get(source).is_none() {
        return Err(missing());
    }
    let mut windows = Vec::with_capacity(raw.windows.len());
    for [a, b] in raw.windows {
        if !(a.is_finite() && b.is_finite() && a <= b) {
            return Err(bad("fenêtre de rencontre invalide"));
        }
        windows.push((a, b));
    }
    let gm_m3_per_s2 = match raw.gm_m3_per_s2 {
        None => None,
        Some(g) => {
            if !(g.value.is_finite() && g.value > 0.0) || g.origin.is_empty() {
                return Err(bad("GM invalide"));
            }
            let source = SourceId(g.source);
            if sources.get(source).is_none() {
                return Err(missing());
            }
            Some(Quantity {
                value_si: g.value,
                unit: Unit::M3PerS2,
                provenance: Provenance::Real { source },
            })
        }
    };
    Ok(TestMassEntry {
        id: ObjectId(raw.id),
        designation: raw.designation,
        name: raw.name,
        population: raw.population,
        kind,
        h_mag: raw.h_mag,
        horizons_command: raw.horizons_command,
        horizons_source: raw.horizons_source,
        extracted_utc: raw.extracted_utc,
        source,
        nongravitational: raw.nongravitational,
        solution_epoch_jd_tdb: raw.solution_epoch_jd_tdb,
        windows,
        gm_m3_per_s2,
    })
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

fn parse_sha256(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

/// Années couvertes par un jeu (D42 : T0 de 1976 à 2076) : `files` en contient exactement une par année.
const FIRST_YEAR: i32 = 1976;
const LAST_YEAR: i32 = 2076;

/// `files` : exactement les années 1976..=2076, clés sous forme canonique (« 2029 », pas « +2029 » ni « 02029 »), empreintes
/// SHA-256 hexadécimales. Une année manquante est une erreur de l'index (jeu invalide), pas une erreur différée au choix de T0.
fn parse_files(
    files: BTreeMap<String, String>,
    path: &str,
) -> Result<BTreeMap<i32, [u8; 32]>, DataError> {
    let mut out = BTreeMap::new();
    for (key, sha) in files {
        let year = key
            .parse::<i32>()
            .ok()
            .filter(|y| y.to_string() == key && (FIRST_YEAR..=LAST_YEAR).contains(y))
            .ok_or_else(|| {
                DataError::schema(
                    path,
                    format!(
                        "files : année « {key} » non canonique ou hors de {FIRST_YEAR} à {LAST_YEAR}"
                    ),
                )
            })?;
        let digest = parse_sha256(&sha).ok_or_else(|| {
            DataError::schema(path, format!("files : empreinte de {key} invalide"))
        })?;
        out.insert(year, digest);
    }
    if out.len() != (LAST_YEAR - FIRST_YEAR + 1) as usize {
        return Err(DataError::schema(
            path,
            format!(
                "files : {} années, {FIRST_YEAR} à {LAST_YEAR} attendues sans exception",
                out.len()
            ),
        ));
    }
    Ok(out)
}

/// Liste figée des masses-tests du jeu `set` : format, jeu annoncé (`set` doit être celui de l'emplacement : pas de
/// mélange échantillon / jeu complet), effectif annoncé, ids strictement croissants, source « JPL#… » par objet, dates,
/// empreintes de `files`. Sans repli : l'absence de l'index est une `DataError::Io`.
pub fn load_index_of(
    root: &DataRoot,
    sources: &SourceTable,
    set: TestMassSet,
) -> Result<TestMassIndex, DataError> {
    let path = set.index_path();
    let (bytes, digest) = root.read(path)?;
    let raw: RawIndex = parse_json(path, &bytes)?;
    let schema = |m: &str| DataError::schema(path, m);
    if raw.format != INDEX_FORMAT || raw.version != INDEX_VERSION {
        return Err(schema("format ou version inattendus"));
    }
    if raw.set != set.as_str() {
        return Err(schema(&format!(
            "champ set « {} » dans l'index du jeu « {} » (jeux mélangés)",
            raw.set,
            set.as_str()
        )));
    }
    if raw.recipe_version == 0 || raw.horizons_api_version.is_empty() {
        return Err(schema("version de recette ou de l'API Horizons manquante"));
    }
    let dates_ok = crate::sources::is_iso_date(&raw.list.queried_utc)
        && crate::sources::is_iso_date(&raw.extraction.extracted_utc);
    if !dates_ok || raw.list.sbq_signature_version.is_empty() || raw.epochs.asteroid_rule.is_empty()
    {
        return Err(schema("dates ou version de la requête de liste manquantes"));
    }
    if !(raw.epochs.comet_origin_tdb_s.is_finite() && raw.epochs.comet_step_s > 0.0) {
        return Err(schema("grille des comètes invalide"));
    }
    if raw.list.total != raw.objects.len() {
        return Err(schema("effectif annoncé différent du nombre d'objets"));
    }
    for s in [raw.list.source, raw.extraction.source] {
        if sources.get(SourceId(s)).is_none() {
            return Err(DataError::MissingSource {
                path: path.to_owned(),
            });
        }
    }
    let files = parse_files(raw.files, path)?;
    let entries = raw
        .objects
        .into_iter()
        .map(|e| entry_from(e, sources, path))
        .collect::<Result<Vec<_>, _>>()?;
    if entries.windows(2).any(|w| w[0].id >= w[1].id) {
        return Err(schema("ids non strictement croissants"));
    }
    Ok(TestMassIndex {
        set,
        fallback: None,
        recipe_version: raw.recipe_version,
        horizons_api_version: raw.horizons_api_version,
        queried_utc: raw.list.queried_utc,
        sbq_signature_version: raw.list.sbq_signature_version,
        entries,
        files,
        digest,
    })
}

/// Choix du jeu (ADR-0019 point 4) : le jeu complet s'il existe, sinon l'échantillon avec `fallback` renseigné. Seule
/// l'absence de `full/index.json` déclenche le repli ; un jeu complet présent mais invalide est une erreur.
///
/// Si `fallback` est `Some` dans le résultat, l'appelant (application) **doit** le journaliser et afficher le bandeau :
/// ne jamais lancer un produit livré ou une mesure officielle sur l'échantillon sans le dire.
#[must_use = "vérifier `fallback` du résultat : journaliser et afficher le repli sur l'échantillon"]
pub fn load_index(root: &DataRoot, sources: &SourceTable) -> Result<TestMassIndex, DataError> {
    if root.exists(FULL_INDEX_PATH)? {
        return load_index_of(root, sources, TestMassSet::Full);
    }
    let mut index = load_index_of(root, sources, TestMassSet::Sample)?;
    index.fallback = Some(SampleFallback {
        missing_path: FULL_INDEX_PATH.to_owned(),
    });
    Ok(index)
}

/// Un état Horizons stocké à une époque.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StoredEpoch {
    pub t_tdb_s: f64,
    pub state: StateVector,
}

/// Les époques stockées d'une année, par objet (ordre des ids).
#[derive(Debug, Clone)]
pub struct TestMassYear {
    pub year: i32,
    pub objects: BTreeMap<ObjectId, Vec<StoredEpoch>>,
    pub digest: FileDigest,
}

/// Charge à la demande le `.bin` d'une année du jeu de `index` ; l'empreinte doit être celle de `files`, l'année et la
/// version de recette celles de l'en-tête de l'index, et la table contenir exactement les objets de l'index (mêmes ids,
/// mêmes sources).
pub fn load_year(
    root: &DataRoot,
    year: i32,
    index: &TestMassIndex,
) -> Result<TestMassYear, DataError> {
    let expected = index.files.get(&year).ok_or_else(|| {
        DataError::schema(
            index.set.index_path(),
            format!("année {year} absente de files"),
        )
    })?;
    let path = index.set.year_path(year);
    let (bytes, digest) = root.read(&path)?;
    if digest.sha256 != *expected {
        return Err(DataError::DigestMismatch {
            path,
            expected: hex(expected),
            actual: hex(&digest.sha256),
        });
    }
    let file = binary::decode_year_file(&path, &bytes)?;
    if file.year != year || file.recipe_version != index.recipe_version {
        return Err(DataError::schema(
            &path,
            "année ou version de recette différentes de l'index",
        ));
    }
    let mut objects = BTreeMap::new();
    for o in file.objects {
        let entry = index
            .get(ObjectId(o.id))
            .ok_or_else(|| DataError::schema(&path, format!("id {} absent de l'index", o.id)))?;
        if entry.source.0 != o.source {
            return Err(DataError::schema(
                &path,
                format!("id {} : source de la table différente de l'index", o.id),
            ));
        }
        objects.insert(ObjectId(o.id), o.epochs);
    }
    if objects.len() != index.entries.len() {
        return Err(DataError::schema(
            &path,
            format!(
                "{} objets dans le fichier, {} dans l'index (chaque fichier annuel les contient tous)",
                objects.len(),
                index.entries.len()
            ),
        ));
    }
    Ok(TestMassYear {
        year,
        objects,
        digest,
    })
}

/// Époque de départ choisie pour T0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StartEpoch<'a> {
    pub epoch: &'a StoredEpoch,
    /// `true` si l'époque est un jour d'une fenêtre de rencontre.
    pub in_window: bool,
}

impl StartEpoch<'_> {
    /// L'état Horizons est celui de T0 : aucune propagation (provenance « réel »).
    pub fn is_exact(&self, t0_tdb_s: f64) -> bool {
        self.epoch.t_tdb_s == t0_tdb_s
    }
}

fn inside(t: f64, w: (f64, f64)) -> bool {
    (w.0..=w.1).contains(&t)
}

/// Une propagation de `a` à `b` traverse la rencontre de la fenêtre `w` : elle recouvre l'intérieur de `w` sans que
/// ses deux bouts soient dans `w`. Partir d'un bord de fenêtre vers l'extérieur ne traverse rien.
fn crosses(a: f64, b: f64, w: (f64, f64)) -> bool {
    let (lo, hi) = (a.min(b), a.max(b));
    lo < w.1 && hi > w.0 && !(inside(a, w) && inside(b, w))
}

/// **À appeler avec les seules époques du fichier de l'année de T0** (`TestMassYear::objects`), jamais avec celles
/// d'un autre fichier : le fichier de l'année contient tout ce qu'un T0 de l'année peut demander (époque de l'année,
/// fenêtres, bords), et la règle de non-traversée n'est garantie que sur cet ensemble.
///
/// Règle du § 3.2 : l'époque stockée la plus proche de `t0_tdb_s` dont la propagation ne traverse aucune fenêtre de
/// rencontre (à distance égale, la plus ancienne). Un jour de fenêtre est exact. `None` si aucune époque ne convient.
pub fn start_epoch<'a>(
    entry: &TestMassEntry,
    epochs: &'a [StoredEpoch],
    t0_tdb_s: f64,
) -> Option<StartEpoch<'a>> {
    epochs
        .iter()
        .filter(|e| {
            !entry
                .windows
                .iter()
                .any(|&w| crosses(e.t_tdb_s, t0_tdb_s, w))
        })
        .min_by(|a, b| {
            let (da, db) = ((a.t_tdb_s - t0_tdb_s).abs(), (b.t_tdb_s - t0_tdb_s).abs());
            da.total_cmp(&db).then(a.t_tdb_s.total_cmp(&b.t_tdb_s))
        })
        .map(|epoch| StartEpoch {
            epoch,
            in_window: entry.windows.iter().any(|&w| inside(epoch.t_tdb_s, w)),
        })
}

#[cfg(test)]
mod tests {
    use super::binary::test_support::{encode, reseal, state};
    use super::*;
    use crate::root::test_support::{root_with, root_with_bytes};
    use crate::sources::{SOURCES_PATH, load_sources};
    use sha2::{Digest, Sha256};

    const DAY: f64 = 86_400.0;

    fn obj(id: u64, extra: &str) -> String {
        format!(
            r#"{{"id":{id},"designation":"{id}","name":"n","population":"pha","kind":"asteroid","h_mag":19.7,
            "horizons_command":"{id};","horizons_source":"JPL#220","extracted_utc":"2026-10-28","source":1,
            "nongravitational":false,"solution_epoch_jd_tdb":2459215.5,"windows":[],"gm_m3_per_s2":null{extra}}}"#
        )
    }

    fn sha_hex(bytes: &[u8]) -> String {
        hex(&Sha256::digest(bytes))
    }

    fn index_json(set: &str, objects: &[String], total: usize, files: &[(i32, String)]) -> String {
        // `files` doit couvrir 1976..=2076 : les années non données reçoivent une empreinte factice.
        let mut files: Vec<(i32, String)> = files.to_vec();
        for y in FIRST_YEAR..=LAST_YEAR {
            if !files.iter().any(|(k, _)| *k == y) {
                files.push((y, "00".repeat(32)));
            }
        }
        let files: Vec<String> = files
            .iter()
            .map(|(y, h)| format!(r#""{y}":"{h}""#))
            .collect();
        format!(
            r#"{{"format":"pandora-testmasses-index","version":2,"set":"{set}","recipe_version":1,
            "horizons_api_version":"1.2",
            "list":{{"queried_utc":"2026-10-20","sbq_signature_version":"1.0","source":2,"total":{total}}},
            "extraction":{{"extracted_utc":"2026-10-28","source":1}},
            "epochs":{{"asteroid_rule":"2 juillet","comet_origin_tdb_s":-7.0e8,"comet_step_s":2764800.0}},
            "files":{{{}}},
            "objects":[{}]}}"#,
            files.join(","),
            objects.join(",")
        )
    }

    fn index_text(objects: &[String], total: usize) -> String {
        index_json("sample", objects, total, &[])
    }

    const SOURCES2: &str = r#"[{"id":1,"key":"k","citation":"c","url":"u","retrieved_utc":"2026-10-20","licence":"l"},
        {"id":2,"key":"k2","citation":"c","url":"u","retrieved_utc":"2026-10-20","licence":"l"}]"#;

    fn load_index_text(name: &str, text: &str) -> Result<TestMassIndex, DataError> {
        let root = root_with(name, &[(SOURCES_PATH, SOURCES2), (SAMPLE_INDEX_PATH, text)]);
        let (sources, _) = load_sources(&root).unwrap();
        load_index_of(&root, &sources, TestMassSet::Sample)
    }

    #[test]
    fn a_valid_index_loads_and_finds_objects_by_id() {
        let a = FIRST_TESTMASS_OBJECT_ID;
        let text = index_text(&[obj(a, ""), obj(a + 1, "")], 2);
        let index = load_index_text("tm-index-ok", &text).unwrap();
        assert_eq!(index.entries.len(), 2);
        assert_eq!(
            index.get(ObjectId(a + 1)).unwrap().horizons_source,
            "JPL#220"
        );
        assert!(index.get(ObjectId(a + 2)).is_none());
        assert_eq!(index.queried_utc, "2026-10-20");
        assert_eq!(index.set, TestMassSet::Sample);
        assert_eq!(index.recipe_version, 1);
        assert_eq!(index.horizons_api_version, "1.2");
        assert_eq!(index.entries[0].solution_epoch_jd_tdb, 2_459_215.5);
        assert!(index.fallback.is_none());
    }

    #[test]
    fn an_index_that_breaks_the_rules_of_section_3_4_is_refused() {
        let a = FIRST_TESTMASS_OBJECT_ID;
        let good = obj(a, "");
        let one = |o: String| index_text(&[o], 1);
        let sha = sha_hex(b"x");
        let cases = [
            (index_text(std::slice::from_ref(&good), 2), "effectif"),
            (index_text(&[obj(a + 1, ""), obj(a, "")], 2), "ordre"),
            (index_text(&[obj(5, "")], 1), "id hors plage"),
            (
                one(good.replace("JPL#220", "ORX_merged_DE424")),
                "source non JPL#",
            ),
            (one(good.replace("\"pha\"", "\"\"")), "population vide"),
            (one(good.replace("asteroid", "planet")), "kind"),
            (one(good.replace("[]", "[[2.0,1.0]]")), "fenêtre inversée"),
            (one(good.replace("2026-10-28", "bientôt")), "date"),
            (
                index_json("full", std::slice::from_ref(&good), 1, &[]),
                "set mélangé",
            ),
            (
                index_text(std::slice::from_ref(&good), 1)
                    .replace("\"version\":2", "\"version\":1"),
                "ancienne version",
            ),
            (
                index_text(std::slice::from_ref(&good), 1)
                    .replace("\"recipe_version\":1", "\"recipe_version\":0"),
                "recette 0",
            ),
            (
                index_text(std::slice::from_ref(&good), 1).replace(
                    "\"horizons_api_version\":\"1.2\"",
                    "\"horizons_api_version\":\"\"",
                ),
                "version d'API vide",
            ),
            (
                index_json(
                    "sample",
                    std::slice::from_ref(&good),
                    1,
                    &[(2029, "zz".into())],
                ),
                "empreinte non hexadécimale",
            ),
            (
                index_json(
                    "sample",
                    std::slice::from_ref(&good),
                    1,
                    &[(2029, sha.clone() + "0")],
                ),
                "empreinte trop longue",
            ),
            (
                index_json("sample", std::slice::from_ref(&good), 1, &[(2029, sha)])
                    .replace("\"2029\"", "\"vingt\""),
                "année de files",
            ),
        ];
        for (text, what) in &cases {
            let r = load_index_text(&format!("tm-bad-{}", what.replace([' ', '\''], "")), text);
            assert!(matches!(r, Err(DataError::Schema { .. })), "{what} : {r:?}");
        }
        let unknown = one(good.replace("\"source\":1", "\"source\":9"));
        assert!(matches!(
            load_index_text("tm-bad-src", &unknown),
            Err(DataError::MissingSource { .. })
        ));
    }

    #[test]
    fn files_must_hold_exactly_the_years_1976_to_2076_in_canonical_form() {
        let good = index_text(&[obj(FIRST_TESTMASS_OBJECT_ID, "")], 1);
        assert!(load_index_text("tm-files-ok", &good).is_ok());
        let year = |y: i32| format!("\"{y}\":\"{}\"", "00".repeat(32));
        let cases = [
            (
                "année manquante",
                good.replace(&format!("{},", year(2029)), ""),
            ),
            (
                "dernière manquante",
                good.replace(&format!(",{}", year(2076)), ""),
            ),
            ("+2029", good.replace("\"2029\"", "\"+2029\"")),
            ("02029", good.replace("\"2029\"", "\"02029\"")),
            ("hors plage", good.replace("\"2076\"", "\"2077\"")),
            (
                "1975 en plus",
                good.replace("\"files\":{", &format!("\"files\":{{{},", year(1975))),
            ),
            (
                "vide",
                format!(
                    "{}{}",
                    &good[..good.find("\"files\"").unwrap()],
                    "\"files\":{},"
                )
                .to_string()
                    + &good[good.find("\"objects\"").unwrap()..],
            ),
        ];
        for (what, text) in cases {
            assert_ne!(text, good, "{what} : cas sans effet");
            let r = load_index_text(&format!("tm-files-{}", what.replace([' ', '+'], "")), &text);
            assert!(matches!(r, Err(DataError::Schema { .. })), "{what} : {r:?}");
        }
    }

    /// Racine contenant l'index du jeu `set` (avec les empreintes de `years`) et les `.bin` donnés.
    fn root_of(
        name: &str,
        set: TestMassSet,
        objects: &[String],
        years: &[(i32, Vec<u8>)],
    ) -> (DataRoot, SourceTable) {
        let files: Vec<(i32, String)> = years.iter().map(|(y, b)| (*y, sha_hex(b))).collect();
        let index = index_json(set.as_str(), objects, objects.len(), &files);
        let mut entries: Vec<(String, Vec<u8>)> = vec![
            (SOURCES_PATH.to_owned(), SOURCES2.as_bytes().to_vec()),
            (set.index_path().to_owned(), index.into_bytes()),
        ];
        entries.extend(years.iter().map(|(y, b)| (set.year_path(*y), b.clone())));
        let refs: Vec<(&str, &[u8])> = entries.iter().map(|(p, b)| (p.as_str(), &b[..])).collect();
        let root = root_with_bytes(name, &refs);
        let (sources, _) = load_sources(&root).unwrap();
        (root, sources)
    }

    fn one_year(name: &str, bin: Vec<u8>, objects: &[String]) -> Result<TestMassYear, DataError> {
        let (root, sources) = root_of(name, TestMassSet::Sample, objects, &[(2029, bin)]);
        let index = load_index_of(&root, &sources, TestMassSet::Sample)?;
        load_year(&root, 2029, &index)
    }

    #[test]
    fn a_year_file_loads_its_epochs_for_every_object_of_the_index() {
        let a = FIRST_TESTMASS_OBJECT_ID;
        let bin = encode(
            2029,
            1,
            &[
                (a, 1, vec![state(0, 1.0), state(1, 2.0)]),
                (a + 1, 1, vec![state(0, 3.0)]),
            ],
        );
        let year = one_year("tm-year-ok", bin, &[obj(a, ""), obj(a + 1, "")]).unwrap();
        assert_eq!(year.objects[&ObjectId(a)].len(), 2);
        assert_eq!(
            year.objects[&ObjectId(a)][1].state.velocity_m_per_s,
            [-2.0, 0.5, 0.25]
        );
        assert_eq!(year.objects[&ObjectId(a)][1].t_tdb_s, DAY - 43_200.0);
        assert_eq!(year.digest.path, "data/testmasses/2029.bin");
    }

    #[test]
    fn a_year_file_that_disagrees_with_the_index_is_refused() {
        let a = FIRST_TESTMASS_OBJECT_ID;
        let objects = [obj(a, ""), obj(a + 1, "")];
        let both = |year: i32, recipe: u32, source: u32| {
            encode(
                year,
                recipe,
                &[
                    (a, source, vec![state(0, 1.0)]),
                    (a + 1, source, vec![state(0, 2.0)]),
                ],
            )
        };
        let cases = [
            ("autre année", both(2030, 1, 1), "année"),
            ("autre recette", both(2029, 2, 1), "recette"),
            ("autre source", both(2029, 1, 2), "source"),
            (
                "objet manquant",
                encode(2029, 1, &[(a, 1, vec![state(0, 1.0)])]),
                "chaque fichier annuel",
            ),
            (
                "id inconnu",
                encode(
                    2029,
                    1,
                    &[(a, 1, vec![state(0, 1.0)]), (a + 7, 1, vec![state(0, 1.0)])],
                ),
                "absent de l'index",
            ),
        ];
        for (what, bin, expect) in cases {
            let r = one_year(&format!("tm-year-{}", what.replace(' ', "")), bin, &objects);
            match r {
                Err(DataError::Schema { message, .. }) => {
                    assert!(message.contains(expect), "{what} : {message}");
                }
                other => panic!("{what} : {other:?}"),
            }
        }
    }

    #[test]
    fn a_corrupted_bin_whose_digest_matches_the_index_is_still_refused_by_its_own_checks() {
        let a = FIRST_TESTMASS_OBJECT_ID;
        let mut bin = encode(2029, 1, &[(a, 1, vec![state(0, 1.0)])]);
        bin[0] = b'X';
        let r = one_year("tm-year-magic", bin, &[obj(a, "")]);
        assert!(matches!(r, Err(DataError::Schema { .. })), "{r:?}");
        let mut bin = encode(2029, 1, &[(a, 1, vec![state(0, 1.0)])]);
        let last = bin.len() - 1;
        bin[last] ^= 1;
        let r = one_year("tm-year-content", bin, &[obj(a, "")]);
        assert!(matches!(r, Err(DataError::Schema { .. })), "{r:?}");
    }

    #[test]
    fn a_valid_bin_of_another_generation_is_refused_by_its_digest() {
        let a = FIRST_TESTMASS_OBJECT_ID;
        let good = encode(2029, 1, &[(a, 1, vec![state(0, 1.0)])]);
        let other = encode(2029, 1, &[(a, 1, vec![state(0, 1.5)])]);
        let (root, sources) = root_of(
            "tm-year-digest",
            TestMassSet::Sample,
            &[obj(a, "")],
            &[(2029, good)],
        );
        let path = root.dir().join(TestMassSet::Sample.year_path(2029));
        std::fs::write(path, &other).unwrap();
        let index = load_index_of(&root, &sources, TestMassSet::Sample).unwrap();
        match load_year(&root, 2029, &index) {
            Err(DataError::DigestMismatch {
                path,
                expected,
                actual,
            }) => {
                assert_eq!(path, "data/testmasses/2029.bin");
                assert_eq!(actual, sha_hex(&other));
                assert_ne!(expected, actual);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn an_unlisted_year_is_a_schema_error_and_a_missing_file_an_io_error() {
        let a = FIRST_TESTMASS_OBJECT_ID;
        let bin = encode(2029, 1, &[(a, 1, vec![state(0, 1.0)])]);
        let (root, sources) = root_of(
            "tm-year-absent",
            TestMassSet::Sample,
            &[obj(a, "")],
            &[(2029, bin)],
        );
        let index = load_index_of(&root, &sources, TestMassSet::Sample).unwrap();
        assert!(matches!(
            load_year(&root, 1900, &index),
            Err(DataError::Schema { .. })
        ));
        std::fs::remove_file(root.dir().join(TestMassSet::Sample.year_path(2029))).unwrap();
        assert!(matches!(
            load_year(&root, 2029, &index),
            Err(DataError::Io { .. })
        ));
    }

    #[test]
    fn reseal_makes_a_tampered_but_consistent_file_pass_the_header_digest() {
        // garde du banc d'essai : `reseal` recalcule bien le SHA-256 de l'en-tête (les tests de contenu s'en servent)
        let a = FIRST_TESTMASS_OBJECT_ID;
        let mut bin = encode(2029, 1, &[(a, 1, vec![state(0, 1.0)])]);
        let last = bin.len() - 1;
        bin[last] ^= 1;
        reseal(&mut bin);
        assert!(one_year("tm-reseal", bin, &[obj(a, "")]).is_ok());
    }

    fn full_and_sample_root(name: &str, full: Option<(&str, bool)>) -> (DataRoot, SourceTable) {
        // Échantillon : 1 objet (valeur 1.0) ; jeu complet : 2 objets (valeur 9.0), index d'un `set` donné.
        let a = FIRST_TESTMASS_OBJECT_ID;
        let sample_bin = encode(2029, 1, &[(a, 1, vec![state(0, 1.0)])]);
        let sample_index = index_json("sample", &[obj(a, "")], 1, &[(2029, sha_hex(&sample_bin))]);
        let full_bin = encode(
            2029,
            1,
            &[(a, 1, vec![state(0, 9.0)]), (a + 1, 1, vec![state(0, 9.5)])],
        );
        let mut files: Vec<(String, Vec<u8>)> = vec![
            (SOURCES_PATH.into(), SOURCES2.as_bytes().to_vec()),
            (SAMPLE_INDEX_PATH.into(), sample_index.into_bytes()),
            (TestMassSet::Sample.year_path(2029), sample_bin),
        ];
        if let Some((set, valid)) = full {
            let text = index_json(
                set,
                &[obj(a, ""), obj(a + 1, "")],
                2,
                &[(2029, sha_hex(&full_bin))],
            );
            let text = if valid {
                text
            } else {
                text.replace("pandora-testmasses-index", "autre")
            };
            files.push((FULL_INDEX_PATH.into(), text.into_bytes()));
            files.push((TestMassSet::Full.year_path(2029), full_bin));
        }
        let refs: Vec<(&str, &[u8])> = files.iter().map(|(p, b)| (p.as_str(), &b[..])).collect();
        let root = root_with_bytes(name, &refs);
        let (sources, _) = load_sources(&root).unwrap();
        (root, sources)
    }

    #[test]
    fn without_a_full_set_the_sample_is_loaded_with_a_warning() {
        let (root, sources) = full_and_sample_root("tm-fb-none", None);
        let index = load_index(&root, &sources).unwrap();
        assert_eq!(index.set, TestMassSet::Sample);
        let fallback = index.fallback.clone().expect("avertissement");
        assert_eq!(fallback.missing_path, "data/testmasses/full/index.json");
        assert_eq!(fallback.message_key(), "data-testmasses-sample-fallback");
        assert_eq!(fallback.message_args()[0].0, "path");
        let year = load_year(&root, 2029, &index).unwrap();
        assert_eq!(year.objects.len(), 1);
    }

    #[test]
    fn a_full_directory_without_its_index_still_falls_back() {
        let (root, sources) = full_and_sample_root("tm-fb-empty-dir", None);
        std::fs::create_dir_all(root.dir().join("data/testmasses/full")).unwrap();
        std::fs::write(root.dir().join("data/testmasses/full/2029.bin"), b"partiel").unwrap();
        let index = load_index(&root, &sources).unwrap();
        assert_eq!(index.set, TestMassSet::Sample);
        assert!(index.fallback.is_some());
    }

    #[test]
    fn a_present_full_set_is_preferred_and_the_sample_is_not_mixed_in() {
        let (root, sources) = full_and_sample_root("tm-fb-full", Some(("full", true)));
        let index = load_index(&root, &sources).unwrap();
        assert_eq!(
            (index.set, index.fallback.is_none()),
            (TestMassSet::Full, true)
        );
        assert_eq!(index.entries.len(), 2);
        let year = load_year(&root, 2029, &index).unwrap();
        assert_eq!(year.digest.path, "data/testmasses/full/2029.bin");
        assert_eq!(year.objects.len(), 2);
    }

    #[test]
    fn explicit_sample_loading_ignores_a_full_set_even_if_present_and_even_if_invalid() {
        let (root, sources) = full_and_sample_root("tm-fb-explicit", Some(("full", false)));
        let index = load_index_of(&root, &sources, TestMassSet::Sample).unwrap();
        assert_eq!((index.set, index.entries.len()), (TestMassSet::Sample, 1));
        assert!(index.fallback.is_none());
    }

    #[test]
    fn a_present_but_invalid_full_set_is_an_error_never_a_fallback() {
        for (name, full) in [
            ("tm-fb-bad-schema", ("full", false)),
            ("tm-fb-bad-set", ("sample", true)),
        ] {
            let (root, sources) = full_and_sample_root(name, Some(full));
            let r = load_index(&root, &sources);
            assert!(matches!(r, Err(DataError::Schema { .. })), "{name} : {r:?}");
        }
        // jeu complet dont un `.bin` est altéré : l'index se charge, l'année échoue par empreinte, sans repli
        let (root, sources) = full_and_sample_root("tm-fb-bad-digest", Some(("full", true)));
        std::fs::write(
            root.dir().join(TestMassSet::Full.year_path(2029)),
            b"altere",
        )
        .unwrap();
        let index = load_index(&root, &sources).unwrap();
        assert_eq!(index.set, TestMassSet::Full);
        assert!(matches!(
            load_year(&root, 2029, &index),
            Err(DataError::DigestMismatch { .. })
        ));
    }

    fn entry(windows: Vec<(f64, f64)>) -> TestMassEntry {
        let text = index_text(&[obj(FIRST_TESTMASS_OBJECT_ID, "")], 1);
        let mut e = load_index_text("tm-entry", &text)
            .unwrap()
            .entries
            .remove(0);
        e.windows = windows;
        e
    }

    fn epoch(t: f64) -> StoredEpoch {
        StoredEpoch {
            t_tdb_s: t,
            state: StateVector {
                position_m: [t, 0.0, 0.0],
                velocity_m_per_s: [0.0; 3],
            },
        }
    }

    #[test]
    fn without_windows_the_nearest_stored_epoch_is_chosen_and_ties_go_to_the_earlier() {
        let epochs: Vec<_> = [0.0, 100.0 * DAY, 200.0 * DAY].map(epoch).to_vec();
        let e = entry(vec![]);
        let pick = |t: f64| start_epoch(&e, &epochs, t).unwrap().epoch.t_tdb_s / DAY;
        assert_eq!(pick(30.0 * DAY), 0.0);
        assert_eq!(pick(70.0 * DAY), 100.0);
        assert_eq!(pick(50.0 * DAY), 0.0);
        assert_eq!(pick(100.0 * DAY), 100.0);
        assert!(
            start_epoch(&e, &epochs, 100.0 * DAY)
                .unwrap()
                .is_exact(100.0 * DAY)
        );
        assert!(
            !start_epoch(&e, &epochs, 101.0 * DAY)
                .unwrap()
                .is_exact(101.0 * DAY)
        );
        assert!(start_epoch(&e, &[], 0.0).is_none());
    }

    #[test]
    fn windows_pick_the_edge_on_the_same_side_and_days_inside_are_exact() {
        let mut epochs = vec![epoch(-183.0 * DAY), epoch(182.0 * DAY), epoch(0.0)];
        epochs.extend((100..=105).map(|d| epoch(f64::from(d) * DAY)));
        epochs.sort_by(|a, b| a.t_tdb_s.total_cmp(&b.t_tdb_s));
        let e = entry(vec![(100.0 * DAY, 105.0 * DAY)]);
        let day = |t: f64| start_epoch(&e, &epochs, t * DAY).unwrap();
        // T0 jour 60 : avant la fenêtre ; E_Y (182) est de l'autre côté, interdit ; le plus proche valide est 100 (bord).
        assert_eq!(day(60.0).epoch.t_tdb_s, 100.0 * DAY);
        assert!(day(60.0).in_window);
        // T0 jour 140 : après la fenêtre ; 105 (bord) est plus proche (35 j) que 182 (42 j) et du même côté.
        assert_eq!(day(140.0).epoch.t_tdb_s, 105.0 * DAY);
        // T0 jour 170 : 182 est à 12 j, même côté que T0 (après la fenêtre).
        assert_eq!(day(170.0).epoch.t_tdb_s, 182.0 * DAY);
        assert!(!day(170.0).in_window);
        // T0 un jour de la fenêtre : état Horizons de ce jour, sans propagation.
        let inside_day = day(102.0);
        assert!(inside_day.is_exact(102.0 * DAY) && inside_day.in_window);
        // T0 dans la fenêtre entre deux jours : départ d'un jour de la fenêtre (jamais de l'extérieur).
        assert!(day(102.5).in_window);
        // T0 jour -100 : l'époque stockée la plus proche et du même côté de la fenêtre est celle du jour -183.
        assert_eq!(day(-100.0).epoch.t_tdb_s, -183.0 * DAY);
    }

    #[test]
    fn windows_without_a_valid_start_give_none() {
        // Seule époque : de l'autre côté de la fenêtre.
        let e = entry(vec![(100.0 * DAY, 105.0 * DAY)]);
        let epochs = vec![epoch(182.0 * DAY)];
        assert!(start_epoch(&e, &epochs, 0.0).is_none());
    }
}
