//! Système isolé, loin du Soleil (E2.1 lot 5, ADR-0030) : distance minimale (CRA § 8, `docs/physics/creation-astres.md`)
//! et masse d'une région. `create-system`, les avertissements des ajouts et le formulaire appellent ces fonctions.

pub use pandora_events::MAX_CREATED_REGIONS;
use pandora_events::{Change, EventContext};
use pandora_model::{DynamicsRole, MessageKey, Object, ObjectId, RegionId, keys};
use pandora_sim::constants::{AU_M, GM_SUN_NOMINAL_M3_PER_S2};
use pandora_sim::det_math::cbrt;

use super::values::value_of;

/// Distance minimale au Soleil (et entre deux systèmes isolés) jusqu'à 12 M☉ : 5 × 10⁴ au (CRA § 8).
pub const ISOLATED_MIN_DISTANCE_M: f64 = 50_000.0 * AU_M;
/// Distance maximale au Soleil : 9 × 10⁴ au (ADR-0030 point 5).
pub const ISOLATED_MAX_DISTANCE_M: f64 = 90_000.0 * AU_M;
/// Masse du système, en M☉, au-delà de laquelle le minimum croît comme `M^(1/3)` (CRA § 8).
pub const ISOLATED_REFERENCE_SOLAR_MASSES: f64 = 12.0;
/// TX-13 (spec 005 § 6).
pub const NEGLECTED_ATTRACTION_WARNING: &str = "ui-creator-tx13";

/// `d_min(M) = 5 × 10⁴ au × max(1, (M / 12)^(1/3))`, M en M☉ (CRA § 8), sans écrêtage.
pub fn isolated_minimum_distance_m(solar_masses: f64) -> f64 {
    ISOLATED_MIN_DISTANCE_M * cbrt(solar_masses / ISOLATED_REFERENCE_SOLAR_MASSES).max(1.0)
}

/// Distance exigée à la création : le minimum, ramené à 9 × 10⁴ au quand aucune place ne le respecte.
pub fn isolated_required_distance_m(solar_masses: f64) -> f64 {
    isolated_minimum_distance_m(solar_masses).min(ISOLATED_MAX_DISTANCE_M)
}

pub(crate) fn length_m(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn gm_of(object: &Object) -> f64 {
    value_of(object, keys::GM).unwrap_or(0.0)
}

fn is_massive(ctx: &EventContext<'_>, object: &Object) -> bool {
    ctx.categories
        .get(&object.category)
        .is_some_and(|c| c.dynamics_role() == DynamicsRole::Massive)
}

/// Masse de la région en M☉, `changes` appliqués : tous ses corps massifs, ceux ajoutés ou modifiés compris.
pub(crate) fn region_solar_masses(
    ctx: &EventContext<'_>,
    region: RegionId,
    changes: &[Change],
) -> f64 {
    let new_gm = |id: ObjectId| {
        changes.iter().rev().find_map(|c| match c {
            Change::SetProperty {
                id: target,
                key,
                quantity,
            } if *target == id && key.0 == keys::GM => Some(quantity.value_si),
            _ => None,
        })
    };
    let existing: f64 = ctx
        .objects
        .iter()
        .filter(|o| o.region == region && is_massive(ctx, o))
        .map(|o| new_gm(o.id).unwrap_or_else(|| gm_of(o)))
        .fold(0.0, |a, b| a + b);
    let added: f64 = changes
        .iter()
        .filter_map(|c| match c {
            Change::AddObject { object, .. }
                if object.region == region && is_massive(ctx, object) =>
            {
                Some(gm_of(object))
            }
            _ => None,
        })
        .fold(0.0, |a, b| a + b);
    (existing + added) / GM_SUN_NOMINAL_M3_PER_S2
}

/// Le minimum d'une région isolée placée à `offset_m` du Soleil et de masse `solar_masses` est-il dépassé, contre le Soleil
/// ou contre un autre système (avec la plus grande des deux masses) ?
pub(crate) fn above_threshold(
    ctx: &EventContext<'_>,
    region: RegionId,
    offset_m: [f64; 3],
    solar_masses: f64,
) -> bool {
    // Tolérance d'arrondi de la position relue : bien sous `TOL-86` (a).
    let slack = 1.0 - 1.0e-12;
    if length_m(offset_m) < slack * isolated_minimum_distance_m(solar_masses) {
        return true;
    }
    ctx.states
        .regions()
        .iter()
        .filter(|r| r.id != region && r.id != RegionId(0))
        .any(|r| {
            ctx.states.region_offset_m(r.id).is_some_and(|other| {
                let d = length_m(std::array::from_fn(|k| offset_m[k] - other[k]));
                let m = solar_masses.max(region_solar_masses(ctx, r.id, &[]));
                d < slack * isolated_minimum_distance_m(m)
            })
        })
}

/// TX-13 quand `changes` ajoutent ou alourdissent un corps d'une région isolée au point de dépasser son minimum : la région
/// ne bouge pas, l'événement n'est pas refusé (CRA § 8, D27).
pub(crate) fn isolated_warnings(ctx: &EventContext<'_>, changes: &[Change]) -> Vec<MessageKey> {
    let region = changes.iter().find_map(|c| match c {
        Change::AddObject { object, .. } => Some(object.region),
        Change::SetProperty { id, key, .. } if key.0 == keys::GM => {
            ctx.objects.get(*id).map(|o| o.region)
        }
        _ => None,
    });
    let Some(region) = region.filter(|r| *r != RegionId(0)) else {
        return Vec::new();
    };
    let Some(offset) = ctx.states.region_offset_m(region) else {
        return Vec::new();
    };
    let mass = region_solar_masses(ctx, region, changes);
    if above_threshold(ctx, region, offset, mass) {
        vec![MessageKey::from_static(NEGLECTED_ATTRACTION_WARNING)]
    } else {
        Vec::new()
    }
}
