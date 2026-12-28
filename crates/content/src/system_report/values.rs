//! Valeurs d'un astre avant et après (EVA § 4) : hôte, distance, éléments osculateurs sur l'écliptique J2000 ou `v∞`,
//! température d'équilibre (`creation-astres.md` § 3).

use pandora_events::{BodyRef, BodyReport, BodyValues, Elements, Motion, Temperature};
use pandora_model::emission::EmissionModel;
use pandora_model::{Object, ObjectId, PropertyKey, keys};
use pandora_sim::elements_from_state;

use super::verdicts::{Outcome, Side, norm, sub};
use crate::bond_albedo;
use crate::categories::star::STAR_ID;
use crate::creator::{ReferencePlane, equilibrium_temperature_k, reference_basis};

pub(super) fn body_ref(object: &Object) -> BodyRef {
    BodyRef {
        id: object.id,
        name: object.name.clone(),
        horizons_id: object.horizons_id.clone(),
    }
}

pub(super) fn row(
    before: &Side<'_>,
    after: &Side<'_>,
    object: &Object,
    outcome: Outcome,
    on_demand: bool,
) -> BodyReport {
    let id = object.id;
    let held = host_of(before, id, &[], &[]);
    let companions = if before.is_star(id) {
        before.companions(id)
    } else {
        Vec::new()
    };
    let mut after_values = of(after, id, &held, &companions);
    if let Some(values) = after_values.as_mut()
        && !on_demand
        && let Some(motion) = vanished_star(before, after, id)
    {
        values.motion = motion;
    }
    BodyReport {
        body: body_ref(object),
        region: object.region,
        category: object.category.clone(),
        verdict: outcome.verdict,
        also_released: outcome.also_released,
        note: outcome.note,
        remnant: outcome.remnant,
        before: of(before, id, &[], &[]),
        after: after_values,
    }
}

/// Hôte dont les éléments sont montrés, membres dans l'ordre des sommes. `former` : hôte d'avant ; `companions` :
/// anciennes compagnes d'une étoile.
fn host_of(
    side: &Side<'_>,
    id: ObjectId,
    former: &[ObjectId],
    companions: &[ObjectId],
) -> Vec<ObjectId> {
    let host = side.host(id);
    if !host.is_empty() {
        return host;
    }
    let groups = side.star_groups(id);
    let closest = side.closest_of(id, groups.iter().cloned());
    if let Some((group, energy)) = &closest
        && *energy < 0.0
    {
        // La règle « le plus lourd n'a pas d'orbite à montrer » ne vaut que lié ou seul.
        return if side.is_heaviest(id) {
            Vec::new()
        } else {
            group.clone()
        };
    }
    // Non lié : `v∞` face aux anciennes compagnes d'une étoile, à l'ancien hôte d'une planète, sinon au plus proche.
    if !companions.is_empty() {
        let holding = groups
            .into_iter()
            .filter(|g| g.iter().any(|s| companions.contains(s)));
        return side
            .closest_of(id, holding)
            .map_or_else(Vec::new, |(g, _)| g);
    }
    let same = |g: &&Vec<ObjectId>| g.len() == former.len() && g.iter().all(|s| former.contains(s));
    match groups.iter().find(same) {
        Some(group) => group.clone(),
        None => closest.map_or_else(Vec::new, |(g, _)| g),
    }
}

/// « Plus aucune étoile » (EVA § 4) : vitesse d'une planète face à son hôte d'avant, disparu.
fn vanished_star(before: &Side<'_>, after: &Side<'_>, id: ObjectId) -> Option<Motion> {
    if after.has_star() || !before.has_star() || before.is_star(id) || !after.host(id).is_empty() {
        return None;
    }
    // Une lune affranchie remonte à l'hôte stellaire de sa planète.
    let mut host = host_of(before, id, &[], &[]);
    for _ in 0..2 {
        if host.is_empty() || before.all_stars(&host) {
            break;
        }
        host = host_of(before, host[0], &[], &[]);
    }
    if !before.all_stars(&host) {
        return None;
    }
    let (body, (centre, _)) = (after.state(id)?, before.centre(&host)?);
    Some(Motion::VanishedStar {
        speed_m_per_s: norm(sub(body.velocity_m_per_s, centre.velocity_m_per_s)),
        host: refs(before, &host),
    })
}

/// Par identifiant : deux hôtes de mêmes membres se comparent égaux.
fn refs(side: &Side<'_>, ids: &[ObjectId]) -> Vec<BodyRef> {
    let mut out: Vec<BodyRef> = ids
        .iter()
        .filter_map(|&id| side.object(id).map(body_ref))
        .collect();
    out.sort_by_key(|r| r.id);
    out
}

/// Mouvement autour du centre des corps `host`. Le signe de `ε` décide : `v∞` si `ε ≥ 0`, sinon l'ellipse à deux corps
/// autour du barycentre, ou « orbite non calculée ».
fn motion(side: &Side<'_>, id: ObjectId, host: &[ObjectId]) -> (Option<f64>, Motion) {
    let (Some(body), Some((centre, gm))) = (side.state(id), side.centre(host)) else {
        return (None, Motion::None);
    };
    let r = sub(body.position_m, centre.position_m);
    let v = sub(body.velocity_m_per_s, centre.velocity_m_per_s);
    let distance = norm(r);
    let mu = gm + side.gm(id);
    let speed = norm(v);
    let two_body = 0.5 * speed * speed - mu / distance;
    let energy = if side.all_stars(host) {
        side.energy(id, host).unwrap_or(two_body)
    } else {
        two_body
    };
    if energy >= 0.0 {
        let v_inf_m_per_s = (2.0 * energy).sqrt();
        return (Some(distance), Motion::Unbound { v_inf_m_per_s });
    }
    let (_, ecliptic) = reference_basis(ReferencePlane::EclipticJ2000, None);
    let found = elements_from_state(
        ecliptic.to_plane(r),
        ecliptic.to_plane(v),
        mu,
        side.snapshot.t_tdb_s,
    );
    let motion = found.map_or(Motion::NotComputed, |el| {
        Motion::Bound(Elements {
            semi_major_axis_m: el.a_m,
            eccentricity: el.e,
            inclination_rad: el.i_rad,
            period_s: 2.0 * std::f64::consts::PI * (el.a_m * el.a_m * el.a_m / mu).sqrt(),
            periapsis_m: el.a_m * (1.0 - el.e),
            mu_m3_per_s2: mu,
        })
    });
    (Some(distance), motion)
}

fn temperature(side: &Side<'_>, object: &Object) -> Temperature {
    let t_tdb_s = side.snapshot.t_tdb_s;
    if object.category.0 == STAR_ID {
        return EmissionModel::of(object).map_or(Temperature::NoEmission, |m| {
            Temperature::Effective(m.at(t_tdb_s).effective_temperature_k)
        });
    }
    let Some(at) = side.state(object.id).map(|s| s.position_m) else {
        return Temperature::NoLuminousStar;
    };
    let stars: Vec<_> = side
        .emitters
        .iter()
        .filter(|(id, _, _)| *id != object.id)
        .map(|(_, emission, position_m)| (*emission, norm(sub(*position_m, at))))
        .collect();
    if stars.is_empty() {
        return Temperature::NoLuminousStar;
    }
    object
        .properties
        .get(&PropertyKey::new(keys::BOND_ALBEDO))
        .map(|a| a.value_si)
        .or_else(|| object.horizons_id.as_deref().and_then(bond_albedo::of))
        .and_then(|a| equilibrium_temperature_k(a, &stars))
        .map_or(Temperature::NoAlbedo, Temperature::Equilibrium)
}

/// `None` : l'astre n'est pas dans ce monde.
fn of(
    side: &Side<'_>,
    id: ObjectId,
    former: &[ObjectId],
    companions: &[ObjectId],
) -> Option<BodyValues> {
    let object = side.object(id)?;
    // Étoile dont aucune ancienne compagne n'existe plus : ni hôte ni `v∞`.
    let alone = !companions.is_empty()
        && !companions.iter().any(|&s| side.is_star(s))
        && !side.bound_to_a_star(id);
    let host = if alone {
        Vec::new()
    } else {
        host_of(side, id, former, companions)
    };
    let (distance_m, motion) = motion(side, id, &host);
    Some(BodyValues {
        host: refs(side, &host),
        distance_m,
        motion,
        temperature: temperature(side, object),
    })
}
