//! Snapshots, restauration et retour arrière du propagateur (lot P3 ; ADR-0009 règles 5 et 6). Découpé de
//! `propagator.rs` (lot P6b, étape 0, sans changement de comportement).

use crate::det_math;
use crate::state::SimError;

use super::nongrav::NonGravity;
use super::particle::{ParticleState, ShardStats};
use super::propagator::{FACTORIAL_7, TestMassPropagator};
use super::propagator_events::{ArmedCheck, Event};

/// État de reprise des masses-tests à un état commun : environ 57 `f64` par particule + `t_g` (§ 3).
#[derive(Debug, Clone, PartialEq)]
pub struct TestMassSnapshot {
    pub(super) particles: Vec<ParticleState>,
    pub(super) grid_origin_tdb_s: f64,
    pub(super) t_common_rel_s: f64,
    pub(super) dt_max_s: f64,
    pub(super) epsilon: f64,
    /// Événements survenus dans le bloc qui commence à cet état commun, à rejouer après lui.
    pub(super) events: Vec<Event>,
    /// Examens « à l'instant » de Roche en attente d'un anneau (lot P6e1, R-2 b) : ils font partie de l'état de
    /// reprise, sinon un snapshot suivi d'une restauration les perdrait. Vide pour un début de bloc (un examen en
    /// attente suppose un anneau qui ne couvre pas l'instant commun : aucun bloc n'a été propagé depuis).
    pub(super) armed: Vec<ArmedCheck>,
}

impl TestMassSnapshot {
    /// Nombre de masses-tests une fois les événements du bloc rejoués (celui du moment où le snapshot a été pris).
    pub fn final_len(&self) -> usize {
        self.events
            .iter()
            .fold(self.particles.len(), |n, e| match e {
                Event::Add { .. } => n + 1,
                Event::Set { .. } => n,
                Event::Remove { .. } => n.saturating_sub(1),
                Event::Props { .. } => n,
            })
    }

    /// Forces non gravitationnelles des particules de départ, `(indice, force)`, hors des octets du codec de ce type.
    pub fn non_gravity(&self) -> Vec<(usize, NonGravity)> {
        self.particles
            .iter()
            .enumerate()
            .filter_map(|(i, p)| p.ng.as_deref().map(|ng| (i, *ng)))
            .collect()
    }

    /// Remet les forces lues d'un fichier.
    ///
    /// # Errors
    /// Indice hors du jeu ou force invalide (rien n'est modifié).
    pub fn set_non_gravity(&mut self, forces: &[(usize, NonGravity)]) -> Result<(), SimError> {
        if forces
            .iter()
            .any(|(i, ng)| *i >= self.particles.len() || !ng.is_valid())
        {
            return Err(SimError::Invalid(
                "force non gravitationnelle : indice ou valeur refusés".into(),
            ));
        }
        for &(i, ng) in forces {
            self.particles[i].ng = Some(Box::new(ng));
        }
        Ok(())
    }

    /// Instant de l'état commun, s TDB.
    pub fn time_tdb_s(&self) -> f64 {
        self.grid_origin_tdb_s + self.t_common_rel_s
    }

    /// `dt_max` des masses-tests au moment du snapshot, s.
    pub fn dt_max_s(&self) -> f64 {
        self.dt_max_s
    }

    /// `epsilon` des masses-tests au moment du snapshot.
    pub fn epsilon(&self) -> f64 {
        self.epsilon
    }

    /// Origine de la grille des blocs `t_g`, s TDB.
    pub fn grid_origin_tdb_s(&self) -> f64 {
        self.grid_origin_tdb_s
    }

    /// Plus petit nombre de corps massifs que cet état de reprise suppose : un de plus que le plus grand indice de corps
    /// cité par un contact, une entrée de Roche ou un examen armé ; 0 s'il n'en cite aucun (contrôle de cohérence d'un
    /// snapshot décodé, `world`).
    pub fn referenced_bodies(&self) -> usize {
        let contacts = self
            .particles
            .iter()
            .filter_map(|p| p.contact.map(|c| c.body));
        let entries = self
            .particles
            .iter()
            .flat_map(|p| p.tidal_entries.iter().map(|e| e.body));
        let armed = self
            .armed
            .iter()
            .filter_map(|a| a.bodies.as_ref())
            .flatten()
            .copied();
        contacts
            .chain(entries)
            .chain(armed)
            .max()
            .map_or(0, |max| max + 1)
    }

    /// Nombre de masses-tests.
    pub fn len(&self) -> usize {
        self.particles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.particles.is_empty()
    }

    /// Octets occupés (comparaison avec le budget de snapshots).
    pub fn bytes(&self) -> usize {
        self.particles.len() * std::mem::size_of::<ParticleState>() + 4 * std::mem::size_of::<f64>()
    }
}

impl TestMassPropagator {
    /// État de reprise au temps validé.
    pub fn snapshot(&self) -> TestMassSnapshot {
        let mut snapshot = self.make_snapshot(self.particles.clone(), self.t_common_rel_s);
        snapshot.armed.clone_from(&self.armed);
        snapshot
    }

    /// État de reprise à l'état commun qui commence le bloc contenant `t_tdb_s` (le temps validé si `t_tdb_s` ne
    /// lui est pas antérieur). Restaurer puis rejouer jusqu'à `t_tdb_s` redonne les mêmes bits.
    ///
    /// # Errors
    /// Instant antérieur aux blocs gardés, ou prédicteurs réinitialisés depuis le début du bloc.
    pub fn snapshot_at(&self, t_tdb_s: f64) -> Result<TestMassSnapshot, SimError> {
        let t = t_tdb_s - self.config.params.grid_origin_tdb_s;
        if t >= self.t_common_rel_s {
            return Ok(self.snapshot());
        }
        self.span_snapshot(t)
    }

    /// État de reprise au début du bloc gardé qui contient `t_tdb_s` ou qui finit en `t_tdb_s` (la coupe exacte d'un
    /// contact en `t_c` repart de là : restaurer ou rembobiner, puis propager exactement jusqu'à `t_c`). Contrairement
    /// à [`Self::snapshot_at`], l'instant commun lui-même est la fin du dernier bloc et non l'état présent.
    ///
    /// # Errors
    /// Instant postérieur à l'état commun ou antérieur aux blocs gardés, ou prédicteurs réinitialisés depuis le début
    /// du bloc.
    pub fn span_start_snapshot(&self, t_tdb_s: f64) -> Result<TestMassSnapshot, SimError> {
        let t = t_tdb_s - self.config.params.grid_origin_tdb_s;
        if t.is_nan() || t > self.t_common_rel_s {
            return Err(SimError::Invalid(format!(
                "span_start_snapshot : {t_tdb_s} suit l'état commun {}",
                self.validated_time_tdb_s()
            )));
        }
        self.span_snapshot(t)
    }

    fn span_snapshot(&self, t: f64) -> Result<TestMassSnapshot, SimError> {
        let span = self
            .spans
            .iter()
            .rev()
            .find(|s| s.start_rel_s <= t)
            .ok_or_else(|| {
                SimError::Invalid("snapshot : instant antérieur aux blocs gardés".into())
            })?;
        let state = span.start_state.as_ref().ok_or_else(|| {
            SimError::Invalid(
                "snapshot : des masses-tests ont changé depuis le début de ce bloc".into(),
            )
        })?;
        let mut snapshot = self.make_snapshot(state.clone(), span.start_rel_s);
        snapshot.events.clone_from(&span.events);
        Ok(snapshot)
    }

    pub(super) fn make_snapshot(
        &self,
        particles: Vec<ParticleState>,
        t_common_rel_s: f64,
    ) -> TestMassSnapshot {
        TestMassSnapshot {
            particles,
            grid_origin_tdb_s: self.config.params.grid_origin_tdb_s,
            t_common_rel_s,
            dt_max_s: self.config.params.dt_max_test_mass_s,
            epsilon: self.config.params.epsilon,
            events: Vec::new(),
            armed: Vec::new(),
        }
    }

    /// Restaure un snapshot : états, origine de grille, `dt_max` et `epsilon` sont ceux du snapshot. L'anneau et les
    /// sorties denses sont vidés : l'appelant re-produit les polynômes à partir de l'état de reprise massif.
    pub fn restore(&mut self, s: &TestMassSnapshot) {
        self.particles.clone_from(&s.particles);
        self.config.params.grid_origin_tdb_s = s.grid_origin_tdb_s;
        self.config.params.dt_max_test_mass_s = s.dt_max_s;
        self.config.params.epsilon = s.epsilon;
        self.prs_factor = det_math::pow(FACTORIAL_7 * s.epsilon, 1.0 / 7.0);
        self.t_common_rel_s = s.t_common_rel_s;
        self.ring.clear();
        self.retain_from_tdb_s = None;
        self.spans.clear();
        self.epoch += 1;
        self.stats = ShardStats::default();
        self.pending.clone_from(&s.events);
        self.armed.clone_from(&s.armed);
    }

    /// Comme [`Self::restore`] mais l'anneau est conservé : retour à un état commun antérieur pour re-propager sur
    /// les polynômes déjà produits (synchronisation dure à un instant déjà couvert par l'anneau, ADR-0009 règles 5
    /// et 6). Les sorties denses gardées sont abandonnées.
    pub fn rewind_to(&mut self, s: &TestMassSnapshot) {
        self.particles.clone_from(&s.particles);
        self.config.params.grid_origin_tdb_s = s.grid_origin_tdb_s;
        self.t_common_rel_s = s.t_common_rel_s;
        self.retain_from_tdb_s = None;
        self.spans.clear();
        self.epoch += 1;
        self.pending.clone_from(&s.events);
        self.armed.clone_from(&s.armed);
    }
}
