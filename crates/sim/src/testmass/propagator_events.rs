//! Événements sur les masses-tests du propagateur : ajout, remplacement, retrait, journal du bloc et rejeu
//! (ADR-0009 règle 6). Découpé de `propagator.rs` (lot P6b, étape 0, sans changement de comportement).

use std::sync::Arc;

use crate::state::SimError;

use crate::tidal::TidalEntry;

use super::blocks::Direction;
use super::contact::{ParticleTidalEntry, TestMassProps, members_cover, tidal_entries_at};
use super::particle::{
    ParticleState, RECORD_STRIDE, ShardStats, check_contact_at, propagate_particle,
};
use super::propagator::{TestMassPropagator, check_finite_state};
use super::propagator_codec::ARMED_TIME_TOLERANCE_S;
use super::propagator_run::make_context;

/// Examen « à l'instant » de Roche (R-2 b) en attente d'un anneau qui couvre son instant : après un événement
/// massif, l'anneau est vide jusqu'à la production des premiers polynômes. Exécuté avant la prochaine propagation.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ArmedCheck {
    pub(super) t_rel_s: f64,
    pub(super) particles: Option<Vec<usize>>,
    pub(super) bodies: Option<Vec<usize>>,
}

/// Événement sur une masse-test, gardé avec le bloc qui le contient et rejoué après lui par `restore`, `rewind_to` :
/// la trajectoire d'une masse-test ne dépend que de son état à l'instant de l'événement et de l'anneau (ADR-0009
/// règle 6), donc rejouer après la propagation du bloc rend les mêmes bits que l'application en cours de bloc.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Event {
    Add {
        t_rel_s: f64,
        x: [f64; 3],
        v: [f64; 3],
        props: TestMassProps,
    },
    Set {
        index: usize,
        t_rel_s: f64,
        x: [f64; 3],
        v: [f64; 3],
    },
    Remove {
        index: usize,
    },
    /// Changement des propriétés de contact à `t_rel_s` : sans effet sur une trajectoire, journalisé pour le rejeu
    /// (la détection est refaite depuis `t_rel_s`, voir `propagator_props.rs`).
    Props {
        index: usize,
        t_rel_s: f64,
        props: TestMassProps,
    },
}

impl TestMassPropagator {
    /// Ajoute une masse-test à l'instant `t_tdb_s` (apparition, EF-21) SANS couper ni modifier les autres : elle part
    /// de `t_tdb_s` avec b = 0 et le pas d'essai du § 2.3, puis rejoint seule l'état commun (indépendance, D5).
    /// Renvoie son indice. L'événement est gardé avec le dernier bloc : un snapshot de ce bloc le rejoue. Propriétés
    /// de contact inconnues ([`Self::add_particle_with`]).
    ///
    /// # Errors
    /// État non fini, instant postérieur à l'état commun, anneau ne couvrant pas `[t, état commun]`, échec numérique.
    pub fn add_particle(
        &mut self,
        t_tdb_s: f64,
        x: [f64; 3],
        v: [f64; 3],
    ) -> Result<usize, SimError> {
        self.add_particle_with(t_tdb_s, x, v, TestMassProps::default())
    }

    /// Comme [`Self::add_particle`], avec le rayon et le GM de la masse-test (lus par la détection de contact). Une
    /// masse-test créée dans un corps massif, sur sa surface ou à moins de `R_j + R_p` est en contact à `t_tdb_s`.
    ///
    /// # Errors
    /// Celles d'`add_particle`, plus des propriétés invalides.
    pub fn add_particle_with(
        &mut self,
        t_tdb_s: f64,
        x: [f64; 3],
        v: [f64; 3],
        props: TestMassProps,
    ) -> Result<usize, SimError> {
        let t_rel_s = self.checked_relative_time(t_tdb_s)?;
        let index = self.add_internal(t_rel_s, x, v, props)?;
        self.record(Event::Add {
            t_rel_s,
            x,
            v,
            props,
        });
        Ok(index)
    }

    /// Change le rayon et le GM de la masse-test `i` au temps validé (EF-17, D55) : aucune trajectoire ne change, la
    /// détection lit les nouvelles valeurs à partir de maintenant. Journalisé dans le bloc courant (rejeu). Voir
    /// [`Self::set_particle_props_at`] pour un instant antérieur.
    ///
    /// # Errors
    /// Indice inconnu, propriétés invalides.
    pub fn set_particle_props(&mut self, i: usize, props: TestMassProps) -> Result<(), SimError> {
        let t_rel_s = self.t_common_rel_s;
        self.set_props_internal(i, t_rel_s, props)?;
        self.record(Event::Props {
            index: i,
            t_rel_s,
            props,
        });
        Ok(())
    }

    /// Comme [`Self::set_particle_props`], à l'instant `t_tdb_s` (événement de modification, ADR-0023 point 6) : les
    /// contacts et les entrées de Roche d'instant `>= t_tdb_s` sont ceux des nouvelles propriétés, même dans un bloc
    /// déjà validé ; ceux d'avant ne changent pas. Aucune trajectoire ne change d'un bit (seule la détection lit ces
    /// valeurs) : la détection est refaite sur la sortie dense gardée, sans repropager.
    ///
    /// # Errors
    /// Indice inconnu, propriétés invalides, instant postérieur à l'état commun ou antérieur au dernier bloc gardé, ou
    /// particule gelée en contact après `t_tdb_s` dont les nouvelles propriétés ne donnent aucun contact dans la
    /// sortie dense gardée (la trajectoire d'après le contact n'existe pas : restaurer un snapshot et rejouer).
    pub fn set_particle_props_at(
        &mut self,
        i: usize,
        t_tdb_s: f64,
        props: TestMassProps,
    ) -> Result<(), SimError> {
        let t_rel_s = self.checked_relative_time(t_tdb_s)?;
        self.set_props_internal(i, t_rel_s, props)?;
        self.record(Event::Props {
            index: i,
            t_rel_s,
            props,
        });
        Ok(())
    }

    pub(super) fn add_internal(
        &mut self,
        t_rel_s: f64,
        x: [f64; 3],
        v: [f64; 3],
        props: TestMassProps,
    ) -> Result<usize, SimError> {
        let index = self.particles.len();
        check_finite_state(index, &x, &v)?;
        props.validate(index)?;
        self.particles.push(ParticleState::with_props(x, v, props));
        for s in &mut self.spans {
            s.push_particle_records();
        }
        self.catch_up(index, t_rel_s)
            .and_then(|()| self.examine_particle(index, t_rel_s, (x, v), None))
            .inspect_err(|_| {
                self.particles.pop();
                for s in &mut self.spans {
                    s.pop_particle_records();
                }
            })?;
        Ok(index)
    }

    /// Remplace l'état de la masse-test `i` à l'instant `t_tdb_s` (modification, EF-17) : mêmes règles
    /// qu'`add_particle`. Transactionnel : en cas d'échec, l'ancien état et l'ancienne sortie dense sont rétablis.
    ///
    /// # Errors
    /// Indice inconnu, état non fini, instant hors de l'état commun, échec numérique.
    pub fn set_particle_state(
        &mut self,
        i: usize,
        t_tdb_s: f64,
        x: [f64; 3],
        v: [f64; 3],
    ) -> Result<(), SimError> {
        let t_rel_s = self.checked_relative_time(t_tdb_s)?;
        self.set_internal(i, t_rel_s, x, v)?;
        self.record(Event::Set {
            index: i,
            t_rel_s,
            x,
            v,
        });
        Ok(())
    }

    pub(super) fn set_internal(
        &mut self,
        i: usize,
        t_rel_s: f64,
        x: [f64; 3],
        v: [f64; 3],
    ) -> Result<(), SimError> {
        if i >= self.particles.len() {
            return Err(SimError::Invalid(format!("masse-test {i} inconnue")));
        }
        check_finite_state(i, &x, &v)?;
        let props = self.particles[i].props;
        let mut fresh = ParticleState::with_props(x, v, props);
        // Les entrées de Roche antérieures à l'événement restent vraies ; la trajectoire d'après est nouvelle.
        fresh.tidal_entries = self.particles[i]
            .tidal_entries
            .iter()
            .filter(|e| e.t_rel_s < t_rel_s)
            .copied()
            .collect();
        // Un visiteur déplacé ou modifié garde sa force (§ 3.1).
        fresh.ng = self.particles[i].ng.clone();
        let old_state = std::mem::replace(&mut self.particles[i], fresh);
        let old_records: Vec<Arc<Vec<f64>>> = self
            .spans
            .iter()
            .map(|s| Arc::clone(&s.records[i]))
            .collect();
        for s in &mut self.spans {
            // L'ancienne trajectoire ne vaut plus à partir de l'événement. Un bloc dont rien n'est coupé n'est pas
            // écrit (donc pas copié si une vue le retient).
            let rec = &s.records[i];
            let keep = (0..rec.len() / RECORD_STRIDE)
                .take_while(|k| rec[k * RECORD_STRIDE] < t_rel_s)
                .count();
            if keep * RECORD_STRIDE < rec.len() {
                s.particle_records_mut(i).truncate(keep * RECORD_STRIDE);
            }
        }
        self.catch_up(i, t_rel_s)
            .and_then(|()| self.examine_particle(i, t_rel_s, (x, v), None))
            .inspect_err(|_| {
                self.particles[i] = old_state.clone();
                for (s, rec) in self.spans.iter_mut().zip(old_records.iter()) {
                    s.restore_particle_records(i, Arc::clone(rec));
                }
            })
    }

    /// Retire la masse-test `i` (suppression, EF-20) ; les suivantes sont décalées d'un rang. Les autres masses-tests
    /// ne sont ni coupées ni modifiées.
    ///
    /// # Errors
    /// Indice inconnu.
    pub fn remove_particle(&mut self, i: usize) -> Result<(), SimError> {
        self.remove_internal(i)?;
        self.record(Event::Remove { index: i });
        Ok(())
    }

    /// Retire d'un coup les masses-tests `removed` (indices croissants), sans journal de bloc : aucun bloc ne doit être
    /// gardé (suspension, ADR-0033 § 3). O(n), contre O(n²) pour des retraits un à un.
    ///
    /// # Errors
    /// Bloc encore gardé, indices non croissants ou hors du jeu (rien n'est modifié).
    pub fn remove_particles_between_blocks(&mut self, removed: &[usize]) -> Result<(), SimError> {
        let ascending = removed.windows(2).all(|w| w[0] < w[1]);
        if !self.spans.is_empty()
            || !ascending
            || removed.last().is_some_and(|&i| i >= self.particles.len())
        {
            return Err(SimError::Invalid(
                "retrait groupé de masses-tests refusé".into(),
            ));
        }
        let mut index = 0;
        self.particles.retain(|_| {
            let keep = removed.binary_search(&index).is_err();
            index += 1;
            keep
        });
        renumber_armed(&mut self.armed, |c| &mut c.particles, removed);
        Ok(())
    }

    pub(super) fn remove_internal(&mut self, i: usize) -> Result<(), SimError> {
        if i >= self.particles.len() {
            return Err(SimError::Invalid(format!("masse-test {i} inconnue")));
        }
        self.particles.remove(i);
        for s in &mut self.spans {
            s.remove_particle_records(i);
        }
        // Les examens armés visent des particules par indice : retirer `i` et reculer les suivants (revue P6e2, M1).
        renumber_armed(&mut self.armed, |c| &mut c.particles, &[i]);
        Ok(())
    }

    /// Les indices de corps visés par les examens armés changent (`map` : ancien indice -> nouvel indice, `None` : le corps n'existe
    /// plus). Indices massifs ET virtuels (membres, règle P-B) : un ajout de corps massif, un retrait de lune ou une dissolution au
    /// même instant décalent les indices virtuels, que `bodies_removed` ne suit pas. Un examen dont tous les corps sont partis est
    /// abandonné, il ne devient pas « tous les corps ». À appeler avec le nouveau champ.
    pub fn remap_armed_bodies(&mut self, map: impl Fn(usize) -> Option<usize>) {
        self.armed.retain_mut(|check| {
            let Some(list) = check.bodies.as_mut() else {
                return true;
            };
            let mut mapped: Vec<usize> = Vec::with_capacity(list.len());
            for j in list.iter().filter_map(|&j| map(j)) {
                if !mapped.contains(&j) {
                    mapped.push(j);
                }
            }
            *list = mapped;
            !list.is_empty()
        });
    }

    /// Des corps massifs viennent d'être retirés (`removed` : indices d'AVANT le retrait) : les examens armés qui
    /// visent des corps par indice les suivent (corps retirés ôtés, suivants reculés ; un examen dont tous les corps
    /// sont partis est abandonné, il ne devient pas « tous les corps », revue P6e2, M1). À appeler avec le nouveau champ.
    pub fn bodies_removed(&mut self, removed: &[usize]) {
        renumber_armed(&mut self.armed, |c| &mut c.bodies, removed);
    }

    /// Garde l'événement avec le dernier bloc : `snapshot_at` le rejoue après l'état de début de ce bloc. Sans bloc
    /// gardé, l'état commun courant le contient déjà.
    pub(super) fn record(&mut self, event: Event) {
        let last = self.spans.len().saturating_sub(1);
        for (k, span) in self.spans.iter_mut().enumerate() {
            if k == last {
                span.events.push(event.clone());
            } else {
                // Les événements des blocs suivants ne sont pas dans ses `events` : plus de reprise possible ici
                // (l'instant courant d'une région est toujours dans le dernier bloc).
                span.start_state = None;
            }
        }
    }

    /// Rejoue les événements d'un snapshot restauré, une fois propagué le bloc qui les contient.
    ///
    /// Un événement déjà accepté en direct ne peut pas être rejeté au rejeu : il part du même état commun, avec les
    /// mêmes bits, sur le même anneau (ADR-0009 règle 6) ; l'indice, la finitude et la couverture de l'anneau ont
    /// déjà été vérifiés, et `catch_up` est déterministe. Un échec ici ne se produit donc que sur un snapshot
    /// incohérent ou une rupture de déterminisme. Par prudence, l'événement en échec et ceux qui le suivent sont
    /// remis en file (`pending`, dans l'ordre) au lieu d'être perdus par `mem::take`.
    pub(super) fn replay_pending(&mut self) -> Result<(), SimError> {
        let mut queue = std::mem::take(&mut self.pending).into_iter();
        // Somme des listes des examens armés au début du rejeu : un retrait les parcourt toutes, et elles ne font que
        // rétrécir pendant le rejeu (majorant).
        let armed_len = self.armed_list_len();
        while let Some(event) = queue.next() {
            let applied = self
                .charge_event(&event, armed_len)
                .and_then(|()| match &event {
                    Event::Add {
                        t_rel_s,
                        x,
                        v,
                        props,
                    } => self.add_internal(*t_rel_s, *x, *v, *props).map(|_| ()),
                    Event::Set {
                        index,
                        t_rel_s,
                        x,
                        v,
                    } => self.set_internal(*index, *t_rel_s, *x, *v),
                    Event::Remove { index } => self.remove_internal(*index),
                    Event::Props {
                        index,
                        t_rel_s,
                        props,
                    } => self.set_props_internal(*index, *t_rel_s, *props),
                });
            if let Err(e) = applied {
                self.pending.push(event);
                self.pending.extend(queue);
                return Err(e);
            }
            self.record(event);
        }
        Ok(())
    }

    pub(super) fn checked_relative_time(&self, t_tdb_s: f64) -> Result<f64, SimError> {
        let t = t_tdb_s - self.config.params.grid_origin_tdb_s;
        if !t.is_finite() || t > self.t_common_rel_s {
            return Err(SimError::Invalid(format!(
                "instant {t_tdb_s} postérieur à l'état commun {}",
                self.validated_time_tdb_s()
            )));
        }
        Ok(t)
    }

    /// Propage la particule `i` seule de `t_rel_s` à l'état commun, sa sortie dense allant dans le dernier bloc.
    ///
    /// À l'instant commun lui-même il n'y a pas de pas à faire, mais une particule qui apparaît dans un corps est en
    /// contact à cet instant : le recouvrement est testé si l'anneau le couvre (sinon la première propagation le
    /// verra, au même instant).
    pub(super) fn catch_up(&mut self, i: usize, t_rel_s: f64) -> Result<(), SimError> {
        if t_rel_s == self.t_common_rel_s {
            let t_g = self.config.params.grid_origin_tdb_s;
            if self.ring.index_at_rel(t_rel_s, t_g).is_ok() {
                let ctx = make_context(
                    &self.config,
                    &self.ring,
                    self.prs_factor,
                    self.epoch,
                    self.work.as_ref(),
                );
                check_contact_at(&ctx, &mut self.scratch[0], &mut self.particles[i], t_rel_s)?;
            }
            return Ok(());
        }
        self.epoch += 1;
        // Le tronçon du rattrapage va de l'instant de la masse-test à l'état commun (§ 6.4).
        let pair_caps = self.pair_caps(t_rel_s, self.t_common_rel_s);
        let mut ctx = make_context(
            &self.config,
            &self.ring,
            self.prs_factor,
            self.epoch,
            self.work.as_ref(),
        );
        ctx.pair_caps = pair_caps;
        let mut stats = ShardStats::default();
        let mut sink = Vec::new();
        let records = self
            .spans
            .back_mut()
            .map_or(&mut sink, |s| s.particle_records_mut(i));
        propagate_particle(
            &ctx,
            &mut self.scratch[0],
            &mut self.particles[i],
            i,
            t_rel_s,
            self.t_common_rel_s,
            Direction::Forward,
            Some(records),
            &mut stats,
        )?;
        self.stats.merge(&stats);
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------------------
// Entrées sous la limite de Roche (lot P6e1 ; impacts.md § Règle sans état R-1 à R-4)

impl TestMassPropagator {
    /// Entrées des masses-tests sous la limite de Roche fluide du corps massif `P` : franchissements `d > a_fluide`
    /// -> `d <= a_fluide` des sous-pas avant (R-2 a) et examens « à l'instant » (R-2 b : `add_particle_with`,
    /// `set_particle_state`, `set_particle_props`, [`Self::arm_tidal_check`]), sans contact prévu (R-3). Ce sont celles
    /// de la dernière propagation avant et des événements survenus depuis (le début d'une propagation vide la liste :
    /// l'appelant les relève entre deux propagations) ; elles sont dans les snapshots. `primary` = indice du corps
    /// massif, `secondary` = indice de la particule ; ordre : particule, puis instant de détection. Lecture seule :
    /// aucune trajectoire ne dépend de ces entrées. Une particule sans rayon ou sans GM connus n'a pas de limite.
    pub fn tidal_entries(&self) -> Vec<TidalEntry> {
        let t_g = self.config.params.grid_origin_tdb_s;
        let mut out = Vec::new();
        for (secondary, p) in self.particles.iter().enumerate() {
            for e in &p.tidal_entries {
                out.push(TidalEntry {
                    t_tdb_s: t_g + e.t_rel_s,
                    primary: e.body,
                    secondary,
                });
            }
        }
        out
    }

    /// R-2 b côté masses-tests : arme l'examen « à l'instant » `t_tdb_s` (le temps validé, à 1 ms près : un événement
    /// massif vient d'être appliqué) des particules `particles` (toutes si `None`) face aux corps `bodies` (tous si
    /// `None`), à appeler quand `P` est le corps massif dont le GM, le rayon ou l'état a changé (C20). L'examen est
    /// fait tout de suite si l'anneau couvre l'instant, sinon avant la prochaine propagation (l'anneau est vide
    /// jusqu'aux premiers polynômes d'après l'événement). `rebuild_for_field` seul n'est jamais une entrée.
    ///
    /// # Errors
    /// Instant qui n'est pas le temps validé, indice de particule ou de corps inconnu.
    pub fn arm_tidal_check(
        &mut self,
        t_tdb_s: f64,
        particles: Option<&[usize]>,
        bodies: Option<&[usize]>,
    ) -> Result<(), SimError> {
        let t_rel_s = t_tdb_s - self.config.params.grid_origin_tdb_s;
        let at_validated_time = (t_rel_s - self.t_common_rel_s).abs() <= ARMED_TIME_TOLERANCE_S;
        if !at_validated_time {
            return Err(SimError::Invalid(format!(
                "arm_tidal_check : {t_tdb_s} n'est pas le temps validé {}",
                self.validated_time_tdb_s()
            )));
        }
        // Corps visés : massifs, puis membres virtuels des systèmes de la règle P-B (lot 1f, passe 5).
        let body_count = self.config.gm_m3_per_s2.len()
            + self.config.pb.as_ref().map_or(0, |pb| {
                pb.systems
                    .iter()
                    .map(|s| s.member_orbits.len())
                    .sum::<usize>()
            });
        if particles.is_some_and(|l| l.iter().any(|&i| i >= self.particles.len()))
            || bodies.is_some_and(|l| l.iter().any(|&j| j >= body_count))
        {
            return Err(SimError::Invalid(
                "arm_tidal_check : indice de masse-test ou de corps inconnu".into(),
            ));
        }
        self.armed.push(ArmedCheck {
            t_rel_s,
            particles: particles.map(<[usize]>::to_vec),
            bodies: bodies.map(<[usize]>::to_vec),
        });
        self.run_armed_checks()
    }

    /// Examine la particule `i` à `t_rel_s` dans l'état `state` (entrée « à l'instant », R-2 b) ; sans effet si elle
    /// est gelée en contact. Si l'anneau ne couvre pas l'instant commun, l'examen est armé.
    pub(super) fn examine_particle(
        &mut self,
        i: usize,
        t_rel_s: f64,
        state: ([f64; 3], [f64; 3]),
        bodies: Option<&[usize]>,
    ) -> Result<(), SimError> {
        let t_g = self.config.params.grid_origin_tdb_s;
        // Gelée à l'instant de l'examen ou avant (apparue dans un corps) : le contact a la préséance.
        if self.particles[i]
            .contact
            .is_some_and(|c| c.t_rel_s <= t_rel_s)
        {
            return Ok(());
        }
        let covered = self.ring.index_at_rel(t_rel_s, t_g).is_ok() && {
            let ctx = make_context(
                &self.config,
                &self.ring,
                self.prs_factor,
                self.epoch,
                self.work.as_ref(),
            );
            members_cover(&ctx, state.0, t_rel_s)
        };
        if !covered {
            if t_rel_s != self.t_common_rel_s {
                return Err(SimError::Invalid(format!(
                    "masse-test {i} : l'anneau ne couvre pas l'instant {t_rel_s} s de l'examen de Roche"
                )));
            }
            self.armed.push(ArmedCheck {
                t_rel_s,
                particles: Some(vec![i]),
                bodies: bodies.map(<[usize]>::to_vec),
            });
            return Ok(());
        }
        let ctx = make_context(
            &self.config,
            &self.ring,
            self.prs_factor,
            self.epoch,
            self.work.as_ref(),
        );
        let p = &mut self.particles[i];
        let mut found = Vec::new();
        tidal_entries_at(&ctx, &p.props, state, t_rel_s, bodies, &mut found)?;
        merge_entries(&mut p.tidal_entries, found);
        Ok(())
    }

    /// Exécute les examens armés dont l'anneau couvre l'instant, sur l'état commun courant ; garde les autres.
    pub(super) fn run_armed_checks(&mut self) -> Result<(), SimError> {
        if self.armed.is_empty() {
            return Ok(());
        }
        let t_g = self.config.params.grid_origin_tdb_s;
        let mut waiting = Vec::new();
        for check in std::mem::take(&mut self.armed) {
            if self.ring.index_at_rel(check.t_rel_s, t_g).is_err() {
                waiting.push(check);
                continue;
            }
            let ctx = make_context(
                &self.config,
                &self.ring,
                self.prs_factor,
                self.epoch,
                self.work.as_ref(),
            );
            // Un anneau de sous-système en retard sur le global (membres lus par l'examen) fait attendre l'examen.
            let targeted: Vec<usize> = check
                .particles
                .clone()
                .unwrap_or_else(|| (0..self.particles.len()).collect());
            let members_ready = targeted.iter().all(|&i| {
                self.particles
                    .get(i)
                    .is_none_or(|p| members_cover(&ctx, p.x, check.t_rel_s))
            });
            if !members_ready {
                waiting.push(check);
                continue;
            }
            // Garde-fou : l'examen lit l'état commun courant ; après une attente (anneau ou membres en retard) il ne vaut que si cet
            // état est encore celui de l'instant de l'examen. Aucun chemin actuel n'y mène (la propagation exécute les examens avant
            // d'avancer l'état commun) ; si un jour il y en a un, mieux vaut un refus qu'un examen sur un état périmé (m1).
            check_armed_state_current(check.t_rel_s, self.t_common_rel_s)?;
            self.charge_armed_check(&check)?;
            let all: Vec<usize> = (0..self.particles.len()).collect();
            for &i in check.particles.as_ref().unwrap_or(&all) {
                let Some(p) = self.particles.get_mut(i).filter(|p| p.contact.is_none()) else {
                    continue;
                };
                let mut found = Vec::new();
                let state = (p.x, p.v);
                tidal_entries_at(
                    &ctx,
                    &p.props,
                    state,
                    check.t_rel_s,
                    check.bodies.as_deref(),
                    &mut found,
                )?;
                merge_entries(&mut p.tidal_entries, found);
            }
        }
        self.armed = waiting;
        Ok(())
    }
}

/// Diviseur des termes de comparaison de listes (`contains`) dans les coûts : une comparaison d'entiers coûte environ
/// 0,3 ns, soit 1/600 d'unité de 0,19 us ; 1/64 majore de près de 10 fois (le but est la borne, pas l'exactitude).
const COMPARE_UNITS_DIVISOR: u64 = 64;

impl TestMassPropagator {
    /// Somme des longueurs des listes (particules et corps) des examens armés.
    fn armed_list_len(&self) -> u64 {
        self.armed
            .iter()
            .map(|a| {
                a.particles.as_ref().map_or(0, Vec::len) + a.bodies.as_ref().map_or(0, Vec::len)
            })
            .sum::<usize>() as u64
    }

    /// Prélève sur la limite de travail (s'il y en a une) le coût de l'examen armé `check` : chaque particule visée
    /// (toutes si `None` ; un indice hors du jeu coûte aussi la lecture de la liste) est examinée contre tous les
    /// corps (`units_per_exam`), le filtre `bodies.contains` de `tidal_entries_at` coûte `corps x |bodies|`
    /// comparaisons par particule, et la fusion des entrées trouvées `corps x entrées déjà présentes de la particule`.
    /// Appelé AVANT toute allocation ou boucle sur l'examen.
    fn charge_armed_check(&self, check: &ArmedCheck) -> Result<(), SimError> {
        let Some(work) = &self.work else {
            return Ok(());
        };
        let bodies = self.config.gm_m3_per_s2.len() as u64;
        let listed = check.bodies.as_ref().map_or(0, Vec::len) as u64;
        let entries_of = |p: &ParticleState| p.tidal_entries.len() as u64;
        let (targeted, entries) = match &check.particles {
            Some(list) => (
                list.len() as u64,
                list.iter()
                    .filter_map(|&i| self.particles.get(i))
                    .map(entries_of)
                    .sum::<u64>(),
            ),
            None => (
                self.particles.len() as u64,
                self.particles.iter().map(entries_of).sum::<u64>(),
            ),
        };
        let per_particle = work
            .units_per_exam()
            .saturating_add(bodies.saturating_mul(listed) / COMPARE_UNITS_DIVISOR);
        let merge = bodies.saturating_mul(entries) / COMPARE_UNITS_DIVISOR;
        work.charge(
            targeted
                .saturating_mul(per_particle)
                .saturating_add(merge)
                .saturating_add(1),
        )
    }

    /// Prélève le coût de rejeu de `event` : l'examen de la particule (`units_per_exam`), les tableaux de la taille du
    /// jeu qu'un événement déplace ou parcourt (`particles.remove`, `records.remove` : `n / 2` unités ; les listes des
    /// examens armés que renumérote un retrait : `armed_len / 8`), puis, pour une particule désignée, la copie de ses
    /// enregistrements denses (1 unité par 16 `f64`), la fusion de ses entrées de Roche, et pour un changement de
    /// propriétés rétroactif la détection refaite sur CHAQUE enregistrement (une tentative de sous-pas chacun, comme
    /// `scan_records`). Les propagations qu'un ajout ou un état déclenchent sont comptées par leurs sous-pas.
    fn charge_event(&self, event: &Event, armed_len: u64) -> Result<(), SimError> {
        let Some(work) = &self.work else {
            return Ok(());
        };
        let (n, bodies) = (
            self.particles.len() as u64,
            self.config.gm_m3_per_s2.len() as u64,
        );
        let mut units = work
            .units_per_exam()
            .saturating_add(n / 2)
            .saturating_add(armed_len / 8)
            .saturating_add(1);
        let own = match event {
            Event::Add { .. } => None,
            Event::Set { index, .. } | Event::Remove { index } | Event::Props { index, .. } => {
                Some(*index)
            }
        };
        if let Some(i) = own {
            let floats: u64 = self
                .spans
                .iter()
                .map(|s| s.records.get(i).map_or(0, |r| r.len()) as u64)
                .sum();
            let entries = self
                .particles
                .get(i)
                .map_or(0, |p| p.tidal_entries.len() as u64);
            units = units
                .saturating_add(floats / 16)
                .saturating_add(bodies.saturating_mul(entries) / COMPARE_UNITS_DIVISOR);
            if matches!(event, Event::Props { .. }) {
                let records = self
                    .spans
                    .back()
                    .and_then(|s| s.records.get(i))
                    .map_or(0, |r| (r.len() / RECORD_STRIDE) as u64);
                units = units.saturating_add(records.saturating_mul(work.units_per_substep()));
            }
        }
        work.charge(units)
    }
}

/// Renumérote la liste d'indices `select` de chaque examen armé après le retrait des indices `removed` ; `None` (tous)
/// reste `None`, un examen dont la liste devient vide est abandonné.
fn renumber_armed(
    armed: &mut Vec<ArmedCheck>,
    select: impl Fn(&mut ArmedCheck) -> &mut Option<Vec<usize>>,
    removed: &[usize],
) {
    armed.retain_mut(|check| {
        let Some(list) = select(check).as_mut() else {
            return true;
        };
        list.retain(|i| !removed.contains(i));
        for i in list.iter_mut() {
            *i -= removed.iter().filter(|&&r| r < *i).count();
        }
        !list.is_empty()
    });
}

/// L'état commun `t_common_rel_s` est celui de l'instant `t_rel_s` d'un examen armé, à `ARMED_TIME_TOLERANCE_S` près (la tolérance
/// de `arm_tidal_check` et du codec).
///
/// # Errors
/// L'état commun a avancé depuis l'armement : l'examen se ferait sur un état périmé.
fn check_armed_state_current(t_rel_s: f64, t_common_rel_s: f64) -> Result<(), SimError> {
    if (t_rel_s - t_common_rel_s).abs() > ARMED_TIME_TOLERANCE_S {
        return Err(SimError::Invalid(format!(
            "examen de Roche armé à {t_rel_s} s : l'état commun est à {t_common_rel_s} s (examen différé sur un état périmé)"
        )));
    }
    Ok(())
}

pub(super) fn merge_entries(into: &mut Vec<ParticleTidalEntry>, found: Vec<ParticleTidalEntry>) {
    for e in found {
        if !into.contains(&e) {
            into.push(e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// m1 : un examen armé ne s'exécute que sur l'état commun de son instant (à la tolérance des examens armés près) ; sinon refus.
    #[test]
    fn a_deferred_check_on_a_stale_common_state_is_refused() {
        assert!(check_armed_state_current(10.0, 10.0).is_ok());
        assert!(check_armed_state_current(10.0, 10.0 + 0.5 * ARMED_TIME_TOLERANCE_S).is_ok());
        let stale = check_armed_state_current(10.0, 10.0 + 60.0).expect_err("état périmé");
        assert!(format!("{stale}").contains("périmé"), "{stale}");
        assert!(check_armed_state_current(10.0, 10.0 - 2.0 * ARMED_TIME_TOLERANCE_S).is_err());
    }
}
