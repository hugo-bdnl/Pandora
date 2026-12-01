//! Systèmes planète + lunes d'une région analytique (lot 1d d'E1.2, ADR-0029 § 1, `lunes-et-aplatissement.md` § 8) : structure,
//! barycentre et validation. Enfant de `analytic.rs` (voit ses éléments privés).

use pandora_model::StateVector;
use pandora_sim::ConicElements;

use crate::error::WorldError;
use crate::region::invalid;

/// Un système planète + lunes de la région analytique, en indices locaux (la planète d'abord, lunes dans l'ordre des données).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalyticGroup {
    pub planet: usize,
    pub moons: Vec<usize>,
}

/// Un système ancré : sa structure et la conique de son barycentre autour du primaire (GM `GM_primaire + mu_S`).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct GroupState {
    pub(super) layout: AnalyticGroup,
    pub(super) barycentre: ConicElements,
}

/// Somme pondérée `Somme gm_k s_k / mu` des états `members` (ordre donné : la planète d'abord), `mu` leur GM total.
pub(super) fn weighted_state(
    gm: &[f64],
    abs: &[StateVector],
    members: &[usize],
    mu: f64,
) -> StateVector {
    let (mut p, mut v) = ([0.0_f64; 3], [0.0_f64; 3]);
    for &i in members {
        for k in 0..3 {
            p[k] += gm[i] * abs[i].position_m[k];
            v[k] += gm[i] * abs[i].velocity_m_per_s[k];
        }
    }
    StateVector {
        position_m: p.map(|x| x / mu),
        velocity_m_per_s: v.map(|x| x / mu),
    }
}

/// GM du système (`mu_S`) : la planète d'abord, puis les lunes dans l'ordre (somme en ordre d'indice, règle D4).
pub(super) fn group_mu(gm: &[f64], g: &AnalyticGroup) -> f64 {
    g.moons.iter().fold(gm[g.planet], |acc, m| acc + gm[*m])
}

/// Barycentre `Somme mu_k s_k / mu_S` d'un système et son GM `mu_S`, depuis les états absolus de ses membres (la planète d'abord,
/// puis les lunes dans l'ordre : somme en ordre d'indice, règle D4).
pub(crate) fn group_barycentre(
    gm: &[f64],
    states: &[StateVector],
    g: &AnalyticGroup,
) -> (StateVector, f64) {
    let mu_s = group_mu(gm, g);
    let members: Vec<usize> = std::iter::once(g.planet)
        .chain(g.moons.iter().copied())
        .collect();
    (weighted_state(gm, states, &members, mu_s), mu_s)
}

/// Valide la structure des systèmes : indices dans la liste, distincts, hors primaire, GM de la planète strictement positif.
pub(super) fn check_layout(
    primary: usize,
    gm: &[f64],
    layout: &[AnalyticGroup],
) -> Result<(), WorldError> {
    let mut seen = vec![false; gm.len()];
    seen[primary] = true;
    for g in layout {
        let members = std::iter::once(g.planet).chain(g.moons.iter().copied());
        for i in members {
            if i >= gm.len() || std::mem::replace(&mut seen[i], true) {
                return Err(invalid(
                    "région analytique : système avec un indice absent, répété ou égal au primaire",
                ));
            }
        }
        if g.moons.is_empty() || !(gm[g.planet].is_finite() && gm[g.planet] > 0.0) {
            return Err(invalid(
                "région analytique : système sans lune ou dont la planète n'a pas de GM strictement positif",
            ));
        }
    }
    Ok(())
}
