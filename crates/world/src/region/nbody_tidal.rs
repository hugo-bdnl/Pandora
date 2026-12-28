//! Entrées sous la limite de Roche de la région N-corps (lot P6e2 ; EF-29b ; ADR-0023 points 1 et 6 ; impacts.md
//! § Règle sans état, R-1 à R-4 ; lot 1f, passe 3 : les membres des sous-systèmes).
//!
//! Sous-module de `nbody` (accès aux champs privés de la région). La détection est celle de `sim` (lot P6e1) ; la
//! région en tient la LISTE, seule autorité de ce qui reste à rendre au monde :
//! - paires massives : franchissements de chaque pas massif produit (`tidal::tidal_entries`) et entrées « à
//!   l'instant » d'un événement massif (`tidal::tidal_entry_at`, R-2 b) ;
//! - paires de membres d'un système vivant (planète–lune, lune–lune) : franchissements de chaque pas naturel du
//!   sous-système (`SubsystemIntegrator::take_tidal_entries`, mêmes fonctions de `sim` sur les positions `rho`, qui ne
//!   dépendent que de la position relative) et entrées « à l'instant » des membres édités ou d'une région neuve. Un corps
//!   massif du global ne peut pas entrer dans la limite d'un membre sans rompre d'abord la hiérarchie (intrusion sous
//!   `f_H R_H`, ADR-0029 § 4) : le système est alors dissous et ses membres sont des corps massifs ;
//! - masses-tests : le propagateur vide ses entrées au début de chaque propagation avant, la région les RELÈVE donc
//!   après chaque bloc validé, après chaque coupe et après chaque événement d'une masse-test. Un membre d'un système
//!   retenu est un corps « virtuel » du propagateur (règle P-B), traduit ici en `Local::Member`.
//!
//! Invariant : la liste ne contient que des entrées d'instant >= instant de la région, sans doublon (instant au bit
//! près, primaire, secondaire), en indices locaux typés (`Local`). Une coupe à `t_e` ne garde que les entrées
//! d'instant `t_e` (celles d'après sont redétectées sur la nouvelle trajectoire) ; un corps créé, déplacé, ou dont le GM
//! ou le rayon change voit ses entrées recalculées (ADR-0023 point 6). La liste est portée par le snapshot : une entrée
//! « à l'instant » ne se redétecte pas par propagation.
//!
//! Lecture seule pour la dynamique : aucune trajectoire ni aucun hachage ne dépend de cette liste. Mutation sur place
//! de la liste (hors boucle chaude).

use std::collections::BTreeSet;

use super::subsystems::absolute_members;
use pandora_sim::tidal::{TidalEntry, tidal_entries, tidal_entry_at};
use pandora_sim::{BodyState, Integrator};

use super::{Local, NBodyRegion, sim};
use crate::error::WorldError;
use crate::region::{MassiveApplied, Occurrence};

/// Entrée à rendre : `primary` est un corps massif ou un membre de sous-système (la limite d'une lune, ou de la planète d'un
/// système vivant), `secondary` un corps massif, un membre ou une masse-test.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PendingEntry {
    pub(super) t_tdb_s: f64,
    pub(super) primary: Local,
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

/// Disposition des corps visés par les examens armés du propagateur AVANT un événement massif : nombre de corps massifs, puis, pour
/// chaque membre virtuel (règle P-B), `(rang du système, rang d'origine du membre)`. L'identité d'un membre ne change pas quand
/// l'indice change (ajout de corps massif, retrait de lune, dissolution au même instant).
#[derive(Debug, Clone)]
pub(super) struct ArmedLayout {
    massive: usize,
    members: Vec<(usize, usize)>,
}

impl<I: Integrator> NBodyRegion<I> {
    /// La disposition courante des corps visés par les examens armés.
    pub(super) fn armed_layout(&self) -> ArmedLayout {
        let members = self.subs.as_ref().map_or_else(Vec::new, |subs| {
            subs.live
                .iter()
                .flat_map(|l| l.ranks.iter().map(|r| (l.system, *r)))
                .collect()
        });
        ArmedLayout {
            massive: self.propagator.config().gm_m3_per_s2.len(),
            members,
        }
    }

    /// Nouvel indice de corps du propagateur de l'ancien indice `old` de `before` : massif (décalé par les retraits `removed`, indices
    /// d'avant), membre encore vivant (indice virtuel courant), membre d'un système dissous entre-temps (indice massif de la lune),
    /// `None` si le corps n'existe plus.
    fn remapped_body(
        &self,
        before: &ArmedLayout,
        removed: &BTreeSet<usize>,
        old: usize,
    ) -> Option<usize> {
        if old < before.massive {
            return (!removed.contains(&old)).then(|| old - removed.range(..old).count());
        }
        let (system, rank) = *before.members.get(old - before.massive)?;
        let subs = self.subs.as_ref()?;
        let mut index = self.propagator.config().gm_m3_per_s2.len();
        for live in &subs.live {
            if live.system == system {
                return live
                    .ranks
                    .iter()
                    .position(|r| *r == rank)
                    .map(|p| index + p);
            }
            index += live.ranks.len();
        }
        let d = subs.dissolved.iter().find(|d| d.system == system)?;
        d.ranks
            .iter()
            .position(|r| *r == rank)
            .map(|p| d.members[p])
    }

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
                // `primary` : indice de corps du propagateur, massif ou membre virtuel (règle P-B).
                let primary = match self.virtual_member(e.primary) {
                    Some((system, member)) => Local::Member { system, member },
                    None => Local::Massive(e.primary),
                };
                let entry = PendingEntry {
                    t_tdb_s: e.t_tdb_s,
                    primary,
                    secondary: Local::TestMass(e.secondary),
                };
                self.push_tidal(entry, from_tdb_s);
            }
        }
    }

    /// Relève les entrées de Roche des paires de membres des systèmes vivants (pas naturels des sous-systèmes depuis le dernier
    /// relevé), d'instant >= `from_tdb_s`. Les indices sont des rangs de membre, ceux de `Local::Member`.
    pub(super) fn harvest_member_tidal(&mut self, from_tdb_s: f64) {
        self.harvest_member_tidal_until(from_tdb_s, f64::INFINITY);
    }

    /// Comme [`Self::harvest_member_tidal`], sans garder les entrées d'instant `> until_tdb_s` (le sous-système les a rendues, elles
    /// sont écartées).
    pub(super) fn harvest_member_tidal_until(&mut self, from_tdb_s: f64, until_tdb_s: f64) {
        let Some(subs) = self.subs.as_mut() else {
            return;
        };
        let mut found: Vec<PendingEntry> = Vec::new();
        for (live, sys) in subs.live.iter().zip(subs.set.systems_mut()) {
            for e in sys.take_tidal_entries() {
                let member = |m: usize| Local::Member {
                    system: live.system,
                    member: m,
                };
                found.push(PendingEntry {
                    t_tdb_s: e.t_tdb_s,
                    primary: member(e.primary),
                    secondary: member(e.secondary),
                });
            }
        }
        for entry in found.into_iter().filter(|e| e.t_tdb_s <= until_tdb_s) {
            self.push_tidal(entry, from_tdb_s);
        }
    }

    /// Entrées « à l'instant » (R-2 b) des paires de membres de `system` dont un membre est dans `changed` (rangs courants), à
    /// l'état courant du sous-système (coupé à `t_tdb_s`) ; sans `changed`, toutes les paires (région neuve). Positions `rho` :
    /// une paire ne dépend que de sa position relative.
    pub(super) fn member_tidal_at(
        &mut self,
        t_tdb_s: f64,
        system: usize,
        changed: Option<&[usize]>,
    ) {
        let Some(subs) = self.subs.as_ref() else {
            return;
        };
        let Some(slot) = subs.slot_of(system) else {
            return;
        };
        let (live, sys) = (&subs.live[slot], &subs.set.systems()[slot]);
        let (rho, drho) = sys.current_state();
        let gm = sys.gm();
        if rho.len() != gm.len() || live.orbits.len() != gm.len() {
            return;
        }
        let bodies: Vec<BodyState> = (0..gm.len())
            .map(|m| BodyState {
                gm_m3_per_s2: gm[m],
                radius_m: live.orbits[m].radius_m,
                position_m: rho[m],
                velocity_m_per_s: drho[m],
            })
            .collect();
        let radii: Vec<f64> = bodies.iter().map(|b| b.radius_m).collect();
        let all: Vec<usize> = (0..bodies.len()).collect();
        let found = tidal_entry_at(t_tdb_s, &bodies, &radii, changed.unwrap_or(&all));
        for e in found {
            let member = |m: usize| Local::Member { system, member: m };
            let entry = PendingEntry {
                t_tdb_s: e.t_tdb_s,
                primary: member(e.primary),
                secondary: member(e.secondary),
            };
            self.push_tidal(entry, t_tdb_s);
        }
    }

    /// Après l'édition de membres à `t_e` (R-2 b) : seules les entrées dont un membre édité est partie sont recalculées (`changed` :
    /// `(système, rang courant du membre édité)`). Les autres gardent leur instant : paires de membres non édités, et entrées
    /// `(membre non édité, masse-test)`. Un membre retiré (`gone` : `(système, rang d'AVANT l'événement)`) emporte ses entrées, les
    /// rangs suivants reculent dans les entrées gardées, comme dans `Local::Member` des indices locaux. Ici, les paires de membres
    /// recalculées tout de suite ; les entrées `(membre édité, masse-test)` sont recalculées par l'examen que
    /// `tidal_after_massive` arme dans le propagateur (`MassiveApplied::changed_member_ranks`), après son propre renumérotage.
    pub(super) fn tidal_after_members(
        &mut self,
        t_e_tdb_s: f64,
        systems: &[usize],
        changed: &[(usize, usize)],
        gone: &[(usize, usize)],
    ) {
        // Rangs d'avant l'événement -> rangs courants ; `None` : le membre est retiré.
        let renumber = |l: &mut Local| -> bool {
            let Local::Member { system, member } = l else {
                return true;
            };
            if gone.contains(&(*system, *member)) {
                return false;
            }
            *member -= gone
                .iter()
                .filter(|(s, m)| s == system && m < member)
                .count();
            true
        };
        self.tidal
            .retain_mut(|e| renumber(&mut e.primary) && renumber(&mut e.secondary));
        let edited = |l: Local| matches!(l, Local::Member { system, member } if changed.contains(&(system, member)));
        self.tidal
            .retain(|e| !(edited(e.primary) || edited(e.secondary)));
        for &system in systems {
            let members: Vec<usize> = changed
                .iter()
                .filter(|(s, _)| *s == system)
                .map(|(_, m)| *m)
                .collect();
            if !members.is_empty() {
                self.member_tidal_at(t_e_tdb_s, system, Some(&members));
            }
        }
    }

    /// Indice de corps du propagateur (virtuel, règle P-B) du membre `member` du système `system` : l'inverse de `virtual_member`.
    fn virtual_index_of(&self, system: usize, member: usize) -> Option<usize> {
        let subs = self.subs.as_ref()?;
        let mut index = self.propagator.config().gm_m3_per_s2.len();
        for (live, sys) in subs.live.iter().zip(subs.set.systems()) {
            if live.system == system {
                return (member < sys.members()).then_some(index + member);
            }
            index += sys.members();
        }
        None
    }

    /// Dissolution du système `system` : ses membres deviennent des corps massifs (`members[m]` : indice massif du membre `m`).
    pub(super) fn tidal_after_dissolution(&mut self, system: usize, members: &[usize]) {
        let remap = |l: &mut Local| {
            if let Local::Member { system: s, member } = *l
                && s == system
                && let Some(i) = members.get(member)
            {
                *l = Local::Massive(*i);
            }
        };
        for e in &mut self.tidal {
            remap(&mut e.primary);
            remap(&mut e.secondary);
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
    /// « créés » à T0 ; sans contact prévu, R-3), puis celles des paires de membres des systèmes vivants.
    pub(super) fn initial_massive_tidal(&mut self) {
        // État de l'intégrateur (à T0), pas le gabarit : celui-ci date de l'ancre de la grille.
        let bodies = self.massive.state().bodies.clone();
        let all: Vec<usize> = (0..bodies.len()).collect();
        let radii: Vec<f64> = bodies.iter().map(|b| b.radius_m).collect();
        for e in tidal_entry_at(self.time_tdb_s, &bodies, &radii, &all) {
            self.push_tidal(massive_entry(&e), self.time_tdb_s);
        }
        let systems: Vec<usize> = self
            .subs
            .as_ref()
            .map_or_else(Vec::new, |s| s.live.iter().map(|l| l.system).collect());
        for system in systems {
            self.member_tidal_at(self.time_tdb_s, system, None);
        }
    }

    /// Coupe à `t_e` : seules les entrées d'instant `t_e` restent (celles d'avant sont consommées, celles d'après
    /// seront redétectées) ; si les masses-tests viennent d'être re-propagées jusqu'à `t_e`, leurs entrées à `t_e`
    /// sont relevées (événements du bloc rejoués). Sans propagation, les listes du propagateur ne sont pas relues :
    /// elles peuvent dater d'avant un événement massif (indices de corps périmés). Les pas des sous-systèmes refaits par la coupe
    /// sont relevés de même (ceux d'avant `t_e` sont consommés).
    pub(super) fn cut_tidal(&mut self, t_e_tdb_s: f64, propagated: bool) {
        self.tidal.retain(|e| e.t_tdb_s == t_e_tdb_s);
        self.harvest_member_tidal(t_e_tdb_s);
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
        before: &ArmedLayout,
        applied: &MassiveApplied,
    ) -> Result<(), WorldError> {
        let in_set =
            |l: Local, set: &dyn Fn(usize) -> bool| matches!(l, Local::Massive(i) if set(i));
        let gone = |e: &PendingEntry| {
            let removed = |i: usize| removed.contains(&i);
            in_set(e.primary, &removed) || in_set(e.secondary, &removed)
        };
        self.tidal.retain(|e| !gone(e));
        // Les examens armés par un événement antérieur du même instant visent des corps par indice (revue P6e2, M1).
        // Ils visent des corps par indice, massif ou virtuel : un retrait, un ajout, un retrait de lune ou une dissolution au même
        // instant les décale (m-c de la passe 5). Ils suivent l'IDENTITÉ du corps.
        let map: Vec<(usize, Option<usize>)> = (0..before.massive + before.members.len())
            .map(|old| (old, self.remapped_body(before, removed, old)))
            .collect();
        self.propagator
            .remap_armed_bodies(|old| map.get(old).and_then(|(_, new)| *new));
        let shifted = |i: usize| i - removed.range(..i).count();
        for e in &mut self.tidal {
            for l in [&mut e.primary, &mut e.secondary] {
                if let Local::Massive(i) = l {
                    *i = shifted(*i);
                }
            }
        }
        let mut touched: Vec<usize> = applied.changed_after.clone();
        for local in &applied.added_locals {
            if let Some(Local::Massive(i)) = self.locals.get(*local) {
                touched.push(*i);
            }
        }
        // Le barycentre d'un système vivant n'est pas un corps du global pour les entrées : le système y est représenté par ses
        // membres (règle P-B ; paires de membres, `tidal_after_members`). Il ne doit pas être examiné comme tel.
        if let Some(subs) = &self.subs {
            touched.retain(|i| subs.live.iter().all(|l| l.barycentre != *i));
        }
        touched.sort_unstable();
        touched.dedup();
        // Examen « à l'instant » des masses-tests face aux corps touchés et aux membres édités (R-2 b) : indices massifs, puis
        // virtuels (dans le nouvel ordre : l'examen est armé après le renumérotage ci-dessus).
        let members: Vec<usize> = applied
            .changed_member_ranks
            .iter()
            .filter_map(|&(system, member)| self.virtual_index_of(system, member))
            .collect();
        let armed: Vec<usize> = touched.iter().copied().chain(members).collect();
        self.tidal_of_edited_planets(t_e_tdb_s, applied);
        if !armed.is_empty() && !self.propagator.is_empty() {
            self.propagator
                .arm_tidal_check(t_e_tdb_s, None, Some(&armed))
                .map_err(sim)?;
        }
        if touched.is_empty() {
            return Ok(());
        }
        let recomputed = |e: &PendingEntry| {
            let touched = |i: usize| touched.contains(&i);
            in_set(e.primary, &touched) || in_set(e.secondary, &touched)
        };
        self.tidal.retain(|e| !recomputed(e));
        let radii: Vec<f64> = applied.bodies_after.iter().map(|b| b.radius_m).collect();
        for e in tidal_entry_at(t_e_tdb_s, &applied.bodies_after, &radii, &touched) {
            self.push_tidal(massive_entry(&e), t_e_tdb_s);
        }
        Ok(())
    }

    /// R-2 b d'une planète à système vivant posée, ou changée, par un événement : le global n'en voit que le barycentre,
    /// écarté ci-dessus, et les paires de membres ne la comparent qu'à ses lunes. Elle est examinée ici avec son propre état
    /// face aux corps du global. L'entrée porte le membre 0 : une dissolution au même instant la suit.
    fn tidal_of_edited_planets(&mut self, t_e_tdb_s: f64, applied: &MassiveApplied) {
        for &(system, member) in &applied.changed_member_ranks {
            if member != 0 {
                continue;
            }
            let Some((bodies, barycentre)) = self.with_planet_for_barycentre(system, applied)
            else {
                continue;
            };
            let radii: Vec<f64> = bodies.iter().map(|b| b.radius_m).collect();
            let planet = |i: usize| {
                if i == barycentre {
                    Local::Member { system, member: 0 }
                } else {
                    Local::Massive(i)
                }
            };
            for e in tidal_entry_at(t_e_tdb_s, &bodies, &radii, &[barycentre]) {
                let entry = PendingEntry {
                    t_tdb_s: e.t_tdb_s,
                    primary: planet(e.primary),
                    secondary: planet(e.secondary),
                };
                self.push_tidal(entry, t_e_tdb_s);
            }
        }
    }

    /// Les corps du global après l'événement, la planète du système `system` à la place de son barycentre, et son indice.
    fn with_planet_for_barycentre(
        &self,
        system: usize,
        applied: &MassiveApplied,
    ) -> Option<(Vec<BodyState>, usize)> {
        let subs = self.subs.as_ref()?;
        let slot = subs.slot_of(system)?;
        let (live, sys) = (&subs.live[slot], &subs.set.systems()[slot]);
        let (rho, drho) = sys.current_state();
        let mut bodies = applied.bodies_after.clone();
        let centre = bodies.get_mut(live.barycentre)?;
        let (position_m, velocity_m_per_s) = *absolute_members(centre, &rho, &drho).first()?;
        *centre = BodyState {
            gm_m3_per_s2: *sys.gm().first()?,
            radius_m: live.orbits.first()?.radius_m,
            position_m,
            velocity_m_per_s,
        };
        Some((bodies, live.barycentre))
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
            out.push(Occurrence::TidalEntry {
                t_tdb_s: e.t_tdb_s,
                primary: self.local_index_of(e.primary)?,
                secondary: self.local_index_of(e.secondary)?,
            });
        }
        Ok(())
    }

    /// Indice local (celui du monde) du corps `l`.
    fn local_index_of(&self, l: Local) -> Result<usize, WorldError> {
        match l {
            Local::Massive(i) => self.local_of_massive(i),
            Local::TestMass(j) => self.local_of_test_mass(j),
            Local::Parked => Err(crate::region::invalid(
                "entrée de Roche : masse-test non suivie",
            )),
            Local::Member { system, member } => self
                .locals
                .iter()
                .position(|x| *x == Local::Member { system, member })
                .ok_or_else(|| {
                    crate::region::invalid(
                        "entrée de Roche : membre de sous-système sans indice local",
                    )
                }),
        }
    }
}

fn massive_entry(e: &TidalEntry) -> PendingEntry {
    PendingEntry {
        t_tdb_s: e.t_tdb_s,
        primary: Local::Massive(e.primary),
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
