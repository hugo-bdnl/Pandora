//! Systèmes de lunes que la saisie romprait à `t_e` (TX-10) et bloc massif qui en résulte (TX-09). Les critères sont
//! ceux de la région (`first_break` : lune non liée, hors de la sphère de Hill, intrus ; ADR-0029 § 4), appliqués à
//! l'état d'après la saisie : un événement qui vise la planète ou une lune n'est pas un intrus. Ne sert qu'à
//! l'évaluation d'avant validation, jamais à `apply`.

use std::collections::BTreeSet;

use pandora_model::ObjectId;
use pandora_sim::subsystem::{HILL_FRACTION, HierarchyWatch, first_break};

use super::system::SystemBody;

/// Système encore intégré à part, réduit à ses membres présents : planète en tête, barycentre et GM.
struct Live<'a> {
    planet: ObjectId,
    members: Vec<&'a SystemBody>,
    barycentre: SystemBody,
}

/// Barycentre des membres, sous l'identifiant de la planète.
fn barycentre_of(members: &[&SystemBody]) -> SystemBody {
    let gm: f64 = members.iter().map(|b| b.gm_m3_per_s2).sum();
    let mean = |read: fn(&SystemBody) -> [f64; 3]| -> [f64; 3] {
        std::array::from_fn(|k| {
            members
                .iter()
                .map(|b| b.gm_m3_per_s2 * read(b)[k])
                .sum::<f64>()
                / gm
        })
    };
    let mut out = *members[0];
    out.gm_m3_per_s2 = gm;
    out.state.position_m = mean(|b| b.state.position_m);
    out.state.velocity_m_per_s = mean(|b| b.state.velocity_m_per_s);
    out
}

fn live_of<'a>(system: &'a [SystemBody], planet: ObjectId, moons: &[ObjectId]) -> Option<Live<'a>> {
    let find = |id: ObjectId| system.iter().find(|b| b.id == id);
    let mut members = vec![find(planet)?];
    members.extend(moons.iter().filter_map(|m| find(*m)));
    (members.len() > 1).then(|| Live {
        planet,
        barycentre: barycentre_of(&members),
        members,
    })
}

/// Le système `rank` rompt-il, face au bloc global (corps hors système et barycentres des systèmes) ?
fn breaks(system: &[SystemBody], live: &[Live<'_>], rank: usize, sun: Option<ObjectId>) -> bool {
    let inside: BTreeSet<ObjectId> = live
        .iter()
        .flat_map(|l| l.members.iter().map(|b| b.id))
        .collect();
    let outside = system.iter().filter(|b| !inside.contains(&b.id));
    let global: Vec<&SystemBody> = outside.chain(live.iter().map(|l| &l.barycentre)).collect();
    let barycentre = global.len() - live.len() + rank;
    let centre = live[rank].barycentre.state;
    let members = &live[rank].members;
    let gm: Vec<f64> = members.iter().map(|b| b.gm_m3_per_s2).collect();
    let relative = |read: fn(&SystemBody) -> [f64; 3], origin: [f64; 3]| -> Vec<f64> {
        members
            .iter()
            .flat_map(|b| {
                let x = read(b);
                std::array::from_fn::<f64, 3, _>(|k| x[k] - origin[k])
            })
            .collect()
    };
    let watch = HierarchyWatch {
        hill_fraction: HILL_FRACTION,
        sun: sun.and_then(|id| global.iter().position(|b| b.id == id)),
    };
    first_break(
        &watch,
        &gm,
        &relative(|b| b.state.position_m, centre.position_m),
        &relative(|b| b.state.velocity_m_per_s, centre.velocity_m_per_s),
        &global
            .iter()
            .flat_map(|b| b.state.position_m)
            .collect::<Vec<_>>(),
        &global.iter().map(|b| b.gm_m3_per_s2).collect::<Vec<_>>(),
        barycentre,
        |j| global[j].state.velocity_m_per_s,
    )
    .is_some()
}

/// Ce que la saisie fait aux systèmes vivants.
pub(super) struct Dissolution {
    /// Planètes dont le système serait dissous.
    pub(super) planets: Vec<ObjectId>,
    /// Lunes de ces systèmes : elles entrent dans le bloc global.
    pub(super) released: BTreeSet<ObjectId>,
    /// Lunes des systèmes qui restent : intégrées à part, elles ne demandent aucun pas au bloc massif.
    pub(super) kept: BTreeSet<ObjectId>,
}

/// `system` est le bloc massif à `t_e`, astre saisi compris ; `live` les systèmes vivants `(planète, lunes)`.
pub(super) fn dissolution_of(
    system: &[SystemBody],
    live: &[(ObjectId, Vec<ObjectId>)],
    sun: Option<ObjectId>,
) -> Dissolution {
    let present: Vec<Live<'_>> = live
        .iter()
        .filter_map(|(planet, moons)| live_of(system, *planet, moons))
        .collect();
    let mut out = Dissolution {
        planets: Vec::new(),
        released: BTreeSet::new(),
        kept: BTreeSet::new(),
    };
    for (rank, l) in present.iter().enumerate() {
        let moons = l.members.iter().skip(1).map(|b| b.id);
        if breaks(system, &present, rank, sun) {
            out.planets.push(l.planet);
            out.released.extend(moons);
        } else {
            out.kept.extend(moons);
        }
    }
    out
}
