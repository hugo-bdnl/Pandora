//! Qui tourne autour de quoi à `t_e` : entrée commune de la stabilité et du débit estimé.
//!
//! Le magasin ne garde pas le centre d'une orbite. Le corps que l'on pose par ses éléments le DÉCLARE (`centre`) ; pour
//! les autres il se retrouve dans les états, par la règle « autour de quoi tourne un corps » de
//! `docs/physics/creation-astres.md` § 6 : tous les centres possibles, corps seuls et paires, comparés par leur sphère de
//! Hill.

use std::collections::{BTreeMap, BTreeSet};

use pandora_model::{ObjectId, StateVector};
use pandora_sim::det_math;

use super::placement::Centre;

/// Fraction de masse d'un compagnon, `m / (m_hôte + m)`, sous laquelle il n'est qu'une « planète » de l'hôte
/// (CRA § 6 : domaine de Holman et Wiegert, `0,1 ≤ μ ≤ 0,9`).
pub(super) const COMPANION_MIN_FRACTION: f64 = 0.1;
/// Au-delà, le compagnon joue le rôle de l'étoile et l'hôte celui de la planète (S-4, S-5).
pub(super) const COMPANION_MAX_FRACTION: f64 = 0.9;

/// Centre d'une orbite. Une paire n'a pas d'ordre : `Pair(a, b) == Pair(b, a)` (CRA § 6).
#[derive(Debug, Clone, Copy)]
pub enum Host {
    Body(ObjectId),
    /// Barycentre de deux corps.
    Pair(ObjectId, ObjectId),
}

impl PartialEq for Host {
    fn eq(&self, other: &Self) -> bool {
        match (*self, *other) {
            (Self::Body(a), Self::Body(b)) => a == b,
            (Self::Pair(a, b), Self::Pair(c, d)) => (a, b) == (c, d) || (a, b) == (d, c),
            _ => false,
        }
    }
}

impl Eq for Host {}

/// Un corps massif tel que les avertissements le lisent. La liste est le bloc massif à `t_e`, astre saisi compris ;
/// identifiants distincts, le primaire de la région (le Soleil, ou l'étoile d'un système isolé) en tête.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SystemBody {
    pub id: ObjectId,
    pub gm_m3_per_s2: f64,
    pub radius_m: f64,
    pub state: StateVector,
    /// Créé ou modifié : seules les paires qui en contiennent un sont examinées.
    pub changed: bool,
    /// Centre déclaré d'un corps posé par ses éléments ; `None` : retrouvé dans les états.
    pub centre: Option<Host>,
}

pub(super) fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(super) fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(super) fn norm(v: [f64; 3]) -> f64 {
    dot(v, v).sqrt()
}

pub(super) fn centre_of_body(body: &SystemBody) -> Centre {
    Centre {
        position_m: body.state.position_m,
        velocity_m_per_s: body.state.velocity_m_per_s,
        gm_m3_per_s2: body.gm_m3_per_s2,
    }
}

/// Centre (position, vitesse, GM) de `host` à l'instant des états ; `None` si un corps manque.
pub fn centre_of(system: &[SystemBody], host: Host) -> Option<Centre> {
    let find = |id: ObjectId| system.iter().find(|b| b.id == id).map(centre_of_body);
    match host {
        Host::Body(id) => find(id),
        Host::Pair(a, b) => Some(Centre::pair(&find(a)?, &find(b)?)),
    }
}

/// Liaison à deux corps : `v²/2 − (μ_c + μ)/r < 0`.
fn bound(body: &SystemBody, centre: &Centre) -> bool {
    let r = norm(sub(body.state.position_m, centre.position_m));
    let v = sub(body.state.velocity_m_per_s, centre.velocity_m_per_s);
    0.5 * dot(v, v) - (centre.gm_m3_per_s2 + body.gm_m3_per_s2) / r < 0.0
}

/// Paire déclarée dont le plus léger est sous le domaine des binaires : l'hôte est le plus lourd, l'autre son compagnon.
fn normalise(system: &[SystemBody], host: Host) -> Option<Host> {
    let find = |id: ObjectId| system.iter().find(|b| b.id == id);
    match host {
        Host::Body(id) => find(id).map(|_| host),
        Host::Pair(a, b) => {
            let (ba, bb) = (find(a)?, find(b)?);
            let (heavy, light) = if ba.gm_m3_per_s2 >= bb.gm_m3_per_s2 {
                (ba, bb)
            } else {
                (bb, ba)
            };
            let fraction = light.gm_m3_per_s2 / (heavy.gm_m3_per_s2 + light.gm_m3_per_s2);
            Some(if fraction < COMPANION_MIN_FRACTION {
                Host::Body(heavy.id)
            } else {
                Host::Pair(a.min(b), a.max(b))
            })
        }
    }
}

/// Un centre possible du corps examiné : sa sphère de Hill (infinie sans plus lourd) et son attraction `μ/d²`.
#[derive(Debug, Clone, Copy)]
struct Candidate {
    hill_m: f64,
    pull: f64,
    host: Host,
}

/// Sphère de Hill d'un corps ou d'une paire `X` (position `at`, `GM` `mu`), dont `head` est le corps seul ou le plus lourd de
/// la paire ; `None` : le corps à la distance `distance_m` est en dehors et `X` n'est pas un candidat (CRA § 6, règle 3).
///
/// `heavier` : les corps plus lourds que `head`. Sans hôte mais avec plus lourd qu'elle (planète ou étoile déliée), la sphère
/// se calcule face à celui qui l'attire le plus, et au-delà elle est infinie : une étoile déliée garde ses planètes lointaines.
fn hill_sphere_m(
    system: &[SystemBody],
    hosts: &[Option<Host>],
    heavier: &[usize],
    head: usize,
    (at, mu): ([f64; 3], f64),
    distance_m: f64,
) -> Option<f64> {
    let radius = |centre_m: [f64; 3], centre_mu: f64| {
        norm(sub(at, centre_m)) * det_math::cbrt(mu / (3.0 * centre_mu))
    };
    if let Some(c) = hosts[head].and_then(|h| centre_of(system, h)) {
        let r = radius(c.position_m, c.gm_m3_per_s2);
        return (distance_m < r).then_some(r);
    }
    let pull = |b: &SystemBody| {
        let d = norm(sub(at, b.state.position_m));
        b.gm_m3_per_s2 / (d * d)
    };
    let strongest = heavier
        .iter()
        .map(|&i| &system[i])
        .max_by(|a, b| pull(a).total_cmp(&pull(b)));
    let r = strongest.map_or(f64::INFINITY, |b| {
        radius(b.state.position_m, b.gm_m3_per_s2)
    });
    Some(if distance_m < r { r } else { f64::INFINITY })
}

/// Les paires admises comme centre de `body` (la plus écartée par hôte), et les corps qu'elles remplacent.
fn pair_candidates(
    system: &[SystemBody],
    hosts: &[Option<Host>],
    placed: &[usize],
    body: &SystemBody,
) -> (Vec<Candidate>, BTreeSet<usize>) {
    let mut widest: BTreeMap<usize, (f64, Candidate)> = BTreeMap::new();
    let mut replaced = BTreeSet::new();
    for &c in placed {
        let companion = &system[c];
        let Some(Host::Body(host_id)) = hosts[c] else {
            continue;
        };
        let Some((rank, h)) = placed
            .iter()
            .enumerate()
            .find_map(|(rank, &h)| (system[h].id == host_id).then_some((rank, h)))
        else {
            continue;
        };
        let host = &system[h];
        // Un corps non touché n'entoure pas une paire formée par un astre que l'on vient de poser : son orbite est
        // jugée autour de son hôte d'avant.
        if !body.changed && companion.centre.is_some() {
            continue;
        }
        let total = host.gm_m3_per_s2 + companion.gm_m3_per_s2;
        let separation = norm(sub(companion.state.position_m, host.state.position_m));
        let outside =
            |b: &SystemBody| norm(sub(body.state.position_m, b.state.position_m)) > separation;
        let centre = Centre::pair(&centre_of_body(host), &centre_of_body(companion));
        let admitted = companion.gm_m3_per_s2 / total >= COMPANION_MIN_FRACTION
            && body.gm_m3_per_s2 / (total + body.gm_m3_per_s2) < COMPANION_MIN_FRACTION
            && bound(companion, &centre_of_body(host))
            && outside(host)
            && outside(companion)
            && bound(body, &centre);
        if !admitted {
            continue;
        }
        let distance = norm(sub(body.state.position_m, centre.position_m));
        let Some(hill_m) = hill_sphere_m(
            system,
            hosts,
            &placed[..rank],
            h,
            (centre.position_m, total),
            distance,
        ) else {
            continue;
        };
        replaced.extend([h, c]);
        if widest.get(&h).is_none_or(|(s, _)| separation > *s) {
            let candidate = Candidate {
                hill_m,
                pull: total / (distance * distance),
                host: Host::Pair(host.id, companion.id),
            };
            widest.insert(h, (separation, candidate));
        }
    }
    (widest.into_values().map(|(_, c)| c).collect(), replaced)
}

/// Hôte du corps `j` parmi les corps plus lourds déjà placés, seuls et paires : la plus petite sphère de Hill qui le
/// contient, puis la plus forte attraction (CRA § 6, règle 2).
fn infer(
    system: &[SystemBody],
    hosts: &[Option<Host>],
    placed: &[usize],
    j: usize,
) -> Option<Host> {
    let body = &system[j];
    let (mut candidates, replaced) = pair_candidates(system, hosts, placed, body);
    for (rank, &i) in placed.iter().enumerate() {
        let single = &system[i];
        // Un corps non touché ne tourne pas autour d'un astre que l'on vient de poser.
        if replaced.contains(&i)
            || (!body.changed && single.centre.is_some())
            || !bound(body, &centre_of_body(single))
        {
            continue;
        }
        let distance = norm(sub(body.state.position_m, single.state.position_m));
        let sphere = (single.state.position_m, single.gm_m3_per_s2);
        if let Some(hill_m) = hill_sphere_m(system, hosts, &placed[..rank], i, sphere, distance) {
            candidates.push(Candidate {
                hill_m,
                pull: single.gm_m3_per_s2 / (distance * distance),
                host: Host::Body(single.id),
            });
        }
    }
    candidates
        .into_iter()
        .min_by(|a, b| {
            a.hill_m
                .total_cmp(&b.hill_m)
                .then(b.pull.total_cmp(&a.pull))
        })
        .map(|c| c.host)
}

/// Hôte de chaque corps, dans l'ordre de `system` ; `None` : racine, ou corps lié à rien.
pub fn hosts(system: &[SystemBody]) -> Vec<Option<Host>> {
    let mut order: Vec<usize> = (0..system.len()).collect();
    order.sort_by(|&a, &b| {
        system[b]
            .gm_m3_per_s2
            .total_cmp(&system[a].gm_m3_per_s2)
            .then(system[a].id.cmp(&system[b].id))
    });
    let mut hosts: Vec<Option<Host>> = vec![None; system.len()];
    // Les centres déclarés d'abord : ils fixent les sphères de Hill et les paires des autres corps.
    for (j, body) in system.iter().enumerate() {
        hosts[j] = body.centre.and_then(|h| normalise(system, h));
    }
    for (rank, &j) in order.iter().enumerate() {
        if system[j].centre.is_none() {
            hosts[j] = infer(system, &hosts, &order[..rank], j);
        }
    }
    hosts
}

/// Le corps `id` est-il une lune : il tourne autour d'un corps plus lourd que lui, qui est lui-même une « planète » (moins
/// de 0,1 de la masse commune) d'un autre corps ou d'une paire ?
pub fn is_moon(system: &[SystemBody], id: ObjectId) -> bool {
    let hosts = hosts(system);
    let index = |id: ObjectId| system.iter().position(|b| b.id == id);
    let gm = |id: ObjectId| index(id).map(|i| system[i].gm_m3_per_s2);
    let Some(j) = index(id) else {
        return false;
    };
    let Some(Host::Body(planet)) = hosts[j] else {
        return false;
    };
    let Some(p) = index(planet) else {
        return false;
    };
    let gm_planet = system[p].gm_m3_per_s2;
    let centre_gm = match hosts[p] {
        Some(Host::Body(star)) => gm(star),
        Some(Host::Pair(a, b)) => gm(a).zip(gm(b)).map(|(a, b)| a + b),
        None => None,
    };
    system[j].gm_m3_per_s2 < gm_planet
        && centre_gm.is_some_and(|c| gm_planet / (c + gm_planet) < COMPANION_MIN_FRACTION)
}
