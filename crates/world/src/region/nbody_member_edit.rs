//! Événement utilisateur sur un membre de sous-système : chemin définitif (ADR-0029 § 4, lot 1e d'E1.2).
//!
//! Sous-module de `nbody` (accès aux champs privés de la région). Pour un événement massif (EF-16 : GM, rayon, état) qui vise la
//! planète ou une lune d'un système vivant, `apply_massive` fait, après la coupe dure du global et des systèmes à `t_e`
//! (`hard_sync`) :
//!
//! 1. les membres GARDENT leurs états absolus `r_B + rho_i`, sauf celui dont l'état est saisi ;
//! 2. le GM et l'état du barycentre sont RECALCULÉS : `mu_S' = somme des GM`, `r_B' = somme(gm_i r_i) / mu_S'` (idem pour la
//!    vitesse) ; la quantité de mouvement du système change donc exactement de ce que l'événement apporte ;
//! 3. le sous-système est reconstruit à `t_e` (états `rho_i' = r_i - r_B'`, GM à jour) : un nouvel IAS15, dont le premier pas est
//!    celui que fait toute construction (fonction de l'état seul) ;
//! 4. le système est CONSERVÉ ; le contrôle des déclencheurs à `t_e` est fait en fin d'événement
//!    ([`NBodyRegion::check_hierarchy_at_event`], pour tous les systèmes vivants) : une lune devenue non liée est une survenue `HierarchyBreak` à `t_e`, que le
//!    monde journalise en `dissolve-subsystem` (source de la notification EF-45).
//!
//! Arrondis : `r_B' = r_B + s` avec `s = somme(gm_i d_i) / mu_S'`, `d_i` = écart de chaque membre à l'ANCIEN barycentre (`rho_i`
//! pour un membre non édité : aucun aller-retour par les positions absolues ; `etat saisi - r_B` pour un membre édité, une
//! différence de deux nombres proches donc exacte). Un membre lu après l'événement (`r_B' + rho_i'`) est à l'arrondi de
//! l'addition près de l'état voulu (`TOL-69`, environ 1 ulp par composante).
//!
//! Le rayon d'un membre n'a pas de place dans l'intégrateur : il est dans `Live::orbits[m].radius_m` (porté par le snapshot et
//! le codec), lu par les contacts des masses-tests, le rapport de champ et la dissolution.
//!
//! Mutation sur place : l'intégrateur d'un système édité est REMPLACÉ dans son `SubsystemSet` (hors de la boucle chaude).

use std::collections::BTreeMap;

use pandora_model::StateVector;
use pandora_sim::constants::DEFAULT_EPS;
use pandora_sim::subsystem::SubsystemInit;
use pandora_sim::{BodyState, Integrator};

use super::subsystems::{Subsystems, absolute_members};
use super::{NBodyRegion, sim};
use crate::error::WorldError;
use crate::region::invalid;

/// Ce qu'un événement change sur un membre (EF-16, liste fermée de E1 : masse, rayon, position et vitesse).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum MemberChange {
    /// GM du membre, m^3/s^2 (le GM de la planète effective pour le membre 0).
    Gm(f64),
    /// Rayon du membre, m.
    Radius(f64),
    /// État absolu (repère de la région) à `t_e`.
    State(StateVector),
}

/// Une édition d'un membre de sous-système, résolue par le plan de l'événement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct MemberEdit {
    /// Rang du système dans `SystemsContext::defs`.
    pub system: usize,
    /// Rang du membre (0 : la planète).
    pub member: usize,
    pub change: MemberChange,
}

/// Ce que l'application des éditions rend à `apply_massive`.
#[derive(Debug, Default)]
pub(super) struct MembersApplied {
    /// États absolus d'avant l'événement des membres dont l'état est saisi, par `(système, membre)`.
    pub previous: BTreeMap<(usize, usize), StateVector>,
    /// Corps « virtuels » des membres édités après l'événement (état absolu, GM, rayon), par `(système, membre)` : le marquage
    /// « hors domaine » (D27) les lit comme les corps massifs qu'ils étaient avant les sous-systèmes.
    pub edited: BTreeMap<(usize, usize), BodyState>,
}

fn add3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|c| a[c] + b[c])
}

fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|c| a[c] - b[c])
}

/// `somme_i gm_i x_i / total`, composante par composante, dans l'ordre des membres (aucune réduction parallèle, D4).
fn weighted_mean(gm: &[f64], x: &[[f64; 3]], total: f64) -> [f64; 3] {
    std::array::from_fn(|c| {
        let mut acc = 0.0;
        for (g, v) in gm.iter().zip(x) {
            acc += g * v[c];
        }
        acc / total
    })
}

/// Le système doit être coupé EXACTEMENT à `t_e` (contrat de `apply_member_edits`, m2 de la revue du lot 1e) : une édition sur un
/// système resté à un autre instant ferait un état mélangé.
fn check_system_at_event(rank: usize, t_sys_tdb_s: f64, t_e_tdb_s: f64) -> Result<(), WorldError> {
    if t_sys_tdb_s == t_e_tdb_s {
        Ok(())
    } else {
        Err(invalid(format!(
            "région N-corps : le système {rank} est à {t_sys_tdb_s} s TDB, pas à l'instant de l'événement {t_e_tdb_s} s"
        )))
    }
}

impl<I: Integrator> NBodyRegion<I> {
    /// Applique `edits` aux systèmes qu'elles visent, à `t_e_tdb_s` (le global et les systèmes sont déjà coupés à `t_e`). `bodies` est
    /// l'état massif à `t_e` AVANT les retraits de l'événement (indices des barycentres d'avant le décalage) ; le barycentre de
    /// chaque système édité y est remplacé. Voir le module.
    ///
    /// # Errors
    /// Système non vivant, membre absent, système qui n'est pas à `t_e`, GM total non fini ou nul, état invalide.
    pub(super) fn apply_member_edits(
        &mut self,
        t_e_tdb_s: f64,
        edits: &[MemberEdit],
        bodies: &mut [BodyState],
    ) -> Result<MembersApplied, WorldError> {
        let mut applied = MembersApplied::default();
        if edits.is_empty() {
            return Ok(applied);
        }
        let mut groups: BTreeMap<usize, Vec<&MemberEdit>> = BTreeMap::new();
        for edit in edits {
            groups.entry(edit.system).or_default().push(edit);
        }
        let primary = self.propagator.config().primary;
        let Some(subs) = self.subs.as_mut() else {
            return Err(invalid("région N-corps : aucun sous-système à éditer"));
        };
        for (rank, list) in groups {
            let slot = subs.slot_of(rank).ok_or_else(|| {
                invalid(format!(
                    "région N-corps : le système {rank} n'est pas un sous-système vivant"
                ))
            })?;
            let barycentre = subs.live[slot].barycentre;
            let sys = &subs.set.systems()[slot];
            let (rho, drho) = sys.current_state();
            let mut gm = sys.gm().to_vec();
            let mut radius_m: Vec<f64> =
                subs.live[slot].orbits.iter().map(|o| o.radius_m).collect();
            let n = gm.len();
            if radius_m.len() != n || bodies.get(barycentre).is_none() {
                return Err(invalid(format!(
                    "région N-corps : le système {rank} est incohérent ({n} membres, {} rayons)",
                    radius_m.len()
                )));
            }
            let t_sys = sys.time_tdb_s();
            check_system_at_event(rank, t_sys, t_e_tdb_s)?;
            let b_old = bodies[barycentre].clone();
            let before = absolute_members(&b_old, &rho, &drho);
            // Écarts à l'ancien barycentre : ceux des membres non édités sont leurs `rho` exacts.
            let (mut d, mut dv) = (rho.clone(), drho.clone());
            let mut edited: Vec<usize> = Vec::new();
            for edit in &list {
                let m = edit.member;
                if m >= n {
                    return Err(invalid(format!(
                        "région N-corps : le système {rank} n'a pas de membre {m} ({n} membres)"
                    )));
                }
                match edit.change {
                    MemberChange::Gm(value) => gm[m] = value,
                    MemberChange::Radius(value) => radius_m[m] = value,
                    MemberChange::State(state) => {
                        d[m] = sub3(state.position_m, b_old.position_m);
                        dv[m] = sub3(state.velocity_m_per_s, b_old.velocity_m_per_s);
                        applied.previous.entry((rank, m)).or_insert(StateVector {
                            position_m: before[m].0,
                            velocity_m_per_s: before[m].1,
                        });
                    }
                }
                if !edited.contains(&m) {
                    edited.push(m);
                }
            }
            let total: f64 = gm.iter().sum();
            // Écrit en positif : un GM total NaN ou nul est refusé.
            let usable = total.is_finite() && total > 0.0;
            if !usable {
                return Err(invalid(format!(
                    "région N-corps : GM total du système {rank} invalide ({total})"
                )));
            }
            let shift_pos = weighted_mean(&gm, &d, total);
            let shift_vel = weighted_mean(&gm, &dv, total);
            let rho_new: Vec<[f64; 3]> = d.iter().map(|x| sub3(*x, shift_pos)).collect();
            let drho_new: Vec<[f64; 3]> = dv.iter().map(|x| sub3(*x, shift_vel)).collect();
            let b_new = BodyState {
                position_m: add3(b_old.position_m, shift_pos),
                velocity_m_per_s: add3(b_old.velocity_m_per_s, shift_vel),
                gm_m3_per_s2: total,
                radius_m: radius_m[0],
            };
            for &m in &edited {
                let (position_m, velocity_m_per_s) =
                    absolute_members(&b_new, &rho_new[m..=m], &drho_new[m..=m])[0];
                applied.edited.insert(
                    (rank, m),
                    BodyState {
                        position_m,
                        velocity_m_per_s,
                        gm_m3_per_s2: gm[m],
                        radius_m: radius_m[m],
                    },
                );
            }
            // Nouvel intégrateur à l'instant courant du système, qui est `t_e` (vérifié plus haut).
            let def = subs.def(rank);
            let init = SubsystemInit {
                model: def.model_for(gm[0]),
                barycentre,
                gm_m3_per_s2: gm,
                rho_m: rho_new,
                drho_m_per_s: drho_new,
                t0_tdb_s: t_sys,
                eps: DEFAULT_EPS,
            };
            let integrator = Subsystems::integrator(&init, primary).map_err(sim)?;
            subs.set.systems_mut()[slot] = integrator;
            let live = &mut subs.live[slot];
            live.pushed_end_s = t_sys;
            for (orbit, radius) in live.orbits.iter_mut().zip(&radius_m) {
                orbit.radius_m = *radius;
            }
            bodies[barycentre] = b_new;
        }
        Ok(applied)
    }

    /// Contrôle des déclencheurs à `t_e` pour TOUS les systèmes vivants (ADR-0029 § 4 et § 6, lunes-et-aplatissement.md § 6 et
    /// § 6.1), pour tout événement massif : une création, un retrait ou un déplacement peut faire entrer un corps dans une
    /// sphère de Hill, un GM changé déplace `R_H`. Sur l'état du global APRÈS l'événement (`bodies`, à `t_e`). Une rupture
    /// vraie est consignée à `t_e` ; elle est rendue comme survenue `HierarchyBreak` par le balayage suivant. À appeler après
    /// `set_primary` (qui réarme la surveillance). Un système déjà rompu garde sa rupture (le contrôle ne l'écrase pas).
    pub(super) fn check_hierarchy_at_event(&mut self, bodies: &[BodyState]) {
        let Some(subs) = self.subs.as_mut() else {
            return;
        };
        let pos: Vec<f64> = bodies.iter().flat_map(|b| b.position_m).collect();
        let gm: Vec<f64> = bodies.iter().map(|b| b.gm_m3_per_s2).collect();
        for system in subs.set.systems_mut() {
            system.check_hierarchy_now(&pos, &gm);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// m2 : un système qui n'est pas à `t_e` est refusé ; à `t_e` exactement il est accepté.
    #[test]
    fn a_system_off_the_event_instant_is_refused() {
        assert!(check_system_at_event(3, 1.0e9, 1.0e9).is_ok());
        let next = f64::from_bits(1.0e9_f64.to_bits() + 1);
        let err = check_system_at_event(3, next, 1.0e9).expect_err("un ulp d'écart");
        assert!(format!("{err}").contains("système 3"), "{err}");
        assert!(check_system_at_event(0, 0.0, 1.0).is_err());
    }
}
