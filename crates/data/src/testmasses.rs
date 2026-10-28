//! Chargement des masses-tests `data/testmasses/` (format fixé par A1 / P2), lot P2. Politique d'époques :
//! `docs/physics/masses-tests-donnees.md` § 3 (décision owner D43, option B, ≈ 86 Mo).
//!
//! Deux sortes de fichiers, générés par `tools/data/cli.py testmasses` :
//!
//! - `data/testmasses/index.json` : `{ format, version, list, extraction, epochs, objects }`. `list` fige la liste
//!   (`queried_utc`, `sbq_signature_version`, `source`, `total` = nombre d'objets). `objects` : un objet par masse-test
//!   avec `id`, `designation`, `name`, `population`, `kind` (`asteroid` ou `comet`), `h_mag`, `horizons_command`,
//!   `horizons_source` (« JPL#… » exigé), `extracted_utc`, `source` (`SourceId`), `nongravitational`
//!   (A1, A2, A3 ou AMRAT non nuls dans SBDB : mention EF-44), `windows` (fenêtres de rencontre `[début, fin]` en s TDB,
//!   états journaliers) et `gm_m3_per_s2` (`{ value, source, origin }` ou `null` : jamais estimé ici, point ouvert O-3).
//! - `data/testmasses/<année>.json` : `{ format, version, year, objects: [{ id, epochs: [[t_tdb_s, x, y, z, vx, vy,
//!   vz], ...] }] }`, états Horizons (m, m/s, ICRF barycentrique, TDB), époques strictement croissantes. Le fichier de
//!   l'année Y contient tout ce qu'un T0 de Y peut demander (époque de l'année, fenêtres, époques de bord).
//!
//! Aucune propagation ici : `start_epoch` choisit l'époque de départ, la propagation à T0 est celle du lot P3.

use std::collections::BTreeMap;

use pandora_model::{
    FileDigest, ObjectId, Provenance, Quantity, SourceId, SourceTable, StateVector, Unit,
};
use serde::Deserialize;

use crate::error::DataError;
use crate::initial::FIRST_RUNTIME_OBJECT_ID;
use crate::root::{DataRoot, parse_json};

pub const INDEX_PATH: &str = "data/testmasses/index.json";
/// Les ids des masses-tests commencent ici (les corps massifs occupent 0 à 13) et restent sous
/// `FIRST_RUNTIME_OBJECT_ID`.
pub const FIRST_TESTMASS_OBJECT_ID: u64 = 1 << 20;
const INDEX_FORMAT: &str = "pandora-testmasses-index";
const YEAR_FORMAT: &str = "pandora-testmasses-year";
const VERSION: u32 = 1;

/// Chemin relatif du fichier d'une année.
pub fn year_path(year: i32) -> String {
    format!("data/testmasses/{year}.json")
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
    /// Fenêtres de rencontre `(début, fin)` en s TDB, bornes incluses.
    pub windows: Vec<(f64, f64)>,
    /// GM publié par SBDB, sinon `None` (la masse estimée relève de l'impact, O-3).
    pub gm_m3_per_s2: Option<Quantity>,
}

#[derive(Debug, Clone)]
pub struct TestMassIndex {
    pub queried_utc: String,
    pub sbq_signature_version: String,
    pub entries: Vec<TestMassEntry>,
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
    windows: Vec<[f64; 2]>,
    gm_m3_per_s2: Option<RawGm>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawIndex {
    format: String,
    version: u32,
    list: RawList,
    extraction: RawExtraction,
    epochs: RawEpochs,
    objects: Vec<RawEntry>,
}

fn entry_from(raw: RawEntry, sources: &SourceTable) -> Result<TestMassEntry, DataError> {
    let bad = |m: &str| DataError::schema(INDEX_PATH, format!("objet {} : {m}", raw.designation));
    let missing = || DataError::MissingSource {
        path: INDEX_PATH.to_owned(),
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
        windows,
        gm_m3_per_s2,
    })
}

/// Liste figée des masses-tests : format, effectif annoncé, ids strictement croissants, source « JPL#… » par objet,
/// date de requête de la liste et d'extraction des états.
pub fn load_index(root: &DataRoot, sources: &SourceTable) -> Result<TestMassIndex, DataError> {
    let (bytes, digest) = root.read(INDEX_PATH)?;
    let raw: RawIndex = parse_json(INDEX_PATH, &bytes)?;
    let schema = |m: &str| DataError::schema(INDEX_PATH, m);
    if raw.format != INDEX_FORMAT || raw.version != VERSION {
        return Err(schema("format ou version inattendus"));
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
                path: INDEX_PATH.to_owned(),
            });
        }
    }
    let entries = raw
        .objects
        .into_iter()
        .map(|e| entry_from(e, sources))
        .collect::<Result<Vec<_>, _>>()?;
    if entries.windows(2).any(|w| w[0].id >= w[1].id) {
        return Err(schema("ids non strictement croissants"));
    }
    Ok(TestMassIndex {
        queried_utc: raw.list.queried_utc,
        sbq_signature_version: raw.list.sbq_signature_version,
        entries,
        digest,
    })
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawYearObject {
    id: u64,
    epochs: Vec<[f64; 7]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawYear {
    format: String,
    version: u32,
    year: i32,
    objects: Vec<RawYearObject>,
}

/// Charge à la demande le fichier d'une année ; chaque id doit être dans l'index.
pub fn load_year(
    root: &DataRoot,
    year: i32,
    index: &TestMassIndex,
) -> Result<TestMassYear, DataError> {
    let path = year_path(year);
    let (bytes, digest) = root.read(&path)?;
    let raw: RawYear = parse_json(&path, &bytes)?;
    if raw.format != YEAR_FORMAT || raw.version != VERSION || raw.year != year {
        return Err(DataError::schema(
            &path,
            "format, version ou année inattendus",
        ));
    }
    let mut objects = BTreeMap::new();
    for o in raw.objects {
        let id = ObjectId(o.id);
        if index.get(id).is_none() {
            return Err(DataError::schema(
                &path,
                format!("id {} absent de l'index", o.id),
            ));
        }
        let finite = o.epochs.iter().flatten().all(|v| v.is_finite());
        let ascending = o.epochs.windows(2).all(|w| w[0][0] < w[1][0]);
        if o.epochs.is_empty() || !finite || !ascending {
            return Err(DataError::schema(
                &path,
                format!("id {} : époques vides, non finies ou non croissantes", o.id),
            ));
        }
        let epochs = o
            .epochs
            .iter()
            .map(|e| StoredEpoch {
                t_tdb_s: e[0],
                state: StateVector {
                    position_m: [e[1], e[2], e[3]],
                    velocity_m_per_s: [e[4], e[5], e[6]],
                },
            })
            .collect();
        if objects.insert(id, epochs).is_some() {
            return Err(DataError::schema(&path, format!("id {} en double", o.id)));
        }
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
    use super::*;
    use crate::root::test_support::root_with;
    use crate::sources::{SOURCES_PATH, load_sources};

    const DAY: f64 = 86_400.0;

    fn obj(id: u64, extra: &str) -> String {
        format!(
            r#"{{"id":{id},"designation":"{id}","name":"n","population":"pha","kind":"asteroid","h_mag":19.7,
            "horizons_command":"{id};","horizons_source":"JPL#220","extracted_utc":"2026-10-28","source":1,
            "nongravitational":false,"windows":[],"gm_m3_per_s2":null{extra}}}"#
        )
    }

    fn index_text(objects: &[String], total: usize) -> String {
        format!(
            r#"{{"format":"pandora-testmasses-index","version":1,
            "list":{{"queried_utc":"2026-10-20","sbq_signature_version":"1.0","source":2,"total":{total}}},
            "extraction":{{"extracted_utc":"2026-10-28","source":1}},
            "epochs":{{"asteroid_rule":"2 juillet","comet_origin_tdb_s":-7.0e8,"comet_step_s":2764800.0}},
            "objects":[{}]}}"#,
            objects.join(",")
        )
    }

    const SOURCES2: &str = r#"[{"id":1,"key":"k","citation":"c","url":"u","retrieved_utc":"2026-10-20","licence":"l"},
        {"id":2,"key":"k2","citation":"c","url":"u","retrieved_utc":"2026-10-20","licence":"l"}]"#;

    fn load_index_text(name: &str, text: &str) -> Result<TestMassIndex, DataError> {
        let root = root_with(name, &[(SOURCES_PATH, SOURCES2), (INDEX_PATH, text)]);
        let (sources, _) = load_sources(&root).unwrap();
        load_index(&root, &sources)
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
    }

    #[test]
    fn an_index_that_breaks_the_rules_of_section_3_4_is_refused() {
        let a = FIRST_TESTMASS_OBJECT_ID;
        let good = obj(a, "");
        let cases = [
            (index_text(std::slice::from_ref(&good), 2), "effectif"),
            (index_text(&[obj(a + 1, ""), obj(a, "")], 2), "ordre"),
            (index_text(&[obj(5, "")], 1), "id hors plage"),
            (
                index_text(&[good.replace("JPL#220", "ORX_merged_DE424")], 1),
                "source non JPL#",
            ),
            (
                index_text(&[good.replace("\"pha\"", "\"\"")], 1),
                "population vide",
            ),
            (index_text(&[good.replace("asteroid", "planet")], 1), "kind"),
            (
                index_text(&[good.replace("[]", "[[2.0,1.0]]")], 1),
                "fenêtre inversée",
            ),
            (
                index_text(&[good.replace("2026-10-28", "bientôt")], 1),
                "date",
            ),
        ];
        for (text, what) in &cases {
            let r = load_index_text(&format!("tm-bad-{}", what.replace(' ', "")), text);
            assert!(matches!(r, Err(DataError::Schema { .. })), "{what} : {r:?}");
        }
        let unknown = index_text(&[good.replace("\"source\":1", "\"source\":9")], 1);
        assert!(matches!(
            load_index_text("tm-bad-src", &unknown),
            Err(DataError::MissingSource { .. })
        ));
    }

    #[test]
    fn a_year_file_loads_its_epochs_and_refuses_unknown_ids_and_disorder() {
        let a = FIRST_TESTMASS_OBJECT_ID;
        let index_json = index_text(&[obj(a, "")], 1);
        let year = |objects: &str| {
            format!(
                r#"{{"format":"pandora-testmasses-year","version":1,"year":2029,"objects":[{objects}]}}"#
            )
        };
        let ep = "[1.0,2.0,3.0,4.0,5.0,6.0,7.0]";
        let load = |name: &str, objects: String| {
            let path = year_path(2029);
            let text = year(&objects);
            let root = root_with(
                name,
                &[
                    (SOURCES_PATH, SOURCES2),
                    (INDEX_PATH, &index_json),
                    (&path, &text),
                ],
            );
            let (sources, _) = load_sources(&root).unwrap();
            let index = load_index(&root, &sources).unwrap();
            load_year(&root, 2029, &index)
        };
        let ok = load(
            "tm-year-ok",
            format!(r#"{{"id":{a},"epochs":[{ep},[2.0,2.0,3.0,4.0,5.0,6.0,7.0]]}}"#),
        )
        .unwrap();
        assert_eq!(ok.objects[&ObjectId(a)].len(), 2);
        assert_eq!(
            ok.objects[&ObjectId(a)][1].state.velocity_m_per_s,
            [5.0, 6.0, 7.0]
        );
        for (i, objects) in [
            format!(r#"{{"id":{},"epochs":[{ep}]}}"#, a + 7),
            format!(r#"{{"id":{a},"epochs":[{ep},{ep}]}}"#),
            format!(r#"{{"id":{a},"epochs":[]}}"#),
            format!(r#"{{"id":{a},"epochs":[{ep}]}},{{"id":{a},"epochs":[{ep}]}}"#),
        ]
        .into_iter()
        .enumerate()
        {
            let r = load(&format!("tm-year-bad{i}"), objects);
            assert!(
                matches!(r, Err(DataError::Schema { .. })),
                "cas {i} : {r:?}"
            );
        }
    }

    #[test]
    fn a_year_file_must_hold_every_object_of_the_index() {
        let a = FIRST_TESTMASS_OBJECT_ID;
        let index_json = index_text(&[obj(a, ""), obj(a + 1, "")], 2);
        let path = year_path(2029);
        let text = format!(
            r#"{{"format":"pandora-testmasses-year","version":1,"year":2029,"objects":[
            {{"id":{a},"epochs":[[1.0,2.0,3.0,4.0,5.0,6.0,7.0]]}}]}}"#
        );
        let root = root_with(
            "tm-year-missing",
            &[
                (SOURCES_PATH, SOURCES2),
                (INDEX_PATH, &index_json),
                (&path, &text),
            ],
        );
        let (sources, _) = load_sources(&root).unwrap();
        let index = load_index(&root, &sources).unwrap();
        assert!(matches!(
            load_year(&root, 2029, &index),
            Err(DataError::Schema { .. })
        ));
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

    fn entry(windows: Vec<(f64, f64)>) -> TestMassEntry {
        let text = index_text(&[obj(FIRST_TESTMASS_OBJECT_ID, "")], 1);
        let mut e = load_index_text("tm-entry", &text)
            .unwrap()
            .entries
            .remove(0);
        e.windows = windows;
        e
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
