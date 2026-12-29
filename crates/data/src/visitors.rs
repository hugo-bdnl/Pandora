//! Visiteurs interstellaires réels (lot A5a d'E2.2a, EF-38) : `data/visitors/visitors.json`, produit par
//! `tools/data/cli.py visitors`. Autorité : `docs/physics/evenements-astres.md` § 3.1.
//!
//! Fichier séparé des masses-tests : l'empreinte du jeu d'astéroïdes, vérifiée à l'import d'une partie, ne change pas.
//! Pour chacun : un état Horizons au 1er janvier 00:00 TDB de chaque année de 1976 à 2076, la solution d'orbite et le
//! passage. Masse inconnue : ce sont des masses-tests.

use std::sync::Arc;

use pandora_model::{FileDigest, ObjectId, SourceId, SourceTable, StateVector};
use serde::Deserialize;

use crate::calendar;
use crate::error::DataError;
use crate::root::{DataRoot, parse_json};

pub const VISITORS_PATH: &str = "data/visitors/visitors.json";
/// Au-dessus des masses-tests (`1 << 20` et suivants), sous `FIRST_RUNTIME_OBJECT_ID`.
pub const FIRST_VISITOR_OBJECT_ID: u64 = 1 << 30;
pub const VISITOR_COUNT: usize = 3;
const FIRST_YEAR: i32 = 1976;
const LAST_YEAR: i32 = 2076;
const FORMAT: &str = "pandora-visitors";
const DAY_S: f64 = 86_400.0;
const JULIAN_YEAR_S: f64 = 365.25 * DAY_S;
const J2000_JD: f64 = 2_451_545.0;
/// § 3.1 : au-delà de cette durée du passage, la position est « estimée », avec son incertitude.
pub const UNCERTAINTY_AFTER_S: f64 = 10.0 * JULIAN_YEAR_S;

/// Solution d'orbite, unités du JPL dans les noms.
#[derive(Debug, Clone, PartialEq)]
pub struct VisitorSolution {
    pub number: u32,
    pub date_tdb_s: f64,
    /// Arc observé : hors de lui, « trajectoire recalculée, non observée ».
    pub first_observation_tdb_s: f64,
    pub last_observation_tdb_s: f64,
    pub a1_au_per_d2: f64,
    pub a2_au_per_d2: f64,
    pub a3_au_per_d2: f64,
    pub sigma_a1_au_per_d2: f64,
    pub sigma_a2_au_per_d2: f64,
    pub sigma_a3_au_per_d2: f64,
    pub dt_d: f64,
    pub aln: f64,
    pub nm: f64,
    pub nn: f64,
    pub nk: f64,
    pub r0_au: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Visitor {
    pub id: ObjectId,
    pub key: String,
    pub name: String,
    pub horizons_command: String,
    pub states_source: SourceId,
    pub solution_source: SourceId,
    pub extracted_utc: String,
    pub solution: VisitorSolution,
    pub passage_tdb_s: f64,
    pub passage_distance_m: f64,
    /// Taux affiché `s` du § 3.1, m par année julienne écoulée depuis le passage.
    pub uncertainty_rate_m_per_year: f64,
    /// Un état ICRF barycentrique par 1er janvier, de 1976 à 2076.
    pub states: Vec<StateVector>,
}

impl Visitor {
    /// Instant et état stockés les plus proches de `t_tdb_s` (propagation la plus courte).
    pub fn nearest_state(&self, t_tdb_s: f64) -> (f64, StateVector) {
        let mut best = (calendar::jan_1_tdb_s(FIRST_YEAR), self.states[0]);
        for (year, state) in (FIRST_YEAR..).zip(&self.states) {
            let epoch = calendar::jan_1_tdb_s(year);
            if (epoch - t_tdb_s).abs() < (best.0 - t_tdb_s).abs() {
                best = (epoch, *state);
            }
        }
        best
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VisitorSet {
    /// Par identifiant croissant : 1I, 2I, 3I.
    pub visitors: Vec<Visitor>,
    pub digest: FileDigest,
}

impl VisitorSet {
    pub fn get(&self, id: ObjectId) -> Option<&Visitor> {
        self.visitors.iter().find(|v| v.id == id)
    }
}

/// `δ = s × |t - t_passage|`, arrondi vers le haut à un chiffre significatif, en m ; `None` à dix ans du passage ou
/// moins (§ 3.1, TX-64).
pub fn position_uncertainty_m(
    t_tdb_s: f64,
    passage_tdb_s: f64,
    rate_m_per_year: f64,
) -> Option<f64> {
    let elapsed = (t_tdb_s - passage_tdb_s).abs();
    let value = rate_m_per_year * (elapsed / JULIAN_YEAR_S);
    if !(elapsed > UNCERTAINTY_AFTER_S && rate_m_per_year > 0.0 && value.is_finite()) {
        return None;
    }
    let mut unit = 1.0;
    while value >= 10.0 * unit {
        unit *= 10.0;
    }
    Some((value / unit).ceil() * unit)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFile {
    format: String,
    version: u32,
    frame: String,
    centre: String,
    time_scale: String,
    first_year: i32,
    visitors: Vec<RawVisitor>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawVisitor {
    key: String,
    name: String,
    horizons_command: String,
    states_source: u32,
    solution_source: u32,
    extracted_utc: String,
    solution: RawSolution,
    passage: RawPassage,
    uncertainty_rate_km_per_year: f64,
    states: Vec<[f64; 6]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSolution {
    number: u32,
    date_utc: String,
    first_observation: String,
    last_observation: String,
    a1_au_per_d2: f64,
    a2_au_per_d2: f64,
    a3_au_per_d2: f64,
    sigma_a1_au_per_d2: f64,
    sigma_a2_au_per_d2: f64,
    sigma_a3_au_per_d2: f64,
    dt_d: f64,
    aln: f64,
    nm: f64,
    nn: f64,
    nk: f64,
    r0_au: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPassage {
    jd_tdb: f64,
    distance_m: f64,
}

/// `AAAA-MM-JJ` (le reste, une heure, est ignoré) à 00:00, s TDB : précision d'affichage.
fn date_tdb_s(text: &str) -> Option<f64> {
    let mut parts = text.get(..10)?.split('-');
    let year: i32 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let days = calendar::days_from_civil(year, month, day) - calendar::days_from_civil(year, 1, 1);
    Some(calendar::jan_1_tdb_s(year) + days as f64 * DAY_S)
}

/// Taux le plus grand lu du fichier (km/an) : 5 000 fois celui de 1I.
const MAX_RATE_KM_PER_YEAR: f64 = 1.0e9;

fn visitor_from(index: usize, raw: RawVisitor, sources: &SourceTable) -> Result<Visitor, String> {
    let s = raw.solution;
    let values = [
        s.a1_au_per_d2,
        s.a2_au_per_d2,
        s.a3_au_per_d2,
        s.sigma_a1_au_per_d2,
        s.sigma_a2_au_per_d2,
        s.sigma_a3_au_per_d2,
        s.dt_d,
        s.aln,
        s.nm,
        s.nn,
        s.nk,
        s.r0_au,
        raw.passage.jd_tdb,
        raw.passage.distance_m,
        raw.uncertainty_rate_km_per_year,
    ];
    if !values.iter().all(|v| v.is_finite()) || s.r0_au.is_nan() || s.r0_au <= 0.0 {
        return Err(format!("{} : valeur non finie ou R0 <= 0", raw.key));
    }
    if !(0.0..=MAX_RATE_KM_PER_YEAR).contains(&raw.uncertainty_rate_km_per_year) {
        return Err(format!("{} : taux d'incertitude hors bornes", raw.key));
    }
    let years = (LAST_YEAR - FIRST_YEAR + 1) as usize;
    if raw.states.len() != years || raw.states.iter().flatten().any(|v| !v.is_finite()) {
        return Err(format!("{} : {years} états finis exigés", raw.key));
    }
    let source = |id: u32| {
        let id = SourceId(id);
        sources
            .get(id)
            .map(|_| id)
            .ok_or_else(|| format!("{} : source {} absente de data/sources.json", raw.key, id.0))
    };
    let date =
        |text: &str| date_tdb_s(text).ok_or_else(|| format!("{} : date « {text} »", raw.key));
    Ok(Visitor {
        id: ObjectId(FIRST_VISITOR_OBJECT_ID + index as u64),
        states_source: source(raw.states_source)?,
        solution_source: source(raw.solution_source)?,
        solution: VisitorSolution {
            number: s.number,
            date_tdb_s: date(&s.date_utc)?,
            first_observation_tdb_s: date(&s.first_observation)?,
            last_observation_tdb_s: date(&s.last_observation)?,
            a1_au_per_d2: s.a1_au_per_d2,
            a2_au_per_d2: s.a2_au_per_d2,
            a3_au_per_d2: s.a3_au_per_d2,
            sigma_a1_au_per_d2: s.sigma_a1_au_per_d2,
            sigma_a2_au_per_d2: s.sigma_a2_au_per_d2,
            sigma_a3_au_per_d2: s.sigma_a3_au_per_d2,
            dt_d: s.dt_d,
            aln: s.aln,
            nm: s.nm,
            nn: s.nn,
            nk: s.nk,
            r0_au: s.r0_au,
        },
        passage_tdb_s: (raw.passage.jd_tdb - J2000_JD) * DAY_S,
        passage_distance_m: raw.passage.distance_m,
        uncertainty_rate_m_per_year: raw.uncertainty_rate_km_per_year * 1000.0,
        states: raw
            .states
            .iter()
            .map(|v| StateVector {
                position_m: [v[0], v[1], v[2]],
                velocity_m_per_s: [v[3], v[4], v[5]],
            })
            .collect(),
        key: raw.key,
        name: raw.name,
        horizons_command: raw.horizons_command,
        extracted_utc: raw.extracted_utc,
    })
}

/// Charge et valide le fichier des visiteurs.
///
/// # Errors
/// Fichier absent, illisible, d'un autre format, incomplet ou citant une source inconnue.
pub fn load_visitors(root: &DataRoot, sources: &SourceTable) -> Result<Arc<VisitorSet>, DataError> {
    let (bytes, digest) = root.read(VISITORS_PATH)?;
    let raw: RawFile = parse_json(VISITORS_PATH, &bytes)?;
    let bad = |m: String| DataError::schema(VISITORS_PATH, m);
    if raw.format != FORMAT
        || raw.version != 1
        || raw.frame != "ICRF"
        || raw.centre != "500@0"
        || raw.time_scale != "TDB"
        || raw.first_year != FIRST_YEAR
        || raw.visitors.len() != VISITOR_COUNT
    {
        return Err(bad("format, repère ou effectif inattendu".to_owned()));
    }
    let visitors = raw
        .visitors
        .into_iter()
        .enumerate()
        .map(|(i, v)| visitor_from(i, v, sources))
        .collect::<Result<Vec<_>, _>>()
        .map_err(bad)?;
    Ok(Arc::new(VisitorSet { visitors, digest }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::root::{load, load_e11_scene, locate_root};

    fn root() -> DataRoot {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        locate_root(Some(&dir), std::path::Path::new(".")).expect("racine")
    }

    #[test]
    fn the_three_visitors_load_with_their_solution_and_a_state_per_year() {
        let ds = load(&root())
            .expect("données")
            .with_visitors(&root())
            .expect("visiteurs");
        let set = ds.visitors.as_ref().expect("visiteurs");
        let got: Vec<_> = set
            .visitors
            .iter()
            .map(|v| (v.key.as_str(), v.solution.number, v.states.len()))
            .collect();
        assert_eq!(got, [("1I", 16, 101), ("2I", 54, 101), ("3I", 55, 101)]);
        let one = &set.visitors[0];
        // § 3.1 : sigma(A1) de 1I, distance du passage de 3I.
        assert_eq!(one.solution.sigma_a1_au_per_d2, 3.574e-8);
        assert_eq!(set.visitors[2].passage_distance_m, 202_921_926_600.0);
        let t = calendar::jan_1_tdb_s(2017) + 200.0 * DAY_S;
        assert_eq!(one.nearest_state(t).0, calendar::jan_1_tdb_s(2018));
        assert_eq!(
            one.nearest_state(t - 100.0 * DAY_S).0,
            calendar::jan_1_tdb_s(2017)
        );
    }

    #[test]
    fn a_rate_out_of_bounds_is_refused_at_load() {
        let ds = load(&root()).expect("données");
        let (bytes, _) = root().read(VISITORS_PATH).expect("fichier");
        for (rate, accepted) in [(2.0e5, true), (1.0e10, false), (-1.0, false)] {
            let mut raw: RawFile = parse_json(VISITORS_PATH, &bytes).expect("JSON");
            let mut first = raw.visitors.swap_remove(0);
            first.uncertainty_rate_km_per_year = rate;
            assert_eq!(
                visitor_from(0, first, &ds.sources).is_ok(),
                accepted,
                "{rate}"
            );
        }
    }

    #[test]
    fn the_default_and_e11_sets_have_no_visitor() {
        assert!(load(&root()).expect("données").visitors.is_none());
        assert!(load_e11_scene(&root()).expect("données").visitors.is_none());
    }

    /// Valeurs du § 3.1 : `s` × durée, un chiffre significatif, arrondi vers le haut.
    #[test]
    fn the_uncertainty_is_given_only_beyond_ten_years_and_rounded_up() {
        let year = JULIAN_YEAR_S;
        let of = |years: f64| position_uncertainty_m(years * year, 0.0, 2.0e8);
        assert_eq!(of(10.0), None);
        assert_eq!(of(-9.0), None);
        assert_eq!(of(10.5), Some(3.0e9));
        assert_eq!(of(-100.0), Some(2.0e10));
        assert_eq!(of(1000.0), Some(2.0e11));
        assert_eq!(of(f64::NAN), None);
        // Un produit qui déborde ne doit ni boucler ni rendre l'infini.
        assert_eq!(position_uncertainty_m(1.0e300, 0.0, 1.0e300), None);
        assert!(position_uncertainty_m(1.0e308, 0.0, 7.0).is_some());
    }
}
