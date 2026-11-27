//! Les 14 corps d'EF-02 d'E1.1 : GM, rayon, catégorie, source (lot P2). `load_bodies` lit ce fichier tel quel ; les 26 corps
//! d'E1.2 sont obtenus par la fusion de [`crate::solar_bodies`] (`DataSet::bodies`).
//!
//! Format `data/bodies/bodies.json` (généré par `tools/data/cli.py bodies`) : `{ format, version, primary,
//! extracted_utc, gm_source_url, constants, bodies: [...] }`. Chaque corps : `id` (ObjectId, < `FIRST_TESTMASS_OBJECT_ID`),
//! `name`, `category`, `horizons_id` (valeur de `COMMAND`), `system_barycentre`, `gm_m3_per_s2` et `radius_m`
//! (`{ value, source, origin }` : valeur SI, `SourceId` de `data/sources.json`, origine exacte de la valeur).
//!
//! **Convention du primaire** : `bodies[0]` est l'étoile primaire (le Soleil). `initial_conditions` conserve cet ordre,
//! donc `InitialConditions.objects[0]` est le primaire massif de GM > 0 (règle 1 de `modele-dynamique.md`) ; aucun
//! champ « primaire » n'existe ailleurs.

use pandora_model::{
    CategoryId, FileDigest, ObjectId, Provenance, Quantity, SourceId, SourceTable, Unit,
};
use serde::Deserialize;

use crate::error::DataError;
use crate::root::{DataRoot, parse_json};
use crate::testmasses::FIRST_TESTMASS_OBJECT_ID;

pub const BODIES_PATH: &str = "data/bodies/bodies.json";
const FORMAT: &str = "pandora-bodies";
const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq)]
pub struct BodyRecord {
    /// Identifiant stable du corps (réservé aux corps massifs : < `FIRST_TESTMASS_OBJECT_ID`).
    pub id: ObjectId,
    pub name: String,
    pub category: CategoryId,
    pub horizons_id: String,
    /// `true` seulement pour un enregistrement de `bodies.json` qui est un barycentre de système (E1.1, `horizons_id` 4 à 9) :
    /// la fusion de [`crate::solar_bodies`] le remplace par la planète. Toujours `false` dans `DataSet::bodies`.
    pub system_barycentre: bool,
    /// GM vu par la dynamique : celui de `bodies.json` ; pour une planète à lunes repliées, la planète effective `μ_P'`
    /// (`Derived`, E1.2).
    pub gm_m3_per_s2: Quantity,
    /// GM de la planète seule avec sa propre source (EF-02 (3), E1.2) quand il diffère du GM dynamique ; sinon `None`.
    pub gm_display_m3_per_s2: Option<Quantity>,
    pub radius_m: Quantity,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Constants {
    au_m: f64,
    emrat: f64,
    denum: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Valued {
    value: f64,
    source: u32,
    origin: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    id: u64,
    name: String,
    category: String,
    horizons_id: String,
    system_barycentre: bool,
    gm_m3_per_s2: Valued,
    radius_m: Valued,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: String,
    version: u32,
    primary: String,
    extracted_utc: String,
    gm_source_url: String,
    constants: Constants,
    bodies: Vec<Entry>,
}

fn quantity(
    v: &Valued,
    unit: Unit,
    what: &str,
    sources: &SourceTable,
) -> Result<Quantity, DataError> {
    if !v.value.is_finite() || v.value <= 0.0 {
        return Err(DataError::schema(
            BODIES_PATH,
            format!("{what} : valeur {} non finie ou non positive", v.value),
        ));
    }
    if v.origin.trim().is_empty() {
        return Err(DataError::schema(
            BODIES_PATH,
            format!("{what} : origine vide"),
        ));
    }
    let source = SourceId(v.source);
    if sources.get(source).is_none() {
        return Err(DataError::MissingSource {
            path: BODIES_PATH.to_owned(),
        });
    }
    Ok(Quantity {
        value_si: v.value,
        unit,
        provenance: Provenance::Real { source },
    })
}

/// Corps validés : format et version, GM et rayon finis et > 0, source de chaque grandeur dans la table, identifiants
/// d'objet et de Horizons uniques, `bodies[0]` = primaire.
pub fn load_bodies(
    root: &DataRoot,
    sources: &SourceTable,
) -> Result<(Vec<BodyRecord>, FileDigest), DataError> {
    let (bytes, digest) = root.read(BODIES_PATH)?;
    let file: File = parse_json(BODIES_PATH, &bytes)?;
    if file.format != FORMAT || file.version != VERSION {
        return Err(DataError::schema(
            BODIES_PATH,
            format!(
                "format « {} » v{} attendu « {FORMAT} » v{VERSION}",
                file.format, file.version
            ),
        ));
    }
    let metadata_ok = !file.primary.is_empty()
        && !file.gm_source_url.is_empty()
        && crate::sources::is_iso_date(&file.extracted_utc)
        && file.constants.au_m > 0.0
        && file.constants.emrat > 0.0
        && file.constants.denum > 0.0;
    if !metadata_ok || file.bodies.is_empty() {
        return Err(DataError::schema(
            BODIES_PATH,
            "métadonnées incomplètes (date d'extraction, constantes) ou liste vide",
        ));
    }
    if file.bodies[0].category != "star" {
        return Err(DataError::schema(
            BODIES_PATH,
            "bodies[0] doit être l'étoile primaire (catégorie « star »)",
        ));
    }
    let mut records: Vec<BodyRecord> = Vec::with_capacity(file.bodies.len());
    for e in &file.bodies {
        if e.id >= FIRST_TESTMASS_OBJECT_ID
            || e.name.is_empty()
            || e.category.is_empty()
            || e.horizons_id.is_empty()
        {
            return Err(DataError::schema(
                BODIES_PATH,
                format!("corps « {} » : identifiant ou champ invalide", e.name),
            ));
        }
        if records
            .iter()
            .any(|r| r.id.0 == e.id || r.horizons_id == e.horizons_id)
        {
            return Err(DataError::schema(
                BODIES_PATH,
                format!("corps « {} » : id ou horizons_id en double", e.name),
            ));
        }
        records.push(BodyRecord {
            id: ObjectId(e.id),
            name: e.name.clone(),
            category: CategoryId::new(&e.category),
            horizons_id: e.horizons_id.clone(),
            system_barycentre: e.system_barycentre,
            gm_display_m3_per_s2: None,
            gm_m3_per_s2: quantity(
                &e.gm_m3_per_s2,
                Unit::M3PerS2,
                &format!("{} gm", e.name),
                sources,
            )?,
            radius_m: quantity(&e.radius_m, Unit::M, &format!("{} rayon", e.name), sources)?,
        });
    }
    Ok((records, digest))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::root::test_support::root_with;
    use crate::sources::{SOURCES_PATH, load_sources};

    const SOURCES: &str = r#"[{"id":1,"key":"k","citation":"c","url":"u","retrieved_utc":"2026-10-20","licence":"l"}]"#;

    fn body(id: u64, hid: &str, gm: &str, src: u32) -> String {
        let cat = if id == 0 { "star" } else { "planet" };
        format!(
            r#"{{"id":{id},"name":"B{id}","category":"{cat}","horizons_id":"{hid}","system_barycentre":false,
            "gm_m3_per_s2":{{"value":{gm},"source":{src},"origin":"o"}},"radius_m":{{"value":1000.0,"source":1,"origin":"o"}}}}"#
        )
    }

    fn file(bodies: &[String]) -> String {
        format!(
            r#"{{"format":"pandora-bodies","version":1,"primary":"p","extracted_utc":"2026-10-27","gm_source_url":"u",
            "constants":{{"au_m":1.0,"emrat":1.0,"denum":440.0}},"bodies":[{}]}}"#,
            bodies.join(",")
        )
    }

    fn load_text(name: &str, text: &str) -> Result<Vec<BodyRecord>, DataError> {
        let root = root_with(name, &[(SOURCES_PATH, SOURCES), (BODIES_PATH, text)]);
        let (sources, _) = load_sources(&root).unwrap();
        load_bodies(&root, &sources).map(|(b, _)| b)
    }

    #[test]
    fn valid_bodies_keep_file_order_and_carry_real_provenance() {
        let text = file(&[body(0, "10", "1.0e20", 1), body(1, "199", "2.0e13", 1)]);
        let bodies = load_text("bodies-ok", &text).unwrap();
        assert_eq!(bodies.iter().map(|b| b.id.0).collect::<Vec<_>>(), [0, 1]);
        assert_eq!(bodies[0].gm_m3_per_s2.unit, Unit::M3PerS2);
        assert_eq!(
            bodies[1].radius_m.provenance,
            Provenance::Real {
                source: SourceId(1)
            }
        );
    }

    #[test]
    fn invalid_values_unknown_sources_and_duplicates_are_refused() {
        let ok = body(0, "10", "1.0e20", 1);
        let cases: Vec<(String, bool)> = vec![
            (file(&[body(0, "10", "-1.0", 1)]), false),
            (file(&[body(0, "10", "0.0", 1)]), false),
            (file(&[body(0, "10", "1.0e20", 9)]), true),
            (file(&[ok.clone(), body(0, "11", "1.0", 1)]), false),
            (file(&[ok.clone(), body(1, "10", "1.0", 1)]), false),
            (file(&[body(1 << 32, "10", "1.0", 1)]), false),
            (file(&[ok.clone(), body(1 << 20, "11", "1.0", 1)]), false),
            (
                file(std::slice::from_ref(&ok)).replace("star", "planet"),
                false,
            ),
            (file(&[]), false),
            (
                file(std::slice::from_ref(&ok)).replace("pandora-bodies", "autre"),
                false,
            ),
            (file(&[ok]).replace("2026-10-27", "demain"), false),
        ];
        for (i, (text, missing_source)) in cases.iter().enumerate() {
            let result = load_text(&format!("bodies-bad{i}"), text);
            match (result, missing_source) {
                (Err(DataError::MissingSource { .. }), true)
                | (Err(DataError::Schema { .. }), false) => {}
                (other, _) => panic!("cas {i} : {other:?}"),
            }
        }
    }
}
