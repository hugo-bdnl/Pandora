//! Dissolution d'un sous-système : repli en un bloc (ADR-0029 § 4 ; lunes-et-aplatissement.md § 6 et § 7).
//!
//! Une rupture de hiérarchie (`Occurrence::HierarchyBreak`, relevée par `hierarchy_breaks`) est constatée par le
//! sous-système lui-même, à la fin d'un de ses pas naturels. La dissolution est une COUPE DURE à cet instant `t_d` : le global
//! et tous les sous-systèmes sont coupés à `t_d` (`hard_sync`), puis le système rompu est replié en un bloc :
//!
//! - le barycentre du global cède sa place à la planète (états absolus `r_B + rho_0`, GM effectif du sous-système) ;
//! - les lunes sont AJOUTÉES en fin d'état massif, dans l'ordre des membres (les indices des autres corps ne bougent pas) ;
//! - la planète devient un corps aplati du global (J2, J4 de ses constantes, `Delta J_n` pour ses anciens membres) et porte sa
//!   figure propre et son 1PN par une force additionnelle de l'intégrateur global (`set_dissolved`) ;
//! - les `Local::Member` du système deviennent des `Local::Massive` ;
//! - le champ des masses-tests, `dt_max` (D61 sur l'état global) et la règle P-B (orbites recalculées, D118) sont reconstruits.
//!
//! Tout est fonction de l'état et du journal : aucun résultat ne dépend du nombre de masses-tests ni de fils (EF-03).

use pandora_sim::{BodyState, Integrator, State, TestMassField, test_mass_dt_max_s};

use super::subsystems::{Dissolved, absolute_members};
use super::{Local, NBodyRegion};
use crate::error::WorldError;
use crate::region::invalid;

impl<I: Integrator> NBodyRegion<I> {
    /// Dissout les systèmes `systems` (rangs) à `t_d_tdb_s`, dans l'ordre croissant des rangs.
    ///
    /// # Errors
    /// Instant antérieur à l'instant courant ou hors de la fenêtre reprenable, système qui n'est pas un sous-système vivant,
    /// échec numérique.
    pub fn dissolve_systems(
        &mut self,
        t_d_tdb_s: f64,
        systems: &[usize],
    ) -> Result<(), WorldError> {
        let mut ranks: Vec<usize> = systems.to_vec();
        ranks.sort_unstable();
        ranks.dedup();
        if ranks.is_empty() {
            return Ok(());
        }
        if self.subs.is_none() {
            return Err(invalid("région N-corps : aucun sous-système à dissoudre"));
        }
        // Coupe dure : le global et chaque sous-système sont coupés à `t_d` (point de synchronisation, ADR-0029 § 2).
        self.hard_sync(t_d_tdb_s, false)?;
        let before = self.massive.state();
        let mut bodies = before.bodies.clone();
        let mut new_dissolved: Vec<Dissolved> = Vec::new();
        for rank in ranks {
            let dissolved = self.fold_system(rank, t_d_tdb_s, &mut bodies)?;
            new_dissolved.push(dissolved);
        }
        let Some(subs) = self.subs.as_mut() else {
            return Err(invalid("région N-corps : aucun sous-système à dissoudre"));
        };
        subs.dissolved.extend(new_dissolved.iter().cloned());
        let context = std::sync::Arc::clone(&subs.context);
        subs.refresh_orbits();
        // Champ zonal : celui d'avant, plus le corps aplati de chaque planète dissoute.
        let zonal =
            Self::zonal_with_dissolved(self.massive.zonal().as_ref(), &new_dissolved, &context)?;
        let after = State {
            t_tdb_s: t_d_tdb_s,
            bodies,
        };
        self.massive.set_zonal(zonal.clone()).map_err(super::sim)?;
        self.massive
            .set_dissolved(self.block_systems(&after.bodies)?)
            .map_err(super::sim)?;
        self.massive
            .reset(&after, self.forces)
            .map_err(super::sim)?;
        let primary = self.propagator.config().primary;
        let field = TestMassField {
            gm_m3_per_s2: after.bodies.iter().map(|b| b.gm_m3_per_s2).collect(),
            radius_m: after.bodies.iter().map(|b| b.radius_m).collect(),
            primary,
            solar_1pn: self.propagator.config().solar_1pn,
        };
        // D61 sur l'état du global seul (D110) : la planète et ses lunes en font partie après la dissolution.
        let dt_max_s = test_mass_dt_max_s(&after.bodies, primary);
        let pb = self.pb_config();
        self.propagator
            .set_field_full(field.clone(), zonal.clone(), pb.clone())
            .map_err(super::sim)?;
        self.propagator
            .rebuild_for_field_full(field, zonal, pb, dt_max_s)
            .map_err(super::sim)?;
        self.massive_template = after.bodies;
        self.resume.clear();
        self.resume
            .push_back((self.massive.time_tdb_s(), self.massive.snapshot()));
        self.massive_contact = None;
        self.finish_subsystems_cut();
        self.refresh_shapes()?;
        Ok(())
    }

    /// Replie le système `rank` dans `bodies` (voir le module) ; rend ses indices massifs, la planète d'abord.
    fn fold_system(
        &mut self,
        rank: usize,
        t_d_tdb_s: f64,
        bodies: &mut Vec<BodyState>,
    ) -> Result<Dissolved, WorldError> {
        let Some(subs) = self.subs.as_mut() else {
            return Err(invalid("région N-corps : aucun sous-système à dissoudre"));
        };
        let slot = subs.slot_of(rank).ok_or_else(|| {
            invalid(format!(
                "région N-corps : le système {rank} n'est pas un sous-système vivant"
            ))
        })?;
        let barycentre = subs.live[slot].barycentre;
        let sys = &subs.set.systems()[slot];
        if (sys.time_tdb_s() - t_d_tdb_s).abs() > 1.0e-3 {
            return Err(invalid(format!(
                "région N-corps : le sous-système {rank} n'est pas à l'instant de la coupe ({} s, attendu {t_d_tdb_s} s)",
                sys.time_tdb_s()
            )));
        }
        let (rho, drho) = sys.current_state();
        let gm = sys.gm().to_vec();
        let absolute = absolute_members(&bodies[barycentre], &rho, &drho);
        // Rayons COURANTS des membres (`Live::orbits`, planète en tête) : un événement EF-16 a pu en changer un (lot 1e).
        let radius_m: Vec<f64> = subs.live[slot].orbits.iter().map(|o| o.radius_m).collect();
        if radius_m.len() != gm.len() {
            return Err(invalid(format!(
                "région N-corps : le système {rank} porte {} rayons pour {} membres",
                radius_m.len(),
                gm.len()
            )));
        }
        bodies[barycentre] = BodyState {
            position_m: absolute[0].0,
            velocity_m_per_s: absolute[0].1,
            gm_m3_per_s2: gm[0],
            radius_m: radius_m[0],
        };
        let mut members = vec![barycentre];
        for (k, (position_m, velocity_m_per_s)) in absolute.iter().enumerate().skip(1) {
            members.push(bodies.len());
            bodies.push(BodyState {
                position_m: *position_m,
                velocity_m_per_s: *velocity_m_per_s,
                gm_m3_per_s2: gm[k],
                radius_m: radius_m[k],
            });
        }
        for local in &mut self.locals {
            if let Local::Member { system, member } = *local
                && system == rank
            {
                *local = Local::Massive(members[member]);
            }
        }
        subs.set.remove(slot);
        let ranks = subs.live.remove(slot).ranks;
        // Les entrées de Roche des membres suivent leurs corps massifs.
        self.tidal_after_dissolution(rank, &members);
        Ok(Dissolved {
            system: rank,
            members,
            ranks,
        })
    }
}
