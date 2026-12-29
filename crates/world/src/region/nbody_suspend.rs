//! Suspension pendant une avance longue (lot A1.4 d'E2.2a, ADR-0033 § 3) : masses-tests retirées du calcul et systèmes de
//! lunes figés par rapport à leur barycentre. Sous-module de `nbody` (accès aux champs privés de la région).
//!
//! Le global n'est JAMAIS coupé ici : ses bits sont ceux d'une avance où tout est suivi. Seules les masses-tests sont
//! synchronisées à l'instant de la région quand la règle P-B change (un système figé est pour elles un point, à son
//! barycentre).

use pandora_model::StateVector;
use pandora_sim::Integrator;
use pandora_sim::subsystem::{
    HILL_FRACTION, HierarchyWatch, SubsystemInit, SubsystemSet, first_break,
};
use pandora_sim::testmass::TestMassProps;

use super::subsystems::{Live, Subsystems};
use super::{Local, NBodyRegion, sim};
use crate::error::WorldError;
use crate::region::{SystemOffsets, invalid};

/// Pas d'échantillonnage des trajectoires devant le voisinage d'un système figé.
const NEIGHBOURHOOD_STEP_S: f64 = pandora_sim::constants::DAY_S;
/// Hystérésis : un système ne se refige que si aucune masse-test n'approche à moins de cette fois `R_out` d'un bloc entier.
const REFREEZE_RATIO: f64 = 1.1;

fn distance_m(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// Un système de lunes figé. `rho`, `drho` : membres par rapport au barycentre, gardés au bit près.
#[derive(Debug, Clone)]
pub(super) struct Frozen {
    pub live: Live,
    pub gm: Vec<f64>,
    pub rho_m: Vec<[f64; 3]>,
    pub drho_m_per_s: Vec<[f64; 3]>,
    /// Fin du premier pas du global où un corps massif atteint le système ; `None` : aucun.
    pub wake_tdb_s: Option<f64>,
    /// Début du premier bloc de masses-tests pendant lequel l'une d'elles entre dans la couronne `R_out` ; refait avec les
    /// blocs.
    pub near_tdb_s: Option<f64>,
}

/// Global entrelacé à un instant : positions, vitesses et GM de tous ses corps.
struct GlobalArrays {
    pos: Vec<f64>,
    vel: Vec<f64>,
    gm: Vec<f64>,
}

impl<I: Integrator> NBodyRegion<I> {
    pub(super) fn park_test_masses(&mut self, locals: &[usize]) -> Result<(), WorldError> {
        let mut removed = Vec::with_capacity(locals.len());
        for &local in locals {
            let Some(&Local::TestMass(j)) = self.locals.get(local) else {
                return Err(invalid(
                    "suspension : l'indice n'est pas une masse-test suivie",
                ));
            };
            removed.push(j);
        }
        if removed.is_empty() {
            return Ok(());
        }
        removed.sort_unstable();
        self.sync_test_masses()?;
        self.propagator
            .remove_particles_between_blocks(&removed)
            .map_err(sim)?;
        for &local in locals {
            self.locals[local] = Local::Parked;
        }
        // Indice après retrait ; `None` : retirée.
        let shifted = |k: usize| removed.binary_search(&k).err().map(|before| k - before);
        for l in &mut self.locals {
            if let Local::TestMass(k) = l {
                *k = shifted(*k).unwrap_or(*k);
            }
        }
        self.tidal.retain_mut(|e| match &mut e.secondary {
            Local::TestMass(k) => shifted(*k).map(|new| *k = new).is_some(),
            _ => true,
        });
        Ok(())
    }

    pub(super) fn unpark_test_masses(
        &mut self,
        bodies: &[(usize, StateVector, TestMassProps)],
    ) -> Result<(), WorldError> {
        let parked: Vec<_> = bodies
            .iter()
            .filter(|(local, ..)| self.locals.get(*local) == Some(&Local::Parked))
            .collect();
        if parked.is_empty() {
            return Ok(());
        }
        self.sync_test_masses()?;
        for (local, state, props) in parked {
            crate::region::check_finite_state(state)?;
            let j = self
                .propagator
                .add_particle_with(
                    self.time_tdb_s,
                    state.position_m,
                    state.velocity_m_per_s,
                    *props,
                )
                .map_err(sim)?;
            self.locals[*local] = Local::TestMass(j);
        }
        self.harvest_tidal(self.time_tdb_s, None);
        Ok(())
    }

    /// Nouveau facteur `L/L☉` des visiteurs réels : les masses-tests sont ramenées à l'instant de la région, puisque la
    /// force change à partir de là.
    pub(super) fn rescale_non_gravity(&mut self, scale: f64) -> Result<(), WorldError> {
        let changed: Vec<_> = (0..self.propagator.len())
            .filter_map(|i| Some((i, self.propagator.particle_non_gravity(i)?)))
            .filter(|(_, ng)| ng.scale != scale)
            .collect();
        if changed.is_empty() {
            return Ok(());
        }
        self.sync_test_masses()?;
        for (i, ng) in changed {
            self.propagator
                .set_particle_non_gravity(
                    i,
                    Some(pandora_sim::testmass::NonGravity { scale, ..ng }),
                )
                .map_err(sim)?;
        }
        Ok(())
    }

    /// Masses-tests exactement à l'instant de la région, grille ré-ancrée : aucun bloc ne reste à rejouer sous l'ancienne
    /// règle P-B. Le global n'est pas touché.
    fn sync_test_masses(&mut self) -> Result<(), WorldError> {
        let t = self.time_tdb_s;
        self.produce_until(t)?;
        let start = self.propagator.snapshot_at(t).map_err(sim)?;
        self.propagator.rewind_to(&start);
        let propagated = self.propagator.validated_time_tdb_s() < t;
        self.propagator.propagate_exact_to(t).map_err(sim)?;
        self.cut_tidal(t, propagated);
        self.propagator.reanchor(t).map_err(sim)?;
        // Les blocs d'après `t` seront refaits, donc revus.
        if let Some(subs) = self.subs.as_mut() {
            subs.frozen.iter_mut().for_each(|f| f.near_tdb_s = None);
            subs.waiting.values_mut().for_each(|t| *t = None);
        }
        Ok(())
    }

    /// Positions, vitesses et GM du global à `t` (et non à son instant de production, en avance d'une durée qui dépend de
    /// l'historique).
    fn global_arrays_at(&self, t_tdb_s: f64) -> Result<GlobalArrays, WorldError> {
        let bodies = self.massive.state().bodies;
        let mut pos = Vec::with_capacity(3 * bodies.len());
        let mut vel = Vec::with_capacity(3 * bodies.len());
        for i in 0..bodies.len() {
            let state = self.massive_state(i, t_tdb_s)?;
            pos.extend(state.position_m);
            vel.extend(state.velocity_m_per_s);
        }
        let gm = bodies.iter().map(|b| b.gm_m3_per_s2).collect();
        Ok(GlobalArrays { pos, vel, gm })
    }

    /// Un critère de hiérarchie d'ADR-0029 (dont l'intrusion) est-il vrai pour ce système figé face au global donné ?
    fn breaks(&self, f: &Frozen, global: &GlobalArrays) -> bool {
        let watch = HierarchyWatch {
            hill_fraction: HILL_FRACTION,
            sun: self.propagator.config().primary,
        };
        first_break(
            &watch,
            &f.gm,
            f.rho_m.as_flattened(),
            f.drho_m_per_s.as_flattened(),
            &global.pos,
            &global.gm,
            f.live.barycentre,
            |j| std::array::from_fn(|c| global.vel[3 * j + c]),
        )
        .is_some()
    }

    /// Note `t` comme premier instant de réveil des systèmes figés qu'un intrus y atteint.
    fn watch_frozen_at(&mut self, t_tdb_s: f64) -> Result<(), WorldError> {
        if self.subs.as_ref().is_none_or(|s| s.frozen.is_empty()) {
            return Ok(());
        }
        let global = self.global_arrays_at(t_tdb_s)?;
        let due: Vec<usize> = self.subs.as_ref().map_or_else(Vec::new, |s| {
            (0..s.frozen.len())
                .filter(|&k| s.frozen[k].wake_tdb_s.is_none() && self.breaks(&s.frozen[k], &global))
                .collect()
        });
        if let Some(subs) = self.subs.as_mut() {
            for k in due {
                subs.frozen[k].wake_tdb_s = Some(t_tdb_s);
            }
        }
        Ok(())
    }

    /// Après un pas du global : note le premier instant où un système figé doit reprendre.
    pub(super) fn watch_frozen_systems(&mut self) -> Result<(), WorldError> {
        self.watch_frozen_at(self.massive.time_tdb_s())
    }

    /// Rayon hors duquel une masse-test ne voit d'un système que son barycentre, figé ou non : `R_out` de la règle P-B.
    fn neighbourhood_m(&self, live: &Live, gm: &[f64]) -> f64 {
        self.subs.as_ref().map_or(0.0, |s| {
            s.def(live.system)
                .pb_from_orbits(live.barycentre, gm, live.orbits.clone())
                .r_out_m()
        })
    }

    /// Une masse-test suivie passe-t-elle à moins de `radius_m` du barycentre global `barycentre` entre `from` et `to` ?
    fn approached(
        &self,
        barycentre: usize,
        radius_m: f64,
        from_tdb_s: f64,
        to_tdb_s: f64,
    ) -> Result<bool, WorldError> {
        let steps = ((to_tdb_s - from_tdb_s) / NEIGHBOURHOOD_STEP_S)
            .ceil()
            .max(1.0);
        let step_s = (to_tdb_s - from_tdb_s) / steps;
        for j in 0..self.propagator.len() {
            for n in 0..=steps as u32 {
                let t = if f64::from(n) == steps {
                    to_tdb_s
                } else {
                    from_tdb_s + f64::from(n) * step_s
                };
                let (x, v) = self.propagator.sample_particle(t, j).map_err(sim)?;
                let b = self.massive_state(barycentre, t)?;
                // Marge : le chemin possible jusqu'à l'échantillon voisin, majoré d'un quart.
                let reach_m = 0.625 * step_s * distance_m(v, b.velocity_m_per_s);
                if distance_m(x, b.position_m) - reach_m <= radius_m {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// Après la validation du bloc de masses-tests parti de `from` : un système figé qu'une masse-test suivie approche
    /// reprend au début du bloc, avant qu'elle n'y entre (le bloc est alors refait avec les lunes) ; un système en attente
    /// qu'aucune n'a approché de tout le bloc se refige à sa fin.
    pub(super) fn watch_frozen_neighbourhoods(
        &mut self,
        from_tdb_s: f64,
    ) -> Result<(), WorldError> {
        let Some(subs) = self.subs.as_ref() else {
            return Ok(());
        };
        let to = self.propagator.validated_time_tdb_s();
        if (subs.frozen.is_empty() && subs.waiting.is_empty()) || to <= from_tdb_s {
            return Ok(());
        }
        let mut near = Vec::new();
        for (k, f) in subs.frozen.iter().enumerate() {
            let radius_m = self.neighbourhood_m(&f.live, &f.gm);
            if f.near_tdb_s.is_none()
                && self.approached(f.live.barycentre, radius_m, from_tdb_s, to)?
            {
                near.push(k);
            }
        }
        let mut clear = Vec::new();
        for (&rank, _) in subs.waiting.iter().filter(|(_, t)| t.is_none()) {
            let Some(slot) = subs.slot_of(rank) else {
                continue;
            };
            let live = &subs.live[slot];
            let radius_m =
                REFREEZE_RATIO * self.neighbourhood_m(live, subs.set.systems()[slot].gm());
            if !self.approached(live.barycentre, radius_m, from_tdb_s, to)? {
                clear.push(rank);
            }
        }
        if let Some(subs) = self.subs.as_mut() {
            for k in near {
                subs.frozen[k].near_tdb_s = Some(from_tdb_s);
            }
            for rank in clear {
                subs.waiting.insert(rank, Some(to));
            }
        }
        Ok(())
    }

    /// `(rang, instant)` des systèmes en attente à refiger.
    pub(super) fn frozen_refreezes(&self) -> Vec<(usize, f64)> {
        self.subs.as_ref().map_or_else(Vec::new, |s| {
            s.waiting
                .iter()
                .filter(|(rank, _)| s.slot_of(**rank).is_some())
                .filter_map(|(rank, t)| Some((*rank, (*t)?)))
                .collect()
        })
    }

    /// `(rang, instant, réveil jusqu'à la fin)` : un intrus garde le système éveillé, le voisinage d'une masse-test
    /// seulement jusqu'à la prochaine mise en sommeil.
    pub(super) fn frozen_wakes(&self) -> Vec<(usize, f64, bool)> {
        self.subs.as_ref().map_or_else(Vec::new, |s| {
            s.frozen
                .iter()
                .filter_map(|f| {
                    let (t, keep) = match (f.wake_tdb_s, f.near_tdb_s) {
                        (Some(w), Some(n)) if n < w => (n, false),
                        (Some(w), _) => (w, true),
                        (None, n) => (n?, false),
                    };
                    Some((f.live.system, t, keep))
                })
                .collect()
        })
    }

    pub(super) fn has_frozen_wake_until(&self, t_tdb_s: f64) -> bool {
        self.frozen_wakes().iter().any(|(_, t, _)| *t <= t_tdb_s)
            || self.frozen_refreezes().iter().any(|(_, t)| *t <= t_tdb_s)
    }

    pub(super) fn frozen_member_state(
        &self,
        f: &Frozen,
        member: usize,
        t_tdb_s: f64,
    ) -> Result<StateVector, WorldError> {
        let b = self.massive_state(f.live.barycentre, t_tdb_s)?;
        let (rho, drho) = f
            .rho_m
            .get(member)
            .zip(f.drho_m_per_s.get(member))
            .ok_or_else(|| invalid("système figé : membre inconnu"))?;
        let add = |a: [f64; 3], x: &[f64; 3]| [a[0] + x[0], a[1] + x[1], a[2] + x[2]];
        Ok(StateVector {
            position_m: add(b.position_m, rho),
            velocity_m_per_s: add(b.velocity_m_per_s, drho),
        })
    }

    pub(super) fn system_offsets(&self) -> Vec<SystemOffsets> {
        let Some(subs) = self.subs.as_ref() else {
            return Vec::new();
        };
        let t = self.time_tdb_s;
        let live = subs
            .live
            .iter()
            .zip(subs.set.systems())
            .filter_map(|(l, sys)| {
                let offsets = if sys.time_tdb_s() == t {
                    sys.current_state()
                } else {
                    sys.rho_at(t).ok()?
                };
                Some((l.system, l.barycentre, offsets))
            });
        let frozen = subs.frozen.iter().map(|f| {
            (
                f.live.system,
                f.live.barycentre,
                (f.rho_m.clone(), f.drho_m_per_s.clone()),
            )
        });
        let mut out: Vec<SystemOffsets> = live
            .chain(frozen)
            .filter_map(|(system, barycentre, (rho_m, drho_m_per_s))| {
                Some(SystemOffsets {
                    system,
                    barycentre: self.massive_state(barycentre, t).ok()?,
                    rho_m,
                    drho_m_per_s,
                })
            })
            .collect();
        out.sort_by_key(|o| o.system);
        out
    }

    pub(super) fn freeze(&mut self, ranks: &[usize]) -> Result<(), WorldError> {
        let Some(subs) = self.subs.as_ref() else {
            return Ok(());
        };
        if !subs.live.iter().any(|l| ranks.contains(&l.system)) {
            return Ok(());
        }
        self.sync_test_masses()?;
        let t = self.time_tdb_s;
        let global = self.global_arrays_at(t)?;
        for &rank in ranks {
            let Some(subs) = self.subs.as_ref() else {
                break;
            };
            let Some(slot) = subs.slot_of(rank) else {
                if let Some(subs) = self.subs.as_mut() {
                    subs.waiting.remove(&rank);
                }
                continue;
            };
            let sys = &subs.set.systems()[slot];
            let (rho_m, drho_m_per_s) = if sys.time_tdb_s() == t {
                sys.current_state()
            } else {
                sys.rho_at(t).map_err(sim)?
            };
            let frozen = Frozen {
                live: subs.live[slot].clone(),
                gm: sys.gm().to_vec(),
                rho_m,
                drho_m_per_s,
                wake_tdb_s: None,
                near_tdb_s: None,
            };
            let barycentre = self.massive_state(frozen.live.barycentre, t)?.position_m;
            let r_out_m = self.neighbourhood_m(&frozen.live, &frozen.gm);
            let occupied = (0..self.propagator.len())
                .any(|j| distance_m(self.propagator.validated_state(j).0, barycentre) <= r_out_m);
            // Une rupture vue par un sous-système produit au-delà de `t` ne compte pas encore.
            let broken = sys.hierarchy_break().is_some_and(|b| b.t_tdb_s <= t);
            let intruded = broken || self.breaks(&frozen, &global);
            if let Some(subs) = self.subs.as_mut() {
                // Seulement occupé : à refiger quand le corps suivi sera parti.
                if occupied && !intruded {
                    subs.waiting.insert(rank, None);
                } else {
                    subs.waiting.remove(&rank);
                }
            }
            if occupied || intruded {
                continue;
            }
            if let Some(subs) = self.subs.as_mut() {
                subs.live.remove(slot);
                drop(subs.set.remove(slot));
                let at = subs.frozen.partition_point(|f| f.live.system < rank);
                subs.frozen.insert(at, frozen);
                // Ses entrées de Roche à venir sont celles de lunes qui ne sont plus calculées.
                self.tidal.retain(|e| {
                    ![e.primary, e.secondary]
                        .iter()
                        .any(|l| matches!(l, Local::Member { system, .. } if *system == rank))
                });
            }
        }
        // Le global déjà produit au-delà de l'instant de la région est relu : le réveil ne dépend pas de cette avance.
        let ends: Vec<f64> = (0..self.propagator.ring().len())
            .filter_map(|k| self.propagator.ring().entry(k))
            .map(|e| e.poly.t1_tdb_s)
            .filter(|end| *end > t && *end <= self.massive.time_tdb_s())
            .collect();
        for end in ends {
            self.watch_frozen_at(end)?;
        }
        self.apply_systems()
    }

    pub(super) fn thaw(&mut self, ranks: Option<&[usize]>) -> Result<(), WorldError> {
        let wanted = |f: &Frozen| ranks.is_none_or(|r| r.contains(&f.live.system));
        // Réveil complet : plus rien n'attend. Réveil partiel : ceux qu'une masse-test a réveillés attendent son départ.
        let neighbours: Vec<usize> = self
            .frozen_wakes()
            .into_iter()
            .filter(|(rank, _, keep)| !keep && ranks.is_some_and(|r| r.contains(rank)))
            .map(|(rank, ..)| rank)
            .collect();
        if let Some(subs) = self.subs.as_mut() {
            if ranks.is_none() {
                subs.waiting.clear();
            }
            subs.waiting
                .extend(neighbours.into_iter().map(|r| (r, None)));
        }
        if !self
            .subs
            .as_ref()
            .is_some_and(|s| s.frozen.iter().any(wanted))
        {
            return Ok(());
        }
        self.sync_test_masses()?;
        let t = self.time_tdb_s;
        let primary = self.propagator.config().primary;
        let Some(subs) = self.subs.as_mut() else {
            return Ok(());
        };
        let (thawed, kept): (Vec<Frozen>, Vec<Frozen>) = std::mem::take(&mut subs.frozen)
            .into_iter()
            .partition(wanted);
        subs.frozen = kept;
        let mut systems = Vec::new();
        while !subs.set.systems().is_empty() {
            systems.push((subs.live.remove(0), subs.set.remove(0)));
        }
        for f in thawed {
            let def = subs.def(f.live.system);
            let init = SubsystemInit {
                model: def
                    .model_for_ranks(def.mu_planet_effective_m3_per_s2, &f.live.ranks)
                    .map_err(sim)?,
                barycentre: f.live.barycentre,
                gm_m3_per_s2: f.gm,
                rho_m: f.rho_m,
                drho_m_per_s: f.drho_m_per_s,
                t0_tdb_s: t,
                eps: pandora_sim::constants::DEFAULT_EPS,
            };
            let integrator = Subsystems::integrator(&init, primary).map_err(sim)?;
            let mut live = f.live;
            live.pushed_end_s = t;
            systems.push((live, integrator));
        }
        systems.sort_by_key(|(l, _)| l.system);
        let (live, integrators): (Vec<_>, Vec<_>) = systems.into_iter().unzip();
        subs.set = SubsystemSet::new(integrators, subs.threads).map_err(sim)?;
        subs.live = live;
        subs.sync_models().map_err(sim)?;
        subs.set_primary(primary);
        self.apply_systems()
    }

    /// Règle P-B, anneaux annexes et formes de contact pour les systèmes désormais intégrés.
    fn apply_systems(&mut self) -> Result<(), WorldError> {
        let pb = self.pb_config();
        self.propagator.set_pb_keeping_ring(pb).map_err(sim)?;
        // Comme après chaque pas du global (donc comme à la relecture d'une partie) : les sous-systèmes le suivent.
        self.advance_subsystems()?;
        self.refresh_shapes()
    }
}
