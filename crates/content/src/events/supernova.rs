//! Événement `supernova` (lot A4a d'E2.2a ; EF-56, EF-59 ; `docs/physics/evenements-astres.md` § 1, « EVA ») :
//! l'utilisateur fait exploser une étoile, et lui seul (H-13). Le reste, la masse perdue et l'impulsion sont calculés
//! avec la masse à `t_e`.
//!
//! ```json
//! { "object": 0, "seed": 42 }
//! { "object": 0, "seed": 42, "chosen_speed_m_per_s": 270000.0, "chosen_direction": [0.0, 1.0, 0.0] }
//! ```
//!
//! À la création (`complete`), la charge utile reçoit `kick`, seule vitesse montrée, enregistrée et appliquée : tirée de
//! `seed` avec la réduction due à la retombée à la masse connue alors, ou saisie, jamais réduite. Le rejeu la lit, il ne
//! retire jamais. `record` (données de `docs/physics/effets-visuels.md` § 7, énergie reçue) est écrit par le monde à
//! l'application : les lecteurs la lisent sans recalcul, `apply` l'ignore.

use pandora_events::{
    ADVANCED_PROPERTY, BodyFate, Change, EventContext, EventError, EventKind, EventOutcome,
    EventType, OFF_MODEL_PROPERTY, REMNANT_PROPERTY, Remnant, Report, SystemCause, SystemMarks,
};
use pandora_model::{
    Category, DynamicsRole, Fidelity, MessageKey, ModelError, ModelId, Object, ObjectId,
    PropertyKey, Provenance, Quantity, StateVector, Unit, keys,
};
use pandora_sim::constants::{GM_SUN_NOMINAL_M3_PER_S2, SPEED_OF_LIGHT_M_PER_S};
use serde::{Deserialize, Serialize};

use super::supernova_record::received_by_bodies;
pub use super::supernova_record::{Received, Record};
use crate::bounds::{self, VELOCITY_MAX_OVER_C};
use crate::categories::Star;
use crate::end_of_life::{EndOfLife, ModelFate, Nature, Products, end_of_life, kick, remnant};
use crate::stellar;

/// `EventKind` du type.
pub const KIND: &str = "supernova";
/// Version du schéma de la charge utile.
pub const SCHEMA_VERSION: u32 = 1;
/// Titre du rapport.
pub const REPORT_TITLE: &str = "event-report-supernova";
/// Modèle des masses du reste et de la matière éjectée.
pub const MODEL_REMNANT: &str = "supernova-remnant-f12";

/// Mentions du rapport et de la prévision (TX-44 à TX-52).
pub mod mention {
    pub const ADVANCED: &str = "event-warning-supernova-advanced";
    pub const OFF_MODEL: &str = "event-warning-supernova-off-model";
    pub const BELOW_THRESHOLD: &str = "event-warning-supernova-below-threshold";
    pub const DIRECT_COLLAPSE: &str = "event-warning-supernova-direct-collapse";
    pub const FORCED_WIND: &str = "event-warning-supernova-forced-wind";
    pub const ESTIMATES: &str = "event-warning-supernova-estimates";
    pub const KICK_CHOSEN: &str = "event-warning-supernova-kick-chosen";
    pub const EXTRAPOLATED: &str = "event-warning-supernova-extrapolated";
    pub const BEYOND_MODEL: &str = "event-warning-supernova-beyond-model";
    pub const BLACK_HOLE: &str = "event-warning-supernova-black-hole";
}

/// Clés des valeurs du rapport ; les masses sont des GM.
pub mod item {
    pub const STAR_MASS: &str = "supernova-star-mass";
    pub const EJECTED_MASS: &str = "supernova-ejected-mass";
    pub const REMNANT_MASS: &str = "supernova-remnant-mass";
    pub const NEUTRINO_MASS: &str = "supernova-neutrino-mass";
    pub const KICK_SPEED: &str = "supernova-kick-speed";
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Supernova;

/// L'impulsion telle qu'elle s'applique.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kick {
    pub speed_m_per_s: f64,
    /// Unitaire, ICRF.
    pub direction: [f64; 3],
}

impl Kick {
    pub fn velocity_change_m_per_s(&self) -> [f64; 3] {
        self.direction.map(|n| self.speed_m_per_s * n)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Payload {
    pub object: u64,
    pub seed: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen_speed_m_per_s: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen_direction: Option<[f64; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kick: Option<Kick>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<Record>,
}

impl Payload {
    /// « Choisi par vous » : la vitesse ou la direction a été saisie.
    pub fn is_chosen(&self) -> bool {
        self.chosen_speed_m_per_s.is_some() || self.chosen_direction.is_some()
    }
}

/// Marque de l'événement (EF-59).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mark {
    /// Le modèle ne prévoit pas cette explosion.
    OffModel,
    /// Il la prévoit, mais plus tard.
    AdvancedByYou,
}

impl Mark {
    pub fn of(fate: ModelFate) -> Self {
        match fate {
            ModelFate::Explodes => Self::AdvancedByYou,
            ModelFate::BelowThreshold | ModelFate::DirectCollapse => Self::OffModel,
        }
    }
}

/// Ce que le formulaire lit avant de valider : le même calcul que l'application, sur les états affichés.
#[derive(Debug, Clone, PartialEq)]
pub struct Forecast {
    /// Masses, nature, îlot, extrapolation, `R_max`.
    pub end: EndOfLife,
    pub mark: Mark,
    pub kick: Kick,
    /// Faux sans reste : l'impulsion est tirée et enregistrée, mais ignorée.
    pub kick_applies: bool,
    pub chosen: bool,
    pub remnant_radius_m: Option<f64>,
    pub received: Vec<Received>,
    /// Mentions du rapport à venir.
    pub mentions: Vec<&'static str>,
}

/// « Forcer une supernova » : les étoiles, jamais un reste (spec 006, PO-2).
pub fn is_explodable(object: &Object) -> bool {
    object.category == Star.id()
}

/// Graine proposée par le formulaire : la même pour le même astre au même instant.
pub fn default_seed(object: ObjectId, t_tdb_s: f64) -> u64 {
    object.0.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ t_tdb_s.to_bits()
}

fn invalid(reason: &str) -> EventError {
    EventError::InvalidPayload(reason.to_owned())
}

fn parse(payload: &serde_json::Value) -> Result<Payload, EventError> {
    serde_json::from_value(payload.clone()).map_err(|e| EventError::InvalidPayload(e.to_string()))
}

fn quantity(object: &Object, key: &str) -> Option<f64> {
    object
        .properties
        .get(&PropertyKey::new(key))
        .map(|q| q.value_si)
        .filter(|v| v.is_finite() && *v > 0.0)
}

fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

fn check_speed(speed_m_per_s: f64) -> Result<(), EventError> {
    let limit = VELOCITY_MAX_OVER_C * SPEED_OF_LIGHT_M_PER_S;
    if speed_m_per_s.is_finite() && speed_m_per_s >= 0.0 && speed_m_per_s < limit {
        Ok(())
    } else {
        Err(EventError::OutOfBounds {
            quantity: "velocity".to_owned(),
            value: speed_m_per_s,
        })
    }
}

fn unit_vector(v: [f64; 3]) -> Result<[f64; 3], EventError> {
    let n = norm(v);
    if n.is_finite() && n > 0.0 {
        Ok(v.map(|x| x / n))
    } else {
        Err(invalid(
            "supernova : direction d'impulsion nulle ou non finie",
        ))
    }
}

/// Comme la rupture : la région de l'astre est en N-corps. Sans régions connues (relecture, import) : rien à refuser.
pub(super) fn check_dynamics(ctx: &EventContext<'_>, object: &Object) -> Result<(), EventError> {
    let elsewhere = ctx
        .states
        .regions()
        .iter()
        .any(|r| r.id == object.region && r.fidelity != Fidelity::NBody);
    if elsewhere {
        Err(EventError::RequiresNBody(object.id))
    } else {
        Ok(())
    }
}

/// Une étoile détruite ne doit pas être le dernier corps massif de sa région : refusé comme sa suppression.
fn check_not_alone(ctx: &EventContext<'_>, star: &Object) -> Result<(), EventError> {
    let another = ctx.objects.iter().any(|o| {
        o.id != star.id
            && o.region == star.region
            && ctx
                .categories
                .get(&o.category)
                .is_some_and(|c| c.dynamics_role() == DynamicsRole::Massive)
    });
    if another {
        Ok(())
    } else {
        Err(EventError::RemovesLastMassive(star.id))
    }
}

fn star<'a>(ctx: &EventContext<'a>, id: ObjectId) -> Result<(&'a Object, f64), EventError> {
    let object = ctx
        .objects
        .get(id)
        .ok_or(EventError::Model(ModelError::UnknownObject(id)))?;
    if !is_explodable(object) {
        return Err(invalid("supernova : étoiles seulement"));
    }
    let gm =
        quantity(object, keys::GM).ok_or_else(|| invalid("supernova : GM de l'étoile requis"))?;
    Ok((object, gm))
}

/// L'impulsion d'une saisie pour une étoile de GM `gm_m3_per_s2`.
fn kick_of(p: &Payload, gm_m3_per_s2: f64) -> Result<Kick, EventError> {
    let drawn = kick::draw(p.seed);
    let speed_m_per_s = match p.chosen_speed_m_per_s {
        Some(v) => v,
        None => {
            let reduction = end_of_life(stellar::to_solar_masses(gm_m3_per_s2)).kick_reduction;
            kick::speed_m_per_s(drawn.z, reduction)
        }
    };
    check_speed(speed_m_per_s)?;
    let direction = match p.chosen_direction {
        Some(v) => unit_vector(v)?,
        None => drawn.direction,
    };
    Ok(Kick {
        speed_m_per_s,
        direction,
    })
}

/// Le calcul sur les états à `t_e`, partagé par `apply`, les marques, l'enregistrement et la prévision.
struct Plan<'a> {
    object: &'a Object,
    end: EndOfLife,
    kick: Kick,
    chosen: bool,
    record: Record,
}

impl Plan<'_> {
    fn products(&self) -> &Products {
        &self.end.forced
    }

    fn remnant_gm(&self) -> f64 {
        self.products().remnant_solar * GM_SUN_NOMINAL_M3_PER_S2
    }
}

fn plan<'a>(ctx: &EventContext<'a>, p: &Payload) -> Result<Plan<'a>, EventError> {
    let id = ObjectId(p.object);
    let (object, gm) = star(ctx, id)?;
    check_dynamics(ctx, object)?;
    let kick = p
        .kick
        .ok_or_else(|| invalid("supernova : impulsion absente de l'événement"))?;
    let state: StateVector = ctx
        .states
        .state(id)
        .ok_or(EventError::Model(ModelError::UnknownObject(id)))?;
    let radius_m = quantity(object, keys::RADIUS)
        .ok_or_else(|| invalid("supernova : rayon de l'étoile requis"))?;
    let end = end_of_life(stellar::to_solar_masses(gm));
    let nature = end.forced.nature;
    let ejected = end.forced.ejected_solar * GM_SUN_NOMINAL_M3_PER_S2;
    if nature == Nature::Destroyed {
        check_not_alone(ctx, object)?;
    } else {
        // Vitesse totale après l'impulsion (EVA § 1.4) ; la position n'est pas saisie.
        let change = kick.velocity_change_m_per_s();
        let v = state.velocity_m_per_s;
        bounds::check_velocity(&std::array::from_fn(|k| v[k] + change[k]))?;
    }
    let record = Record {
        mu_before_m3_per_s2: gm,
        ejected_mu_m3_per_s2: ejected,
        remnant_mu_m3_per_s2: end.forced.remnant_solar * GM_SUN_NOMINAL_M3_PER_S2,
        neutrino_mu_m3_per_s2: end.forced.neutrino_solar * GM_SUN_NOMINAL_M3_PER_S2,
        region: object.region.0,
        radius_before_m: radius_m,
        position_before_m: state.position_m,
        velocity_before_m_per_s: state.velocity_m_per_s,
        nature,
        mark: Mark::of(end.fate),
        hydrogen_envelope_mu_m3_per_s2: None,
        received: received_by_bodies(ctx, object, state.position_m, end.max_radius_solar),
    };
    Ok(Plan {
        object,
        end,
        kick,
        chosen: p.is_chosen(),
        record,
    })
}

fn mentions(plan: &Plan<'_>) -> Vec<&'static str> {
    use mention::*;
    let mut out = vec![match Mark::of(plan.end.fate) {
        Mark::OffModel => OFF_MODEL,
        Mark::AdvancedByYou => ADVANCED,
    }];
    match plan.end.fate {
        ModelFate::BelowThreshold => out.push(BELOW_THRESHOLD),
        ModelFate::DirectCollapse => out.extend([DIRECT_COLLAPSE, FORCED_WIND]),
        ModelFate::Explodes => out.push(FORCED_WIND),
    }
    let nature = plan.products().nature;
    if nature != Nature::Destroyed {
        // TX-65 remplace TX-49 : jamais les deux.
        out.push(if plan.chosen { KICK_CHOSEN } else { ESTIMATES });
    }
    if plan.end.beyond_model {
        out.push(BEYOND_MODEL);
    } else if plan.end.extrapolated {
        out.push(EXTRAPOLATED);
    }
    if nature == Nature::BlackHole {
        out.push(BLACK_HOLE);
    }
    out
}

/// Prévision avant validation : la même fonction que la saisie puis l'application.
///
/// # Errors
/// Astre inconnu, qui n'est pas une étoile, sans GM ni rayon, hors N-corps, ou impulsion saisie hors bornes.
pub fn forecast(
    ctx: &EventContext<'_>,
    object: ObjectId,
    seed: u64,
    chosen_speed_m_per_s: Option<f64>,
    chosen_direction: Option<[f64; 3]>,
) -> Result<Forecast, EventError> {
    let mut payload = Payload {
        object: object.0,
        seed,
        chosen_speed_m_per_s,
        chosen_direction,
        kick: None,
        record: None,
    };
    let (_, gm) = star(ctx, object)?;
    payload.kick = Some(kick_of(&payload, gm)?);
    let plan = plan(ctx, &payload)?;
    let nature = plan.products().nature;
    Ok(Forecast {
        end: plan.end,
        mark: Mark::of(plan.end.fate),
        kick: plan.kick,
        kick_applies: nature != Nature::Destroyed,
        chosen: plan.chosen,
        remnant_radius_m: (nature != Nature::Destroyed)
            .then(|| remnant::values(nature, plan.remnant_gm()).radius_m),
        mentions: mentions(&plan),
        received: plan.record.received,
    })
}

fn changes(ctx: &EventContext<'_>, plan: &Plan<'_>) -> Result<Vec<Change>, EventError> {
    let id = plan.object.id;
    let nature = plan.products().nature;
    if nature == Nature::Destroyed {
        return Ok(vec![Change::RemoveObject { id }]);
    }
    let gm = plan.remnant_gm();
    let mut out = remnant::changes(plan.object, nature, gm, false)?;
    let property = |key: &str, value_si, unit, provenance| Change::SetProperty {
        id,
        key: PropertyKey::new(key),
        quantity: Quantity {
            value_si,
            unit,
            provenance,
        },
    };
    let estimated = Provenance::Estimated {
        model: ModelId(MODEL_REMNANT.to_owned()),
    };
    out.push(property(keys::GM, gm, Unit::M3PerS2, estimated));
    let mark = match Mark::of(plan.end.fate) {
        Mark::OffModel => OFF_MODEL_PROPERTY,
        Mark::AdvancedByYou => ADVANCED_PROPERTY,
    };
    for key in [REMNANT_PROPERTY, mark] {
        let created = Provenance::Created { event: ctx.event };
        out.push(property(key, 1.0, Unit::Dimensionless, created));
    }
    out.push(Change::Kick {
        id,
        velocity_change_m_per_s: plan.kick.velocity_change_m_per_s(),
    });
    Ok(out)
}

fn report(plan: &Plan<'_>) -> Report {
    let value = |key: &'static str, value_si: f64, unit| {
        (
            MessageKey::from_static(key),
            Quantity {
                value_si,
                unit,
                provenance: Provenance::Estimated {
                    model: ModelId(MODEL_REMNANT.to_owned()),
                },
            },
        )
    };
    let r = &plan.record;
    let mut items = vec![
        value(item::STAR_MASS, r.mu_before_m3_per_s2, Unit::M3PerS2),
        value(item::EJECTED_MASS, r.ejected_mu_m3_per_s2, Unit::M3PerS2),
    ];
    if r.nature != Nature::Destroyed {
        items.extend([
            value(item::REMNANT_MASS, r.remnant_mu_m3_per_s2, Unit::M3PerS2),
            value(item::NEUTRINO_MASS, r.neutrino_mu_m3_per_s2, Unit::M3PerS2),
            value(item::KICK_SPEED, plan.kick.speed_m_per_s, Unit::MPerS),
        ]);
    }
    Report {
        title: MessageKey::from_static(REPORT_TITLE),
        items,
        warnings: mentions(plan)
            .into_iter()
            .map(MessageKey::from_static)
            .collect(),
        system: None,
    }
}

impl EventType for Supernova {
    fn kind(&self) -> EventKind {
        EventKind(KIND.to_owned())
    }

    fn schema_version(&self) -> u32 {
        SCHEMA_VERSION
    }

    fn complete(
        &self,
        payload: serde_json::Value,
        ctx: &EventContext<'_>,
    ) -> Result<serde_json::Value, EventError> {
        let mut p = parse(&payload)?;
        let (object, gm) = star(ctx, ObjectId(p.object))?;
        check_dynamics(ctx, object)?;
        p.kick = Some(kick_of(&p, gm)?);
        p.record = None;
        // Saisie à l'instant des états lus : ce que l'application refuserait est refusé maintenant.
        if ctx.states.epoch_of_states() == Some(ctx.t_tdb_s) {
            plan(ctx, &p)?;
        }
        serde_json::to_value(p).map_err(|e| EventError::InvalidPayload(e.to_string()))
    }

    fn validate(
        &self,
        payload: &serde_json::Value,
        _ctx: &EventContext<'_>,
    ) -> Result<(), EventError> {
        let p = parse(payload)?;
        let kick = p
            .kick
            .ok_or_else(|| invalid("supernova : impulsion absente de l'événement"))?;
        check_speed(kick.speed_m_per_s)?;
        if (norm(kick.direction) - 1.0).abs() > 1.0e-9 || !norm(kick.direction).is_finite() {
            return Err(invalid("supernova : direction d'impulsion non unitaire"));
        }
        Ok(())
    }

    fn apply(
        &self,
        payload: &serde_json::Value,
        ctx: &EventContext<'_>,
    ) -> Result<EventOutcome, EventError> {
        self.validate(payload, ctx)?;
        let plan = plan(ctx, &parse(payload)?)?;
        Ok(EventOutcome {
            changes: changes(ctx, &plan)?,
            report: Some(report(&plan)),
        })
    }

    fn record(
        &self,
        payload: &serde_json::Value,
        ctx: &EventContext<'_>,
    ) -> Option<serde_json::Value> {
        let mut p = parse(payload).ok()?;
        p.record = Some(plan(ctx, &p).ok()?.record);
        serde_json::to_value(p).ok()
    }

    fn discard_record(&self, payload: &serde_json::Value) -> Option<serde_json::Value> {
        let mut p = parse(payload).ok()?;
        p.record.take()?;
        serde_json::to_value(p).ok()
    }

    fn system_marks(&self, payload: &serde_json::Value, ctx: &EventContext<'_>) -> SystemMarks {
        let Ok(plan) = parse(payload).and_then(|p| plan(ctx, &p)) else {
            return SystemMarks::default();
        };
        let fate = match plan.products().nature {
            Nature::Destroyed => BodyFate::Destroyed,
            Nature::NeutronStar => BodyFate::Remnant(Remnant::NeutronStar),
            Nature::BlackHole => BodyFate::Remnant(Remnant::BlackHole),
        };
        SystemMarks {
            cause: Some(SystemCause::Supernova),
            fates: vec![(plan.object.id, fate)],
        }
    }

    fn created_object_ids(&self, _payload: &serde_json::Value) -> Vec<u64> {
        Vec::new()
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
