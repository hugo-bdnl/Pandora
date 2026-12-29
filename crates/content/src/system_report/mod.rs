//! Calcul du rapport de système (EF-66 ; `docs/physics/evenements-astres.md` § 4, « EVA »). Fonctions pures de deux
//! instantanés : ni état ni hachage modifiés.
//!
//! Triggers : la cause déclarée par le type d'événement (supernova, rupture), sinon une étoile ajoutée ou retirée (dont
//! la fusion de deux étoiles). Chaque région est comparée seule : aucune force entre régions.

mod values;
mod verdicts;

use std::collections::{BTreeMap, BTreeSet};

use pandora_events::{
    BodyFate, BodyReport, Change, EventEnvelope, EventLog, SystemCause, SystemComparison,
    SystemMarks, SystemReport, SystemReporter, Verdict,
};
use pandora_model::{Object, ObjectId, ObjectStore, RegionId};
use serde_json::Value;

use self::verdicts::Side;
use crate::categories::black_hole::BLACK_HOLE_ID;
use crate::categories::debris_cluster::DEBRIS_CLUSTER_ID;
use crate::categories::is_stellar;
use crate::categories::neutron_star::NEUTRON_STAR_ID;
use crate::categories::star::STAR_ID;
use crate::events::{create, create_system, disruption, impact, remove, spawn, supernova};

/// Identifiant du Soleil dans `data/bodies/bodies.json` (`"id": 0`).
pub const SUN_OBJECT_ID: u64 = 0;

/// Catégories qui ont une ligne ; les autres sont comptées (EVA § 4 : « Astéroïdes, comètes : comptes »).
const LISTED_CATEGORIES: [&str; 7] = [
    STAR_ID,
    NEUTRON_STAR_ID,
    BLACK_HOLE_ID,
    "planet",
    "moon",
    "dwarf_planet",
    DEBRIS_CLUSTER_ID,
];

/// Étoile ou reste : ajoutés ou retirés, ils déclenchent un rapport.
fn is_star(object: &Object) -> bool {
    is_stellar(&object.category)
}

/// Le calcul enregistré par `builtin()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Reporter;

impl SystemReporter for Reporter {
    fn cause(
        &self,
        changes: &[Change],
        marks: &SystemMarks,
        objects: &ObjectStore,
    ) -> Option<SystemCause> {
        if marks.cause.is_some() {
            return marks.cause;
        }
        let added = changes
            .iter()
            .any(|c| matches!(c, Change::AddObject { object, .. } if is_star(object)));
        let removed = changes.iter().any(
            |c| matches!(c, Change::RemoveObject { id } if objects.get(*id).is_some_and(is_star)),
        );
        if added {
            Some(SystemCause::StarAdded)
        } else {
            removed.then_some(SystemCause::StarRemoved)
        }
    }

    fn report(&self, comparison: &SystemComparison<'_>) -> SystemReport {
        let subjects = subjects(comparison);
        let regions = regions_of(comparison, &subjects);
        let mut bodies: Vec<BodyReport> = Vec::new();
        let mut counted: BTreeMap<Verdict, u32> = BTreeMap::new();
        for region in regions {
            let before = Side::new(comparison.before, comparison.categories, region);
            let after = Side::new(comparison.after, comparison.categories, region);
            let ids: BTreeSet<ObjectId> = before.ids().chain(after.ids()).collect();
            for id in ids {
                let Some(object) = after.object(id).or_else(|| before.object(id)) else {
                    continue;
                };
                // Jamais de verdict déduit d'un état manquant.
                let unread =
                    |side: &Side<'_>| side.object(id).is_some() && side.state(id).is_none();
                if unread(&before) || unread(&after) {
                    continue;
                }
                let outcome = verdicts::of(&before, &after, comparison.fates, id);
                if LISTED_CATEGORIES.contains(&object.category.0.as_str()) {
                    bodies.push(values::row(
                        &before,
                        &after,
                        object,
                        outcome,
                        comparison.cause == SystemCause::OnDemand,
                    ));
                } else {
                    *counted.entry(outcome.verdict).or_insert(0) += 1;
                }
            }
        }
        SystemReport {
            cause: comparison.cause,
            subjects: subjects
                .iter()
                .filter_map(|id| {
                    let snapshot = [comparison.before, comparison.after]
                        .into_iter()
                        .find(|s| s.objects.get(*id).is_some())?;
                    snapshot.objects.get(*id).map(values::body_ref)
                })
                .collect(),
            from_tdb_s: comparison.before.t_tdb_s,
            to_tdb_s: comparison.after.t_tdb_s,
            bodies,
            counted,
        }
    }
}

/// Astres de l'événement : ceux des sorts déclarés (supernova, rupture), ou les étoiles apparues ou disparues.
fn subjects(c: &SystemComparison<'_>) -> Vec<ObjectId> {
    let stars_only_in = |a: &ObjectStore, b: &ObjectStore| -> Vec<ObjectId> {
        a.iter()
            .filter(|o| is_star(o) && b.get(o.id).is_none())
            .map(|o| o.id)
            .collect()
    };
    match c.cause {
        SystemCause::Supernova | SystemCause::Disruption => c
            .fates
            .iter()
            .filter(|(_, f)| !matches!(f, BodyFate::Fragment { .. }))
            .map(|(id, _)| *id)
            .collect(),
        SystemCause::StarAdded => stars_only_in(&c.after.objects, &c.before.objects),
        SystemCause::StarRemoved => stars_only_in(&c.before.objects, &c.after.objects),
        SystemCause::OnDemand => Vec::new(),
    }
}

/// Les régions des sujets pour le rapport d'un événement, toutes à la demande.
fn regions_of(c: &SystemComparison<'_>, subjects: &[ObjectId]) -> BTreeSet<RegionId> {
    let both = c.before.objects.iter().chain(c.after.objects.iter());
    if c.cause == SystemCause::OnDemand {
        return both.map(|o| o.region).collect();
    }
    both.filter(|o| subjects.contains(&o.id))
        .map(|o| o.region)
        .collect()
}

fn payload_u64(e: &EventEnvelope, field: &str) -> Option<u64> {
    e.payload.get(field).and_then(Value::as_u64)
}

fn payload_is(e: &EventEnvelope, field: &str, value: &str) -> bool {
    e.payload.get(field).and_then(Value::as_str) == Some(value)
}

/// Cet événement crée-t-il une étoile, et laquelle.
fn created_star(e: &EventEnvelope) -> Option<u64> {
    let creates = match e.kind.0.as_str() {
        create::KIND => payload_is(e, "body", "star"),
        spawn::KIND => payload_is(e, "kind", "star"),
        create_system::KIND => true,
        _ => false,
    };
    creates.then(|| payload_u64(e, "object")).flatten()
}

/// La cause du rapport que l'événement `event` a dû produire, lue au journal seul : pour dire « non disponible » un
/// rapport perdu (partie rechargée, EF-62 (4)). `None` : aucun.
pub fn expected_cause(event: &EventEnvelope, log: &EventLog) -> Option<SystemCause> {
    let is_star_id = |id: Option<u64>| {
        id.is_some_and(|id| id == SUN_OBJECT_ID || log.iter().any(|e| created_star(e) == Some(id)))
    };
    if created_star(event).is_some() {
        return Some(SystemCause::StarAdded);
    }
    if event.kind.0 == supernova::KIND {
        return Some(SystemCause::Supernova);
    }
    if event.kind.0 == disruption::KIND {
        return Some(SystemCause::Disruption);
    }
    let removed = match event.kind.0.as_str() {
        remove::KIND => payload_u64(event, "object"),
        impact::KIND => payload_u64(event, "projectile"),
        _ => None,
    };
    is_star_id(removed).then_some(SystemCause::StarRemoved)
}
