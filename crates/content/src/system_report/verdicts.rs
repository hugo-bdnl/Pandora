//! Verdicts d'EVA § 4 : liaison d'un astre à un groupe d'étoiles, lunes, priorité.

use std::cmp::Ordering;

use pandora_events::{BodyFate, Remnant, SystemSnapshot, Verdict, VerdictNote};
use pandora_model::emission::{Emission, EmissionModel};
use pandora_model::{
    CategoryRegistry, DynamicsRole, Object, ObjectId, PropertyKey, RegionId, StateVector, keys,
};

use crate::categories::star::STAR_ID;
use crate::creator::{Host, SystemBody, hosts};

/// Profondeur maximale d'une chaîne lune, planète, étoile (garde contre un cycle d'hôtes).
const MAX_PARENT_DEPTH: usize = 4;

pub(super) fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|k| a[k] - b[k])
}

pub(super) fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn gm_of(object: &Object) -> f64 {
    object
        .properties
        .get(&PropertyKey::new(keys::GM))
        .map_or(0.0, |q| q.value_si)
}

/// Une région à un instant.
pub(super) struct Side<'a> {
    pub snapshot: &'a SystemSnapshot,
    pub region: RegionId,
    /// Corps massifs, ceux que la règle « autour de quoi tourne un corps » considère.
    massive: Vec<SystemBody>,
    hosts: Vec<Option<Host>>,
    /// Indices des étoiles dans `massive`.
    stars: Vec<usize>,
    /// Corps de la région qui émettent, et leur position : lus une fois, pour la température de chaque ligne.
    pub emitters: Vec<(ObjectId, Emission, [f64; 3])>,
}

impl<'a> Side<'a> {
    pub fn new(
        snapshot: &'a SystemSnapshot,
        categories: &CategoryRegistry,
        region: RegionId,
    ) -> Self {
        let massive: Vec<SystemBody> = snapshot
            .objects
            .iter()
            .filter(|o| {
                o.region == region
                    && categories
                        .get(&o.category)
                        .is_some_and(|c| c.dynamics_role() == DynamicsRole::Massive)
            })
            .filter_map(|o| {
                Some(SystemBody {
                    id: o.id,
                    gm_m3_per_s2: Some(gm_of(o)).filter(|gm| *gm > 0.0)?,
                    // La règle des hôtes ne lit pas le rayon.
                    radius_m: 0.0,
                    state: *snapshot.states.get(&o.id)?,
                    changed: false,
                    centre: None,
                })
            })
            .collect();
        let stars = (0..massive.len())
            .filter(|&i| {
                snapshot
                    .objects
                    .get(massive[i].id)
                    .is_some_and(|o| o.category.0 == STAR_ID)
            })
            .collect();
        let hosts = hosts(&massive);
        let emitters = snapshot
            .objects
            .iter()
            .filter(|o| o.region == region)
            .filter_map(|o| {
                let emission = EmissionModel::of(o)?.at(snapshot.t_tdb_s);
                Some((o.id, emission, snapshot.states.get(&o.id)?.position_m))
            })
            .collect();
        Self {
            snapshot,
            region,
            massive,
            hosts,
            stars,
            emitters,
        }
    }

    /// Objets de la région, par identifiant.
    pub fn ids(&self) -> impl Iterator<Item = ObjectId> + '_ {
        self.snapshot
            .objects
            .iter()
            .filter(|o| o.region == self.region)
            .map(|o| o.id)
    }

    pub fn object(&self, id: ObjectId) -> Option<&'a Object> {
        self.snapshot
            .objects
            .get(id)
            .filter(|o| o.region == self.region)
    }

    pub fn state(&self, id: ObjectId) -> Option<StateVector> {
        self.object(id)?;
        self.snapshot.states.get(&id).copied()
    }

    pub fn gm(&self, id: ObjectId) -> f64 {
        self.object(id).map_or(0.0, gm_of)
    }

    fn index(&self, id: ObjectId) -> Option<usize> {
        self.massive.iter().position(|b| b.id == id)
    }

    pub fn is_star(&self, id: ObjectId) -> bool {
        self.stars.iter().any(|&i| self.massive[i].id == id)
    }

    pub fn has_star_other_than(&self, id: ObjectId) -> bool {
        self.stars.iter().any(|&i| self.massive[i].id != id)
    }

    pub fn all_stars(&self, ids: &[ObjectId]) -> bool {
        !ids.is_empty() && ids.iter().all(|&id| self.is_star(id))
    }

    /// Hôte du corps massif `id` selon la règle « autour de quoi tourne un corps ».
    pub fn host(&self, id: ObjectId) -> Vec<ObjectId> {
        match self.index(id).and_then(|i| self.hosts[i]) {
            Some(Host::Body(a)) => vec![a],
            Some(Host::Pair(a, b)) => vec![a, b],
            None => Vec::new(),
        }
    }

    /// Le corps massif le plus lourd (à égalité, le premier identifiant) : il n'a pas d'orbite à montrer.
    pub fn is_heaviest(&self, id: ObjectId) -> bool {
        self.massive
            .iter()
            .max_by(|a, b| {
                a.gm_m3_per_s2
                    .total_cmp(&b.gm_m3_per_s2)
                    .then(b.id.cmp(&a.id))
            })
            .is_some_and(|b| b.id == id)
    }

    /// Barycentre et GM total des corps `ids` ; un seul corps : son état tel quel, au bit près.
    pub fn centre(&self, ids: &[ObjectId]) -> Option<(StateVector, f64)> {
        if let [one] = ids {
            return Some((self.state(*one)?, self.gm(*one)));
        }
        let mut gm = 0.0;
        let mut position_m = [0.0; 3];
        let mut velocity_m_per_s = [0.0; 3];
        for &id in ids {
            let (s, mu) = (self.state(id)?, self.gm(id));
            gm += mu;
            for k in 0..3 {
                position_m[k] += mu * s.position_m[k];
                velocity_m_per_s[k] += mu * s.velocity_m_per_s[k];
            }
        }
        (gm > 0.0).then(|| {
            let state = StateVector {
                position_m: position_m.map(|x| x / gm),
                velocity_m_per_s: velocity_m_per_s.map(|x| x / gm),
            };
            (state, gm)
        })
    }

    /// `ε_i(G)` d'EVA § 4.
    pub fn energy(&self, id: ObjectId, group: &[ObjectId]) -> Option<f64> {
        let body = self.state(id)?;
        let (centre, gm_group) = self.centre(group)?;
        let v = norm(sub(body.velocity_m_per_s, centre.velocity_m_per_s));
        let mut attraction = 0.0;
        for &j in group {
            attraction += self.gm(j) / norm(sub(body.position_m, self.state(j)?.position_m));
        }
        Some(0.5 * v * v - (1.0 + self.gm(id) / gm_group) * attraction)
    }

    /// `(−μ, x, y, z, v_x, v_y, v_z)` : l'ordre des membres d'un groupe, sans identifiant (EVA § 4).
    fn key(&self, id: ObjectId) -> [f64; 7] {
        let (p, v) = self
            .state(id)
            .map_or(([0.0; 3], [0.0; 3]), |s| (s.position_m, s.velocity_m_per_s));
        [-self.gm(id), p[0], p[1], p[2], v[0], v[1], v[2]]
    }

    fn compare_members(&self, a: &[ObjectId], b: &[ObjectId]) -> Ordering {
        a.iter()
            .zip(b)
            .map(|(&x, &y)| {
                self.key(x)
                    .iter()
                    .zip(&self.key(y))
                    .map(|(u, w)| u.total_cmp(w))
                    .find(|o| o.is_ne())
                    .unwrap_or(Ordering::Equal)
            })
            .find(|o| o.is_ne())
            .unwrap_or_else(|| a.len().cmp(&b.len()))
    }

    /// Demi-grand axe de l'orbite relative des barycentres de deux groupes, s'ils sont liés.
    fn bound_semi_major_axis(&self, a: &[ObjectId], b: &[ObjectId]) -> Option<f64> {
        let ((ca, gm_a), (cb, gm_b)) = (self.centre(a)?, self.centre(b)?);
        let v = norm(sub(ca.velocity_m_per_s, cb.velocity_m_per_s));
        let mu = gm_a + gm_b;
        let energy = 0.5 * v * v - mu / norm(sub(ca.position_m, cb.position_m));
        (energy < 0.0).then(|| -mu / (2.0 * energy))
    }

    /// Groupes d'EVA § 4 sur les étoiles `stars` : chacune, puis chaque réunion du couple lié de plus petit demi-grand
    /// axe, les groupes intermédiaires gardés. Membres de chaque groupe dans l'ordre des sommes (`key`).
    fn tree(&self, stars: impl Iterator<Item = ObjectId>) -> Vec<Vec<ObjectId>> {
        let mut active: Vec<Vec<ObjectId>> = stars.map(|s| vec![s]).collect();
        active.sort_by(|a, b| self.compare_members(a, b));
        let mut kept = active.clone();
        loop {
            let mut best: Option<(f64, Vec<ObjectId>, usize, usize)> = None;
            for i in 0..active.len() {
                for j in i + 1..active.len() {
                    let Some(a) = self.bound_semi_major_axis(&active[i], &active[j]) else {
                        continue;
                    };
                    let mut members = [active[i].as_slice(), &active[j]].concat();
                    members.sort_by(|&x, &y| self.compare_members(&[x], &[y]));
                    if best.as_ref().is_none_or(|(sma, held, ..)| {
                        a.total_cmp(sma)
                            .then_with(|| self.compare_members(&members, held))
                            .is_lt()
                    }) {
                        best = Some((a, members, i, j));
                    }
                }
            }
            let Some((_, members, i, j)) = best else {
                return kept;
            };
            // `j > i` : retirer `j` d'abord garde `i` valide.
            active.remove(j);
            active.remove(i);
            active.push(members.clone());
            kept.push(members);
        }
    }

    fn star_ids(&self) -> impl Iterator<Item = ObjectId> + '_ {
        self.stars.iter().map(|&i| self.massive[i].id)
    }

    /// Groupes auxquels `id` peut être lié : ceux des étoiles de la région sauf lui.
    pub fn star_groups(&self, id: ObjectId) -> Vec<Vec<ObjectId>> {
        self.tree(self.star_ids().filter(|&s| s != id))
    }

    /// Anciennes compagnes de l'étoile `id` : celles réunies avec elle dans l'arbre de toutes les étoiles.
    pub fn companions(&self, id: ObjectId) -> Vec<ObjectId> {
        let mut out: Vec<ObjectId> = self
            .tree(self.star_ids())
            .into_iter()
            .filter(|g| g.contains(&id))
            .flatten()
            .filter(|&s| s != id)
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    pub fn has_star(&self) -> bool {
        !self.stars.is_empty()
    }

    /// Le groupe de plus petite énergie pour `id` parmi `groups`, et cette énergie.
    pub fn closest_of(
        &self,
        id: ObjectId,
        groups: impl IntoIterator<Item = Vec<ObjectId>>,
    ) -> Option<(Vec<ObjectId>, f64)> {
        groups
            .into_iter()
            .filter_map(|g| self.energy(id, &g).map(|e| (g, e)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Lié à une étoile : `ε_i(G) < 0` pour au moins un `G`.
    pub fn bound_to_a_star(&self, id: ObjectId) -> bool {
        self.closest_of(id, self.star_groups(id))
            .is_some_and(|(_, e)| e < 0.0)
    }

    /// Planète (ou paire de planètes) dont `id` est la lune.
    fn parent(&self, id: ObjectId) -> Vec<ObjectId> {
        let host = self.host(id);
        if self.is_star(id) || host.iter().any(|&h| self.is_star(h)) {
            Vec::new()
        } else {
            host
        }
    }

    /// Le plus lourd des corps `ids` : c'est son sort que la lune d'une paire suit.
    fn heaviest_of(&self, ids: &[ObjectId]) -> Option<ObjectId> {
        ids.iter()
            .copied()
            .max_by(|&a, &b| self.gm(a).total_cmp(&self.gm(b)).then(b.cmp(&a)))
    }

    /// Lié à une étoile, une lune héritant du sort de sa planète.
    fn liaison(&self, id: ObjectId, depth: usize) -> bool {
        match self.heaviest_of(&self.parent(id)) {
            Some(planet) if depth < MAX_PARENT_DEPTH => self.liaison(planet, depth + 1),
            _ => self.bound_to_a_star(id),
        }
    }

    /// Énergie de `id` autour des corps `planet`, à deux corps, négative.
    fn bound_to_planet(&self, id: ObjectId, planet: &[ObjectId]) -> bool {
        let (Some(body), Some((centre, gm))) = (self.state(id), self.centre(planet)) else {
            return false;
        };
        let v = norm(sub(body.velocity_m_per_s, centre.velocity_m_per_s));
        0.5 * v * v - (gm + self.gm(id)) / norm(sub(body.position_m, centre.position_m)) < 0.0
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Outcome {
    pub verdict: Verdict,
    pub also_released: bool,
    pub note: Option<VerdictNote>,
    pub remnant: Option<Remnant>,
}

/// `(libéré, précision)` d'un astre présent après l'événement. `origin` : l'astre dont il est issu (lui-même, ou le
/// corps rompu pour un second amas).
fn liberation(
    before: &Side<'_>,
    after: &Side<'_>,
    origin: ObjectId,
    id: ObjectId,
) -> (bool, Option<VerdictNote>) {
    if before.object(origin).is_none() {
        return (false, None);
    }
    let was_bound = before.liaison(origin, 0);
    let former = before.parent(id);
    let kept_planet = !former.is_empty()
        && former.iter().all(|&p| after.object(p).is_some())
        && after.bound_to_planet(id, &former);
    let is_bound = match after.heaviest_of(&former) {
        Some(planet) if kept_planet => after.liaison(planet, 1),
        _ if !former.is_empty() => after.bound_to_a_star(id),
        _ => after.liaison(id, 0),
    };
    // Une étoile n'est « libérée » que s'il lui reste une ancienne compagne (EVA § 4).
    let lost_companions = before.is_star(origin) && {
        let former = before.companions(origin);
        !former.is_empty() && !former.iter().any(|&s| after.is_star(s))
    };
    let released = was_bound && !is_bound && !lost_companions;
    let note = if lost_companions && !is_bound {
        Some(VerdictNote::NoCompanionLeft)
    } else if released {
        kept_planet.then_some(VerdictNote::ReleasedWithPlanet)
    } else if !former.is_empty() && !kept_planet && is_bound {
        Some(VerdictNote::NowOrbitsStar)
    } else if !was_bound && !is_bound && before.has_star_other_than(origin) {
        Some(VerdictNote::AlreadyUnbound)
    } else {
        None
    };
    (released, note)
}

/// Verdict de `id`, par priorité : absorbé, détruit, supprimé, rompu, libéré, présent.
pub(super) fn of(
    before: &Side<'_>,
    after: &Side<'_>,
    fates: &[(ObjectId, BodyFate)],
    id: ObjectId,
) -> Outcome {
    let has = |fate: BodyFate| fates.iter().any(|(b, f)| *b == id && *f == fate);
    let fragment_of = fates.iter().find_map(|(b, f)| match f {
        BodyFate::Fragment { of } if *b == id => Some(*of),
        _ => None,
    });
    let remnant = fates.iter().find_map(|(b, f)| match f {
        BodyFate::Remnant(r) if *b == id => Some(*r),
        _ => None,
    });
    let plain = |verdict| Outcome {
        verdict,
        also_released: false,
        note: None,
        remnant,
    };
    if has(BodyFate::Absorbed) {
        return plain(Verdict::Absorbed);
    }
    if has(BodyFate::Destroyed) {
        return plain(Verdict::Destroyed);
    }
    if after.object(id).is_none() {
        return plain(Verdict::Removed);
    }
    let (released, note) = liberation(before, after, fragment_of.unwrap_or(id), id);
    if has(BodyFate::Disrupted) || fragment_of.is_some() {
        return Outcome {
            verdict: Verdict::Disrupted,
            also_released: released,
            note,
            remnant,
        };
    }
    Outcome {
        verdict: if released {
            Verdict::Released
        } else {
            Verdict::Present
        },
        also_released: false,
        note,
        remnant,
    }
}
