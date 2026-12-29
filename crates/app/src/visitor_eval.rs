//! Évaluation de la saisie d'un visiteur (EF-39) sur une vue publiée du monde : la charge utile de `spawn-body`, les
//! avertissements et l'aperçu viennent de `pandora_content::creator::evaluate_visitor`, la fonction de la pose. Aucune
//! loi ici.

use std::sync::Arc;

use pandora_content::creator::{
    CentreRef, PosedBody, VisitorPath, evaluate_visitor, pose_visitor, visitor_mass_kg,
};
use pandora_content::events::spawn::{SpawnKind, Trajectory};
use pandora_events::{EventContext, EventError, Registries};
use pandora_model::{ObjectId, PropertyKey, RegionId, keys};
use pandora_ui::{VisitorAnswer, VisitorAssessment, VisitorCentre, VisitorDraft, VisitorRefusal};
use pandora_world::PublishView;
use serde_json::{Value, json};

use crate::creator_eval::with_context;
use crate::creator_preview::{OrbitPreview, PreviewCentre};
use crate::preview_bridge::gm_of;

/// Segments de la trajectoire tracée, de part et d'autre du passage au plus près.
const HALF_SEGMENTS: i32 = 256;
/// Étalement des instants : serrés près du passage, où la courbure est.
const SPREAD: f64 = 4.0;
/// La trajectoire est tracée jusqu'à dix fois la distance minimale, et au moins 5 au (convention d'affichage).
const DRAWN_PERIAPSIDES: f64 = 10.0;
const DRAWN_MIN_M: f64 = 5.0 * 149_597_870_700.0;
/// Et au-delà de l'astre lui-même.
const BEYOND_BODY: f64 = 1.2;

fn path_of(draft: &VisitorDraft) -> VisitorPath {
    VisitorPath {
        center: match draft.centre {
            VisitorCentre::Body(a) => CentreRef::Body(a.0),
            VisitorCentre::Pair(a, b) => CentreRef::Pair(a.0, b.0),
        },
        v_inf_m_per_s: draft.v_inf_m_per_s,
        source_longitude_rad: draft.source_longitude_rad,
        source_latitude_rad: draft.source_latitude_rad,
        periapsis_m: draft.periapsis_m,
        passage_tdb_s: draft.passage_tdb_s,
        side_rad: draft.side_rad,
    }
}

/// La charge utile de `spawn-body` (le monde attribue `object`). Au niveau des données, le visiteur est un astéroïde :
/// sa masse seule décide s'il est massif.
fn payload_of(draft: &VisitorDraft) -> Result<Value, serde_json::Error> {
    let trajectory = serde_json::to_value(Trajectory::Visitor(path_of(draft)))?;
    Ok(json!({
        "kind": serde_json::to_value(SpawnKind::Asteroid)?,
        "name": draft.name,
        "region": draft.region,
        "mass_kg": visitor_mass_kg(draft.diameter_m, draft.density_kg_per_m3),
        "radius_m": 0.5 * draft.diameter_m,
        "trajectory": trajectory,
    }))
}

fn refusal_of(error: &EventError) -> VisitorRefusal {
    match error {
        EventError::VisitorTooSlow { .. } => VisitorRefusal::TooSlow,
        EventError::OutOfBounds { .. } => VisitorRefusal::OutOfBounds,
        other => {
            log::debug!("visiteur refusé : {other:?}");
            VisitorRefusal::Unavailable
        }
    }
}

/// État du centre dans sa région : le corps, ou le barycentre de la paire.
fn centre_position(centre: VisitorCentre, ctx: &EventContext<'_>) -> Option<[f64; 3]> {
    let position = |id: ObjectId| ctx.states.state(id).map(|s| s.position_m);
    match centre {
        VisitorCentre::Body(id) => position(id),
        VisitorCentre::Pair(a, b) => {
            let gm = |id| ctx.objects.get(id).and_then(gm_of);
            let (ga, gb) = (gm(a)?, gm(b)?);
            let (pa, pb) = (position(a)?, position(b)?);
            Some(std::array::from_fn(|k| {
                (ga * pa[k] + gb * pb[k]) / (ga + gb)
            }))
        }
    }
}

/// Instants tracés, en secondes depuis le passage au plus près : serrés autour de lui, jusqu'à dix distances
/// minimales (au moins 5 au) et au-delà de l'astre, à `since_s` du passage.
pub(crate) fn instants(periapsis_m: f64, v_inf_m_per_s: f64, since_s: f64) -> Vec<f64> {
    let reach = (DRAWN_PERIAPSIDES * periapsis_m).max(DRAWN_MIN_M);
    let span = (reach / v_inf_m_per_s).max(BEYOND_BODY * since_s.abs());
    (-HALF_SEGMENTS..=HALF_SEGMENTS)
        .map(|k| {
            let u = f64::from(k) / f64::from(HALF_SEGMENTS);
            span * (SPREAD * u).sinh() / SPREAD.sinh()
        })
        .collect()
}

/// Les corps du centre d'une trajectoire : un, ou les deux d'une paire.
pub(crate) fn centre_of(centre: CentreRef) -> (ObjectId, Option<ObjectId>) {
    match centre {
        CentreRef::Body(a) => (ObjectId(a), None),
        CentreRef::Pair(a, b) => (ObjectId(a), Some(ObjectId(b))),
    }
}

/// La trajectoire : la position que la pose donnerait à d'autres instants, rapportée au centre. Ligne ouverte.
fn preview_of(
    draft: &VisitorDraft,
    body: &PosedBody,
    massive: bool,
    ctx: &EventContext<'_>,
) -> Option<OrbitPreview> {
    let centre = centre_position(draft.centre, ctx)?;
    let relative = |p: [f64; 3]| std::array::from_fn(|k| p[k] - centre[k]);
    let mass_kg = visitor_mass_kg(draft.diameter_m, draft.density_kg_per_m3);
    let path = path_of(draft);
    let since_now = ctx.t_tdb_s - draft.passage_tdb_s;
    let points: Vec<[f64; 3]> = instants(draft.periapsis_m, draft.v_inf_m_per_s, since_now)
        .into_iter()
        .filter_map(|since| {
            // Même pose, le passage déplacé : l'astre à `since` de son passage.
            let moved = VisitorPath {
                passage_tdb_s: ctx.t_tdb_s - since,
                ..path
            };
            pose_visitor(
                &moved,
                RegionId(draft.region),
                body.object.id,
                mass_kg,
                massive,
                ctx,
            )
            .ok()
            .map(|p| relative(p.state.position_m))
        })
        .collect();
    let radius = body
        .object
        .properties
        .get(&PropertyKey::new(keys::RADIUS))
        .map_or(0.0, |q| q.value_si);
    Some(OrbitPreview {
        revision: 0,
        centre: match draft.centre {
            VisitorCentre::Body(id) => PreviewCentre::Body(id),
            VisitorCentre::Pair(a, b) => PreviewCentre::Pair(a, b),
        },
        closed: false,
        points_from_centre_m: Arc::from(points),
        body_from_centre_m: relative(body.state.position_m),
        body_radius_m: radius,
    })
}

/// Évalue la saisie ; l'aperçu n'existe que pour une saisie admise.
pub fn evaluate_visitor_draft(
    draft: &VisitorDraft,
    ctx: &EventContext<'_>,
) -> (VisitorAnswer, Option<OrbitPreview>) {
    let answer = |result| VisitorAnswer {
        revision: draft.revision,
        result,
    };
    let Ok(payload) = payload_of(draft) else {
        return (answer(Err(VisitorRefusal::Unavailable)), None);
    };
    let evaluated = match evaluate_visitor(&payload, ctx) {
        Ok(evaluated) => evaluated,
        Err(error) => return (answer(Err(refusal_of(&error))), None),
    };
    let evaluation = &evaluated.evaluation;
    let preview = preview_of(draft, &evaluation.body, evaluated.massive, ctx);
    let assessment = VisitorAssessment {
        payload,
        at_displayed_date: false,
        impact_with: evaluated.pose.impact_expected,
        body: Some(evaluation.body.object.id),
        unstable: evaluation
            .stability
            .warnings
            .iter()
            .map(|w| (w.criterion as u8 + 1, w.bodies.clone()))
            .collect(),
        not_evaluated: !evaluation.stability.not_evaluated.is_empty(),
        warns_slowdown: evaluation.warns_slowdown,
        years_per_s: evaluation.years_per_s,
        intruded_systems: evaluation.intruded_systems.clone(),
    };
    (answer(Ok(assessment)), preview)
}

/// Évalue la saisie à la date de l'événement quand l'état du centre y est connu de la vue. Sinon à la date affichée,
/// comme le formulaire d'astre, en le disant : un refus qui dépend de la date (bornes) n'est alors pas opposé, l'hôte
/// jugera à la date.
pub fn evaluate_visitor_at(
    draft: &VisitorDraft,
    view: &PublishView,
    registries: &Arc<Registries>,
    displayed_tdb_s: f64,
) -> (VisitorAnswer, Option<OrbitPreview>) {
    if let Some(t) = draft.event_tdb_s {
        let dated = with_context(view, registries, t, |ctx| {
            centre_position(draft.centre, ctx).map(|_| evaluate_visitor_draft(draft, ctx))
        });
        if let Some(out) = dated {
            return out;
        }
    }
    let (answer, preview) = with_context(view, registries, displayed_tdb_s, |ctx| {
        evaluate_visitor_draft(draft, ctx)
    });
    if draft.event_tdb_s.is_none() {
        return (answer, preview);
    }
    let result = match answer.result {
        Ok(assessment) => Ok(VisitorAssessment {
            at_displayed_date: true,
            ..assessment
        }),
        Err(VisitorRefusal::OutOfBounds) => payload_of(draft)
            .map(|payload| VisitorAssessment {
                payload,
                at_displayed_date: true,
                ..VisitorAssessment::default()
            })
            .map_err(|_| VisitorRefusal::Unavailable),
        Err(refusal) => Err(refusal),
    };
    (VisitorAnswer { result, ..answer }, preview)
}
