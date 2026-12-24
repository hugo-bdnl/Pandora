//! Un astre suivi ou sélectionné qu'un impact absorbe laisse sa place au survivant (CA-208), étoile et planète comprises.
//! Lu dans le journal : une suppression par l'utilisateur n'a pas de survivant et laisse la caméra libre.

use pandora_events::EventLog;
use pandora_model::{ObjectId, Selection};
use pandora_navigation::{CameraMode, CameraRig, NavTarget};
use pandora_ui::EventStatusesView;
use pandora_world::FrameState;

/// Événement de fusion (`content::events::impact`) : `projectile` est absorbé par `target`.
const KIND_IMPACT: &str = "impact";

fn shown(frame: &FrameState, id: ObjectId) -> bool {
    frame.objects.iter().any(|o| o.id == id)
}

/// L'astre que la caméra vise (orbite, suivi, vol).
fn followed(rig: &CameraRig) -> Option<ObjectId> {
    match rig.mode() {
        CameraMode::Orbit { target }
        | CameraMode::Follow { target }
        | CameraMode::FlyTo { target } => Some(target),
        CameraMode::Free => None,
    }
}

/// L'astre visé par la caméra, sinon sélectionné, que l'image ne contient plus. L'appelant relit alors le journal tout de
/// suite : lu à sa cadence, il peut ignorer encore l'impact que l'image montre, et la caméra serait lâchée.
pub fn lost_body(
    rig: &CameraRig,
    selected: Option<Selection>,
    frame: &FrameState,
) -> Option<ObjectId> {
    let selected = match selected {
        Some(Selection::Object(id)) => Some(id),
        _ => None,
    };
    [followed(rig), selected]
        .into_iter()
        .flatten()
        .find(|id| !shown(frame, *id))
}

/// Le corps présent dans l'image qui a absorbé `lost`, au bout de la chaîne des fusions déjà atteintes à la date de
/// l'image. `None` : `lost` est encore là, ou n'a été absorbé par rien.
pub fn survivor_of(
    lost: ObjectId,
    frame: &FrameState,
    log: &EventLog,
    statuses: &EventStatusesView,
) -> Option<ObjectId> {
    if shown(frame, lost) {
        return None;
    }
    let absorbed_by = |id: ObjectId| {
        log.iter()
            .filter(|e| e.kind.0 == KIND_IMPACT && e.epoch_tdb_s <= frame.t_tdb_s)
            .filter(|e| !statuses.skipped.contains_key(&e.id))
            .find(|e| e.payload.get("projectile").and_then(|v| v.as_u64()) == Some(id.0))
            .and_then(|e| e.payload.get("target")?.as_u64())
            .map(ObjectId)
    };
    let mut current = lost;
    // Au plus une fusion par événement : la chaîne est bornée.
    for _ in 0..log.len() {
        current = absorbed_by(current)?;
        if shown(frame, current) {
            return Some(current);
        }
    }
    None
}

/// Caméra et sélection de l'image `frame` (cibles `targets`), à appeler avant le pas de la caméra.
pub fn hand_over(
    rig: &CameraRig,
    selected: Option<Selection>,
    frame: &FrameState,
    targets: &[NavTarget],
    log: &EventLog,
    statuses: &EventStatusesView,
) -> (CameraRig, Option<Selection>) {
    let survivor = |id| survivor_of(id, frame, log, statuses);
    let selected = match selected {
        Some(Selection::Object(id)) => Some(Selection::Object(survivor(id).unwrap_or(id))),
        other => other,
    };
    let rig = match followed(rig).and_then(|lost| Some((lost, survivor(lost)?))) {
        Some((lost, heir)) => rig.hand_over(lost, heir, targets),
        None => rig.clone(),
    };
    (rig, selected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pandora_coords::{UniversePos, glam::DQuat};
    use pandora_events::{EventEnvelope, EventKind, EventOrigin};
    use pandora_model::{CategoryId, EventId, RenderHint};
    use pandora_ui::SkipView;
    use pandora_world::ObjectSample;
    use serde_json::json;

    fn frame(t_tdb_s: f64, ids: &[u64]) -> FrameState {
        let sample = |&id: &u64| ObjectSample {
            id: ObjectId(id),
            position: UniversePos::ORIGIN,
            radius_m: 1.0,
            orientation: DQuat::IDENTITY,
            category: CategoryId::new("planet"),
            horizons_id: None,
            hint: RenderHint::Point,
            emission: None,
            tint: None,
        };
        FrameState {
            t_tdb_s,
            objects: ids.iter().map(sample).collect(),
            test_mass_positions: Vec::new(),
            fidelity_by_region: Vec::new(),
        }
    }

    fn impact(id: u64, target: u64, projectile: u64) -> EventEnvelope {
        EventEnvelope {
            id: EventId(id),
            seq: id,
            epoch_tdb_s: 10.0 * id as f64,
            kind: EventKind(KIND_IMPACT.to_owned()),
            schema_version: 1,
            origin: EventOrigin::Simulation,
            payload: json!({"target": target, "projectile": projectile}),
        }
    }

    #[test]
    fn the_survivor_follows_two_merges_but_no_skipped_nor_future_one() {
        // 1 est absorbé par 2 (t = 10), puis 2 par 3 (t = 20).
        let log =
            EventLog::from_envelopes(vec![impact(1, 2, 1), impact(2, 3, 2)]).expect("journal");
        let none = EventStatusesView::default();
        let of = |frame: &FrameState, statuses| survivor_of(ObjectId(1), frame, &log, statuses);
        assert_eq!(of(&frame(25.0, &[3]), &none), Some(ObjectId(3)), "chaîne");
        let mut skipped = EventStatusesView::default();
        skipped.skipped.insert(
            EventId(1),
            SkipView {
                key: pandora_model::MessageKey::from_static("x"),
                args: Vec::new(),
            },
        );
        assert_eq!(of(&frame(25.0, &[3]), &skipped), None, "événement ignoré");
        assert_eq!(of(&frame(5.0, &[3]), &none), None, "avant l'impact");
    }
}
