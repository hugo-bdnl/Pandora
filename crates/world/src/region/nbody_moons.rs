//! Lune non liée hors sous-système (D137, EF-45 ; lunes-et-aplatissement.md § 6, « Lune non liée (EF-45) »).
//!
//! Le critère est celui de § 6 (`Unbound`, `HillExit` ; `pandora_sim::subsystem::couple_break`), évalué sur le COUPLE planète–lune
//! du global : la Lune terrestre (jamais dans un sous-système) et les anciens membres d'un système dissous. Les couples viennent
//! du monde ([`RegionPropagator::set_moon_watch`](crate::region::RegionPropagator::set_moon_watch), indices locaux) ; seuls ceux
//! dont les deux corps sont des corps massifs du global comptent (un membre d'un système vivant est surveillé par son
//! sous-système).
//!
//! **Sans état, donc sans réarmement à sauvegarder.** Une notification est un FRANCHISSEMENT : critère faux au début d'un pas
//! naturel du global, vrai à sa fin (polynôme du pas, anneau de la région), ou faux avant et vrai après un événement massif
//! (`moons_unbound_at_event`). « Réarmer » ne demande donc aucun drapeau : une lune qui redevient liée puis se libère de nouveau
//! franchit de nouveau. Les franchissements ne dépendent que de la trajectoire et des pas naturels, jamais de la cadence des
//! demandes (EF-03, ENF-08) ; une partie rechargée les retrouve par le même calcul.
//!
//! Lecture seule : aucune trajectoire, aucun hachage ne dépend de cette observation. Aucun polynôme n'est modifié ; seules les
//! entrées de l'anneau dans `[instant de la région, limite]` sont lues, deux évaluations par couple et par pas.

use std::collections::BTreeSet;

use pandora_sim::subsystem::{BreakMotif, HILL_FRACTION, couple_break};
use pandora_sim::testmass::ring::{RingEntry, eval_body};
use pandora_sim::{BodyState, Integrator};

use super::{Local, NBodyRegion};
use crate::region::{MoonUnbound, Occurrence};

/// Un couple surveillé : indices locaux (pour la sortie) et indices massifs (pour la lecture).
#[derive(Debug, Clone, Copy)]
struct Couple {
    planet_local: usize,
    moon_local: usize,
    planet: usize,
    moon: usize,
}

/// Franchissement constaté par une coupe dure (`note_cut_crossings`), en attente d'être rendu au monde.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct MoonCrossing {
    /// Instant de la coupe.
    pub(super) t_tdb_s: f64,
    pub(super) planet_local: usize,
    pub(super) moon_local: usize,
    pub(super) motif: BreakMotif,
}

/// État absolu `(position, vitesse, GM)` d'un corps de l'anneau à `h`.
fn ring_state(entry: &RingEntry, h: f64, body: usize, gm: &[f64]) -> ([f64; 3], [f64; 3], f64) {
    let (position, velocity) = eval_body(&entry.poly, h, body);
    (position, velocity, gm[body])
}

fn body_state(b: &BodyState) -> ([f64; 3], [f64; 3], f64) {
    (b.position_m, b.velocity_m_per_s, b.gm_m3_per_s2)
}

impl<I: Integrator> NBodyRegion<I> {
    /// Les couples réglés dont les deux corps sont des corps massifs du global.
    fn massive_couples(&self) -> Vec<Couple> {
        let massive = |local: usize| match self.locals.get(local) {
            Some(Local::Massive(i)) => Some(*i),
            _ => None,
        };
        self.moon_watch
            .iter()
            .filter_map(|&(planet_local, moon_local)| {
                Some(Couple {
                    planet_local,
                    moon_local,
                    planet: massive(planet_local)?,
                    moon: massive(moon_local)?,
                })
            })
            .collect()
    }

    /// Franchissements de pas d'instant dans `[instant de la région, limit]` (le critère est faux au début du pas et vrai à sa
    /// fin), puis ceux que des coupes dures ont constatés avant de vider l'anneau.
    pub(super) fn moon_occurrences(&self, limit: f64, out: &mut Vec<Occurrence>) {
        self.ring_crossings(limit, true, out);
        out.extend(
            self.moon_cut
                .iter()
                .filter(|c| c.t_tdb_s >= self.time_tdb_s && c.t_tdb_s <= limit)
                .map(|c| Occurrence::MoonUnbound {
                    t_tdb_s: c.t_tdb_s,
                    planet: c.planet_local,
                    moon: c.moon_local,
                    motif: c.motif,
                }),
        );
    }

    /// Coupe dure à `t_cut` : AVANT que l'anneau ne soit vidé, les franchissements des pas qui finissent au plus tard à `t_cut` (le
    /// pas coupé compris : critère faux à son début, vrai à `t_cut`) sont gardés, datés de la coupe. Sans cela, un franchissement
    /// dans le pas que la coupe interrompt (ou qui finit exactement à `t_cut`) serait perdu : l'anneau d'après commence avec le
    /// critère déjà vrai. Observation seule.
    pub(super) fn note_cut_crossings(&mut self, t_cut: f64) {
        let mut found = Vec::new();
        // Un pas qui finit à l'instant de la région n'est repris que si la coupe y est aussi : sinon le balayage l'a déjà rendu.
        self.ring_crossings(t_cut, t_cut == self.time_tdb_s, &mut found);
        for o in found {
            if let Occurrence::MoonUnbound {
                planet,
                moon,
                motif,
                ..
            } = o
                && !self
                    .moon_cut
                    .iter()
                    .any(|c| c.planet_local == planet && c.moon_local == moon)
            {
                self.moon_cut.push(MoonCrossing {
                    t_tdb_s: t_cut,
                    planet_local: planet,
                    moon_local: moon,
                    motif,
                });
            }
        }
    }

    /// Les franchissements gardés par les coupes, rendus (et oubliés) : l'événement massif les journalise à `t_e`.
    pub(super) fn take_cut_crossings(&mut self) -> Vec<MoonCrossing> {
        std::mem::take(&mut self.moon_cut)
    }

    fn ring_crossings(&self, limit: f64, at_region_time: bool, out: &mut Vec<Occurrence>) {
        if self.moon_watch.is_empty() {
            return;
        }
        let couples = self.massive_couples();
        if couples.is_empty() {
            return;
        }
        let config = self.propagator.config();
        let gm = &config.gm_m3_per_s2;
        let sun = config.primary;
        let ring = self.propagator.ring();
        let bodies = ring.bodies();
        if bodies != gm.len()
            || couples
                .iter()
                .any(|c| c.planet >= bodies || c.moon >= bodies)
        {
            return;
        }
        // Les entrées sont croissantes : on remonte jusqu'à la première dont la fin précède l'instant de la région.
        let end_of = |e: &RingEntry| e.poly.t0_tdb_s + e.poly.dt_s;
        let mut first = ring.len();
        while first > 0
            && ring
                .entry(first - 1)
                .is_some_and(|e| end_of(e) >= self.time_tdb_s)
        {
            first -= 1;
        }
        for index in first..ring.len() {
            let Some(entry) = ring.entry(index) else {
                continue;
            };
            let t_end = end_of(entry);
            if t_end > limit
                || (t_end == self.time_tdb_s && !at_region_time)
                || entry.poly.len() != 3 * bodies
            {
                continue;
            }
            for c in &couples {
                let motif_at = |h: f64| {
                    couple_break(
                        HILL_FRACTION,
                        sun.map(|s| {
                            let (position, _, mu) = ring_state(entry, h, s, gm);
                            (position, mu)
                        }),
                        ring_state(entry, h, c.planet, gm),
                        ring_state(entry, h, c.moon, gm),
                    )
                };
                if motif_at(0.0).is_none()
                    && let Some(motif) = motif_at(1.0)
                {
                    out.push(Occurrence::MoonUnbound {
                        t_tdb_s: t_end,
                        planet: c.planet_local,
                        moon: c.moon_local,
                        motif,
                    });
                }
            }
        }
    }

    /// Lunes que l'événement massif vient de rendre non liées : critère faux sur `before` (état coupé à `t_e`, avant l'édition) et
    /// vrai sur `after` (après l'édition). `removed` : indices massifs retirés (d'AVANT) ; `*_primary` : indice du Soleil dans
    /// chaque liste. Appelée AVANT que `locals` ne change : les indices rendus sont ceux d'avant l'événement.
    pub(super) fn moons_unbound_at_event(
        &self,
        before: (&[BodyState], Option<usize>),
        after: (&[BodyState], Option<usize>),
        removed: &BTreeSet<usize>,
    ) -> Vec<MoonUnbound> {
        let motif_in =
            |(bodies, primary): (&[BodyState], Option<usize>), planet: usize, moon: usize| {
                let (p, m) = (bodies.get(planet)?, bodies.get(moon)?);
                couple_break(
                    HILL_FRACTION,
                    primary
                        .and_then(|s| bodies.get(s))
                        .map(|s| (s.position_m, s.gm_m3_per_s2)),
                    body_state(p),
                    body_state(m),
                )
            };
        let shifted =
            |old: usize| (!removed.contains(&old)).then(|| old - removed.range(..old).count());
        self.massive_couples()
            .into_iter()
            .filter_map(|c| {
                if motif_in(before, c.planet, c.moon).is_some() {
                    return None;
                }
                let (planet, moon) = (shifted(c.planet)?, shifted(c.moon)?);
                motif_in(after, planet, moon).map(|motif: BreakMotif| MoonUnbound {
                    planet_local: c.planet_local,
                    moon_local: c.moon_local,
                    motif,
                })
            })
            .collect()
    }
}
