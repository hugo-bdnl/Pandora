//! Événement `spawn-body` (lot P6d1 ; EF-21 à EF-23, EF-19 ; plan-p6.md § P6d1) : crée un corps dans une région.
//!
//! Charge utile (version 1, champs inconnus refusés) :
//!
//! ```json
//! { "object": 4294967296, "kind": "meteor", "name": "Meteor", "region": 0,
//!   "mass_kg": 1.3e7, "radius_m": 1.5,
//!   "trajectory": { "frame": "barycentric", "state": { "position_m": [x, y, z], "velocity_m_per_s": [vx, vy, vz] } } }
//! ```
//!
//! `trajectory.frame` : `barycentric` (état saisi tel quel, repère local de la région), `relative` (état du corps
//! `reference` à `t_e` plus l'état saisi, même région, `TOL-29`) ou `aimed` (état rendu par la requête de visée
//! [`pandora_events::AimQuery`] : le projectile touche `target` à `impact_epoch_tdb_s`, EF-23) ou `visitor` (visiteur
//! interstellaire inventé, EF-39 : [`crate::creator::VisitorPath`], `kind` `meteor` ou `asteroid`).
//!
//! # Catégorie et rôle dynamique (C2 du plan, ADR-0011 point 2)
//! Il n'y a plus de catégorie `spawned` : un corps créé prend une catégorie existante, donc un seul rôle dynamique.
//! Planète : `planet`. Étoile : `star`. Météore ou astéroïde : `test_mass` sous [`MASSIVE_THRESHOLD_KG`], `asteroid`
//! (massif) à partir de ce seuil, borne comprise. Le type saisi (`kind`) ne vit que dans la charge utile et le nom.
//!
//! # Grandeurs écrites
//! Toutes `Created { event }`. Masse-test : `mass`, `radius`, `gm = G m` (le GM ne donne aucune gravité, EF-03 ; il est
//! la masse d'impact A5). Corps massif : `gm = G m` et `radius` seulement (aucune masse qui se périmerait quand
//! `modify-body` change le GM). Étoile : luminosité et température effective d'après
//! [`crate::stellar::star_values`] (EF-18), `Speculative` hors de 0,179 à 31 M☉ (EF-19).
//!
//! # Validation
//! `validate` : forme et bornes de [`crate::bounds`], nom de 1 à 64 caractères, `object >= first_runtime_object_id`,
//! masse d'un corps massif >= 1 kg (O-1), paramètres de visée (`b` dans [0 ; 0,9], vitesse finie dans ]0 ; 0,1 c[,
//! direction non nulle). Rien ne lit le monde : l'échec d'une visée n'est connu qu'à `apply`, où il est
//! [`EventError::AimFailed`] (l'événement est ignoré avec son motif, ADR-0021 règle 6 ; C19).
//!
//! # Avertissements (EF-19, C8)
//! Le monde ne passe pas les corps ajoutés comme « modifiés » à `massive_warnings` : l'événement émet lui-même ceux
//! qui ne dépendent que du corps créé (étoile hors domaine, corps non stellaire > 0,179 M☉, rayon sous
//! `2 mu / c^2`), plus `spawn-aim-massive-projectile-approximate` pour un projectile massif visé avec
//! `mu_p > AIM_MASSIVE_PROJECTILE_RATIO_MAX mu_T` (A4). Les clés `event-warning-*` sont celles de
//! `pandora_world::world_massive::warning`.
//!
//! `apply` est pur (ADR-0005) : il ne lit que la charge utile et le contexte.

use std::collections::BTreeMap;

use crate::bounds;
use crate::categories::{Asteroid, Planet, Star, TestMass};
use crate::creator::isolated::isolated_warnings;
use crate::creator::{VisitorPath, VisitorPose, check_visitor, pose_visitor};
use crate::stellar::{self, Domain};
use pandora_events::{
    AimQuery, Change, EventContext, EventError, EventKind, EventOutcome, EventType, Report,
};
use pandora_model::{
    Category, CategoryId, DerivedInput, MessageKey, ModelError, ModelId, Object, ObjectId,
    PropertyKey, Provenance, Quantity, QuantityRef, RegionId, StateVector, Unit, keys,
};
use pandora_sim::aim::{
    AIM_IMPACT_PARAMETER_MAX, AIM_MASSIVE_PROJECTILE_RATIO_MAX, AIM_SPAN_MAX_S, aim_geometry,
};
use pandora_sim::constants::{GRAVITATIONAL_CONSTANT_M3_PER_KG_S2, SPEED_OF_LIGHT_M_PER_S};
use pandora_sim::tidal::impact_mass_m3_per_s2;
use serde::{Deserialize, Serialize};

/// `EventKind` du type.
pub const KIND: &str = "spawn-body";
/// Version du schéma de la charge utile.
pub const SCHEMA_VERSION: u32 = 1;
/// Seuil masse-test / corps massif d'un météore ou d'un astéroïde, kg (modele-dynamique.md § Seuil masse-test / corps
/// massif, EF-21, confirmé le 2026-10-11) : sous le seuil masse-test, à partir du seuil (borne comprise) massif.
pub const MASSIVE_THRESHOLD_KG: f64 = 1.0e16;
/// Longueur maximale du nom, en caractères.
pub const NAME_MAX_CHARS: usize = 64;

/// Mention d'un projectile massif visé hors du domaine garanti de `TOL-24` (A4).
pub const MASSIVE_PROJECTILE_WARNING: &str = "spawn-aim-massive-projectile-approximate";
/// EF-19 condition 1 : étoile hors de 0,179 à 31 M☉.
const STAR_MASS_RANGE_WARNING: &str = "event-warning-star-mass-range";
/// EF-19 condition 5 : corps non stellaire de plus de 0,179 M☉.
const NONSTELLAR_GIANT_WARNING: &str = "event-warning-nonstellar-giant";
/// EF-19 condition 4 : rayon sous le rayon de Schwarzschild `2 mu / c^2`.
const SCHWARZSCHILD_WARNING: &str = "event-warning-radius-below-schwarzschild";
/// Titre du rapport.
const REPORT_TITLE: &str = "event-report-spawn";

#[derive(Debug, Clone, Copy, Default)]
pub struct SpawnBody;

/// Type saisi (EF-21).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SpawnKind {
    Meteor,
    Asteroid,
    Planet,
    Star,
}

/// Trajectoire initiale (EF-22, EF-23).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "frame", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Trajectory {
    /// État dans le repère local de la région, tel que saisi.
    Barycentric { state: StateVector },
    /// Translation : état du corps `reference` à `t_e` plus l'état saisi (`TOL-29`).
    Relative { reference: u64, state: StateVector },
    /// Tir visé : le projectile touche `target` à `impact_epoch_tdb_s` avec la vitesse et la direction d'arrivée données.
    Aimed {
        target: u64,
        impact_epoch_tdb_s: f64,
        impact_speed_m_per_s: f64,
        arrival_direction: [f64; 3],
        impact_parameter: f64,
        azimuth_rad: f64,
    },
    /// Visiteur interstellaire : l'état se déduit de la vitesse d'arrivée autour d'un centre (§ 3.2).
    Visitor(VisitorPath),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Payload {
    pub object: u64,
    pub kind: SpawnKind,
    pub name: String,
    pub region: u32,
    pub mass_kg: f64,
    pub radius_m: f64,
    pub trajectory: Trajectory,
}

/// Un corps de ce type et de cette masse est-il massif ? (EF-21)
pub fn is_massive(kind: SpawnKind, mass_kg: f64) -> bool {
    match kind {
        SpawnKind::Planet | SpawnKind::Star => true,
        SpawnKind::Meteor | SpawnKind::Asteroid => mass_kg >= MASSIVE_THRESHOLD_KG,
    }
}

fn category_of(kind: SpawnKind, massive: bool) -> CategoryId {
    match (kind, massive) {
        (SpawnKind::Star, _) => Star.id(),
        (SpawnKind::Planet, _) => Planet.id(),
        (_, true) => Asteroid.id(),
        (_, false) => TestMass.id(),
    }
}

fn invalid(reason: &str) -> EventError {
    EventError::InvalidPayload(reason.to_owned())
}

/// Lit et contrôle la forme et les bornes de la charge utile (sans lire le monde).
pub(crate) fn parse(payload: &serde_json::Value) -> Result<Payload, EventError> {
    let p: Payload = serde_json::from_value(payload.clone())
        .map_err(|e| EventError::InvalidPayload(e.to_string()))?;
    let name_chars = p.name.chars().count();
    if p.name.trim().is_empty() || name_chars > NAME_MAX_CHARS {
        return Err(invalid("nom de 1 à 64 caractères exigé"));
    }
    bounds::check_property(keys::MASS, p.mass_kg, Unit::Kg)?;
    bounds::check_property(keys::RADIUS, p.radius_m, Unit::M)?;
    if is_massive(p.kind, p.mass_kg) {
        bounds::check_property_for(true, keys::MASS, p.mass_kg, Unit::Kg)?;
    }
    match &p.trajectory {
        Trajectory::Barycentric { state } | Trajectory::Relative { state, .. } => {
            bounds::check_state(state)?;
        }
        Trajectory::Aimed { .. } => check_aim(&p.trajectory)?,
        Trajectory::Visitor(path) => {
            if !matches!(p.kind, SpawnKind::Meteor | SpawnKind::Asteroid) {
                return Err(invalid("visiteur : kind meteor ou asteroid exigé"));
            }
            check_visitor(path)?;
        }
    }
    Ok(p)
}

/// Paramètres d'une visée, bornes de la charge utile (A4) ; la durée `t_i - t_e` se vérifie à `apply`.
fn check_aim(trajectory: &Trajectory) -> Result<(), EventError> {
    let Trajectory::Aimed {
        impact_epoch_tdb_s,
        impact_speed_m_per_s,
        arrival_direction,
        impact_parameter,
        azimuth_rad,
        ..
    } = trajectory
    else {
        return Ok(());
    };
    let speed_max = bounds::VELOCITY_MAX_OVER_C * SPEED_OF_LIGHT_M_PER_S;
    if !(impact_speed_m_per_s.is_finite() && *impact_speed_m_per_s > 0.0) {
        return Err(invalid("vitesse d'impact finie et > 0 exigée"));
    }
    if *impact_speed_m_per_s >= speed_max {
        return Err(EventError::OutOfBounds {
            quantity: "velocity".to_owned(),
            value: *impact_speed_m_per_s,
        });
    }
    if !(0.0..=AIM_IMPACT_PARAMETER_MAX).contains(impact_parameter) {
        return Err(invalid("paramètre d'impact dans [0 ; 0,9] exigé"));
    }
    if !impact_epoch_tdb_s.is_finite()
        || aim_geometry(*arrival_direction, *impact_parameter, *azimuth_rad).is_none()
    {
        return Err(invalid(
            "instant d'impact fini, direction non nulle et azimut fini exigés",
        ));
    }
    Ok(())
}

fn check_object_id(p: &Payload, ctx: &EventContext<'_>) -> Result<(), EventError> {
    if p.object < ctx.first_runtime_object_id {
        return Err(invalid(
            "identifiant d'objet sous le premier identifiant d'exécution",
        ));
    }
    Ok(())
}

fn unknown(id: u64) -> EventError {
    EventError::Model(ModelError::UnknownObject(ObjectId(id)))
}

fn same_region(p: &Payload, other: &Object) -> Result<(), EventError> {
    if other.region == RegionId(p.region) {
        Ok(())
    } else {
        Err(invalid(
            "le corps créé doit être dans la région de sa référence ou de sa cible",
        ))
    }
}

/// État initial et avertissement éventuel de visée.
struct Resolved {
    state: StateVector,
    warnings: Vec<MessageKey>,
}

fn translate(reference: &StateVector, entered: &StateVector) -> StateVector {
    StateVector {
        position_m: std::array::from_fn(|k| reference.position_m[k] + entered.position_m[k]),
        velocity_m_per_s: std::array::from_fn(|k| {
            reference.velocity_m_per_s[k] + entered.velocity_m_per_s[k]
        }),
    }
}

fn resolve_relative(
    p: &Payload,
    ctx: &EventContext<'_>,
    reference: u64,
    entered: &StateVector,
) -> Result<StateVector, EventError> {
    let id = ObjectId(reference);
    let object = ctx.objects.get(id).ok_or_else(|| unknown(reference))?;
    same_region(p, object)?;
    let base = ctx.states.state(id).ok_or_else(|| unknown(reference))?;
    let state = translate(&base, entered);
    bounds::check_state(&state)?;
    Ok(state)
}

fn resolve_aimed(
    p: &Payload,
    ctx: &EventContext<'_>,
    massive: bool,
) -> Result<Resolved, EventError> {
    let Trajectory::Aimed {
        target,
        impact_epoch_tdb_s,
        impact_speed_m_per_s,
        arrival_direction,
        impact_parameter,
        azimuth_rad,
    } = &p.trajectory
    else {
        return Err(invalid("trajectoire visée attendue"));
    };
    let target_object = ctx
        .objects
        .get(ObjectId(*target))
        .ok_or_else(|| unknown(*target))?;
    same_region(p, target_object)?;
    let span_s = impact_epoch_tdb_s - ctx.t_tdb_s;
    if !(span_s > 0.0 && span_s <= AIM_SPAN_MAX_S) {
        return Err(invalid(
            "0 < t_i - t_e <= 1 année julienne exigé pour une visée",
        ));
    }
    let projectile_gm = if massive { gm_of(p.mass_kg) } else { 0.0 };
    let state = ctx.states.aimed_state(&AimQuery {
        target: ObjectId(*target),
        impact_epoch_tdb_s: *impact_epoch_tdb_s,
        impact_speed_m_per_s: *impact_speed_m_per_s,
        arrival_direction: *arrival_direction,
        impact_parameter: *impact_parameter,
        azimuth_rad: *azimuth_rad,
        projectile_radius_m: p.radius_m,
        projectile_gm_m3_per_s2: projectile_gm,
    })?;
    let mut warnings = Vec::new();
    if massive && exceeds_massive_ratio(target_object, projectile_gm) {
        warnings.push(MessageKey::from_static(MASSIVE_PROJECTILE_WARNING));
    }
    Ok(Resolved { state, warnings })
}

/// `mu_p > AIM_MASSIVE_PROJECTILE_RATIO_MAX mu_T` ; sans masse d'impact connue de la cible, pas d'avertissement.
fn exceeds_massive_ratio(target: &Object, projectile_gm: f64) -> bool {
    let value = |key: &str| {
        target
            .properties
            .get(&PropertyKey::new(key))
            .map_or(0.0, |q| q.value_si)
    };
    impact_mass_m3_per_s2(value(keys::GM), value(keys::MASS))
        .is_some_and(|mu_t| projectile_gm > AIM_MASSIVE_PROJECTILE_RATIO_MAX * mu_t)
}

fn gm_of(mass_kg: f64) -> f64 {
    GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * mass_kg
}

fn resolve(p: &Payload, ctx: &EventContext<'_>, massive: bool) -> Result<Resolved, EventError> {
    match &p.trajectory {
        Trajectory::Barycentric { state } => Ok(Resolved {
            state: *state,
            warnings: Vec::new(),
        }),
        Trajectory::Relative { reference, state } => Ok(Resolved {
            state: resolve_relative(p, ctx, *reference, state)?,
            warnings: Vec::new(),
        }),
        Trajectory::Aimed { .. } => resolve_aimed(p, ctx, massive),
        Trajectory::Visitor(path) => Ok(Resolved {
            state: pose(p, path, ctx, massive)?.state,
            warnings: Vec::new(),
        }),
    }
}

fn pose(
    p: &Payload,
    path: &VisitorPath,
    ctx: &EventContext<'_>,
    massive: bool,
) -> Result<VisitorPose, EventError> {
    pose_visitor(
        path,
        RegionId(p.region),
        ObjectId(p.object),
        p.mass_kg,
        massive,
        ctx,
    )
}

/// L'astre d'une charge utile de visiteur et son état posé : ce que `apply` écrirait (aperçu, G-6).
pub(crate) fn posed_visitor(
    p: &Payload,
    ctx: &EventContext<'_>,
) -> Result<(Object, VisitorPose), EventError> {
    let Trajectory::Visitor(path) = &p.trajectory else {
        return Err(invalid("trajectoire de visiteur attendue"));
    };
    let massive = is_massive(p.kind, p.mass_kg);
    let posed = pose(p, path, ctx, massive)?;
    Ok((build_object(p, ctx.event, massive), posed))
}

fn quantity(value_si: f64, unit: Unit, event: pandora_model::EventId) -> Quantity {
    Quantity {
        value_si,
        unit,
        provenance: Provenance::Created { event },
    }
}

/// Provenance de L et T d'une étoile créée : dérivée du GM dans le domaine, spéculative hors (EF-19, ADR-0012).
fn stellar_provenance(id: ObjectId, values: &stellar::StellarValues) -> Provenance {
    let model = ModelId(stellar::MODEL_ID.to_owned());
    if values.is_extrapolated() {
        Provenance::Speculative {
            model,
            reason: MessageKey::from_static(stellar::EXTRAPOLATED_REASON_KEY),
        }
    } else {
        Provenance::Derived {
            model,
            inputs: vec![DerivedInput::Quantity(QuantityRef {
                object: id,
                key: PropertyKey::new(keys::GM),
            })],
        }
    }
}

fn build_object(p: &Payload, event: pandora_model::EventId, massive: bool) -> Object {
    let id = ObjectId(p.object);
    let gm = gm_of(p.mass_kg);
    let mut properties = BTreeMap::new();
    let mut put = |key: &str, q: Quantity| {
        properties.insert(PropertyKey::new(key), q);
    };
    put(keys::GM, quantity(gm, Unit::M3PerS2, event));
    put(keys::RADIUS, quantity(p.radius_m, Unit::M, event));
    if !massive {
        put(keys::MASS, quantity(p.mass_kg, Unit::Kg, event));
    }
    if p.kind == SpawnKind::Star {
        let values = stellar::star_values(gm, None);
        let provenance = stellar_provenance(id, &values);
        for (key, value_si, unit) in [
            (keys::LUMINOSITY, values.luminosity_w, Unit::W),
            (
                keys::EFFECTIVE_TEMPERATURE,
                values.effective_temperature_k,
                Unit::K,
            ),
        ] {
            put(
                key,
                Quantity {
                    value_si,
                    unit,
                    provenance: provenance.clone(),
                },
            );
        }
    }
    Object {
        id,
        category: category_of(p.kind, massive),
        name: p.name.clone(),
        horizons_id: None,
        region: RegionId(p.region),
        provenance: Provenance::Created { event },
        state_provenance: Provenance::Created { event },
        properties,
    }
}

/// Avertissements EF-19 qui ne dépendent que du corps créé (C8) : étoile hors domaine, corps non stellaire géant,
/// rayon sous Schwarzschild. Aucun pour une masse-test.
fn body_warnings(p: &Payload, massive: bool) -> Vec<MessageKey> {
    let mut out = Vec::new();
    if !massive {
        return out;
    }
    let gm = gm_of(p.mass_kg);
    let solar = stellar::to_solar_masses(gm);
    if p.kind == SpawnKind::Star {
        if stellar::domain_of(solar) != Domain::Inside {
            out.push(MessageKey::from_static(STAR_MASS_RANGE_WARNING));
        }
    } else if solar > stellar::DOMAIN_MIN_SOLAR {
        out.push(MessageKey::from_static(NONSTELLAR_GIANT_WARNING));
    }
    let c2 = SPEED_OF_LIGHT_M_PER_S * SPEED_OF_LIGHT_M_PER_S;
    if p.radius_m < 2.0 * gm / c2 {
        out.push(MessageKey::from_static(SCHWARZSCHILD_WARNING));
    }
    out
}

impl EventType for SpawnBody {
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
        let p = parse(payload)?;
        check_object_id(&p, ctx)
    }

    fn apply(
        &self,
        payload: &serde_json::Value,
        ctx: &EventContext<'_>,
    ) -> Result<EventOutcome, EventError> {
        let p = parse(payload)?;
        check_object_id(&p, ctx)?;
        let massive = is_massive(p.kind, p.mass_kg);
        let resolved = resolve(&p, ctx, massive)?;
        let mut warnings = body_warnings(&p, massive);
        warnings.extend(resolved.warnings);
        let changes = vec![Change::AddObject {
            object: build_object(&p, ctx.event, massive),
            state: Some(resolved.state),
        }];
        warnings.extend(isolated_warnings(ctx, &changes));
        Ok(EventOutcome {
            changes,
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
        mut payload: serde_json::Value,
        first_free: u64,
    ) -> Result<(serde_json::Value, u64), EventError> {
        let next = first_free
            .checked_add(1)
            .ok_or_else(|| invalid("compteur d'identifiants épuisé"))?;
        payload
            .as_object_mut()
            .ok_or_else(|| invalid("charge utile : objet JSON exigé"))?
            .insert("object".to_owned(), first_free.into());
        Ok((payload, next))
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
