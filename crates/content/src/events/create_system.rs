//! Événement `create-system` v1 (E2.1 lot 5, ADR-0030) : crée une région loin du Soleil et son étoile, en un geste.
//!
//! ```json
//! { "object": 4294967296, "region": 1, "name": "Alpha", "mass_solar": 1.0, "distance_m": 7.48e15,
//!   "longitude_rad": 0.0, "latitude_rad": 0.0 }
//! ```
//!
//! `object` et `region` sont attribués par le monde à la saisie. Facultatifs : `mass_kg` au lieu de `mass_solar`, les
//! valeurs liées d'une étoile (`radius_m`, `effective_temperature_k`, `rotation_period_s`), `distance_m` (absente : la
//! distance minimale), `longitude_rad` et `latitude_rad` (écliptiques J2000, 0 par défaut).
//!
//! `apply` rend `AddRegion` puis `AddObject` (l'étoile, au repos au centre). L'aperçu appelle [`evaluate_new_system`].

use pandora_events::{
    Change, EventContext, EventError, EventKind, EventOutcome, EventType, Report,
};
use pandora_model::{Fidelity, MessageKey, ObjectId, Region, RegionId, StateVector};
use pandora_sim::det_math::{cos, sin};
use serde::{Deserialize, Serialize};

use super::create::body_warnings;
use crate::creator::isolated::{
    ISOLATED_MAX_DISTANCE_M, MAX_CREATED_REGIONS, NEGLECTED_ATTRACTION_WARNING, above_threshold,
    isolated_minimum_distance_m, isolated_required_distance_m, length_m, region_solar_masses,
};
use crate::creator::{
    BodyKind, NewBody, Placement, PosedBody, ReferencePlane, check_new_body, pose_new_body,
    reference_basis,
};

/// `EventKind` du type.
pub const KIND: &str = "create-system";
/// Version du schéma de la charge utile.
pub const SCHEMA_VERSION: u32 = 1;
const REPORT_TITLE: &str = "event-report-spawn";
/// Nom de la région réelle : réservé (l'interface le traduit).
const RESERVED_NAME: &str = "solar-system";

#[derive(Debug, Clone, Copy, Default)]
pub struct CreateSystem;

/// Système isolé à créer : la saisie du formulaire et la charge utile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewSystem {
    #[serde(default)]
    pub object: u64,
    #[serde(default)]
    pub region: u32,
    /// Nom de l'étoile et de la région.
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mass_kg: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mass_solar: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius_m: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_temperature_k: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_period_s: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distance_m: Option<f64>,
    #[serde(default)]
    pub longitude_rad: f64,
    #[serde(default)]
    pub latitude_rad: f64,
}

/// Ce que la saisie donne : l'étoile, sa région et les distances à afficher.
#[derive(Debug, Clone, PartialEq)]
pub struct PosedSystem {
    pub body: PosedBody,
    pub region: Region,
    /// Distance au Soleil retenue, m.
    pub distance_m: f64,
    /// `d_min(M)` de la masse saisie, m, sans écrêtage.
    pub minimum_distance_m: f64,
    /// TX-13.
    pub neglected_above_threshold: bool,
}

fn out_of_bounds(quantity: &str, value: f64) -> EventError {
    EventError::OutOfBounds {
        quantity: quantity.to_owned(),
        value,
    }
}

fn invalid(reason: &str) -> EventError {
    EventError::InvalidPayload(reason.to_owned())
}

/// La saisie de l'étoile seule : au repos au centre de sa région.
fn star_of(input: &NewSystem) -> NewBody {
    NewBody {
        object: input.object,
        region: input.region,
        name: input.name.clone(),
        body: BodyKind::Star,
        mass_kg: input.mass_kg,
        mass_solar: input.mass_solar,
        ice_fraction: None,
        gas_fraction: None,
        radius_m: input.radius_m,
        effective_temperature_k: input.effective_temperature_k,
        bond_albedo: None,
        rotation_period_s: input.rotation_period_s,
        obliquity_rad: None,
        surface_seed: None,
        trajectory: Placement::Barycentric {
            state: StateVector {
                position_m: [0.0; 3],
                velocity_m_per_s: [0.0; 3],
            },
            plane: ReferencePlane::EclipticJ2000,
        },
    }
}

/// Masse de la saisie en M☉, par le GM que l'étoile portera : les mêmes bits que la masse de la région posée, donc le
/// minimum affiché se ressaisit tel quel.
fn solar_masses(input: &NewSystem) -> f64 {
    use pandora_sim::constants::{
        GM_SUN_NOMINAL_M3_PER_S2, GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 as G,
    };
    let gm = match (input.mass_solar, input.mass_kg) {
        (Some(solar), _) => solar * GM_SUN_NOMINAL_M3_PER_S2,
        (None, kg) => G * kg.unwrap_or(0.0),
    };
    gm / GM_SUN_NOMINAL_M3_PER_S2
}

/// Forme et bornes sans lire le monde.
fn check(input: &NewSystem) -> Result<(), EventError> {
    check_new_body(&star_of(input))?;
    if input.name == RESERVED_NAME {
        return Err(invalid("nom réservé à la région du système solaire"));
    }
    if !input.longitude_rad.is_finite() {
        return Err(out_of_bounds("longitude", input.longitude_rad));
    }
    if input.latitude_rad.is_nan() || input.latitude_rad.abs() > std::f64::consts::FRAC_PI_2 {
        return Err(out_of_bounds("latitude", input.latitude_rad));
    }
    if let Some(distance) = input.distance_m {
        let mass = solar_masses(input);
        // Au-delà de la masse limite, aucune distance ne convient : l'étoile est placée à 9 × 10⁴ au (TX-13). Le minimum
        // affiché, au-delà de cette borne, reste admis.
        let minimum = isolated_minimum_distance_m(mass);
        let fits = minimum <= ISOLATED_MAX_DISTANCE_M;
        let too_close = fits && distance < isolated_required_distance_m(mass);
        if !distance.is_finite()
            || distance <= 0.0
            || distance > minimum.max(ISOLATED_MAX_DISTANCE_M)
            || too_close
        {
            return Err(out_of_bounds("distance", distance));
        }
    }
    Ok(())
}

fn pose(input: &NewSystem, ctx: &EventContext<'_>) -> Result<PosedSystem, EventError> {
    check(input)?;
    let id = RegionId(input.region);
    let regions = ctx.states.regions();
    let sun = regions
        .iter()
        .find(|r| r.id == RegionId(0))
        .ok_or_else(|| invalid("région du système solaire absente"))?;
    if regions.iter().any(|r| r.id == id) {
        return Err(invalid("région : identifiant déjà pris"));
    }
    if regions.iter().filter(|r| r.id != RegionId(0)).count() >= MAX_CREATED_REGIONS {
        return Err(invalid("quatre systèmes isolés au plus"));
    }
    let body = pose_new_body(&star_of(input), ctx)?;
    let changes = [Change::AddObject {
        object: body.object.clone(),
        state: Some(body.state),
    }];
    let mass = region_solar_masses(ctx, id, &changes);
    let minimum_distance_m = isolated_minimum_distance_m(mass);
    let distance_m = if minimum_distance_m > ISOLATED_MAX_DISTANCE_M {
        ISOLATED_MAX_DISTANCE_M
    } else {
        input.distance_m.unwrap_or(minimum_distance_m)
    };
    let (sb, cb) = (sin(input.latitude_rad), cos(input.latitude_rad));
    let (sl, cl) = (sin(input.longitude_rad), cos(input.longitude_rad));
    let direction = reference_basis(ReferencePlane::EclipticJ2000, None)
        .1
        .to_icrf([cb * cl, cb * sl, sb]);
    let offset: [f64; 3] = std::array::from_fn(|k| distance_m * direction[k]);
    for other in regions.iter().filter(|r| r.id != RegionId(0)) {
        let Some(at) = ctx.states.region_offset_m(other.id) else {
            continue;
        };
        let d = length_m(std::array::from_fn(|k| offset[k] - at[k]));
        let heaviest = mass.max(region_solar_masses(ctx, other.id, &[]));
        if d < isolated_required_distance_m(heaviest) {
            return Err(out_of_bounds("system-distance", d));
        }
    }
    let [x, y, z] = offset;
    let region = Region {
        id,
        name: input.name.clone(),
        origin: sun
            .universe_position([x, y, z])
            .map_err(|_| out_of_bounds("distance", distance_m))?,
        fidelity: Fidelity::NBody,
        primary: Some(ObjectId(input.object)),
    };
    Ok(PosedSystem {
        neglected_above_threshold: above_threshold(ctx, id, offset, mass),
        body,
        region,
        distance_m,
        minimum_distance_m,
    })
}

/// Le système tel que la saisie le créerait, pour le formulaire : `object` et `region` sont remplacés par des identifiants
/// libres.
///
/// # Errors
/// Le refus même que `create-system` opposerait.
pub fn evaluate_new_system(
    input: &NewSystem,
    ctx: &EventContext<'_>,
) -> Result<PosedSystem, EventError> {
    let region = ctx
        .states
        .regions()
        .iter()
        .map(|r| r.id.0)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    let input = NewSystem {
        object: ctx.objects.next_id().0.max(ctx.first_runtime_object_id),
        region,
        ..input.clone()
    };
    pose(&input, ctx)
}

/// Lit la charge utile. Un `null` est refusé, comme par `create-body`.
fn parse(payload: &serde_json::Value) -> Result<NewSystem, EventError> {
    if let Some((field, _)) = payload
        .as_object()
        .and_then(|o| o.iter().find(|(_, v)| v.is_null()))
    {
        return Err(EventError::InvalidPayload(format!(
            "{field} : valeur numérique attendue"
        )));
    }
    let input: NewSystem = serde_json::from_value(payload.clone())
        .map_err(|e| EventError::InvalidPayload(e.to_string()))?;
    check(&input)?;
    Ok(input)
}

fn check_ids(input: &NewSystem, ctx: &EventContext<'_>) -> Result<(), EventError> {
    if input.object < ctx.first_runtime_object_id || input.region == 0 {
        return Err(invalid("identifiants d'objet ou de région non attribués"));
    }
    Ok(())
}

fn assign(
    mut payload: serde_json::Value,
    field: &str,
    value: serde_json::Value,
) -> Result<serde_json::Value, EventError> {
    payload
        .as_object_mut()
        .ok_or_else(|| invalid("charge utile : objet JSON exigé"))?
        .insert(field.to_owned(), value);
    Ok(payload)
}

impl EventType for CreateSystem {
    fn kind(&self) -> EventKind {
        EventKind(KIND.to_owned())
    }

    fn schema_version(&self) -> u32 {
        SCHEMA_VERSION
    }

    fn validate(
        &self,
        payload: &serde_json::Value,
        ctx: &EventContext<'_>,
    ) -> Result<(), EventError> {
        check_ids(&parse(payload)?, ctx)
    }

    fn apply(
        &self,
        payload: &serde_json::Value,
        ctx: &EventContext<'_>,
    ) -> Result<EventOutcome, EventError> {
        let input = parse(payload)?;
        check_ids(&input, ctx)?;
        let posed = pose(&input, ctx)?;
        let mut warnings = body_warnings(&posed.body);
        if posed.neglected_above_threshold {
            warnings.push(MessageKey::from_static(NEGLECTED_ATTRACTION_WARNING));
        }
        Ok(EventOutcome {
            changes: vec![
                Change::AddRegion {
                    region: posed.region,
                },
                Change::AddObject {
                    object: posed.body.object,
                    state: Some(posed.body.state),
                },
            ],
            report: Some(Report {
                title: MessageKey::from_static(REPORT_TITLE),
                items: Vec::new(),
                warnings,
                system: None,
            }),
        })
    }

    fn created_object_ids(&self, payload: &serde_json::Value) -> Vec<u64> {
        payload
            .get("object")
            .and_then(serde_json::Value::as_u64)
            .into_iter()
            .collect()
    }

    fn assign_object_ids(
        &self,
        payload: serde_json::Value,
        first_free: u64,
    ) -> Result<(serde_json::Value, u64), EventError> {
        let next = first_free
            .checked_add(1)
            .ok_or_else(|| invalid("compteur d'identifiants épuisé"))?;
        Ok((assign(payload, "object", first_free.into())?, next))
    }

    fn created_region_ids(&self, payload: &serde_json::Value) -> Vec<u32> {
        payload
            .get("region")
            .and_then(serde_json::Value::as_u64)
            .and_then(|r| u32::try_from(r).ok())
            .into_iter()
            .collect()
    }

    fn assign_region_id(
        &self,
        payload: serde_json::Value,
        first_free: u32,
    ) -> Result<(serde_json::Value, u32), EventError> {
        let next = first_free
            .checked_add(1)
            .ok_or_else(|| invalid("compteur de régions épuisé"))?;
        Ok((assign(payload, "region", first_free.into())?, next))
    }

    fn migrate(
        &self,
        from_version: u32,
        payload: serde_json::Value,
    ) -> Result<serde_json::Value, EventError> {
        if from_version == SCHEMA_VERSION {
            Ok(payload)
        } else {
            Err(EventError::UnsupportedVersion {
                kind: self.kind(),
                version: from_version,
            })
        }
    }
}
