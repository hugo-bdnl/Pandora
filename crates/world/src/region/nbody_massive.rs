//! Chemin unique d'un changement de corps massif (lot P5b ; evenements-corps-massifs.md § 2).
//!
//! Sous-module de `nbody` (accès aux champs privés de la région). Étapes, numérotées comme dans la spec :
//! 0. validation de la demande AVANT toute coupe (un refus ne change rien) ;
//! 1. `hard_sync(t_e)` : le massif est repris du pas naturel qui contient `t_e` puis coupé en `t_e` (EF-14) ;
//! 2. lecture de `S = massive.state()` et changement sur une copie, ordre des autres corps inchangé ;
//! 3. primaire retiré : `primary = None`, `solar_1pn = false` AVANT `reset` ;
//! 4. `massive.reset(&S', forces)` (pas d'essai `dt_init`, prédicteurs à zéro) ;
//! 5. propagateur reconstruit : champ, `dt_max` (§ 6.3), anneau vide, `t_g = t_e`, particules NEUVES.
//!
//! Lot P6c1 : `MassiveEdit::Add` ajoute un corps en FIN d'état massif, après les retraits (le primaire ne change jamais) ;
//! aucun refus de recouvrement, la production suivante détecte le contact à `t_e`. `changed_after` ne contient pas les
//! corps ajoutés, `added_locals` donne leurs indices locaux.
//!
//! Aucun recentrage du barycentre (§ 1, § 3) : les états des corps restants sont recopiés bit à bit. Mutation sur
//! place : `rebuild_for_field` remplace les particules (hors boucle chaude).

use std::collections::BTreeSet;

use pandora_model::StateVector;
use pandora_sim::{BodyState, ForceModel, Integrator, State, test_mass_dt_max_s};

use super::{Local, NBodyRegion};
use crate::error::WorldError;
use crate::region::{MassiveApplied, MassiveEdit, check_finite_state, invalid};

/// Demande validée : indices dans l'état massif.
#[derive(Debug, Default)]
struct Plan {
    gm: Vec<(usize, f64)>,
    radius: Vec<(usize, f64)>,
    /// `(indice local, indice massif, état)`.
    state: Vec<(usize, usize, StateVector)>,
    remove_massive: BTreeSet<usize>,
    remove_locals: BTreeSet<usize>,
    /// Corps ajoutés, dans l'ordre des changements (lot P6c1).
    add: Vec<BodyState>,
}

impl<I: Integrator> NBodyRegion<I> {
    /// Étape 0 : résout les indices locaux et refuse ce qui ne peut pas s'appliquer. Ne touche à rien.
    fn plan_massive(&self, edits: &[MassiveEdit]) -> Result<Plan, WorldError> {
        let massive_index = |local: usize| -> Result<usize, WorldError> {
            match self.locals.get(local) {
                Some(Local::Massive(i)) => Ok(*i),
                Some(Local::TestMass(_)) => Err(invalid(format!(
                    "région N-corps : l'indice local {local} est une masse-test, pas un corps massif"
                ))),
                Some(Local::Member { .. }) => Err(invalid(format!(
                    "région N-corps : l'indice local {local} est un membre de sous-système : dissoudre le système d'abord"
                ))),
                None => Err(invalid(format!(
                    "région N-corps : indice local {local} absent"
                ))),
            }
        };
        let mut plan = Plan::default();
        for edit in edits {
            match edit {
                MassiveEdit::SetGm {
                    local,
                    gm_m3_per_s2,
                } => {
                    if !(gm_m3_per_s2.is_finite() && *gm_m3_per_s2 > 0.0) {
                        return Err(invalid(
                            "région N-corps : GM d'un corps massif fini et > 0 exigé",
                        ));
                    }
                    plan.gm.push((massive_index(*local)?, *gm_m3_per_s2));
                }
                MassiveEdit::SetRadius { local, radius_m } => {
                    if !(radius_m.is_finite() && *radius_m > 0.0) {
                        return Err(invalid("région N-corps : rayon fini et > 0 exigé"));
                    }
                    plan.radius.push((massive_index(*local)?, *radius_m));
                }
                MassiveEdit::SetState { local, state } => {
                    check_finite_state(state)?;
                    plan.state.push((*local, massive_index(*local)?, *state));
                }
                MassiveEdit::Remove { local } => {
                    plan.remove_massive.insert(massive_index(*local)?);
                    plan.remove_locals.insert(*local);
                }
                MassiveEdit::Add { body } => {
                    check_finite_state(&StateVector {
                        position_m: body.position_m,
                        velocity_m_per_s: body.velocity_m_per_s,
                    })?;
                    if !(body.gm_m3_per_s2.is_finite() && body.gm_m3_per_s2 > 0.0) {
                        return Err(invalid(
                            "région N-corps : GM d'un corps massif ajouté fini et > 0 exigé",
                        ));
                    }
                    if !(body.radius_m.is_finite() && body.radius_m >= 0.0) {
                        return Err(invalid(
                            "région N-corps : rayon d'un corps massif ajouté fini et >= 0 exigé",
                        ));
                    }
                    plan.add.push(body.clone());
                }
            }
        }
        let touched = plan
            .gm
            .iter()
            .map(|(i, _)| *i)
            .chain(plan.radius.iter().map(|(i, _)| *i))
            .chain(plan.state.iter().map(|(_, i, _)| *i));
        for i in touched {
            if plan.remove_massive.contains(&i) {
                return Err(invalid(
                    "région N-corps : un corps retiré par l'événement ne peut pas être modifié",
                ));
            }
        }
        let massive_total = self
            .locals
            .iter()
            .filter(|l| matches!(l, Local::Massive(_)))
            .count();
        if plan.remove_massive.len() >= massive_total {
            return Err(invalid(
                "région N-corps : le dernier corps massif ne peut pas être retiré",
            ));
        }
        Ok(plan)
    }

    /// Applique `edits` à `t_e` en une seule coupe (voir le module). Le monde est déjà à `t_e`.
    ///
    /// # Errors
    /// Demande invalide : région inchangée. Échec de la coupe ou de la reconstruction : l'appelant restaure le
    /// snapshot pris juste avant (ADR-0021 règle 6).
    pub fn apply_massive(
        &mut self,
        t_e_tdb_s: f64,
        edits: &[MassiveEdit],
    ) -> Result<MassiveApplied, WorldError> {
        let plan = self.plan_massive(edits)?;
        // Étape 1.
        self.hard_sync(t_e_tdb_s, false)?;
        // Sous-systèmes : indices décalés par les retraits, orbites des lunes recalculées (D118).
        self.rebase_subsystems(&plan.remove_massive)?;
        if let Some(subs) = self.subs.as_mut() {
            subs.refresh_orbits();
        }
        // Étape 2.
        let before = self.massive.state();
        if before.t_tdb_s != t_e_tdb_s {
            return Err(invalid(
                "région N-corps : l'état massif coupé n'est pas à l'instant de l'événement (EF-14)",
            ));
        }
        let mut bodies = before.bodies.clone();
        let mut applied = MassiveApplied::default();
        for (local, index, state) in &plan.state {
            let b = &before.bodies[*index];
            applied.previous_states.push((
                *local,
                StateVector {
                    position_m: b.position_m,
                    velocity_m_per_s: b.velocity_m_per_s,
                },
            ));
            bodies[*index].position_m = state.position_m;
            bodies[*index].velocity_m_per_s = state.velocity_m_per_s;
        }
        for (index, gm) in &plan.gm {
            bodies[*index].gm_m3_per_s2 = *gm;
        }
        for (index, radius) in &plan.radius {
            bodies[*index].radius_m = *radius;
        }
        // Étape 3 : le primaire et ses dépendances. Les retraits se font du plus grand indice au plus petit.
        let primary_old = self.propagator.config().primary;
        let primary_removed = primary_old.is_some_and(|p| plan.remove_massive.contains(&p));
        let changed_before: BTreeSet<usize> = plan
            .gm
            .iter()
            .map(|(i, _)| *i)
            .chain(plan.radius.iter().map(|(i, _)| *i))
            .chain(plan.state.iter().map(|(_, i, _)| *i))
            .collect();
        let primary_new = match primary_old {
            Some(p) if !primary_removed => Some(p - plan.remove_massive.range(..p).count()),
            _ => None,
        };
        for index in plan.remove_massive.iter().rev() {
            bodies.remove(*index);
        }
        // Les ajouts viennent APRÈS les retraits, en fin d'état massif : le primaire (indice 0) ne change jamais.
        let first_added = bodies.len();
        bodies.extend(plan.add.iter().cloned());
        let forces = ForceModel {
            solar_1pn: self.forces.solar_1pn && primary_new.is_some(),
            ..self.forces
        };
        // Corps aplatis (J2 / J4, lot 1b) : les retraits décalent les indices massifs ; J2, J4 et R_ref restent ceux de la
        // source (« non recalculé », CA-111), le pôle est cinématique.
        let zonal = self
            .massive
            .zonal()
            .map(|z| std::sync::Arc::new(z.after_removal(&plan.remove_massive)));
        // Étape 4.
        let after = State {
            t_tdb_s: t_e_tdb_s,
            bodies,
        };
        self.massive.set_zonal(zonal.clone()).map_err(super::sim)?;
        self.massive
            .set_dissolved(self.block_systems()?)
            .map_err(super::sim)?;
        self.massive.reset(&after, forces).map_err(super::sim)?;
        // Étape 5.
        if let Some(subs) = self.subs.as_mut() {
            subs.set_primary(primary_new);
        }
        let field = pandora_sim::TestMassField {
            gm_m3_per_s2: after.bodies.iter().map(|b| b.gm_m3_per_s2).collect(),
            radius_m: after.bodies.iter().map(|b| b.radius_m).collect(),
            primary: primary_new,
            solar_1pn: forces.solar_1pn,
        };
        let dt_max_s = test_mass_dt_max_s(&after.bodies, primary_new);
        if self.has_subsystems() {
            let pb = self.pb_config();
            self.propagator
                .set_field_full(field.clone(), zonal.clone(), pb.clone())
                .map_err(super::sim)?;
            self.propagator
                .rebuild_for_field_full(field, zonal, pb, dt_max_s)
                .map_err(super::sim)?;
        } else {
            self.propagator
                .set_field_with_zonal(field.clone(), zonal)
                .map_err(super::sim)?;
            self.propagator
                .rebuild_for_field(field, dt_max_s)
                .map_err(super::sim)?;
        }
        // Étape 6 (côté région) : gabarit, modèle de forces, correspondance des indices, état de reprise.
        self.forces = forces;
        applied.bodies_after.clone_from(&after.bodies);
        applied.primary_after = primary_new;
        applied.changed_after = changed_before
            .iter()
            .map(|i| i - plan.remove_massive.range(..*i).count())
            .collect();
        self.massive_template = after.bodies;
        for local in plan.remove_locals.iter().rev() {
            self.locals.remove(*local);
        }
        for l in &mut self.locals {
            if let Local::Massive(k) = l {
                *k -= plan.remove_massive.range(..*k).count();
            }
        }
        for offset in 0..plan.add.len() {
            applied.added_locals.push(self.locals.len());
            self.locals.push(Local::Massive(first_added + offset));
        }
        self.resume.clear();
        self.resume
            .push_back((self.massive.time_tdb_s(), self.massive.snapshot()));
        self.massive_contact = None;
        applied.removed_locals = plan.remove_locals.into_iter().collect();
        applied.primary_removed = primary_removed;
        Ok(applied)
    }
}
