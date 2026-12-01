//! Entrées sous la limite de Roche de la région N-corps (lot P6e2 ; EF-29b ; ADR-0023 points 1 et 6 ; impacts.md
//! § Règle sans état, R-1 à R-4).
//!
//! Sous-module de `nbody` (accès aux champs privés de la région). La détection est celle de `sim` (lot P6e1) ; la
//! région en tient la LISTE, seule autorité de ce qui reste à rendre au monde :
//! - paires massives : franchissements de chaque pas massif produit (`tidal::tidal_entries`) et entrées « à
//!   l'instant » d'un événement massif (`tidal::tidal_entry_at`, R-2 b) ;
//! - masses-tests : le propagateur vide ses entrées au début de chaque propagation avant, la région les RELÈVE donc
//!   après chaque bloc validé, après chaque coupe et après chaque événement d'une masse-test.
//!
//! Invariant : la liste ne contient que des entrées d'instant >= instant de la région, sans doublon (instant au bit
//! près, primaire, secondaire), en indices de l'état massif et du jeu de masses-tests. Une coupe à `t_e` ne garde que
//! les entrées d'instant `t_e` (celles d'après sont redétectées sur la nouvelle trajectoire) ; un corps créé, déplacé,
//! ou dont le GM ou le rayon change voit ses entrées recalculées (ADR-0023 point 6). La liste est portée par le
//! snapshot : une entrée « à l'instant » ne se redétecte pas par propagation.
//!
//! Lecture seule pour la dynamique : aucune trajectoire ni aucun hachage ne dépend de cette liste. Mutation sur place
//! de la liste (hors boucle chaude).

use std::collections::BTreeSet;

use pandora_sim::Integrator;
use pandora_sim::tidal::{TidalEntry, tidal_entries, tidal_entry_at};

use super::{Local, NBodyRegion, sim};
use crate::error::WorldError;
use crate::region::{MassiveApplied, Occurrence};

/// Entrée à rendre : `primary` est un indice de l'état massif, `secondary` un corps massif ou une masse-test.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PendingEntry {
    pub(super) t_tdb_s: f64,
    pub(super) primary: usize,
    pub(super) secondary: Local,
}

/// `t` ramené à `from_tdb_s` s'il en est à un ulp : l'instant d'une entrée « à l'instant » est recomposé par le
/// propagateur (`t_g + (t_e - t_g)`), ce qui peut le décaler d'un ulp de `t_e` et la ferait prendre pour une entrée
/// passée.
fn snapped(t_tdb_s: f64, from_tdb_s: f64) -> f64 {
    if t_tdb_s >= from_tdb_s.next_down() && t_tdb_s <= from_tdb_s.next_up() {
        from_tdb_s
    } else {
        t_tdb_s
    }
}

impl<I: Integrator> NBodyRegion<I> {
    /// Ajoute l'entrée si son instant n'est pas antérieur à `from_tdb_s` et qu'elle n'y est pas déjà.
    fn push_tidal(&mut self, mut entry: PendingEntry, from_tdb_s: f64) {
        entry.t_tdb_s = snapped(entry.t_tdb_s, from_tdb_s);
        self.charge_replay_tidal_search(self.tidal.len());
        if entry.t_tdb_s >= from_tdb_s && !self.tidal.contains(&entry) {
            self.tidal.push(entry);
        }
    }

    /// Relève les entrées des masses-tests gardées par le propagateur (celles de la dernière propagation avant et des
    /// événements survenus depuis), d'instant >= `from_tdb_s` ; `only` restreint à une particule.
    pub(super) fn harvest_tidal(&mut self, from_tdb_s: f64, only: Option<usize>) {
        if self.propagator.is_empty() {
            return;
        }
        for e in self.propagator.tidal_entries() {
            if only.is_none_or(|j| j == e.secondary) {
                self.push_tidal(test_mass_entry(&e), from_tdb_s);
            }
        }
    }

    /// Franchissements des paires massives dans le dernier pas produit (R-2 a).
    pub(super) fn scan_massive_step_tidal(&mut self) {
        let cfg = self.propagator.config();
        if cfg.gm_m3_per_s2.len() < 2 {
            return;
        }
        let found = tidal_entries(
            self.massive.step_polynomial(),
            &cfg.gm_m3_per_s2,
            &cfg.radius_m,
        );
        for e in found {
            self.push_tidal(massive_entry(&e), self.time_tdb_s);
        }
    }

    /// Entrées « à l'instant » des paires massives à l'instant initial de la région (R-2 b, tous les corps sont
    /// « créés » à T0 ; sans contact prévu, R-3).
    pub(super) fn initial_massive_tidal(&mut self) {
        // État de l'intégrateur (à T0), pas le gabarit : celui-ci date de l'ancre de la grille.
        let bodies = self.massive.state().bodies.clone();
        let all: Vec<usize> = (0..bodies.len()).collect();
        let radii: Vec<f64> = bodies.iter().map(|b| b.radius_m).collect();
        for e in tidal_entry_at(self.time_tdb_s, &bodies, &radii, &all) {
            self.push_tidal(massive_entry(&e), self.time_tdb_s);
        }
    }

    /// Coupe à `t_e` : seules les entrées d'instant `t_e` restent (celles d'avant sont consommées, celles d'après
    /// seront redétectées) ; si les masses-tests viennent d'être re-propagées jusqu'à `t_e`, leurs entrées à `t_e`
    /// sont relevées (événements du bloc rejoués). Sans propagation, les listes du propagateur ne sont pas relues :
    /// elles peuvent dater d'avant un événement massif (indices de corps périmés).
    pub(super) fn cut_tidal(&mut self, t_e_tdb_s: f64, propagated: bool) {
        self.tidal.retain(|e| e.t_tdb_s == t_e_tdb_s);
        if propagated {
            self.harvest_tidal(t_e_tdb_s, None);
        }
    }

    /// Oublie les entrées d'instant antérieur à `t` (l'instant de la région vient d'y passer).
    pub(super) fn trim_tidal(&mut self, t_tdb_s: f64) {
        self.tidal.retain(|e| e.t_tdb_s >= t_tdb_s);
    }

    /// Une entrée que le balayage en cours rendra et qui n'a pas pu être journalisée : d'instant strictement après
    /// celui de la région et au plus égal à `min(t, temps validé)` (le balayage s'y arrête). Les autres ne l'arrêtent
    /// pas : celle de l'instant de la région peut déjà être au journal du monde, celle d'après le temps validé n'est
    /// pas encore rendue (revue P6e2, B1).
    pub(super) fn has_tidal_to_render(&self, t_tdb_s: f64) -> bool {
        let limit = t_tdb_s.min(self.propagator.validated_time_tdb_s());
        self.tidal
            .iter()
            .any(|e| e.t_tdb_s > self.time_tdb_s && e.t_tdb_s <= limit)
    }

    /// La masse-test `j` vient d'être créée ou déplacée (ou ses propriétés posées, `props`) à l'instant de la région :
    /// ses entrées sont celles que le propagateur a recalculées (ADR-0023 point 6). Propriétés posées sans anneau :
    /// l'examen est différé à la prochaine propagation, la liste ne change pas.
    pub(super) fn tidal_after_particle_event(&mut self, j: usize, props: bool) {
        if props && self.propagator.ring().start_tdb_s().is_none() {
            return;
        }
        self.tidal.retain(|e| e.secondary != Local::TestMass(j));
        self.harvest_tidal(self.time_tdb_s, Some(j));
    }

    /// La masse-test `j` est retirée : ses entrées disparaissent, les indices suivants reculent d'un rang.
    pub(super) fn tidal_after_particle_removal(&mut self, j: usize) {
        self.tidal.retain(|e| e.secondary != Local::TestMass(j));
        for e in &mut self.tidal {
            if let Local::TestMass(k) = &mut e.secondary
                && *k > j
            {
                *k -= 1;
            }
        }
    }

    /// Après un événement massif à `t_e` (R-2 b, C20 de plan-p6.md) : `removed` sont les indices massifs retirés
    /// (d'AVANT l'événement). Les entrées gardées par la coupe suivent le nouvel ordre de l'état massif ; celles d'un
    /// corps créé, déplacé ou dont le GM ou le rayon a changé sont recalculées : paires massives tout de suite
    /// (`tidal_entry_at`), masses-tests dont ce corps est `P` par un examen armé dans le propagateur
    /// (`arm_tidal_check`, exécuté à la première propagation puis relevé).
    ///
    /// # Errors
    /// Refus du propagateur (indice de corps inconnu, instant qui n'est pas le temps validé).
    pub(super) fn tidal_after_massive(
        &mut self,
        t_e_tdb_s: f64,
        removed: &BTreeSet<usize>,
        applied: &MassiveApplied,
    ) -> Result<(), WorldError> {
        let gone = |e: &PendingEntry| {
            removed.contains(&e.primary)
                || matches!(e.secondary, Local::Massive(i) if removed.contains(&i))
        };
        self.tidal.retain(|e| !gone(e));
        // Les examens armés par un événement antérieur du même instant visent des corps par indice (revue P6e2, M1).
        if !removed.is_empty() {
            let removed_list: Vec<usize> = removed.iter().copied().collect();
            self.propagator.bodies_removed(&removed_list);
        }
        let shifted = |i: usize| i - removed.range(..i).count();
        for e in &mut self.tidal {
            e.primary = shifted(e.primary);
            if let Local::Massive(i) = &mut e.secondary {
                *i = shifted(*i);
            }
        }
        let mut touched: Vec<usize> = applied.changed_after.clone();
        for local in &applied.added_locals {
            if let Some(Local::Massive(i)) = self.locals.get(*local) {
                touched.push(*i);
            }
        }
        touched.sort_unstable();
        touched.dedup();
        if touched.is_empty() {
            return Ok(());
        }
        let recomputed = |e: &PendingEntry| {
            touched.contains(&e.primary)
                || matches!(e.secondary, Local::Massive(i) if touched.contains(&i))
        };
        self.tidal.retain(|e| !recomputed(e));
        let radii: Vec<f64> = applied.bodies_after.iter().map(|b| b.radius_m).collect();
        for e in tidal_entry_at(t_e_tdb_s, &applied.bodies_after, &radii, &touched) {
            self.push_tidal(massive_entry(&e), t_e_tdb_s);
        }
        if !self.propagator.is_empty() {
            self.propagator
                .arm_tidal_check(t_e_tdb_s, None, Some(&touched))
                .map_err(sim)?;
        }
        Ok(())
    }

    /// Entrées d'instant <= `limit_tdb_s`, en indices locaux (voir `RegionPropagator::occurrences_until`).
    pub(super) fn tidal_occurrences(
        &self,
        limit_tdb_s: f64,
        out: &mut Vec<Occurrence>,
    ) -> Result<(), WorldError> {
        for e in &self.tidal {
            if e.t_tdb_s < self.time_tdb_s || e.t_tdb_s > limit_tdb_s {
                continue;
            }
            let secondary = match e.secondary {
                Local::Massive(i) => self.local_of_massive(i)?,
                Local::TestMass(j) => self.local_of_test_mass(j)?,
                Local::Member { .. } => {
                    return Err(crate::region::invalid(
                        "entrée de Roche d'un membre de sous-système (non supportée)",
                    ));
                }
            };
            out.push(Occurrence::TidalEntry {
                t_tdb_s: e.t_tdb_s,
                primary: self.local_of_massive(e.primary)?,
                secondary,
            });
        }
        Ok(())
    }
}

fn test_mass_entry(e: &TidalEntry) -> PendingEntry {
    PendingEntry {
        t_tdb_s: e.t_tdb_s,
        primary: e.primary,
        secondary: Local::TestMass(e.secondary),
    }
}

fn massive_entry(e: &TidalEntry) -> PendingEntry {
    PendingEntry {
        t_tdb_s: e.t_tdb_s,
        primary: e.primary,
        secondary: Local::Massive(e.secondary),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_instant_one_ulp_away_is_snapped_and_a_farther_one_is_kept() {
        let t = 820_497_600.123_f64;
        assert_eq!(snapped(t.next_down(), t), t);
        assert_eq!(snapped(t.next_up(), t), t);
        assert_eq!(snapped(t, t), t);
        let far = t.next_up().next_up();
        assert_eq!(snapped(far, t), far);
        assert_eq!(snapped(0.0, 0.0), 0.0);
    }
}
