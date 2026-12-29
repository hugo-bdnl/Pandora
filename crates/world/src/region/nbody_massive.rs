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
use pandora_sim::codec::MAX_MASSIVE_BODIES;
use pandora_sim::testmass::MAX_PB_BODIES;
use pandora_sim::{BodyState, ForceModel, Integrator, State, test_mass_dt_max_s};

use super::member_edit::{MemberChange, MemberEdit};
use super::{Local, NBodyRegion};
use crate::error::WorldError;
use crate::region::{MassiveApplied, MassiveEdit, check_finite_state, invalid};

/// Cible d'une édition : un corps massif de l'état, ou un membre d'un système vivant (lot 1e).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    Massive(usize),
    Member { system: usize, member: usize },
}

/// Demande validée : indices dans l'état massif.
#[derive(Debug, Default)]
struct Plan {
    gm: Vec<(usize, f64)>,
    radius: Vec<(usize, f64)>,
    /// `(indice local, cible, état)`, dans l'ordre des changements.
    state: Vec<(usize, Target, StateVector)>,
    /// `(indice local, indice massif, variation de vitesse)`, ajoutée à l'état exact de la coupe.
    kick: Vec<(usize, usize, [f64; 3])>,
    /// Éditions des membres de systèmes vivants (GM, rayon, état), dans l'ordre des changements.
    members: Vec<MemberEdit>,
    remove_massive: BTreeSet<usize>,
    /// Corps massifs qui deviennent des points massifs. Un membre d'un système vivant resté tel n'a rien à changer
    /// (sans figure propre : sinon son système est dissous avant, `disruption_dissolutions`).
    point_mass: BTreeSet<usize>,
    remove_locals: BTreeSet<usize>,
    /// Corps ajoutés, dans l'ordre des changements (lot P6c1).
    add: Vec<BodyState>,
}

impl<I: Integrator> NBodyRegion<I> {
    /// Majorant du nombre de corps massifs : `Local::Massive` et `Local::Member`. L'état IAS15 porte un corps par `Massive` et
    /// un barycentre par système vivant (au plus un par groupe de membres) ; une dissolution (`fold_system`) remplace ce
    /// barycentre par ses `k` membres. Ce compte majore donc l'état courant et l'état après toute dissolution.
    pub(super) fn massive_bound(&self) -> usize {
        self.locals
            .iter()
            .filter(|l| matches!(l, Local::Massive(_) | Local::Member { .. }))
            .count()
    }

    /// Un second amas de l'astre `local` tient-il ? Le plafond de la partie (`MAX_MASSIVE_BODIES`), et celui de la règle
    /// P-B tant qu'un système reste vivant une fois celui de l'astre dissous (deux amas le dissolvent).
    pub(super) fn room_for_a_fragment(&self, local: usize) -> bool {
        if self.massive_bound() >= MAX_MASSIVE_BODIES {
            return false;
        }
        let Some(subs) = self.subs.as_ref() else {
            return true;
        };
        let own = match self.locals.get(local) {
            Some(Local::Member { system, .. }) => subs.slot_of(*system),
            _ => None,
        };
        if subs.live.len() == usize::from(own.is_some()) {
            return true;
        }
        // Une dissolution remplace le barycentre par les membres.
        let unfolded = own.map_or(0, |slot| subs.live[slot].ranks.len().saturating_sub(1));
        self.propagator.config().gm_m3_per_s2.len() + unfolded < MAX_PB_BODIES
    }

    /// Étape 0 : résout les indices locaux et refuse ce qui ne peut pas s'appliquer. Ne touche à rien.
    fn plan_massive(&self, edits: &[MassiveEdit]) -> Result<Plan, WorldError> {
        let target = |local: usize| -> Result<Target, WorldError> {
            match self.locals.get(local) {
                Some(Local::Massive(i)) => Ok(Target::Massive(*i)),
                Some(Local::Member { system, member }) => Ok(Target::Member {
                    system: *system,
                    member: *member,
                }),
                Some(Local::Parked) => Err(invalid("région N-corps : masse-test non suivie")),
                Some(Local::TestMass(_)) => Err(invalid(format!(
                    "région N-corps : l'indice local {local} est une masse-test, pas un corps massif"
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
                    match target(*local)? {
                        Target::Massive(i) => plan.gm.push((i, *gm_m3_per_s2)),
                        Target::Member { system, member } => plan.members.push(MemberEdit {
                            system,
                            member,
                            change: MemberChange::Gm(*gm_m3_per_s2),
                        }),
                    }
                }
                MassiveEdit::SetRadius { local, radius_m } => {
                    if !(radius_m.is_finite() && *radius_m > 0.0) {
                        return Err(invalid("région N-corps : rayon fini et > 0 exigé"));
                    }
                    match target(*local)? {
                        Target::Massive(i) => plan.radius.push((i, *radius_m)),
                        Target::Member { system, member } => plan.members.push(MemberEdit {
                            system,
                            member,
                            change: MemberChange::Radius(*radius_m),
                        }),
                    }
                }
                MassiveEdit::SetState { local, state } => {
                    check_finite_state(state)?;
                    let target = target(*local)?;
                    if let Target::Member { system, member } = target {
                        plan.members.push(MemberEdit {
                            system,
                            member,
                            change: MemberChange::State(*state),
                        });
                    }
                    plan.state.push((*local, target, *state));
                }
                MassiveEdit::Kick {
                    local,
                    velocity_change_m_per_s,
                } => {
                    if !velocity_change_m_per_s.iter().all(|v| v.is_finite()) {
                        return Err(invalid(
                            "région N-corps : variation de vitesse finie exigée",
                        ));
                    }
                    match target(*local)? {
                        Target::Massive(i) => {
                            plan.kick.push((*local, i, *velocity_change_m_per_s));
                        }
                        Target::Member { .. } => {
                            return Err(invalid(
                                "région N-corps : pas d'impulsion sur un membre de système",
                            ));
                        }
                    }
                }
                MassiveEdit::Remove { local } => {
                    match target(*local)? {
                        Target::Massive(i) => {
                            plan.remove_massive.insert(i);
                        }
                        // Lune d'un système vivant qui en garde au moins une (EF-20, lot 1f) : le système reste vivant. La
                        // planète et la dernière lune sont repliées avant (`RegionPropagator::apply_massive`).
                        Target::Member { system, member } => plan.members.push(MemberEdit {
                            system,
                            member,
                            change: MemberChange::Remove,
                        }),
                    }
                    plan.remove_locals.insert(*local);
                }
                MassiveEdit::PointMass { local } => {
                    if let Target::Massive(i) = target(*local)? {
                        plan.point_mass.insert(i);
                    }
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
        for edit in &plan.members {
            let removed_too = plan.members.iter().any(|r| {
                r.change == MemberChange::Remove
                    && r.system == edit.system
                    && r.member == edit.member
            });
            if removed_too && edit.change != MemberChange::Remove {
                return Err(invalid(
                    "région N-corps : un membre retiré par l'événement ne peut pas être modifié",
                ));
            }
        }
        let touched = plan
            .gm
            .iter()
            .map(|(i, _)| *i)
            .chain(plan.radius.iter().map(|(i, _)| *i))
            .chain(plan.state.iter().filter_map(|(_, t, _)| match t {
                Target::Massive(i) => Some(*i),
                Target::Member { .. } => None,
            }))
            .chain(plan.kick.iter().map(|k| k.1));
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
        // Plafond par région (les forces sont en O(N²)) : refus avant toute coupe, le même que celui du décodeur. Pire cas
        // après dissolution (les membres des sous-systèmes comptent, `massive_bound`).
        let massive_after = self.massive_bound() - plan.remove_massive.len() + plan.add.len();
        if massive_after > MAX_MASSIVE_BODIES {
            return Err(invalid(format!(
                "région N-corps : {massive_after} corps massifs, au plus {MAX_MASSIVE_BODIES}"
            )));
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
        // Franchissements constatés par la coupe (D137), indices locaux d'avant l'événement.
        let cut_crossings = self.take_cut_crossings();
        // Étape 2.
        let before = self.massive.state();
        if before.t_tdb_s != t_e_tdb_s {
            return Err(invalid(
                "région N-corps : l'état massif coupé n'est pas à l'instant de l'événement (EF-14)",
            ));
        }
        let mut bodies = before.bodies.clone();
        // Membres de systèmes vivants (lot 1e, ADR-0029 § 4) : barycentre, GM et intégrateur du système recalculés. AVANT le
        // décalage des indices par les retraits (les indices des barycentres sont ceux de `bodies`).
        let members = self.apply_member_edits(t_e_tdb_s, &plan.members, &mut bodies)?;
        // Sous-systèmes : indices décalés par les retraits, orbites des lunes recalculées (D118, rayons conservés).
        self.rebase_subsystems(&plan.remove_massive)?;
        if let Some(subs) = self.subs.as_mut() {
            subs.refresh_orbits();
        }
        let mut applied = MassiveApplied::default();
        for (local, target, state) in &plan.state {
            let previous = match *target {
                Target::Massive(index) => {
                    let b = &before.bodies[index];
                    bodies[index].position_m = state.position_m;
                    bodies[index].velocity_m_per_s = state.velocity_m_per_s;
                    StateVector {
                        position_m: b.position_m,
                        velocity_m_per_s: b.velocity_m_per_s,
                    }
                }
                // Le membre est déjà à son nouvel état (`apply_member_edits`) ; l'état d'avant est son état absolu.
                Target::Member { system, member } => {
                    *members.previous.get(&(system, member)).ok_or_else(|| {
                        invalid("région N-corps : état d'un membre édité sans état précédent")
                    })?
                }
            };
            applied.previous_states.push((*local, previous));
        }
        for &(local, index, dv) in &plan.kick {
            let b = &mut bodies[index];
            let previous = StateVector {
                position_m: b.position_m,
                velocity_m_per_s: b.velocity_m_per_s,
            };
            b.velocity_m_per_s = std::array::from_fn(|k| b.velocity_m_per_s[k] + dv[k]);
            applied.previous_states.push((local, previous));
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
            .chain(plan.state.iter().filter_map(|(_, t, _)| match t {
                Target::Massive(i) => Some(*i),
                Target::Member { .. } => None,
            }))
            .chain(plan.kick.iter().map(|k| k.1))
            .collect();
        for &i in &plan.point_mass {
            self.forget_dissolved(i - plan.remove_massive.range(..i).count());
        }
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
        let zonal = self.massive.zonal().map(|z| {
            let mut field = z.after_removal(&plan.remove_massive);
            for &i in &plan.point_mass {
                field = field.without_oblateness(i - plan.remove_massive.range(..i).count());
            }
            std::sync::Arc::new(field)
        });
        // Étape 4.
        let after = State {
            t_tdb_s: t_e_tdb_s,
            bodies,
        };
        // Lunes du global rendues non liées par l'événement (D137, EF-45) : critère faux avant, vrai après (indices locaux d'AVANT).
        applied.moons_unbound = cut_crossings
            .iter()
            .map(|c| crate::region::MoonUnbound {
                planet_local: c.planet_local,
                moon_local: c.moon_local,
                motif: c.motif,
            })
            .collect();
        for m in self.moons_unbound_at_event(
            (&before.bodies, primary_old),
            (&after.bodies, primary_new),
            &plan.remove_massive,
        ) {
            if !applied
                .moons_unbound
                .iter()
                .any(|k| (k.planet_local, k.moon_local) == (m.planet_local, m.moon_local))
            {
                applied.moons_unbound.push(m);
            }
        }
        self.massive.set_zonal(zonal.clone()).map_err(super::sim)?;
        self.massive
            .set_dissolved(self.block_systems(&after.bodies)?)
            .map_err(super::sim)?;
        self.massive.reset(&after, forces).map_err(super::sim)?;
        // Étape 5.
        if let Some(subs) = self.subs.as_mut() {
            subs.set_primary(primary_new);
        }
        // Contrôle des déclencheurs à `t_e` pour TOUS les systèmes vivants (A1 de la revue du lot 1e, ADR-0029 § 4 et § 6), après
        // `set_primary` (qui réarme la surveillance).
        self.check_hierarchy_at_event(&after.bodies);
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
        // Membres édités : corps virtuels dans `members_after` (marquage « hors domaine », D27), séparés de `bodies_after` : les
        // entrées de Roche indexent l'état massif et ne voient que lui. `changed_members_after` indexe `members_after`.
        for body in members.edited.values() {
            applied
                .changed_members_after
                .push(applied.members_after.len());
            applied.members_after.push(body.clone());
        }
        self.massive_template = after.bodies;
        for local in plan.remove_locals.iter().rev() {
            self.locals.remove(*local);
        }
        for l in &mut self.locals {
            if let Local::Massive(k) = l {
                *k -= plan.remove_massive.range(..*k).count();
            }
        }
        // Lunes retirées d'un système vivant (lot 1f) : les rangs des membres suivants reculent (du plus grand au plus petit).
        let mut gone: Vec<(usize, usize)> = plan
            .members
            .iter()
            .filter(|e| e.change == MemberChange::Remove)
            .map(|e| (e.system, e.member))
            .collect();
        gone.sort_unstable_by(|a, b| b.cmp(a));
        for &(system, removed) in &gone {
            for l in &mut self.locals {
                if let Local::Member { system: s, member } = l
                    && *s == system
                    && *member > removed
                {
                    *member -= 1;
                }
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
        self.refresh_shapes()?;
        // R-2 b sur les membres édités (lot 1f, passe 3) : leurs entrées de Roche sont recalculées à l'état courant des systèmes.
        self.tidal_after_members(t_e_tdb_s, &members.systems, &members.changed, &gone);
        applied.changed_member_ranks = members.changed.clone();
        Ok(applied)
    }
}
