//! Avance longue (lot A1.4 d'E2.2a, ADR-0033 § 3, D183, D184) : ce que le monde ne suit plus entre le départ d'un
//! `long-advance` et `until_tdb_s`, et ce qu'il remet à l'arrivée. Méthodes de [`World`].
//!
//! | Corps | Pendant | À l'arrivée |
//! |---|---|---|
//! | Systèmes de lunes intacts, sans `follow_moons` | figés par rapport à leur barycentre | même configuration |
//! | Astéroïdes du catalogue, non modifiés, liés au primaire | retirés du calcul | placés par leur ellipse de départ (EVA § 5.4) |
//! | Tout le reste | intégré | calculé |
//!
//! Un événement de la période s'applique à un monde complet : [`World::apply_event`] réveille, la boucle d'avance
//! rendort ensuite. Un état suspendu n'entre ni dans les snapshots du monde ni dans un fichier.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pandora_data::FIRST_RUNTIME_OBJECT_ID;
use pandora_events::{EventEnvelope, EventKey};
use pandora_model::{DynamicsRole, EventId, Object, ObjectId, Provenance, StateVector, keys};
use pandora_sim::constants::AU_M;
use pandora_sim::kepler::{
    ConicElements, ecliptic_to_icrf, elements_from_state, icrf_to_ecliptic,
    jupiter_longitude_advance_rad, mean_longitude_rad, replaced_elements, state_from_elements,
};

use crate::error::WorldError;
use crate::event_status::{EventStatus, SkipReason};
use crate::region::{RegionPropagator, SystemOffsets, contact_props_of, invalid};
use crate::world::{AdvanceReport, SOLAR_SYSTEM_REGION, World};
use crate::world_events::Processed;

/// `EventKind` de `long-advance` (`pandora-content`).
pub const LONG_ADVANCE_KIND: &str = "long-advance";
/// Au-delà de cette durée, l'hôte suspend (ADR-0033 § 3).
pub const LONG_ADVANCE_THRESHOLD_S: f64 = 100.0 * pandora_sim::constants::JULIAN_YEAR_S;
/// `a_J` (au) hors duquel les troyens et les Hilda suivent la règle générale (EVA § 5.4).
const JUPITER_A_RANGE_AU: std::ops::RangeInclusive<f64> = 5.1..=5.3;

/// Suspension en cours, entre deux appels de `advance_to` (dans la sauvegarde de secours d'une avance).
#[derive(Debug, Clone)]
pub(crate) struct Suspension {
    pub(crate) event: EventId,
    pub(crate) until_tdb_s: f64,
    follow_moons: bool,
    /// La région est suspendue ; faux entre un réveil et la reprise de la boucle d'avance.
    pub(crate) asleep: bool,
    departure: Option<Departure>,
    /// Systèmes réveillés par un intrus : suivis jusqu'à la fin.
    awake: BTreeSet<usize>,
}

/// Les ellipses de départ des astéroïdes retirés du calcul.
#[derive(Debug, Clone)]
struct Departure {
    t_tdb_s: f64,
    primary: ObjectId,
    primary_gm_bits: u64,
    /// Un événement sur l'état du primaire change sa provenance : les ellipses sont relues.
    primary_state: Option<Provenance>,
    /// Longitude moyenne de Jupiter au départ ; `None` : la règle générale pour tous.
    jupiter_longitude_rad: Option<f64>,
    bodies: BTreeMap<ObjectId, ConicElements>,
}

/// Événement ou grandeur de l'utilisateur sur l'objet.
fn modified(o: &Object) -> bool {
    matches!(o.state_provenance, Provenance::Modified { .. })
        || o.properties
            .values()
            .any(|q| matches!(q.provenance, Provenance::Modified { .. }))
}

fn relative(a: StateVector, b: StateVector) -> ([f64; 3], [f64; 3]) {
    let sub = |x: [f64; 3], y: [f64; 3]| [x[0] - y[0], x[1] - y[1], x[2] - y[2]];
    (
        icrf_to_ecliptic(sub(a.position_m, b.position_m)),
        icrf_to_ecliptic(sub(a.velocity_m_per_s, b.velocity_m_per_s)),
    )
}

impl World {
    fn solar_rank(&self) -> Option<usize> {
        self.regions
            .iter()
            .position(|r| r.id == SOLAR_SYSTEM_REGION)
    }

    fn gm_of(&self, id: ObjectId) -> Option<f64> {
        let q = self
            .store
            .get(id)?
            .properties
            .get(&pandora_model::PropertyKey::new(keys::GM))?;
        Some(q.value_si)
    }

    fn state_provenance(&self, id: ObjectId) -> Option<Provenance> {
        self.store.get(id).map(|o| o.state_provenance.clone())
    }

    /// Éléments héliocentriques écliptiques de `id` à l'instant du monde ; `None` : non lié ou illisible.
    fn elements(&self, id: ObjectId, primary: ObjectId, mu: f64) -> Option<ConicElements> {
        let t = self.time_tdb_s;
        let (_, body) = self.local_state(id, t).ok()?;
        let (_, sun) = self.local_state(primary, t).ok()?;
        let (r, v) = relative(body, sun);
        elements_from_state(r, v, mu, t).ok()
    }

    /// Jupiter intact et sur son orbite : ses éléments à l'instant du monde.
    fn jupiter(&self, primary: ObjectId, primary_gm: f64) -> Option<ConicElements> {
        let o = self.store.iter().find(|o| {
            o.region == SOLAR_SYSTEM_REGION && matches!(o.horizons_id.as_deref(), Some("599" | "5"))
        })?;
        if modified(o) {
            return None;
        }
        let el = self.elements(o.id, primary, primary_gm + self.gm_of(o.id)?)?;
        JUPITER_A_RANGE_AU.contains(&(el.a_m / AU_M)).then_some(el)
    }

    /// Astéroïdes du catalogue, non modifiés et liés au primaire, avec leurs ellipses à l'instant du monde.
    fn departure(&self) -> Option<Departure> {
        let primary = self.regions[self.solar_rank()?].primary?;
        let gm = self.gm_of(primary).filter(|g| *g > 0.0)?;
        let bodies = self
            .store
            .iter()
            .filter(|o| {
                o.region == SOLAR_SYSTEM_REGION
                    && o.id.0 < FIRST_RUNTIME_OBJECT_ID
                    && !modified(o)
                    // Un visiteur reste calculé avec sa force, quelle que soit la durée (§ 3.1).
                    && !pandora_events::is_real_visitor(o)
                    && self
                        .categories
                        .get(&o.category)
                        .is_some_and(|c| c.dynamics_role() == DynamicsRole::TestMass)
            })
            .filter_map(|o| Some((o.id, self.elements(o.id, primary, gm)?)))
            .collect();
        Some(Departure {
            t_tdb_s: self.time_tdb_s,
            primary,
            primary_gm_bits: gm.to_bits(),
            primary_state: self.state_provenance(primary),
            jupiter_longitude_rad: self.jupiter(primary, gm).map(|el| mean_longitude_rad(&el)),
            bodies,
        })
    }

    /// Un membre du système a été modifié ou retiré : il n'est pas figé (ADR-0033 § 3).
    fn system_modified(&self, rank: usize) -> bool {
        let Some(context) = &self.systems else {
            return true;
        };
        let members: Vec<&Object> = self
            .store
            .iter()
            .filter(|o| context.member_of(o.id).is_some_and(|(r, _)| r == rank))
            .collect();
        members.len() != context.defs[rank].member_count() || members.into_iter().any(modified)
    }

    /// Indices locaux des astéroïdes de `departure` et systèmes à figer dans la région `region`.
    fn selection(
        &self,
        departure: Option<&Departure>,
        follow_moons: bool,
        awake: &BTreeSet<usize>,
        region: &dyn RegionPropagator,
    ) -> (Vec<usize>, Vec<usize>) {
        let locals = departure.map_or_else(Vec::new, |d| {
            d.bodies
                .keys()
                .filter_map(|id| self.index.get(id).map(|(_, local)| *local))
                .collect()
        });
        let systems = if follow_moons {
            Vec::new()
        } else {
            region
                .integrated_systems()
                .into_iter()
                .filter(|r| !awake.contains(r) && !self.system_modified(*r))
                .collect()
        };
        (locals, systems)
    }

    /// Suspend la région du système solaire selon la suspension en cours (boucle d'avance).
    pub(crate) fn sleep(&mut self) -> Result<(), WorldError> {
        let (Some(shared), Some(rank)) = (self.suspension.clone(), self.solar_rank()) else {
            return Ok(());
        };
        let mut s = Arc::unwrap_or_clone(shared);
        let kept = s.departure.take().filter(|d| {
            self.regions[rank].primary == Some(d.primary)
                && self.gm_of(d.primary).map(f64::to_bits) == Some(d.primary_gm_bits)
                && self.state_provenance(d.primary) == d.primary_state
        });
        s.departure = match kept {
            Some(mut d) => {
                d.bodies
                    .retain(|id, _| self.store.get(*id).is_some_and(|o| !modified(o)));
                Some(d)
            }
            None => self.departure(),
        };
        let (locals, systems) = self.selection(
            s.departure.as_ref(),
            s.follow_moons,
            &s.awake,
            self.engines[rank].propagator.as_ref(),
        );
        let region = &mut self.engines[rank].propagator;
        region.park(&locals)?;
        region.freeze_systems(&systems)?;
        s.asleep = true;
        self.suspension = Some(Arc::new(s));
        self.invalidate_read_plan();
        Ok(())
    }

    /// Remet tout au calcul à l'instant du monde : lunes dans leur configuration gardée, astéroïdes sur leur ellipse.
    pub(crate) fn wake(&mut self) -> Result<(), WorldError> {
        let Some(shared) = self.suspension.clone().filter(|s| s.asleep) else {
            return Ok(());
        };
        let rank = self
            .solar_rank()
            .ok_or_else(|| invalid("suspension : région du système solaire absente"))?;
        self.engines[rank].propagator.thaw_systems(None)?;
        if let Some(d) = &shared.departure {
            let t = self.time_tdb_s;
            let (_, sun) = self.local_state(d.primary, t)?;
            let gm = f64::from_bits(d.primary_gm_bits);
            let advance = d
                .jupiter_longitude_rad
                .zip(self.jupiter(d.primary, gm))
                .map(|(departure, arrival)| {
                    jupiter_longitude_advance_rad(
                        departure,
                        mean_longitude_rad(&arrival),
                        t - d.t_tdb_s,
                    )
                });
            let mut placed = Vec::with_capacity(d.bodies.len());
            for (id, elements) in &d.bodies {
                let (Some(&(_, local)), Some(object)) = (self.index.get(id), self.store.get(*id))
                else {
                    continue;
                };
                let (r, v) = state_from_elements(&replaced_elements(elements, advance, t), t)
                    .map_err(WorldError::Sim)?;
                let add = |a: [f64; 3], b: [f64; 3]| [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
                let state = StateVector {
                    position_m: add(sun.position_m, ecliptic_to_icrf(r)),
                    velocity_m_per_s: add(sun.velocity_m_per_s, ecliptic_to_icrf(v)),
                };
                placed.push((local, state, contact_props_of(object)));
            }
            self.engines[rank].propagator.unpark(&placed)?;
        }
        if let Some(s) = self.suspension.as_mut() {
            Arc::make_mut(s).asleep = false;
        }
        self.invalidate_read_plan();
        Ok(())
    }

    /// Le système figé `system` reprend son intégration ; `keep` : et la garde (intrus).
    pub(crate) fn wake_system(
        &mut self,
        rank: usize,
        system: usize,
        keep: bool,
    ) -> Result<(), WorldError> {
        self.engines[rank]
            .propagator
            .thaw_systems(Some(&[system]))?;
        if keep && let Some(s) = self.suspension.as_mut() {
            Arc::make_mut(s).awake.insert(system);
        }
        Ok(())
    }

    /// La masse-test qui avait réveillé le système `system` est partie : il se refige.
    pub(crate) fn refreeze_system(&mut self, rank: usize, system: usize) -> Result<(), WorldError> {
        self.engines[rank].propagator.freeze_systems(&[system])?;
        self.invalidate_read_plan();
        Ok(())
    }

    /// Fin de la suspension : réveil, puis un snapshot du monde complet (retour arrière vers une date d'après).
    pub(crate) fn end_suspension(&mut self) -> Result<(), WorldError> {
        self.wake()?;
        self.suspension = None;
        self.snapshot_event_boundary();
        Ok(())
    }

    /// Un corps remis au calcul est en contact : il reste à le traiter (EVA § 5.4).
    pub(crate) fn has_contact_now(&self) -> bool {
        self.engines.iter().any(|e| e.propagator.has_contact_now())
    }

    /// Événement `long-advance` : la suspension commence au tour suivant de la boucle d'avance.
    pub(crate) fn process_suspend(
        &mut self,
        envelope: &EventEnvelope,
        until_tdb_s: f64,
        follow_moons: bool,
    ) -> Processed {
        if self.suspension.is_some() {
            return Processed::Skipped(SkipReason::of(&invalid("long-advance déjà en cours")));
        }
        self.snapshot_event_boundary();
        self.suspension = Some(Arc::new(Suspension {
            event: envelope.id,
            until_tdb_s,
            follow_moons,
            asleep: false,
            departure: None,
            awake: BTreeSet::new(),
        }));
        Processed::Applied(None)
    }

    /// « Arrêter ici » : la fin de l'avance longue `id` devient la date atteinte et les corps se réveillent, sans rejeu.
    /// Une avance qui n'a rien avancé est retirée du journal. Un corps remis en contact est traité ici (EVA § 5.4) : ses
    /// impacts sont au rapport.
    ///
    /// # Errors
    /// Échec du réveil.
    pub fn stop_long_advance(&mut self, id: EventId) -> Result<AdvanceReport, WorldError> {
        let Some(envelope) = self.log.get(id).cloned() else {
            return Ok(AdvanceReport::default());
        };
        let applied = matches!(self.statuses.get(&id), Some(EventStatus::Applied));
        let active = self.suspension.as_ref().is_some_and(|s| s.event == id);
        if applied && !active {
            return Ok(AdvanceReport::default());
        }
        let t = self.time_tdb_s;
        self.log = self.log.without(id);
        if applied && t > envelope.epoch_tdb_s {
            let mut stopped = envelope;
            stopped.payload["until_tdb_s"] = serde_json::json!(t);
            self.log = self.log.with(stopped).map_err(WorldError::Event)?;
            self.end_suspension()?;
            return if self.has_contact_now() {
                self.advance_to(t)
            } else {
                Ok(AdvanceReport::default())
            };
        }
        self.statuses.remove(&id);
        if active {
            self.wake()?;
            self.suspension = None;
        }
        self.invalidate_read_plan();
        Ok(AdvanceReport::default())
    }

    /// Avances longues appliquées : clé, départ et fin.
    pub(crate) fn long_advances(&self) -> impl Iterator<Item = (EventKey, f64)> + '_ {
        self.log
            .iter()
            .filter(|e| {
                e.kind.0 == LONG_ADVANCE_KIND
                    && matches!(self.statuses.get(&e.id), Some(EventStatus::Applied))
            })
            .filter_map(|e| {
                let until = e.payload.get("until_tdb_s")?.as_f64()?;
                Some((EventKey::from(e), until))
            })
    }

    /// `t` à l'intérieur d'une avance longue : l'état n'y a pas été gardé (D184).
    pub(crate) fn check_outside_long_advance(&self, t_tdb_s: f64) -> Result<(), WorldError> {
        match self
            .long_advances()
            .find(|(key, until)| key.epoch_tdb_s < t_tdb_s && t_tdb_s < *until)
        {
            Some((key, until_tdb_s)) => Err(WorldError::InsideLongAdvance {
                start_tdb_s: key.epoch_tdb_s,
                until_tdb_s,
            }),
            None => Ok(()),
        }
    }

    /// Date de fin de l'avance longue effacée par le dernier retour arrière (TX-32), rendue une fois.
    pub fn take_erased_advance(&mut self) -> Option<f64> {
        self.erased_advance.take()
    }

    /// Essai à blanc : suspend les copies détachées comme le ferait une avance longue.
    pub(crate) fn suspend_copies(
        &self,
        copies: &mut [Box<dyn RegionPropagator>],
        follow_moons: bool,
    ) -> Result<(), WorldError> {
        let Some(rank) = self.solar_rank() else {
            return Ok(());
        };
        let departure = self.departure();
        let (locals, systems) = self.selection(
            departure.as_ref(),
            follow_moons,
            &BTreeSet::new(),
            copies[rank].as_ref(),
        );
        copies[rank].park(&locals)?;
        copies[rank].freeze_systems(&systems)
    }

    /// Chaque système de lunes à l'instant du monde, avec l'objet de sa planète (CA-219).
    pub fn moon_offsets(&self) -> Vec<(ObjectId, SystemOffsets)> {
        let (Some(rank), Some(context)) = (self.solar_rank(), self.systems.as_ref()) else {
            return Vec::new();
        };
        self.engines[rank]
            .propagator
            .moon_offsets()
            .into_iter()
            .filter_map(|o| {
                let planet = self
                    .store
                    .iter()
                    .find(|p| context.member_of(p.id) == Some((o.system, 0)))?;
                Some((planet.id, o))
            })
            .collect()
    }
}
