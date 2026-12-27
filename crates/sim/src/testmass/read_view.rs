//! Vue de lecture immuable du propagateur de masses-tests (ADR-0028, étape 1 ; D94).
//!
//! La vue permet à un autre fil (le fil de rendu) d'échantillonner la sortie dense SANS le verrou du monde : elle
//! garde, par bloc, un `Arc` sur les enregistrements de sous-pas et une copie de la queue des particules (état
//! commun, instant de contact). Elle est `Send + Sync` et se clone en O(blocs).
//!
//! # Règle de copie sur écriture (à respecter par tout nouveau code)
//!
//! `Span::records` est un `Arc<Vec<Arc<Vec<f64>>>>` : un `Arc` par bloc et un `Arc` par particule. TOUTE mutation des
//! enregistrements d'un bloc passe par les méthodes `*_particle_records*` de `Span` (`Arc::make_mut`) : sans vue
//! retenue les compteurs valent 1 et rien n'est copié ; avec une vue retenue, un événement copie la liste des `Arc`
//! du bloc (O(n) incréments) et les enregistrements de la seule particule touchée ; la vue garde l'ancien, inchangé.
//! `events` et `start_state` restent hors de l'`Arc` : `record(event)` ne copie rien. Les sites actuels : ajout et
//! retrait de particule, modification d'état, rattrapage (`catch_up`), troncature au contact (`apply_retro`) dans
//! `propagator_events.rs` et `propagator_props.rs`. Le test `tests/testmass_read_view.rs` (isolation) vérifie la
//! règle. (L'`Arc` d'un seul niveau de l'ADR-0028 copiait tout le bloc : 20 ms pour 10^3 particules, au-delà du
//! seuil de 1 ms de R2 ; d'où le second niveau.)
//!
//! # Une seule implémentation de l'échantillonnage
//!
//! [`Window`] (fenêtre des blocs gardés, bloc contenant `t`, échantillon d'une particule) et [`sample_record`] sont
//! appelés par le propagateur vivant ET par la vue, sur les mêmes données : les bits sont les mêmes par construction.

use std::collections::VecDeque;
use std::sync::Arc;

use crate::state::SimError;

use super::particle::{ParticleState, RECORD_STRIDE, eval_record, eval_record_position};
use super::propagator::{SAMPLE_SLACK_S, Span, TestMassPropagator};

/// Ce que l'échantillonnage lit d'une particule : état commun et instant de contact (relatif à l'origine de grille).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParticleTail {
    /// Position à l'état commun, m.
    pub x: [f64; 3],
    /// Vitesse à l'état commun, m/s.
    pub v: [f64; 3],
    /// Instant du contact (gel), relatif à `t_g`, s ; `None` : particule libre.
    pub contact_t_rel_s: Option<f64>,
}

impl ParticleTail {
    pub(super) fn of(p: &ParticleState) -> Self {
        Self {
            x: p.x,
            v: p.v,
            contact_t_rel_s: p.contact.map(|c| c.t_rel_s),
        }
    }
}

/// Un bloc vu par la fenêtre : début relatif et enregistrements par particule.
pub(super) trait SpanData {
    fn start_rel_s(&self) -> f64;
    fn records(&self) -> &[Arc<Vec<f64>>];
}

impl SpanData for Span {
    fn start_rel_s(&self) -> f64 {
        self.start_rel_s
    }
    fn records(&self) -> &[Arc<Vec<f64>>] {
        &self.records
    }
}

/// Un bloc de la vue : copie du début et partage des enregistrements.
#[derive(Debug, Clone)]
struct ViewSpan {
    start_rel_s: f64,
    records: Arc<Vec<Arc<Vec<f64>>>>,
}

impl SpanData for ViewSpan {
    fn start_rel_s(&self) -> f64 {
        self.start_rel_s
    }
    fn records(&self) -> &[Arc<Vec<f64>>] {
        &self.records
    }
}

/// Fenêtre d'échantillonnage : origine de grille, état commun et blocs gardés. Emprunte les données du propagateur
/// ou de la vue ; ne copie rien.
pub(super) struct Window<'a, S> {
    pub(super) grid_origin_tdb_s: f64,
    pub(super) t_common_rel_s: f64,
    pub(super) spans: &'a VecDeque<S>,
}

impl<'a, S: SpanData> Window<'a, S> {
    /// Début de la sortie dense gardée, relatif (l'état commun s'il n'y a aucun bloc).
    fn start_rel_s(&self) -> f64 {
        self.spans
            .front()
            .map_or(self.t_common_rel_s, SpanData::start_rel_s)
    }

    /// Instant validé, s TDB.
    pub(super) fn validated_time_tdb_s(&self) -> f64 {
        self.grid_origin_tdb_s + self.t_common_rel_s
    }

    /// Tolérance des bornes en `t` (relatif) : `SAMPLE_SLACK_S`, ou le pas d'un `f64` à la date absolue quand il est plus
    /// grand (après 2^33 s, an 2272) : `origine + début d'un bloc` s'y arrondit de plus de 1 µs.
    fn slack_s(&self, t: f64) -> f64 {
        let date = (self.grid_origin_tdb_s + t).abs();
        SAMPLE_SLACK_S.max(date.next_up() - date)
    }

    /// `t_tdb_s` relatif à l'origine, s'il est dans les blocs gardés (à `SAMPLE_SLACK_S` près).
    pub(super) fn relative_time(&self, t_tdb_s: f64) -> Result<f64, SimError> {
        let t = t_tdb_s - self.grid_origin_tdb_s;
        let start = self.start_rel_s();
        let slack = self.slack_s(t);
        if !(t >= start - slack && t <= self.t_common_rel_s + slack) {
            return Err(SimError::Invalid(format!(
                "sample : t = {t_tdb_s} hors des blocs gardés [{}, {}]",
                self.grid_origin_tdb_s + start,
                self.validated_time_tdb_s()
            )));
        }
        Ok(t)
    }

    /// Le dernier bloc gardé qui commence à `t` ou avant.
    fn span_containing(&self, t: f64) -> Result<&'a S, SimError> {
        self.spans
            .iter()
            .rev()
            .find(|s| s.start_rel_s() - self.slack_s(t) <= t)
            .ok_or_else(|| SimError::Invalid("sample : avant les blocs gardés".into()))
    }

    /// Positions et vitesses de `n` particules à `t_tdb_s` ; `tail(i)` donne la queue de la particule `i`.
    pub(super) fn sample_state_into(
        &self,
        t_tdb_s: f64,
        n: usize,
        tail: impl Fn(usize) -> ParticleTail,
        out_position_m: &mut [[f64; 3]],
        out_velocity_m_per_s: &mut [[f64; 3]],
    ) -> Result<(), SimError> {
        if out_position_m.len() != n || out_velocity_m_per_s.len() != n {
            return Err(SimError::Invalid(format!(
                "sample : {n} masses-tests, sorties de {} et {}",
                out_position_m.len(),
                out_velocity_m_per_s.len()
            )));
        }
        let t = self.relative_time(t_tdb_s)?;
        if t >= self.t_common_rel_s {
            for i in 0..n {
                let p = tail(i);
                out_position_m[i] = p.x;
                out_velocity_m_per_s[i] = p.v;
            }
            return Ok(());
        }
        let span = self.span_containing(t)?;
        for (i, rec) in span.records().iter().enumerate() {
            let (x, v) = sample_one(i, tail(i), rec, t)?;
            out_position_m[i] = x;
            out_velocity_m_per_s[i] = v;
        }
        Ok(())
    }

    /// Position et vitesse de la seule particule `i` (queue `tail`) à `t_tdb_s`.
    pub(super) fn sample_particle(
        &self,
        t_tdb_s: f64,
        i: usize,
        tail: ParticleTail,
    ) -> Result<([f64; 3], [f64; 3]), SimError> {
        let t = self.relative_time(t_tdb_s)?;
        if t >= self.t_common_rel_s {
            return Ok((tail.x, tail.v));
        }
        sample_one(i, tail, &self.span_containing(t)?.records()[i], t)
    }
}

/// Échantillon de la particule `i` dans les enregistrements `rec` : une particule gelée est bornée à son instant de
/// contact (état au contact au-delà), les enregistrements d'un bloc postérieur à son contact étant vides.
fn sample_one(
    i: usize,
    tail: ParticleTail,
    rec: &[f64],
    t: f64,
) -> Result<([f64; 3], [f64; 3]), SimError> {
    match tail.contact_t_rel_s {
        Some(c) if t >= c => Ok((tail.x, tail.v)),
        _ => sample_record(i, rec, t),
    }
}

/// Position et vitesse à `t` (relatif) depuis les enregistrements de sous-pas de la particule `i` (sortie dense).
fn sample_record(i: usize, rec: &[f64], t: f64) -> Result<([f64; 3], [f64; 3]), SimError> {
    let count = rec.len() / RECORD_STRIDE;
    if count == 0 {
        return Err(SimError::Invalid(format!(
            "sample : aucun sous-pas enregistré pour la masse-test {i} (apparue après)"
        )));
    }
    // Dernier enregistrement de début <= t (recherche dichotomique).
    let (mut lo, mut hi) = (0, count - 1);
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if rec[mid * RECORD_STRIDE] <= t {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let r = &rec[lo * RECORD_STRIDE..(lo + 1) * RECORD_STRIDE];
    let h = ((t - r[0]) / r[1]).clamp(0.0, 1.0);
    Ok(eval_record(r, h))
}

/// Position seule de [`sample_record`] (mêmes bits : même recherche, même `h`, même expression).
fn sample_record_position(i: usize, rec: &[f64], t: f64) -> Result<[f64; 3], SimError> {
    let count = rec.len() / RECORD_STRIDE;
    if count == 0 {
        return Err(SimError::Invalid(format!(
            "sample : aucun sous-pas enregistré pour la masse-test {i} (apparue après)"
        )));
    }
    let (mut lo, mut hi) = (0, count - 1);
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if rec[mid * RECORD_STRIDE] <= t {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let r = &rec[lo * RECORD_STRIDE..(lo + 1) * RECORD_STRIDE];
    let h = ((t - r[0]) / r[1]).clamp(0.0, 1.0);
    Ok(eval_record_position(r, h))
}

/// Échantillonneur de positions à un instant fixé : l'instant relatif et le bloc qui le contient sont résolus une fois,
/// puis [`Self::position`] lit une particule (D94, étape A). `Sync` : appelé depuis le pool rayon.
pub struct PositionSampler<'a> {
    t_rel_s: f64,
    /// `None` : `t >= t_common` (l'état commun) ; sinon les enregistrements du bloc contenant `t`.
    records: Option<&'a [Arc<Vec<f64>>]>,
    tails: &'a [ParticleTail],
}

impl PositionSampler<'_> {
    /// Position de la masse-test `i` : mêmes bits que `TestMassReadView::sample_particle(t, i).0`.
    ///
    /// # Errors
    /// Indice inconnu, masse-test apparue après l'instant.
    pub fn position(&self, i: usize) -> Result<[f64; 3], SimError> {
        let tail = *self
            .tails
            .get(i)
            .ok_or_else(|| SimError::Invalid(format!("masse-test {i} inconnue")))?;
        let Some(records) = self.records else {
            return Ok(tail.x);
        };
        match tail.contact_t_rel_s {
            Some(c) if self.t_rel_s >= c => Ok(tail.x),
            _ => {
                let rec = records.get(i).ok_or_else(|| {
                    SimError::Invalid(format!("masse-test {i} sans enregistrement"))
                })?;
                sample_record_position(i, rec, self.t_rel_s)
            }
        }
    }
}

/// Vue immuable de la sortie dense d'un propagateur à un instant donné (voir le module).
#[derive(Debug, Clone)]
pub struct TestMassReadView {
    grid_origin_tdb_s: f64,
    t_common_rel_s: f64,
    spans: VecDeque<ViewSpan>,
    tails: Arc<[ParticleTail]>,
}

impl TestMassReadView {
    fn window(&self) -> Window<'_, ViewSpan> {
        Window {
            grid_origin_tdb_s: self.grid_origin_tdb_s,
            t_common_rel_s: self.t_common_rel_s,
            spans: &self.spans,
        }
    }

    /// Nombre de masses-tests.
    pub fn len(&self) -> usize {
        self.tails.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tails.is_empty()
    }

    /// Instant de l'état commun (temps validé) de la vue, s TDB.
    pub fn validated_time_tdb_s(&self) -> f64 {
        self.window().validated_time_tdb_s()
    }

    /// Début de la sortie dense gardée, s TDB (le temps validé s'il n'y en a pas).
    pub fn oldest_retained_tdb_s(&self) -> f64 {
        self.grid_origin_tdb_s
            + self
                .spans
                .front()
                .map_or(self.t_common_rel_s, |s| s.start_rel_s)
    }

    /// Position et vitesse de la masse-test `i` à `t_tdb_s` : mêmes bits que
    /// [`TestMassPropagator::sample_particle`] au moment où la vue a été prise.
    ///
    /// # Errors
    /// Indice inconnu, instant hors des blocs gardés, masse-test apparue après cet instant.
    pub fn sample_particle(
        &self,
        t_tdb_s: f64,
        i: usize,
    ) -> Result<([f64; 3], [f64; 3]), SimError> {
        let tail = *self
            .tails
            .get(i)
            .ok_or_else(|| SimError::Invalid(format!("masse-test {i} inconnue")))?;
        self.window().sample_particle(t_tdb_s, i, tail)
    }

    /// Échantillonneur de positions à `t_tdb_s` (voir [`PositionSampler`]).
    ///
    /// # Errors
    /// Instant hors des blocs gardés.
    pub fn position_sampler(&self, t_tdb_s: f64) -> Result<PositionSampler<'_>, SimError> {
        let window = self.window();
        let t = window.relative_time(t_tdb_s)?;
        let records = if t >= self.t_common_rel_s {
            None
        } else {
            Some(window.span_containing(t)?.records())
        };
        Ok(PositionSampler {
            t_rel_s: t,
            records,
            tails: &self.tails,
        })
    }

    /// Positions et vitesses de toutes les masses-tests (voir [`TestMassPropagator::sample_state_into`]).
    ///
    /// # Errors
    /// Instant hors des blocs gardés, sorties de mauvaise taille.
    pub fn sample_state_into(
        &self,
        t_tdb_s: f64,
        out_position_m: &mut [[f64; 3]],
        out_velocity_m_per_s: &mut [[f64; 3]],
    ) -> Result<(), SimError> {
        self.window().sample_state_into(
            t_tdb_s,
            self.tails.len(),
            |i| self.tails[i],
            out_position_m,
            out_velocity_m_per_s,
        )
    }

    /// Octets des enregistrements de sous-pas atteignables par cette vue (compte chaque bloc une fois ; ce que la vue
    /// retient au plus en plus du propagateur après une copie sur écriture, ADR-0028 I5).
    pub fn dense_bytes(&self) -> usize {
        self.spans
            .iter()
            .map(|s| {
                s.records
                    .iter()
                    .map(|r| r.len() * std::mem::size_of::<f64>())
                    .sum::<usize>()
            })
            .sum()
    }

    /// Octets des enregistrements du seul bloc le plus récent (borne du surcoût d'une vue retenue, ADR-0028 R2).
    pub fn last_span_bytes(&self) -> usize {
        self.spans.back().map_or(0, |s| {
            s.records
                .iter()
                .map(|r| r.len() * std::mem::size_of::<f64>())
                .sum()
        })
    }

    /// Nombre de blocs de la vue.
    pub fn span_count(&self) -> usize {
        self.spans.len()
    }

    /// Vrai si les enregistrements de la particule `i` du bloc `k` sont les mêmes (même allocation) dans `other`.
    pub fn shares_particle_records_with(&self, k: usize, i: usize, other: &Self) -> bool {
        match (self.spans.get(k), other.spans.get(k)) {
            (Some(a), Some(b)) => match (a.records.get(i), b.records.get(i)) {
                (Some(x), Some(y)) => Arc::ptr_eq(x, y),
                _ => false,
            },
            _ => false,
        }
    }

    /// Vrai si le bloc `k` (0 = le plus ancien) partage ses enregistrements avec `other`.
    pub fn shares_span_with(&self, k: usize, other: &Self, other_k: usize) -> bool {
        match (self.spans.get(k), other.spans.get(other_k)) {
            (Some(a), Some(b)) => Arc::ptr_eq(&a.records, &b.records),
            _ => false,
        }
    }
}

impl TestMassPropagator {
    /// Vue de lecture immuable à l'état présent (ADR-0028) : O(blocs + particules), sans copier les enregistrements.
    pub fn read_view(&self) -> TestMassReadView {
        TestMassReadView {
            grid_origin_tdb_s: self.config.params.grid_origin_tdb_s,
            t_common_rel_s: self.t_common_rel_s,
            spans: self
                .spans
                .iter()
                .map(|s| ViewSpan {
                    start_rel_s: s.start_rel_s,
                    records: Arc::clone(&s.records),
                })
                .collect(),
            tails: self.particles.iter().map(ParticleTail::of).collect(),
        }
    }
}

const fn assert_send_sync<T: Send + Sync>() {}
const _: () = assert_send_sync::<TestMassReadView>();
