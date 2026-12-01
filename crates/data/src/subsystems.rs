//! Grille des sous-systèmes d'E1.2 (lot 0c) : `data/ephemeris-subsystems/<année>.json` (`pandora-ephemeris-subsystems` v1,
//! `tools/data/cli.py moons-ephemeris`), frère de `data/ephemeris/` d'E1.1 et **non lu par `load`** (le comportement d'E1.1
//! est inchangé ; le passage à 26 corps chargés est le lot 1a). Les corps ajoutés (GM, rayons, zonaux, pôles) sont dans
//! [`crate::subsystem_bodies`].
//!
//! Par corps stocké : états `rho` du recentrage de `lunes-et-aplatissement.md` § 4.1 (m, m/s, ICRF, TDB) ; Mars : aucun état
//! stocké (`representation = barycentre_state`) : Phobos et Déimos sont repliés, la planète effective est à l'état DE441 de `4`
//! (`w_P' = 0`). L'en-tête de chaque système
//! donne la planète, les membres stockés, les GM utilisés et les lunes repliées (non stockées).

use pandora_model::{FileDigest, SourceId, SourceTable, StateVector};
use serde::Deserialize;

use crate::calendar;
use crate::error::DataError;
use crate::root::{DataRoot, parse_json};

const EPHEMERIS_FORMAT: &str = "pandora-ephemeris-subsystems";
const VERSION: u32 = 1;
const STEP_S: f64 = 86_400.0;

/// Chemin relatif du fichier d'une année de la grille des sous-systèmes.
pub fn subsystem_year_path(year: i32) -> String {
    format!("data/ephemeris-subsystems/{year}.json")
}

// ---------------------------------------------------------------- grille

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFolded {
    horizons_id: String,
    target: String,
    gm_m3_per_s2: f64,
    horizons_source: String,
    extracted_utc: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSystem {
    barycentre_horizons_id: String,
    centre: String,
    planet_horizons_id: String,
    member_horizons_ids: Vec<String>,
    representation: String,
    planet_gm_m3_per_s2: f64,
    planet_effective_gm_m3_per_s2: f64,
    system_gm_m3_per_s2: f64,
    folded: Vec<RawFolded>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBody {
    horizons_id: String,
    target: String,
    system: String,
    centre: String,
    centre_name: String,
    horizons_source: String,
    centre_source: String,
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
    time_scale: String,
    units: String,
    construction: String,
    request: serde_json::Value,
    first_epoch_tdb_s: f64,
    step_s: f64,
    count: usize,
    systems: Vec<RawSystem>,
    bodies: Vec<RawBody>,
}

/// Une lune repliée dans la planète effective (non stockée) : GM et provenance.
#[derive(Debug, Clone, PartialEq)]
pub struct FoldedMoon {
    pub horizons_id: String,
    pub gm_m3_per_s2: f64,
    pub horizons_source: String,
}

/// En-tête d'un système : GM utilisés par le recentrage et lunes repliées.
#[derive(Debug, Clone, PartialEq)]
pub struct SystemHeader {
    pub barycentre_horizons_id: String,
    pub centre: String,
    /// Planète effective et membres stockés (les seuls corps admis dans ce système).
    pub planet_horizons_id: String,
    pub member_horizons_ids: Vec<String>,
    /// `true` : aucun état stocké, la planète effective est à l'état DE441 du barycentre (Mars, `w_P' = 0`) ; `false` : états
    /// `rho` du centroïde.
    pub barycentre_state: bool,
    pub planet_gm_m3_per_s2: f64,
    pub planet_effective_gm_m3_per_s2: f64,
    pub system_gm_m3_per_s2: f64,
    pub folded: Vec<FoldedMoon>,
}

/// Les états journaliers d'un corps stocké pour une année.
#[derive(Debug, Clone, PartialEq)]
pub struct SubsystemBody {
    pub horizons_id: String,
    /// Numéro NAIF du barycentre du système (`500@<system>`).
    pub system: String,
    pub centre: String,
    /// Sources déclarées par Horizons pour le corps et pour le centre (`jup365_merged`...).
    pub horizons_source: String,
    pub centre_source: String,
    pub source: SourceId,
    pub extracted_utc: String,
    pub states: Vec<StateVector>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubsystemYear {
    pub year: i32,
    pub first_epoch_tdb_s: f64,
    pub count: usize,
    pub systems: Vec<SystemHeader>,
    pub bodies: Vec<SubsystemBody>,
    pub digest: FileDigest,
}

/// Charge et valide le fichier de `year` (format, grille du calendrier, lignes finies, sources, GM positifs, centres
/// `500@<système>` jamais `500@0`).
pub fn load_subsystem_year(
    root: &DataRoot,
    year: i32,
    sources: &SourceTable,
) -> Result<SubsystemYear, DataError> {
    let path = subsystem_year_path(year);
    let (bytes, digest) = root.read(&path)?;
    let raw: RawYear = parse_json(&path, &bytes)?;
    let bad = |m: String| Err(DataError::schema(&path, m));
    let header_ok = raw.format == EPHEMERIS_FORMAT
        && raw.version == VERSION
        && raw.year == year
        && raw.frame == "ICRF"
        && raw.time_scale == "TDB"
        && !raw.units.is_empty()
        && !raw.construction.is_empty()
        && raw.request.is_object();
    if !header_ok {
        return bad("en-tête invalide (format, version, année, repère ou échelle de temps)".into());
    }
    if raw.step_s != STEP_S
        || raw.count != calendar::days_in_year(year)
        || raw.first_epoch_tdb_s != calendar::jan_1_tdb_s(year)
    {
        return bad(format!(
            "grille inattendue : pas {} s, {} nœuds depuis {} s",
            raw.step_s, raw.count, raw.first_epoch_tdb_s
        ));
    }
    let mut systems = Vec::with_capacity(raw.systems.len());
    for s in raw.systems {
        let gm_ok = [
            s.planet_gm_m3_per_s2,
            s.planet_effective_gm_m3_per_s2,
            s.system_gm_m3_per_s2,
        ]
        .iter()
        .all(|g| g.is_finite() && *g > 0.0);
        let representation_ok =
            s.representation == "centroid_rho" || s.representation == "barycentre_state";
        if !gm_ok
            || !representation_ok
            || s.centre != format!("500@{}", s.barycentre_horizons_id)
            || s.barycentre_horizons_id == "0"
        {
            return bad(format!(
                "système {} : GM, représentation ou centre invalide",
                s.barycentre_horizons_id
            ));
        }
        let mut folded = Vec::with_capacity(s.folded.len());
        for f in s.folded {
            let ok = f.gm_m3_per_s2.is_finite()
                && f.gm_m3_per_s2 > 0.0
                && !f.horizons_source.trim().is_empty()
                && !f.target.is_empty()
                && crate::sources::is_iso_date(&f.extracted_utc);
            if !ok {
                return bad(format!("repliée {} invalide", f.horizons_id));
            }
            folded.push(FoldedMoon {
                horizons_id: f.horizons_id,
                gm_m3_per_s2: f.gm_m3_per_s2,
                horizons_source: f.horizons_source,
            });
        }
        systems.push(SystemHeader {
            barycentre_state: s.representation == "barycentre_state",
            barycentre_horizons_id: s.barycentre_horizons_id,
            centre: s.centre,
            planet_horizons_id: s.planet_horizons_id,
            member_horizons_ids: s.member_horizons_ids,
            planet_gm_m3_per_s2: s.planet_gm_m3_per_s2,
            planet_effective_gm_m3_per_s2: s.planet_effective_gm_m3_per_s2,
            system_gm_m3_per_s2: s.system_gm_m3_per_s2,
            folded,
        });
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
        let declared = !b.horizons_source.trim().is_empty()
            && !b.centre_source.trim().is_empty()
            && !b.target.is_empty()
            && !b.centre_name.is_empty();
        if !declared {
            return Err(DataError::MissingSource { path });
        }
        let Some(system) = systems
            .iter()
            .find(|s| s.barycentre_horizons_id == b.system && s.centre == b.centre)
        else {
            return bad(format!(
                "corps {} : système {} ou centre {} inconnu (jamais 500@0)",
                b.horizons_id, b.system, b.centre
            ));
        };
        if system.planet_horizons_id != b.horizons_id
            && !system.member_horizons_ids.contains(&b.horizons_id)
        {
            return bad(format!(
                "corps {} : ni la planète ni un membre déclaré du système {}",
                b.horizons_id, b.system
            ));
        }
        if bodies
            .iter()
            .any(|x: &SubsystemBody| x.horizons_id == b.horizons_id)
        {
            return bad(format!("corps {} en double dans l'année", b.horizons_id));
        }
        if !crate::sources::is_iso_date(&b.extracted_utc) {
            return bad(format!(
                "corps {} : date d'extraction invalide",
                b.horizons_id
            ));
        }
        let source = SourceId(b.source);
        if sources.get(source).is_none() {
            return Err(DataError::MissingSource { path });
        }
        bodies.push(SubsystemBody {
            horizons_id: b.horizons_id,
            system: b.system,
            centre: b.centre,
            horizons_source: b.horizons_source,
            centre_source: b.centre_source,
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
    for s in &systems {
        // Une planète à l'état du barycentre (Mars) n'a aucun état stocké.
        let stored_planet = (!s.barycentre_state).then_some(&s.planet_horizons_id);
        let declared = stored_planet.into_iter().chain(&s.member_horizons_ids);
        for id in declared {
            if !bodies.iter().any(|b| &b.horizons_id == id) {
                return bad(format!(
                    "système {} : corps déclaré {id} absent de l'année",
                    s.barycentre_horizons_id
                ));
            }
        }
    }
    Ok(SubsystemYear {
        year,
        first_epoch_tdb_s: raw.first_epoch_tdb_s,
        count: raw.count,
        systems,
        bodies,
        digest,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::root::test_support::root_with;
    use crate::sources::{SOURCES_PATH, load_sources};
    use serde_json::{Value, json};

    const SOURCES: &str = r#"[{"id":1,"key":"k","citation":"c","url":"u","retrieved_utc":"2026-10-20","licence":"l"}]"#;
    const ROW: [f64; 6] = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];

    fn body(hid: &str, centre: &str, states: usize) -> Value {
        json!({"horizons_id":hid,"target":"t","system":"5","centre":centre,"centre_name":"Jupiter Barycenter (5)",
            "horizons_source":"jup365_merged","centre_source":"jup365_merged","source":1,"extracted_utc":"2026-11-25",
            "states":vec![ROW; states]})
    }

    /// Année valide : système 5, planète 599, membre 501, repliée 505.
    fn year_doc(year: i32, count: usize, first: f64, states: usize) -> Value {
        json!({"format":"pandora-ephemeris-subsystems","version":1,"year":year,"frame":"ICRF","time_scale":"TDB","units":"u",
            "construction":"c","request":{},"first_epoch_tdb_s":first,"step_s":86400.0,"count":count,
            "systems":[{"barycentre_horizons_id":"5","centre":"500@5","planet_horizons_id":"599","member_horizons_ids":["501"],
                "representation":"centroid_rho","planet_gm_m3_per_s2":1.0e17,"planet_effective_gm_m3_per_s2":1.0e17,
                "system_gm_m3_per_s2":1.1e17,"folded":[{"horizons_id":"505","target":"t","gm_m3_per_s2":1.0e8,
                "horizons_source":"jup365_merged","extracted_utc":"2026-11-25"}]}],
            "bodies":[body("599","500@5",states),body("501","500@5",states)]})
    }

    fn load_text(name: &str, text: &str, year: i32) -> Result<SubsystemYear, DataError> {
        let path = subsystem_year_path(year);
        let root = root_with(name, &[(SOURCES_PATH, SOURCES), (&path, text)]);
        let (sources, _) = load_sources(&root).unwrap();
        load_subsystem_year(&root, year, &sources)
    }

    fn load(name: &str, doc: &Value, year: i32) -> Result<SubsystemYear, DataError> {
        load_text(name, &serde_json::to_string(doc).unwrap(), year)
    }

    fn refused(name: &str, doc: &Value, year: i32) {
        let r = load(name, doc, year);
        assert!(matches!(r, Err(DataError::Schema { .. })), "{name} : {r:?}");
    }

    #[test]
    fn a_valid_year_loads_with_its_systems_and_declared_sources() {
        let first = calendar::jan_1_tdb_s(2024);
        let y = load("sub-ok", &year_doc(2024, 366, first, 366), 2024).unwrap();
        assert_eq!(y.count, 366);
        assert_eq!(y.systems[0].folded[0].horizons_id, "505");
        assert_eq!(y.systems[0].member_horizons_ids, ["501"]);
        assert!(!y.systems[0].barycentre_state);
        assert_eq!(y.bodies[1].centre, "500@5");
        assert_eq!(y.bodies[1].centre_source, "jup365_merged");
        assert_eq!(y.bodies[1].states[0].velocity_m_per_s, [4.0, 5.0, 6.0]);
    }

    #[test]
    fn grid_centre_and_value_errors_are_refused() {
        let first = calendar::jan_1_tdb_s(2025);
        refused("sub-leap", &year_doc(2025, 366, first, 366), 2025);
        refused("sub-short", &year_doc(2025, 365, first, 364), 2025);
        let mut d = year_doc(2025, 365, first, 365);
        d["bodies"][1]["centre"] = json!("500@0");
        refused("sub-ssb", &d, 2025);
        let text = serde_json::to_string(&year_doc(2025, 365, first, 365))
            .unwrap()
            .replacen("[1.0,2.0", "[1e999,2.0", 1);
        let r = load_text("sub-inf", &text, 2025);
        assert!(matches!(r, Err(DataError::Schema { .. })), "{r:?}");
        refused("sub-year", &year_doc(2024, 365, first, 365), 2025);
    }

    #[test]
    fn a_duplicate_body_is_refused() {
        let first = calendar::jan_1_tdb_s(2025);
        let mut d = year_doc(2025, 365, first, 365);
        d["bodies"][1] = body("599", "500@5", 365);
        refused("sub-dup", &d, 2025);
    }

    #[test]
    fn a_body_outside_the_declared_members_is_refused() {
        let first = calendar::jan_1_tdb_s(2025);
        let mut d = year_doc(2025, 365, first, 365);
        d["bodies"][1] = body("502", "500@5", 365);
        refused("sub-outside", &d, 2025);
    }

    #[test]
    fn a_declared_member_missing_from_the_year_is_refused() {
        let first = calendar::jan_1_tdb_s(2025);
        let mut d = year_doc(2025, 365, first, 365);
        d["bodies"] = json!([body("599", "500@5", 365)]);
        refused("sub-missing", &d, 2025);
    }

    #[test]
    fn a_missing_declared_source_is_missing_source() {
        let first = calendar::jan_1_tdb_s(2025);
        let mut d = year_doc(2025, 365, first, 365);
        d["bodies"][0]["horizons_source"] = json!(" ");
        let r = load("sub-src", &d, 2025);
        assert!(matches!(r, Err(DataError::MissingSource { .. })), "{r:?}");
    }
}
