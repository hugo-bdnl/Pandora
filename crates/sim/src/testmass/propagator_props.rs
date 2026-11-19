//! Propriétés de contact posées à un instant antérieur au temps validé (lot P6c1, M2 de la revue ; ADR-0023 point 6).
//!
//! Les propriétés (rayon, GM) ne changent aucune trajectoire : seule la détection les lit. La détection de contact et
//! d'entrée de Roche d'instant `>= t_e` est donc refaite sur la sortie dense gardée du dernier bloc (enregistrements
//! `t0, dt, x0, v0, a0, b` de chaque sous-pas, anneau toujours couvert), sans repropager : l'état de la particule
//! n'est touché que si un contact est trouvé (elle est alors gelée dans son état au contact, comme le fait
//! `propagate_particle`). Le même code sert au rejeu d'un `Event::Props` après la propagation de son bloc.

use crate::state::SimError;

use super::contact::{
    FoundContact, ParticleTidalEntry, TestMassProps, detect_in_substep_from,
    detect_tidal_entries_from, freeze, scan_encounters, tidal_entries_at,
};
use super::particle::{ParticleState, RECORD_STRIDE, check_contact_at, eval_record};
use super::propagator::TestMassPropagator;
use super::propagator_events::merge_entries;
use super::propagator_run::make_context;

/// Résultat de la détection refaite depuis `t_e`.
struct Retro {
    contact: Option<FoundContact>,
    entries: Vec<ParticleTidalEntry>,
}

fn record_at(rec: &[f64], k: usize) -> &[f64; RECORD_STRIDE] {
    rec[k * RECORD_STRIDE..(k + 1) * RECORD_STRIDE]
        .try_into()
        .expect("enregistrement de RECORD_STRIDE valeurs")
}

impl TestMassPropagator {
    /// Pose `props` sur la particule `i` à `t_rel_s` (relatif à `t_g`). À l'état commun ou après : valeurs posées et
    /// examen « à l'instant » (R-2 b). Avant : détection refaite sur la sortie dense (voir le module).
    pub(super) fn set_props_internal(
        &mut self,
        i: usize,
        t_rel_s: f64,
        props: TestMassProps,
    ) -> Result<(), SimError> {
        props.validate(i)?;
        let p = self
            .particles
            .get(i)
            .ok_or_else(|| SimError::Invalid(format!("masse-test {i} inconnue")))?;
        if t_rel_s >= self.t_common_rel_s {
            let (state, t_common) = ((p.x, p.v), self.t_common_rel_s);
            self.particles[i].props = props;
            // Un rayon qui la place dans un corps à l'instant commun est un contact à cet instant (recouvrement au
            // départ, M5) : sinon la coupe exacte d'une résolution, qui rejoue cet événement, l'« infirmerait ».
            let t_g = self.config.params.grid_origin_tdb_s;
            if self.ring.index_at_rel(t_common, t_g).is_ok() {
                let ctx = make_context(
                    &self.config,
                    &self.ring,
                    self.prs_factor,
                    self.epoch,
                    self.work.as_ref(),
                );
                check_contact_at(&ctx, &mut self.scratch[0], &mut self.particles[i], t_common)?;
            }
            // R-2 b : des propriétés posées à l'état commun peuvent la placer sous `a_fluide`.
            return self.examine_particle(i, t_common, state, None);
        }
        // Gelée avant `t_e` : le contact a la préséance.
        if p.contact.is_some_and(|c| c.t_rel_s <= t_rel_s) {
            self.particles[i].props = props;
            return Ok(());
        }
        let retro = self.scan_records(i, t_rel_s, &props)?;
        if retro.contact.is_none() && p.contact.is_some() {
            // La trajectoire d'après le contact n'existe pas : cette particule seule repart de son état à `t_e`
            // (sortie dense gardée) avec les nouvelles propriétés et est propagée jusqu'à l'état commun, comme pour une
            // modification d'état. Les autres particules ne sont pas touchées.
            return self.repropagate_with_props(i, t_rel_s, props);
        }
        self.apply_retro(i, t_rel_s, props, retro);
        Ok(())
    }

    /// Voir `set_props_internal` : état de la particule `i` à `t_rel_s` lu dans la sortie dense du dernier bloc, puis
    /// `set_internal` (trajectoire d'après refaite, transactionnel) avec les nouvelles propriétés.
    ///
    /// # Errors
    /// Aucun enregistrement de la particule ne contient `t_rel_s` (antérieur au dernier bloc gardé) ; échec numérique
    /// (l'ancien état, les anciennes propriétés et la sortie dense sont rétablis).
    fn repropagate_with_props(
        &mut self,
        i: usize,
        t_rel_s: f64,
        props: TestMassProps,
    ) -> Result<(), SimError> {
        let (x, v) = self
            .spans
            .back()
            .and_then(|span| {
                let rec = &span.records[i];
                (0..rec.len() / RECORD_STRIDE)
                    .rev()
                    .find(|&k| rec[k * RECORD_STRIDE] <= t_rel_s)
                    .map(|k| {
                        let r = record_at(rec, k);
                        eval_record(r, ((t_rel_s - r[0]) / r[1]).clamp(0.0, 1.0))
                    })
            })
            .ok_or_else(|| {
                SimError::Invalid(format!(
                    "propriétés de la masse-test {i} à {} s : aucun état gardé à cet instant",
                    self.config.params.grid_origin_tdb_s + t_rel_s
                ))
            })?;
        let previous = self.particles[i].props;
        self.particles[i].props = props;
        self.set_internal(i, t_rel_s, x, v).inspect_err(|_| {
            self.particles[i].props = previous;
        })
    }

    fn apply_retro(&mut self, i: usize, t_rel_s: f64, props: TestMassProps, retro: Retro) {
        let p = &mut self.particles[i];
        p.props = props;
        // Les entrées d'instant >= t_e étaient celles des anciennes propriétés.
        p.tidal_entries.retain(|e| e.t_rel_s < t_rel_s);
        let mut entries = retro.entries;
        if let Some(found) = &retro.contact {
            freeze(p, found);
            p.tidal_entries.retain(|e| e.t_rel_s <= found.t_rel_s);
            entries.retain(|e| e.t_rel_s <= found.t_rel_s);
            if let Some(span) = self.spans.back_mut() {
                let rec = &span.records[i];
                let keep = (0..rec.len() / RECORD_STRIDE)
                    .take_while(|k| rec[k * RECORD_STRIDE] < found.t_rel_s)
                    .count();
                if keep * RECORD_STRIDE < rec.len() {
                    span.particle_records_mut(i).truncate(keep * RECORD_STRIDE);
                }
            }
        }
        merge_entries(&mut p.tidal_entries, entries);
    }

    /// Détection des sous-pas du dernier bloc dont la fin suit `t_rel_s`, avec `props` (lecture seule).
    fn scan_records(
        &self,
        i: usize,
        t_rel_s: f64,
        props: &TestMassProps,
    ) -> Result<Retro, SimError> {
        let span = self
            .spans
            .back()
            .filter(|s| s.start_rel_s <= t_rel_s)
            .ok_or_else(|| {
                SimError::Invalid(format!(
                    "propriétés de la masse-test {i} à {} s : antérieur au dernier bloc gardé (sortie dense absente)",
                    self.config.params.grid_origin_tdb_s + t_rel_s
                ))
            })?;
        let rec = &span.records[i];
        let ctx = make_context(
            &self.config,
            &self.ring,
            self.prs_factor,
            self.epoch,
            self.work.as_ref(),
        );
        let mut retro = Retro {
            contact: None,
            entries: Vec::new(),
        };
        let mut candidates = Vec::new();
        let count = rec.len() / RECORD_STRIDE;
        // R-2 b à `t_e` : état de la sortie dense qui le contient.
        if let Some(k) = (0..count)
            .rev()
            .find(|&k| rec[k * RECORD_STRIDE] <= t_rel_s)
        {
            let r = record_at(rec, k);
            let state = eval_record(r, ((t_rel_s - r[0]) / r[1]).clamp(0.0, 1.0));
            tidal_entries_at(&ctx, props, state, t_rel_s, None, &mut retro.entries)?;
        }
        for k in 0..count {
            let r = record_at(rec, k);
            if r[0] + r[1] <= t_rel_s {
                continue;
            }
            let start = ParticleState::with_props([r[2], r[3], r[4]], [r[5], r[6], r[7]], *props);
            let scan = scan_encounters(&ctx, &start, r[0], &mut candidates)?;
            // Départ en recouvrement d'un sous-pas qui commence à `t_e` ou après ; un sous-pas à cheval sur `t_e` est
            // examiné seulement après `t_e` (`from`).
            if r[0] >= t_rel_s
                && let Some(body) = scan.contact_body
            {
                retro.contact = Some(FoundContact {
                    t_rel_s: r[0],
                    body,
                    x: start.x,
                    v: start.v,
                });
                break;
            }
            let x_end = eval_record(r, 1.0).0;
            retro.contact = detect_in_substep_from(&ctx, r, x_end, props, &candidates, t_rel_s)?;
            if retro.contact.is_some() {
                break;
            }
            detect_tidal_entries_from(
                &ctx,
                r,
                x_end,
                props,
                &candidates,
                t_rel_s,
                &mut retro.entries,
            )?;
        }
        Ok(retro)
    }
}
