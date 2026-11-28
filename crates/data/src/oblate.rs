//! Corps aplatis de la scène d'E1.2 (lot 1b, EF-04 (3), CA-110) : constantes zonales sourcées, GM de la planète seule, lunes
//! membres et `ΔJ_n` des lunes repliées, pôle IAU. Extraites de [`DataSet`] (`subsystems.json`, lot 0c) sans nouvelle source :
//! chaque grandeur garde sa `Quantity` et sa provenance `Real` (ENF-12).
//!
//! Qui est aplati (lunes-et-aplatissement.md § 3.3, constantes.md « Zonaux et rayons de référence ») : Mercure, Vénus, la Terre,
//! Mars, Jupiter, Saturne, Uranus, Neptune. Pluton (`J902 = 0`) n'a pas de terme. La scène d'E1.1 (`load_e11_scene`) n'en a
//! aucun : `subsystems` y est `None`, la liste est vide et le chemin de force reste celui d'E1.1, bit à bit.
//!
//! Les `ΔJ_n` sont ceux du fichier (somme des lunes repliées retenues, `a_f <= 0,5 r_min`, états du 2026-01-01) ; ils ne
//! servent qu'aux lunes membres (lunes § 3.5), jamais aux masses-tests.

use pandora_model::{ObjectId, Provenance, Quantity};

use crate::bodies::BodyRecord;
use crate::error::DataError;
use crate::root::DataSet;
use crate::subsystem_bodies::{Pole, SUBSYSTEM_BODIES_PATH, Zonal};

/// Un corps aplati et tout ce que son terme zonal consomme.
#[derive(Debug, Clone, PartialEq)]
pub struct OblateBody {
    pub object: ObjectId,
    pub name: String,
    pub horizons_id: String,
    /// GM de la planète seule (`gm_display` d'une planète à lunes repliées ou de Mars, sinon son GM), `Real`.
    pub mu_alone_m3_per_s2: Quantity,
    /// GM des lunes repliées contenu dans le GM intégré du corps : `GM_intégré - mu_alone` (0 sans lune repliée).
    pub folded_gm_m3_per_s2: f64,
    pub r_ref_m: Quantity,
    pub j2: Quantity,
    pub j4: Option<Quantity>,
    /// Lunes membres du système (ressentent `ΔJ_n`), dans l'ordre du fichier.
    pub members: Vec<ObjectId>,
    pub delta_j2: f64,
    pub delta_j4: f64,
    pub pole: Pole,
}

fn schema<T>(message: impl Into<String>) -> Result<T, DataError> {
    Err(DataError::schema(SUBSYSTEM_BODIES_PATH, message))
}

fn real(name: &str, q: &Quantity) -> Result<(), DataError> {
    if matches!(q.provenance, Provenance::Real { .. }) && q.value_si.is_finite() {
        Ok(())
    } else {
        schema(format!(
            "{name} : valeur finie et provenance Real attendues"
        ))
    }
}

fn find<'a>(ds: &'a DataSet, horizons_id: &str) -> Result<&'a BodyRecord, DataError> {
    ds.bodies
        .iter()
        .find(|b| b.horizons_id == horizons_id)
        .ok_or_else(|| {
            DataError::schema(
                SUBSYSTEM_BODIES_PATH,
                format!("corps aplati {horizons_id} absent des corps massifs"),
            )
        })
}

fn build(
    ds: &DataSet,
    record: &BodyRecord,
    zonal: &Zonal,
    pole: &Pole,
) -> Result<Option<OblateBody>, DataError> {
    let name = &record.name;
    if zonal.j2.value_si == 0.0 {
        return Ok(None); // Pluton : J902 = 0.
    }
    let Some(r_ref) = &zonal.r_ref_m else {
        return schema(format!("{name} : J2 sans rayon de référence"));
    };
    real(name, r_ref)?;
    real(name, &zonal.j2)?;
    if let Some(j4) = &zonal.j4 {
        real(name, j4)?;
    }
    let alone = record
        .gm_display_m3_per_s2
        .clone()
        .unwrap_or_else(|| record.gm_m3_per_s2.clone());
    real(name, &alone)?;
    let folded = record.gm_m3_per_s2.value_si - alone.value_si;
    if folded.is_nan() || folded < 0.0 {
        return schema(format!("{name} : GM replié négatif ({folded})"));
    }
    // Système : lunes membres et `ΔJ_n` du fichier (planète à lunes seulement).
    let members = ds
        .systems
        .iter()
        .find(|s| s.planet == record.id)
        .map(|s| s.members.clone())
        .unwrap_or_default();
    let delta = ds
        .subsystems
        .as_ref()
        .and_then(|s| {
            s.systems
                .iter()
                .find(|sys| sys.planet_horizons_id == record.horizons_id)
        })
        .map_or((0.0, 0.0), |sys| {
            (
                sys.delta_j2.as_ref().map_or(0.0, |q| q.value_si),
                sys.delta_j4.as_ref().map_or(0.0, |q| q.value_si),
            )
        });
    Ok(Some(OblateBody {
        object: record.id,
        name: name.clone(),
        horizons_id: record.horizons_id.clone(),
        mu_alone_m3_per_s2: alone,
        folded_gm_m3_per_s2: folded,
        r_ref_m: r_ref.clone(),
        j2: zonal.j2.clone(),
        j4: zonal.j4.clone(),
        members,
        delta_j2: delta.0,
        delta_j4: delta.1,
        pole: pole.clone(),
    }))
}

/// Les corps aplatis de `ds`, par `ObjectId` croissant. Vide pour la scène d'E1.1 (`subsystems` absent).
///
/// # Errors
/// `DataError::Schema` : constante sans source ou non finie, planète aplatie absente des corps massifs, J2 sans `R_ref`.
pub fn oblate_bodies(ds: &DataSet) -> Result<Vec<OblateBody>, DataError> {
    let Some(subs) = &ds.subsystems else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    // Planètes à lunes et Mars : zonaux dans les enregistrements de corps de subsystems.json.
    for b in &subs.bodies {
        let Some(zonal) = &b.zonal else { continue };
        let record = find(ds, &b.horizons_id)?;
        if let Some(body) = build(ds, record, zonal, &b.pole)? {
            out.push(body);
        }
    }
    // Terre, Mercure, Vénus : blocs `extras` (la Lune n'a que son pôle).
    for e in &subs.extras {
        let (Some(r_ref), Some(j2)) = (&e.r_ref_m, &e.j2) else {
            continue;
        };
        let zonal = Zonal {
            r_ref_m: Some(r_ref.clone()),
            j2: j2.clone(),
            j4: None, // J4 terrestre : non utilisé (constantes.md).
        };
        let record = find(ds, &e.horizons_id)?;
        if let Some(body) = build(ds, record, &zonal, &e.pole)? {
            out.push(body);
        }
    }
    out.sort_by_key(|b| b.object);
    Ok(out)
}
