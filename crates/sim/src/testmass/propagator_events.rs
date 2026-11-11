//! Événements sur les masses-tests du propagateur : ajout, remplacement, retrait, journal du bloc et rejeu
//! (ADR-0009 règle 6). Découpé de `propagator.rs` (lot P6b, étape 0, sans changement de comportement).

use crate::state::SimError;

use super::blocks::Direction;
use super::contact::TestMassProps;
use super::particle::{
    ParticleState, RECORD_STRIDE, ShardStats, check_contact_at, propagate_particle,
};
use super::propagator::{TestMassPropagator, check_finite_state};
use super::propagator_run::make_context;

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
    /// Changement des propriétés de contact : sans effet sur une trajectoire, journalisé pour le rejeu.
    Props {
        index: usize,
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

    /// Change le rayon et le GM de la masse-test `i` (EF-17, D55) : aucune trajectoire ne change, la détection lit les
    /// nouvelles valeurs à partir de maintenant. Journalisé dans le bloc courant (rejeu).
    ///
    /// # Errors
    /// Indice inconnu, propriétés invalides.
    pub fn set_particle_props(&mut self, i: usize, props: TestMassProps) -> Result<(), SimError> {
        self.set_props_internal(i, props)?;
        self.record(Event::Props { index: i, props });
        Ok(())
    }

    fn set_props_internal(&mut self, i: usize, props: TestMassProps) -> Result<(), SimError> {
        props.validate(i)?;
        let p = self
            .particles
            .get_mut(i)
            .ok_or_else(|| SimError::Invalid(format!("masse-test {i} inconnue")))?;
        p.props = props;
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
            s.records.push(Vec::new());
        }
        self.catch_up(index, t_rel_s).inspect_err(|_| {
            self.particles.pop();
            for s in &mut self.spans {
                s.records.pop();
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
        let old_state = std::mem::replace(
            &mut self.particles[i],
            ParticleState::with_props(x, v, props),
        );
        let old_records: Vec<Vec<f64>> = self.spans.iter().map(|s| s.records[i].clone()).collect();
        for s in &mut self.spans {
            // L'ancienne trajectoire ne vaut plus à partir de l'événement.
            let rec = &mut s.records[i];
            let keep = (0..rec.len() / RECORD_STRIDE)
                .take_while(|k| rec[k * RECORD_STRIDE] < t_rel_s)
                .count();
            rec.truncate(keep * RECORD_STRIDE);
        }
        self.catch_up(i, t_rel_s).inspect_err(|_| {
            self.particles[i] = old_state.clone();
            for (s, rec) in self.spans.iter_mut().zip(old_records.iter()) {
                s.records[i].clone_from(rec);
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

    pub(super) fn remove_internal(&mut self, i: usize) -> Result<(), SimError> {
        if i >= self.particles.len() {
            return Err(SimError::Invalid(format!("masse-test {i} inconnue")));
        }
        self.particles.remove(i);
        for s in &mut self.spans {
            s.records.remove(i);
        }
        Ok(())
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
        while let Some(event) = queue.next() {
            let applied = match &event {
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
                Event::Props { index, props } => self.set_props_internal(*index, *props),
            };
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
                let ctx = make_context(&self.config, &self.ring, self.prs_factor, self.epoch);
                check_contact_at(&ctx, &mut self.scratch[0], &mut self.particles[i], t_rel_s)?;
            }
            return Ok(());
        }
        self.epoch += 1;
        let ctx = make_context(&self.config, &self.ring, self.prs_factor, self.epoch);
        let mut stats = ShardStats::default();
        let mut sink = Vec::new();
        let records = self
            .spans
            .back_mut()
            .map_or(&mut sink, |s| &mut s.records[i]);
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
