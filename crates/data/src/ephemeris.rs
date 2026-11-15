//! Grille journalière Horizons `data/ephemeris/<année>.json` (ADR-0004, ADR-0018), lot P2.
//!
//! Format (généré par `tools/data/cli.py ephemeris`) : `{ format, version, year, frame, centre, time_scale, units,
//! request, first_epoch_tdb_s, step_s, count, bodies }`. `bodies` suit l'ordre de `bodies.json` ; chaque entrée porte
//! `horizons_id`, `name`, `target`, `horizons_source` (source déclarée par Horizons : « DE441 », « JPL#48 »…), `source`
//! (`SourceId` de la table), `extracted_utc` et `states` (`count` lignes `[x, y, z, vx, vy, vz]` en m et m/s, repère
//! ICRF barycentrique, TDB). Un fichier par année civile, chargé à la demande (EF-01).

use pandora_model::{FileDigest, SourceId, SourceTable, StateVector};
use serde::Deserialize;

use crate::calendar;
use crate::error::DataError;
use crate::root::{DataRoot, parse_json};

const FORMAT: &str = "pandora-ephemeris";
const VERSION: u32 = 1;
const STEP_S: f64 = 86_400.0;

/// Chemin relatif (séparateur `/`) du fichier d'une année.
pub fn year_path(year: i32) -> String {
    format!("data/ephemeris/{year}.json")
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBody {
    horizons_id: String,
    name: String,
    target: String,
    horizons_source: String,
    source: u32,
    extracted_utc: String,
    states: Vec<[f64; 6]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawYear {
    format: String,
    version: u32,
    year: i32,
    frame: String,
    centre: String,
    time_scale: String,
    units: String,
    request: serde_json::Value,
    first_epoch_tdb_s: f64,
    step_s: f64,
    count: usize,
    bodies: Vec<RawBody>,
}

/// Les états journaliers d'un corps pour une année.
#[derive(Debug, Clone, PartialEq)]
pub struct EphemerisBody {
    pub horizons_id: String,
    pub name: String,
    /// Source déclarée par Horizons pour ce corps (« DE441 », « JPL#48 »).
    pub horizons_source: String,
    /// Source de la table `data/sources.json` (ENF-12).
    pub source: SourceId,
    /// Date d'extraction (`AAAA-MM-JJ`, UTC).
    pub extracted_utc: String,
    pub states: Vec<StateVector>,
}

/// Une année chargée : `count` nœuds à 00:00 TDB, de `first_epoch_tdb_s` par pas de 86 400 s.
#[derive(Debug, Clone, PartialEq)]
pub struct EphemerisYear {
    pub year: i32,
    pub first_epoch_tdb_s: f64,
    pub count: usize,
    pub bodies: Vec<EphemerisBody>,
    pub digest: FileDigest,
}

impl EphemerisYear {
    /// Nœud contenant exactement `epoch_tdb_s`, s'il existe dans l'année.
    pub fn node_of(&self, epoch_tdb_s: f64) -> Option<usize> {
        let k = (epoch_tdb_s - self.first_epoch_tdb_s) / STEP_S;
        (k >= 0.0 && k.fract() == 0.0 && (k as usize) < self.count).then_some(k as usize)
    }
}

/// Charge et valide le fichier de `year` : format, année, grille attendue du calendrier, lignes finies, source de la
/// table, date d'extraction. Hors plage ou fichier absent : `Io` (le fichier n'existe pas).
pub fn load_year(
    root: &DataRoot,
    year: i32,
    sources: &SourceTable,
) -> Result<EphemerisYear, DataError> {
    let path = year_path(year);
    let (bytes, digest) = root.read(&path)?;
    let raw: RawYear = parse_json(&path, &bytes)?;
    let bad = |message: String| Err(DataError::schema(&path, message));
    let header_ok = raw.format == FORMAT
        && raw.version == VERSION
        && raw.frame == "ICRF"
        && raw.time_scale == "TDB"
        && !raw.centre.is_empty()
        && !raw.units.is_empty()
        && raw.request.is_object();
    if !header_ok || raw.year != year {
        return bad(format!(
            "en-tête invalide (format, version, repère, échelle de temps ou année {})",
            raw.year
        ));
    }
    if raw.step_s != STEP_S
        || raw.count != calendar::days_in_year(year)
        || raw.first_epoch_tdb_s != calendar::jan_1_tdb_s(year)
    {
        return bad(format!(
            "grille inattendue : pas {} s, {} nœuds depuis {} s (attendu {} nœuds depuis {} s)",
            raw.step_s,
            raw.count,
            raw.first_epoch_tdb_s,
            calendar::days_in_year(year),
            calendar::jan_1_tdb_s(year)
        ));
    }
    let mut bodies = Vec::with_capacity(raw.bodies.len());
    for b in raw.bodies {
        if b.states.len() != raw.count || b.states.iter().flatten().any(|v| !v.is_finite()) {
            return bad(format!(
                "corps {} : {} lignes ou valeur non finie",
                b.horizons_id,
                b.states.len()
            ));
        }
        if b.horizons_source.trim().is_empty() || b.name.is_empty() || b.target.is_empty() {
            return Err(DataError::MissingSource { path: path.clone() });
        }
        if !crate::sources::is_iso_date(&b.extracted_utc) {
            return bad(format!(
                "corps {} : date d'extraction « {} » invalide",
                b.horizons_id, b.extracted_utc
            ));
        }
        let source = SourceId(b.source);
        if sources.get(source).is_none() {
            return Err(DataError::MissingSource { path: path.clone() });
        }
        bodies.push(EphemerisBody {
            horizons_id: b.horizons_id,
            name: b.name,
            horizons_source: b.horizons_source,
            source,
            extracted_utc: b.extracted_utc,
            states: b
                .states
                .iter()
                .map(|s| StateVector {
                    position_m: [s[0], s[1], s[2]],
                    velocity_m_per_s: [s[3], s[4], s[5]],
                })
                .collect(),
        });
    }
    Ok(EphemerisYear {
        year,
        first_epoch_tdb_s: raw.first_epoch_tdb_s,
        count: raw.count,
        bodies,
        digest,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::root::test_support::root_with;
    use crate::sources::{SOURCES_PATH, load_sources};

    const SOURCES: &str = r#"[{"id":1,"key":"k","citation":"c","url":"u","retrieved_utc":"2026-10-20","licence":"l"}]"#;

    fn year_file(
        year: i32,
        count: usize,
        first: f64,
        source: u32,
        hsource: &str,
        states: usize,
    ) -> String {
        let row = "[1.0,2.0,3.0,4.0,5.0,6.0]";
        let rows = vec![row; states].join(",");
        format!(
            r#"{{"format":"pandora-ephemeris","version":1,"year":{year},"frame":"ICRF","centre":"c","time_scale":"TDB",
            "units":"u","request":{{}},"first_epoch_tdb_s":{first:?},"step_s":86400.0,"count":{count},
            "bodies":[{{"horizons_id":"10","name":"Sun","target":"t","horizons_source":"{hsource}","source":{source},
            "extracted_utc":"2026-10-27","states":[{rows}]}}]}}"#
        )
    }

    fn load(name: &str, text: &str, year: i32) -> Result<EphemerisYear, DataError> {
        let path = year_path(year);
        let root = root_with(name, &[(SOURCES_PATH, SOURCES), (&path, text)]);
        let (sources, _) = load_sources(&root).unwrap();
        load_year(&root, year, &sources)
    }

    #[test]
    fn a_valid_leap_year_loads_and_finds_its_nodes() {
        let first = calendar::jan_1_tdb_s(2024);
        let y = load(
            "eph-ok",
            &year_file(2024, 366, first, 1, "DE441", 366),
            2024,
        )
        .unwrap();
        assert_eq!(y.count, 366);
        assert_eq!(y.node_of(first + 365.0 * 86_400.0), Some(365));
        assert_eq!(y.node_of(first + 366.0 * 86_400.0), None);
        assert_eq!(y.node_of(first + 10.0), None);
        assert_eq!(y.bodies[0].states[0].velocity_m_per_s, [4.0, 5.0, 6.0]);
        assert_eq!(y.bodies[0].horizons_source, "DE441");
    }

    #[test]
    fn grid_errors_are_schema_errors() {
        let first = calendar::jan_1_tdb_s(2025);
        let cases = [
            year_file(2025, 366, first, 1, "DE441", 366),
            year_file(2025, 365, first + 86_400.0, 1, "DE441", 365),
            year_file(2025, 365, first, 1, "DE441", 364),
            year_file(2025, 365, first, 1, "DE441", 365).replace("[1.0,2.0", "[1e999,2.0"),
            year_file(2025, 365, first, 1, "DE441", 365).replace("2026-10-27", "hier"),
            year_file(2025, 365, first, 1, "DE441", 365).replace("\"year\":2025", "\"year\":2024"),
        ];
        for (i, text) in cases.iter().enumerate() {
            let r = load(&format!("eph-bad{i}"), text, 2025);
            assert!(
                matches!(r, Err(DataError::Schema { .. })),
                "cas {i} : {r:?}"
            );
        }
    }

    #[test]
    fn a_missing_horizons_source_or_unknown_source_id_is_missing_source() {
        let first = calendar::jan_1_tdb_s(2025);
        for (i, text) in [
            year_file(2025, 365, first, 1, " ", 365),
            year_file(2025, 365, first, 5, "DE441", 365),
        ]
        .iter()
        .enumerate()
        {
            let r = load(&format!("eph-src{i}"), text, 2025);
            assert!(
                matches!(r, Err(DataError::MissingSource { .. })),
                "cas {i} : {r:?}"
            );
        }
    }

    #[test]
    fn a_missing_year_file_is_an_io_error() {
        let root = root_with("eph-none", &[(SOURCES_PATH, SOURCES)]);
        let (sources, _) = load_sources(&root).unwrap();
        assert!(matches!(
            load_year(&root, 1999, &sources),
            Err(DataError::Io { .. })
        ));
    }
}
