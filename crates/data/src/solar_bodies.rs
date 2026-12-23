//! Les 26 corps massifs d'E1.2 (lot 1a, EF-02, ADR-0029) : fusion de `bodies.json` (E1.1) et de `subsystems.json` (lot 0c).
//!
//! Les deux fichiers restent tels que leurs outils les produisent (ADR-0004 : un fichier par extraction, aucune régénération
//! ni duplication des 63 Mo d'éphémérides) ; la fusion se fait au chargement. Règles :
//! - les 8 corps de `bodies.json` qui ne sont pas un barycentre de système (Soleil, Mercure, Vénus, Terre, Lune, Cérès,
//!   Pallas, Vesta) passent tels quels ;
//! - chacun des 6 barycentres de système (`system_barycentre`, `horizons_id` 4 à 9) est **remplacé par sa planète** (499,
//!   599, ... 999) **au même `ObjectId`** (5 à 10) : l'identité de « Jupiter » ne change pas ; le barycentre devient un
//!   [`SystemBarycentre`] **sans objet**, porteur du GM du système et de l'état DE441 (ADR-0029 § 1) ;
//! - les 12 lunes de `subsystems.json` suivent, `ObjectId` 14 à 25.
//!
//! GM dynamique d'une planète = planète effective `μ_P'` (planète + lunes repliées, `lunes-et-aplatissement.md` § 4.1) :
//! `Derived` (ADR-0020) dont les entrées [`DerivedInput::SourceValue`] listent la planète seule puis chaque lune repliée.
//! La planète seule, avec sa propre source, est `gm_display_m3_per_s2` (EF-02 (3)).

use std::collections::BTreeSet;

use pandora_model::{CategoryId, DerivedInput, ModelId, ObjectId, Provenance, Quantity, Unit};

use crate::bodies::{BODIES_PATH, BodyRecord};
use crate::error::DataError;
use crate::subsystem_bodies::{
    FoldedRecord, MoonBodyRecord, SUBSYSTEM_BODIES_PATH, SubsystemBodies, SystemRecord,
};

/// Modèle de la provenance du GM d'une planète effective.
pub const PLANET_EFFECTIVE_GM_MODEL: &str = "planet-effective-gm";
/// Modèle de la provenance du GM d'un système (somme des GM simulés, ADR-0029 § 1).
pub const SYSTEM_GM_MODEL: &str = "system-gm-sum";
/// Écart relatif admis entre une somme de GM refaite ici et celle du fichier (même ordre : 0 attendu ; 8 epsilon de marge).
const GM_FILE_TOLERANCE: f64 = 8.0 * f64::EPSILON;

/// Barycentre d'un système : corps du global **sans objet** dans le magasin (ADR-0029 § 1). Son état est celui de DE441
/// (`InitialConditions::systems`). Deux GM (`lunes-et-aplatissement.md` § 4.2, révisé le 2026-12-18) : `μ_S` pour le
/// sous-système, le GM système de DE440 pour le point B du global (`gm_de440_m3_per_s2`), de résidu `δ_B`.
#[derive(Debug, Clone, PartialEq)]
pub struct SystemBarycentre {
    /// Numéro Horizons du barycentre (`4` à `9`, `CENTER='500@0'` dans `data/ephemeris/`).
    pub barycentre_horizons_id: String,
    pub name: String,
    /// La planète (au corps) et ses lunes membres, dans l'ordre de `subsystems.json`.
    pub planet: ObjectId,
    pub members: Vec<ObjectId>,
    /// `μ_S = μ_P' + Σ μ_m` (`Derived`, même somme et même ordre que le fichier).
    pub gm_m3_per_s2: Quantity,
    /// GM du système de DE440 (`header.440`, `bodies.json`) : `GM_B^glob`, la masse du point B dans le global (copie bit à bit).
    pub gm_de440_m3_per_s2: Quantity,
    /// `δ_B = GM_k - μ_S` (une soustraction f64, lunes-et-aplatissement.md § 4.2 règle 2) : part du GM du point B du global que
    /// le sous-système ne porte pas. Peut être négatif (Uranus, Neptune) ; ce n'est pas un corps. Dérivé au chargement des deux
    /// GM déjà présents dans `bodies.json` et `subsystems.json` : aucun fichier de données ne le stocke. Nul pour Mars.
    pub residual_gm_m3_per_s2: f64,
    /// Lunes repliées dans la planète effective (GM, `a_f`, `ΔJ_n` figés).
    pub folded: Vec<FoldedRecord>,
}

fn schema<T>(path: &str, message: impl Into<String>) -> Result<T, DataError> {
    Err(DataError::schema(path, message))
}

fn value(name: &str, q: &Quantity) -> Result<DerivedInput, DataError> {
    let Provenance::Real { source } = q.provenance else {
        return schema(
            SUBSYSTEM_BODIES_PATH,
            format!("{name} : provenance Real attendue"),
        );
    };
    Ok(DerivedInput::SourceValue {
        name: name.to_owned(),
        value_si: q.value_si,
        unit: q.unit,
        source,
    })
}

fn derived(model: &str, value_si: f64, inputs: Vec<DerivedInput>) -> Quantity {
    Quantity {
        value_si,
        unit: Unit::M3PerS2,
        provenance: Provenance::Derived {
            model: ModelId(model.to_owned()),
            inputs,
        },
    }
}

/// Planète d'un système : GM effectif (`Derived` si des lunes sont repliées, sinon celui du fichier), GM affiché, rayon ;
/// avec la source du GM de la planète seule.
fn planet_record(
    legacy: &BodyRecord,
    planet: &MoonBodyRecord,
    system: &SystemRecord,
) -> Result<BodyRecord, DataError> {
    let effective = system.planet_effective_gm_m3_per_s2.value_si;
    let alone = &planet.gm_m3_per_s2;
    if !matches!(alone.provenance, Provenance::Real { .. }) {
        return schema(
            SUBSYSTEM_BODIES_PATH,
            format!("{} : GM sans source", planet.name),
        );
    }
    let (gm, display) = if system.folded.is_empty() {
        (alone.clone(), planet.gm_display_m3_per_s2.clone())
    } else {
        let mut inputs = vec![value("planet", alone)?];
        let mut sum = alone.value_si;
        for f in &system.folded {
            inputs.push(value(
                &format!("folded:{}", f.horizons_id),
                &f.gm_m3_per_s2,
            )?);
            sum += f.gm_m3_per_s2.value_si;
        }
        (
            derived(PLANET_EFFECTIVE_GM_MODEL, sum, inputs),
            Some(alone.clone()),
        )
    };
    if (gm.value_si - effective).abs() > GM_FILE_TOLERANCE * effective {
        return schema(
            SUBSYSTEM_BODIES_PATH,
            format!(
                "{} : GM effectif {effective} différent de la somme {}",
                planet.name, gm.value_si
            ),
        );
    }
    if legacy.id != planet.id || legacy.name != planet.name {
        return schema(
            BODIES_PATH,
            format!(
                "barycentre « {} » (objet {}) : la planète est « {} » (objet {}), l'identifiant doit être repris",
                legacy.name, legacy.id.0, planet.name, planet.id.0
            ),
        );
    }
    let record = BodyRecord {
        id: planet.id,
        name: planet.name.clone(),
        category: planet.category.clone(),
        horizons_id: planet.horizons_id.clone(),
        system_barycentre: false,
        gm_m3_per_s2: gm,
        gm_display_m3_per_s2: display,
        radius_m: planet.radius_m.clone(),
    };
    Ok(record)
}

/// `μ_S = μ_P' + Σ μ_m`, somme de gauche à droite dans l'ordre du fichier (`TOL-60` (c)).
fn system_gm(
    planet: &BodyRecord,
    members: &[&MoonBodyRecord],
    file_value: f64,
) -> Result<Quantity, DataError> {
    let mut sum = planet.gm_m3_per_s2.value_si;
    // Les entrées de mu_P' d'abord (planète, puis `folded:*`), puis les membres : la provenance de mu_S cite tout ce qu'il somme.
    let mut inputs = match &planet.gm_m3_per_s2.provenance {
        Provenance::Derived { inputs, .. } => inputs.clone(),
        _ => vec![value("planet", &planet.gm_m3_per_s2)?],
    };
    for m in members {
        inputs.push(value(
            &format!("member:{}", m.horizons_id),
            &m.gm_m3_per_s2,
        )?);
        sum += m.gm_m3_per_s2.value_si;
    }
    if (sum - file_value).abs() > GM_FILE_TOLERANCE * file_value {
        return schema(
            SUBSYSTEM_BODIES_PATH,
            format!(
                "système de {} : GM {file_value} différent de la somme {sum}",
                planet.name
            ),
        );
    }
    Ok(derived(SYSTEM_GM_MODEL, sum, inputs))
}

fn moon_record(moon: &MoonBodyRecord) -> BodyRecord {
    BodyRecord {
        id: moon.id,
        name: moon.name.clone(),
        category: moon.category.clone(),
        horizons_id: moon.horizons_id.clone(),
        system_barycentre: false,
        gm_m3_per_s2: moon.gm_m3_per_s2.clone(),
        gm_display_m3_per_s2: None,
        radius_m: moon.radius_m.clone(),
    }
}

/// Fusionne les 14 corps d'E1.1 et les données de 0c en 26 corps (ordre des `ObjectId`) et 6 barycentres de système.
pub(crate) fn merge(
    legacy: Vec<BodyRecord>,
    subs: &SubsystemBodies,
) -> Result<(Vec<BodyRecord>, Vec<SystemBarycentre>), DataError> {
    let mut bodies = Vec::with_capacity(legacy.len() + subs.bodies.len());
    let mut systems = Vec::new();
    for record in legacy {
        if !record.system_barycentre {
            bodies.push(record);
            continue;
        }
        let Some(system) = subs
            .systems
            .iter()
            .find(|s| s.barycentre_horizons_id == record.horizons_id)
        else {
            return schema(
                SUBSYSTEM_BODIES_PATH,
                format!(
                    "barycentre {} (« {} ») : système absent",
                    record.horizons_id, record.name
                ),
            );
        };
        let find = |hid: &String| subs.bodies.iter().find(|b| &b.horizons_id == hid);
        let Some(planet) = find(&system.planet_horizons_id) else {
            return schema(
                SUBSYSTEM_BODIES_PATH,
                format!("système {} : planète absente", system.name),
            );
        };
        let planet_body = planet_record(&record, planet, system)?;
        let members = system
            .member_horizons_ids
            .iter()
            .map(|m| {
                find(m).ok_or_else(|| {
                    DataError::schema(SUBSYSTEM_BODIES_PATH, format!("membre {m} absent"))
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let gm = system_gm(&planet_body, &members, system.system_gm_m3_per_s2.value_si)?;
        systems.push(SystemBarycentre {
            barycentre_horizons_id: record.horizons_id.clone(),
            name: system.name.clone(),
            planet: planet_body.id,
            members: members.iter().map(|m| m.id).collect(),
            residual_gm_m3_per_s2: record.gm_m3_per_s2.value_si - gm.value_si,
            gm_m3_per_s2: gm,
            gm_de440_m3_per_s2: record.gm_m3_per_s2.clone(),
            folded: system.folded.clone(),
        });
        bodies.push(planet_body);
    }
    if systems.len() != subs.systems.len() {
        return schema(
            SUBSYSTEM_BODIES_PATH,
            format!(
                "{} systèmes déclarés, {} barycentres dans bodies.json",
                subs.systems.len(),
                systems.len()
            ),
        );
    }
    let planets: Vec<&String> = subs.systems.iter().map(|s| &s.planet_horizons_id).collect();
    for moon in subs
        .bodies
        .iter()
        .filter(|b| !planets.contains(&&b.horizons_id))
    {
        if moon.category != CategoryId::new("moon") {
            return schema(
                SUBSYSTEM_BODIES_PATH,
                format!("« {} » : ni planète d'un système ni lune", moon.name),
            );
        }
        bodies.push(moon_record(moon));
    }
    bodies.sort_by_key(|b| b.id);
    let mut ids = BTreeSet::new();
    let mut horizons = BTreeSet::new();
    for b in &bodies {
        if !ids.insert(b.id) || !horizons.insert(b.horizons_id.as_str()) {
            return schema(
                SUBSYSTEM_BODIES_PATH,
                format!(
                    "« {} » : identifiant d'objet ou numéro Horizons {} en double",
                    b.name, b.horizons_id
                ),
            );
        }
    }
    Ok((bodies, systems))
}
