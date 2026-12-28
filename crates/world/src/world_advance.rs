//! Boucle d'avance du monde (lot P6c2 ; ADR-0021 règle 2, ADR-0022, ADR-0023 point 1) : événements du journal à leur
//! instant exact, survenues des régions converties en événements d'origine `Simulation` : contacts en `impact`,
//! entrées sous la limite de Roche en `tidal-warning` (lot P6e2).
//!
//! ```text
//! advance_to(t) :
//!   boucle :
//!     e = next_due(journal, curseur, t)            // relu à chaque tour : des impacts s'insèrent
//!     horizon = époque de e, ou t sans e (inclus)
//!     advance_regions(horizon) :
//!       Atteint      -> e présent : apply_event(e) ; sinon rendre le rapport
//!       Contact(c)   -> record_impact(c)           // appliqué au tour suivant (époque t_c <= horizon)
//!       Roche(liste) -> record_tidal(liste)        // idem ; aucune coupe, aucune trajectoire changée
//! ```
//!
//! Entrées de Roche (ADR-0023 point 1) : à instant égal un contact passe avant elles ; sans contact, les régions sont
//! amenées à l'instant de l'entrée la plus précoce et toutes les entrées de cet instant sont journalisées (ordre : rang
//! de la région, `ObjectId` du primaire, du secondaire). Une région rend une entrée tant que son instant n'a pas dépassé
//! celui de l'entrée : celles de l'instant du monde déjà au journal sont écartées (`World::tidal_journaled`).
//!
//! `advance_regions` demande à chaque région ses survenues d'instant dans `[instant, horizon]` SANS changer son
//! instant (`occurrences_until`), retient la plus précoce (instant, puis rang de la région, puis `ObjectId`), la fait
//! résoudre par SA région (règle 5), amène les autres régions au même instant et rend le contact confirmé. Un contact
//! qui « disparaît » à la coupe relance le balayage. À époque égale à celle d'un événement du journal, l'événement
//! passe d'abord (les survenues sont cherchées strictement avant l'horizon), puis le monde rebalaye : un recouvrement
//! créé par l'événement devient un impact à `t_e` (levée de la décision O-2).
//!
//! Invariant d'engagement (revue P6e2, B1) : une région peut arrêter son balayage avant l'instant demandé ; elle rend
//! l'instant jusqu'où ses survenues sont complètes (`RegionPropagator::scan_occurrences`). Le monde retient le plus
//! petit de ces instants (`Scan::examined_until_tdb_s`), écarte les survenues qui le suivent (elles seront rendues par
//! un balayage ultérieur) et, sans survenue, n'appelle `advance_all_to` QUE par `World::commit_examined`, qui borne la
//! cible à cet instant et reboucle. Aucune région n'est donc engagée au-delà de ce qui a été examiné, quelle que soit
//! la raison de l'arrêt du balayage ; un balayage qui n'avance pas est une erreur, jamais une boucle.
//!
//! Mémoire (lot P6c2, MJ2) : le balayage en avance épingle les blocs de masses-tests entre l'instant de la région et la
//! fin du balayage. Le monde le borne à `RegionPropagator::sweep_window_s` (`retained_spans` blocs) par tour : sans
//! survenue dans la fenêtre il engage les régions à la fin de la fenêtre puis reboucle. Les blocs et les pas étant ceux
//! de la grille, le résultat ne dépend pas de la longueur des fenêtres (mêmes bits qu'un balayage d'un seul tenant).
//!
//! Remise en état (lot P6c2, MJ1) : la copie du monde est PARESSEUSE, prise par `World::ensure_backup` juste avant la
//! première modification que seule une restauration défait : horizon d'un événement (qui engage les régions avant que
//! l'événement ne les modifie), résolution d'un contact, engagement d'une fenêtre intermédiaire. Jusque-là le balayage
//! ne change ni l'instant du monde ni celui des régions (il ne remplit que des caches) : la copie tardive est donc celle
//! de l'état d'avant l'appel. Une avance sans survenue qui tient dans une fenêtre ne copie rien (garantie en cas
//! d'échec : voir `World::advance_to`).

use std::collections::BTreeMap;

use pandora_events::{EventLog, TidalAction, next_due};
use pandora_model::{DynamicsRole, EventId, ObjectId};
use pandora_sim::Contact;

use crate::error::WorldError;
use crate::event_status::EventStatus;
use crate::region::{Occurrence, check_advance, invalid};
use crate::snapshots::WorldSnapshot;
use crate::time::SIM_MAX_TDB_S;
use crate::world::{AdvanceReport, Engine, World};

/// Issue de [`World::advance_regions`].
enum Advanced {
    /// Toutes les régions sont à l'horizon.
    Reached,
    /// Contact confirmé dans la région de rang `rank` ; les régions sont à son instant.
    Contact { rank: usize, contact: Contact },
    /// Entrées de Roche de l'instant le plus précoce, sans contact à cet instant ou avant ; les régions y sont.
    Tidal(Vec<TidalCandidate>),
    /// Rupture de hiérarchie : le système se replie en un bloc à cet instant (ADR-0029 § 4) ; les régions y sont.
    Hierarchy(HierarchyCandidate),
    /// Lunes du global devenues non liées à l'instant le plus précoce (D137) ; les régions y sont. Observation seule.
    Moons(Vec<MoonCandidate>),
}

/// Survenue la plus précoce d'un balayage.
enum Earliest {
    Contact(Candidate),
    Tidal(Vec<TidalCandidate>),
    Hierarchy(HierarchyCandidate),
    Moons(Vec<MoonCandidate>),
}

/// Une rupture de hiérarchie d'un sous-système de la région `rank` (lot 1d d'E1.2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct HierarchyCandidate {
    pub(crate) rank: usize,
    pub(crate) t_tdb_s: f64,
    /// Rang du système dans `SystemsContext::defs`.
    pub(crate) system: usize,
    pub(crate) motif: pandora_sim::subsystem::BreakMotif,
    /// Lune en cause (EF-45) : celle qui n'est plus liée, ou la dernière retirée ; `None` : intrusion ou planète retirée.
    pub(crate) moon: Option<pandora_model::ObjectId>,
    /// Autres lunes libérées au même instant (D137), rangs d'origine (bit `r`) par motif : une notification chacune.
    pub(crate) others_unbound_ranks: u64,
    pub(crate) others_hill_exit_ranks: u64,
    /// Changement de suspension d'un système (ADR-0033 § 3), rien n'est journalisé ; `None` : rupture.
    pub(crate) suspend: Option<SuspendChange>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum SuspendChange {
    /// Il reprend son intégration ; `keep` : un intrus, jusqu'à la fin ; sinon une masse-test voisine.
    Wake { keep: bool },
    /// La masse-test est partie : il se refige.
    Refreeze,
}

/// Une lune du global devenue non liée à sa planète (D137, EF-45), sans sous-système : région, instant, planète, lune et motif.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct MoonCandidate {
    pub(crate) rank: usize,
    pub(crate) t_tdb_s: f64,
    pub(crate) planet: ObjectId,
    pub(crate) moon: ObjectId,
    pub(crate) motif: pandora_sim::subsystem::BreakMotif,
}

/// Garde les franchissements de l'instant le plus précoce, triés `(rang, planète, lune)`.
fn earliest_moons(mut entries: Vec<MoonCandidate>) -> Vec<MoonCandidate> {
    let Some(t) = entries.iter().map(|e| e.t_tdb_s).min_by(f64::total_cmp) else {
        return entries;
    };
    entries.retain(|e| e.t_tdb_s == t);
    entries.sort_by_key(|e| (e.rank, e.planet, e.moon));
    entries
}

/// Résultat d'un balayage de toutes les régions.
struct Scan {
    /// Survenue la plus précoce d'instant `<= examined_until_tdb_s`, s'il y en a une.
    earliest: Option<Earliest>,
    /// Instant jusqu'où TOUTES les régions ont examiné leurs survenues (le plus petit des régions).
    examined_until_tdb_s: f64,
}

/// Une entrée sous la limite de Roche, en `ObjectId` (EF-29b).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TidalCandidate {
    pub(crate) rank: usize,
    pub(crate) t_tdb_s: f64,
    pub(crate) primary: ObjectId,
    pub(crate) secondary: ObjectId,
}

/// Garde les entrées de l'instant le plus précoce, triées `(rang, primaire, secondaire)`.
fn earliest_tidal(mut entries: Vec<TidalCandidate>) -> Vec<TidalCandidate> {
    let Some(t) = entries.iter().map(|e| e.t_tdb_s).min_by(f64::total_cmp) else {
        return entries;
    };
    entries.retain(|e| e.t_tdb_s == t);
    entries.sort_by_key(|e| (e.rank, e.primary, e.secondary));
    entries
}

/// L'état d'avant l'avance, pris à la demande (`World::ensure_backup`) : monde, journal, statuts et créations.
struct Backup {
    snapshot: WorldSnapshot,
    log: EventLog,
    statuses: BTreeMap<EventId, EventStatus>,
    creations: BTreeMap<ObjectId, EventId>,
}

/// Nombre d'essais à `t_c.next_up()` faits par ce processus (diagnostic, sans effet sur la simulation) : les tests le lisent pour
/// vérifier qu'un cas passe bien par cet essai.
static CONTACT_NUDGES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Voir [`CONTACT_NUDGES`].
#[doc(hidden)]
pub fn contact_nudges() -> u64 {
    CONTACT_NUDGES.load(std::sync::atomic::Ordering::Relaxed)
}

/// Un contact candidat : région, contact, et clé d'ordre `(instant, rang, id massif ou plus petit id massif, autre id)`.
struct Candidate {
    rank: usize,
    contact: Contact,
    ids: (ObjectId, ObjectId),
}

impl Candidate {
    fn order(&self, other: &Self) -> std::cmp::Ordering {
        self.contact
            .t_tdb_s
            .total_cmp(&other.contact.t_tdb_s)
            .then(self.rank.cmp(&other.rank))
            .then(self.ids.cmp(&other.ids))
    }
}

impl World {
    /// Avance toutes les régions jusqu'à `t_tdb_s`, dans l'ordre de `RegionId`, en appliquant chaque événement du
    /// journal à son instant exact (ADR-0021 règle 2, ADR-0022) : de clé > curseur et d'époque <= `t_tdb_s`, dans
    /// l'ordre des clés ; l'état à `t_e` est APRÈS l'événement. Les contacts rendus par les régions deviennent des
    /// événements `impact` d'origine `Simulation` (`AdvanceReport::contacts`), appliqués à `t_c` dans la même avance.
    /// Erreur si `t_tdb_s` n'est pas fini ou précède l'instant courant (le retour en arrière passe par `rewind_to`,
    /// `time_travel.rs`).
    ///
    /// Un événement devenu inapplicable est ignoré (`Skipped`, signalé dans le rapport) : jamais d'arrêt, sauf un impact
    /// ignoré dont la paire est redétectée au même instant (`ImpactFailed`).
    ///
    /// Un échec en cours d'avance (propagateur, impact irrésoluble) remet le monde EXACTEMENT dans l'état d'avant
    /// l'appel : régions, magasin, instant, curseur, journal (impacts de l'avance retirés), statuts et créations. Les
    /// compteurs d'identifiants ne reculent pas (ADR-0021 règle 7) et les snapshots pris pendant l'avance sont oubliés.
    ///
    /// Exception, sans copie du monde : une avance SANS événement, sans contact et qui tient dans une fenêtre de
    /// balayage (un seul engagement des régions à `t_tdb_s`). Son échec laisse inchangés l'instant du monde, le curseur,
    /// le journal, les statuts, les créations, le magasin et les snapshots (rien de cela n'a été touché) ; chaque région
    /// garde son contrat propre (`RegionPropagator::advance_to`) : la région N-corps garde son instant et ses états
    /// lisibles, avec en plus des blocs de masses-tests validés en avance (un cache : aucun hachage ni état lu ne
    /// change, et la nouvelle avance repart de là aux mêmes bits). Dans un monde à plusieurs régions, celles déjà
    /// engagées avant la région qui échoue sont remises à leur instant d'avant (`advance_all_to`).
    pub fn advance_to(&mut self, t_tdb_s: f64) -> Result<AdvanceReport, WorldError> {
        check_advance(self.time_tdb_s, t_tdb_s)?;
        // Au-delà, la partie enregistrée serait illisible (ADR-0033 § 2).
        if t_tdb_s > SIM_MAX_TDB_S {
            return Err(WorldError::OutOfRange(t_tdb_s));
        }
        // EF-66 : le départ est lu avant le premier événement.
        self.ensure_system_baseline();
        let mut backup = None;
        let result = self.advance_loop(t_tdb_s, &mut backup);
        if result.is_err()
            && let Some(saved) = backup
        {
            self.log = saved.log;
            self.statuses = saved.statuses;
            let restored = self.restore_snapshot(&saved.snapshot);
            self.creations = saved.creations;
            self.invalidate_read_plan();
            self.snapshots.truncate_after(saved.snapshot.t_tdb_s);
            restored?;
        }
        result
    }

    /// Prend la copie d'avant l'avance, une seule fois : à appeler avant toute modification de l'instant du monde ou
    /// des régions (voir l'en-tête du fichier).
    fn ensure_backup(&self, backup: &mut Option<Backup>) {
        if backup.is_none() {
            *backup = Some(Backup {
                snapshot: self.capture(),
                log: self.log.clone(),
                statuses: self.statuses.clone(),
                creations: self.creations.clone(),
            });
        }
    }

    fn advance_loop(
        &mut self,
        t_tdb_s: f64,
        backup: &mut Option<Backup>,
    ) -> Result<AdvanceReport, WorldError> {
        let mut report = AdvanceReport::default();
        loop {
            // Avance longue (ADR-0033 § 3) : réveil à sa fin, sinon (re)mise en sommeil après un événement.
            let mut goal_tdb_s = t_tdb_s;
            if let Some(s) = self.suspension.clone() {
                if s.until_tdb_s <= self.time_tdb_s {
                    self.ensure_backup(backup);
                    self.end_suspension()?;
                } else {
                    if !s.asleep {
                        self.ensure_backup(backup);
                        self.sleep()?;
                    }
                    goal_tdb_s = t_tdb_s.min(s.until_tdb_s);
                }
            }
            // Copie de l'enveloppe : `apply_event` modifie `self`, donc le journal.
            let due = next_due(&self.log, self.applied, goal_tdb_s).cloned();
            if let Some(event) = &due
                && event.epoch_tdb_s < self.time_tdb_s
            {
                return Err(WorldError::OutOfRange(event.epoch_tdb_s));
            }
            let (horizon_tdb_s, inclusive) = match &due {
                Some(event) => (event.epoch_tdb_s, false),
                None => (goal_tdb_s, true),
            };
            if due.is_some() {
                // L'horizon d'un événement engage les régions, puis l'événement les modifie : copie d'abord.
                self.ensure_backup(backup);
            }
            match self.advance_regions(horizon_tdb_s, inclusive, backup)? {
                Advanced::Reached => match due {
                    Some(event) => self.apply_event(&event, &mut report)?,
                    // Fin d'avance longue atteinte : réveil au tour suivant.
                    None if self
                        .suspension
                        .as_ref()
                        .is_some_and(|s| s.until_tdb_s <= self.time_tdb_s) =>
                    {
                        self.ensure_backup(backup);
                        self.end_suspension()?;
                        // Cible atteinte : pas de balayage au-delà, les intégrateurs réveillés restent à cet instant comme
                        // après un arrêt ou une relecture. Sauf corps remis en contact, traité comme un corps créé
                        // (EVA § 5.4).
                        if self.time_tdb_s >= t_tdb_s && !self.has_contact_now() {
                            return Ok(report);
                        }
                    }
                    None => return Ok(report),
                },
                Advanced::Contact { rank, contact } => {
                    self.record_impact(rank, contact, &mut report)?;
                }
                Advanced::Tidal(entries) => self.record_tidal(&entries)?,
                Advanced::Hierarchy(candidate) => match candidate.suspend {
                    Some(SuspendChange::Wake { keep }) => {
                        self.wake_system(candidate.rank, candidate.system, keep)?;
                    }
                    Some(SuspendChange::Refreeze) => {
                        self.refreeze_system(candidate.rank, candidate.system)?;
                    }
                    None => self.record_hierarchy(&candidate)?,
                },
                Advanced::Moons(candidates) => self.record_moons(&candidates)?,
            }
        }
    }

    /// Amène toutes les régions à `horizon_tdb_s`, en s'arrêtant à la survenue la plus précoce d'instant `< horizon`
    /// (`<=` si `inclusive`). Le balayage avance par fenêtres de `sweep_window_s` (MJ2).
    fn advance_regions(
        &mut self,
        horizon_tdb_s: f64,
        inclusive: bool,
        backup: &mut Option<Backup>,
    ) -> Result<Advanced, WorldError> {
        let mut vanished: Option<(usize, u64)> = None;
        loop {
            let window_end = self.window_end_tdb_s(horizon_tdb_s);
            let scan = match window_end {
                // Fenêtre intermédiaire : survenues strictement avant sa fin (la suivante commence à cet instant).
                Some(end) => self.earliest_occurrence(end, false)?,
                None => self.earliest_occurrence(horizon_tdb_s, inclusive)?,
            };
            let candidate = match scan.earliest {
                None => {
                    let target = window_end.unwrap_or(horizon_tdb_s);
                    if window_end.is_some() {
                        self.ensure_backup(backup);
                    }
                    let reached =
                        self.commit_examined(target, scan.examined_until_tdb_s, backup)?;
                    if reached && window_end.is_none() {
                        return Ok(Advanced::Reached);
                    }
                    continue;
                }
                Some(Earliest::Tidal(entries)) => {
                    // Les régions s'engagent à l'instant de l'entrée et le journal change : copie d'abord.
                    self.ensure_backup(backup);
                    self.advance_all_to(entries[0].t_tdb_s)?;
                    return Ok(Advanced::Tidal(entries));
                }
                Some(Earliest::Hierarchy(candidate)) => {
                    self.ensure_backup(backup);
                    self.advance_all_to(candidate.t_tdb_s)?;
                    return Ok(Advanced::Hierarchy(candidate));
                }
                Some(Earliest::Moons(candidates)) => {
                    self.ensure_backup(backup);
                    self.advance_all_to(candidates[0].t_tdb_s)?;
                    return Ok(Advanced::Moons(candidates));
                }
                Some(Earliest::Contact(candidate)) => candidate,
            };
            self.ensure_backup(backup);
            let (rank, t_c) = (candidate.rank, candidate.contact.t_tdb_s);
            if let Some(contact) = self.resolve_candidate(&candidate)? {
                return Ok(Advanced::Contact { rank, contact });
            }
            // Le contact a disparu à la coupe : la région repart de la coupe. Le même contact qui disparaît deux fois de
            // suite ne se résoudra jamais : garde contre la boucle infinie.
            if vanished == Some((rank, t_c.to_bits())) {
                // `t_c = fl(origine + t_rel)` est arrondi vers le bas (jusqu'à 1/2 ulp de `t`, ~2 mm à 40 km/s) : la coupe exacte s'arrête
                // juste avant la surface, la particule n'est pas gelée, et le contact, redétecté depuis la coupe, retombe sur les mêmes
                // bits (TOL-54 jamais appliqué ; mesuré : `frozen = 0` à `t_c` pour Ariel, lot 4b). Un seul essai à l'ulp suivant,
                // s'il reste dans la fenêtre : la particule y est gelée et confirmée.
                CONTACT_NUDGES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let t_next = t_c.next_up();
                let in_window = if inclusive {
                    t_next <= horizon_tdb_s
                } else {
                    t_next < horizon_tdb_s
                };
                if in_window {
                    let mut nudged = candidate;
                    nudged.contact.t_tdb_s = t_next;
                    if let Some(contact) = self.resolve_candidate(&nudged)? {
                        return Ok(Advanced::Contact { rank, contact });
                    }
                }
                return Err(invalid(
                    "contact détecté puis infirmé deux fois de suite au même instant",
                ));
            }
            vanished = Some((rank, t_c.to_bits()));
        }
    }

    /// Sans survenue : engage les régions à `target_tdb_s` (fin de fenêtre ou horizon), borné à l'instant examiné
    /// (invariant d'engagement, voir l'en-tête du fichier). Rend vrai si la cible est atteinte ; faux si le balayage
    /// s'est arrêté avant elle : le monde est alors à l'instant examiné et l'appelant rebalaye.
    ///
    /// # Errors
    /// Balayage qui n'a rien examiné au-delà de l'instant du monde (il ne finirait jamais) ; erreur d'une région.
    fn commit_examined(
        &mut self,
        target_tdb_s: f64,
        examined_until_tdb_s: f64,
        backup: &mut Option<Backup>,
    ) -> Result<bool, WorldError> {
        // Un instant examiné NaN n'autorise aucun engagement (comparaison fausse).
        if examined_until_tdb_s >= target_tdb_s {
            // L'horizon d'une avance sans événement tenant dans une fenêtre est le seul engagement sans copie
            // (`World::advance_to`) : l'appelant n'a pas de copie à prendre.
            self.advance_all_to(target_tdb_s)?;
            return Ok(true);
        }
        if examined_until_tdb_s.is_nan() || examined_until_tdb_s <= self.time_tdb_s {
            return Err(invalid(format!(
                "balayage des survenues arrêté à {examined_until_tdb_s} s TDB sans survenue ni progrès (monde à {} s, cible {target_tdb_s} s)",
                self.time_tdb_s
            )));
        }
        // Engagement intermédiaire : seule une restauration le défait.
        self.ensure_backup(backup);
        self.advance_all_to(examined_until_tdb_s)?;
        Ok(false)
    }

    /// Fait résoudre le candidat par sa région (règle 5), amène les autres régions à l'instant retenu et rend le
    /// contact confirmé le plus précoce ; `None` si le contact a disparu à la coupe.
    fn resolve_candidate(&mut self, candidate: &Candidate) -> Result<Option<Contact>, WorldError> {
        let rank = candidate.rank;
        let resolution = self.engines[rank]
            .propagator
            .resolve_contact(candidate.contact.t_tdb_s)?;
        for (other, engine) in self.engines.iter_mut().enumerate() {
            if other != rank && engine.propagator.time_tdb_s() < resolution.t_tdb_s {
                engine.propagator.advance_to(resolution.t_tdb_s)?;
            }
        }
        self.time_tdb_s = resolution.t_tdb_s;
        let mut confirmed = Vec::with_capacity(resolution.contacts.len());
        for contact in &resolution.contacts {
            let ids = self.contact_key_ids(rank, contact)?;
            confirmed.push(Candidate {
                rank,
                contact: *contact,
                ids,
            });
        }
        Ok(confirmed
            .into_iter()
            .min_by(Candidate::order)
            .map(|first| first.contact))
    }

    /// Fin de la fenêtre de balayage de ce tour : instant du monde + `sweep_window_s` (le plus petit des régions) si
    /// elle tombe avant l'horizon, `None` sinon (le balayage va alors jusqu'à l'horizon).
    fn window_end_tdb_s(&self, horizon_tdb_s: f64) -> Option<f64> {
        let window_s = self
            .engines
            .iter()
            .filter_map(|e| e.propagator.sweep_window_s())
            .min_by(f64::total_cmp)?;
        let end = self.time_tdb_s + window_s;
        (end > self.time_tdb_s && end < horizon_tdb_s).then_some(end)
    }

    /// Survenue la plus précoce de toutes les régions, d'instant `< horizon` (`<=` si `inclusive`) ; les régions ne
    /// changent pas d'instant. Un contact passe avant les entrées de Roche du même instant (ADR-0023 point 1) ; sinon
    /// toutes les entrées de l'instant le plus précoce sont rendues, hors celles déjà au journal. Seules comptent les
    /// survenues d'instant `<=` l'instant examiné par toutes les régions (invariant d'engagement).
    fn earliest_occurrence(
        &mut self,
        horizon_tdb_s: f64,
        inclusive: bool,
    ) -> Result<Scan, WorldError> {
        let Some(scan_tdb_s) = self.scan_end_tdb_s(horizon_tdb_s, inclusive) else {
            // Rien à balayer : l'horizon est l'instant du monde.
            return Ok(Scan {
                earliest: None,
                examined_until_tdb_s: horizon_tdb_s,
            });
        };
        self.set_moon_watches();
        let mut scans = Vec::with_capacity(self.engines.len());
        for engine in &mut self.engines {
            scans.push(engine.propagator.scan_occurrences(scan_tdb_s)?);
        }
        let examined_until_tdb_s = scans
            .iter()
            .map(|s| s.examined_until_tdb_s)
            .fold(scan_tdb_s, f64::min);
        let mut best: Option<Candidate> = None;
        let mut tidal: Vec<TidalCandidate> = Vec::new();
        let mut breaks: Vec<HierarchyCandidate> = Vec::new();
        let mut moons: Vec<MoonCandidate> = Vec::new();
        for (rank, scan) in scans.into_iter().enumerate() {
            for occurrence in scan.occurrences {
                let t = occurrence.t_tdb_s();
                let within = t < horizon_tdb_s || (inclusive && t == horizon_tdb_s);
                if !within || t > examined_until_tdb_s {
                    continue;
                }
                match occurrence {
                    Occurrence::Contact(contact) => {
                        let ids = self.contact_key_ids(rank, &contact)?;
                        let candidate = Candidate { rank, contact, ids };
                        if best.as_ref().is_none_or(|b| candidate.order(b).is_lt()) {
                            best = Some(candidate);
                        }
                    }
                    Occurrence::TidalEntry {
                        t_tdb_s,
                        primary,
                        secondary,
                    } => {
                        let entry = self.tidal_candidate(rank, t_tdb_s, primary, secondary)?;
                        if !self.tidal_journaled(&entry)
                            && self.tidal_action(&entry) != TidalAction::Ignore
                        {
                            tidal.push(entry);
                        }
                    }
                    Occurrence::HierarchyBreak {
                        t_tdb_s,
                        system,
                        motif,
                        member_rank,
                        others_unbound_ranks,
                        others_hill_exit_ranks,
                    } => breaks.push(HierarchyCandidate {
                        rank,
                        t_tdb_s,
                        system,
                        motif,
                        moon: self.moon_of_system(system, member_rank),
                        others_unbound_ranks,
                        others_hill_exit_ranks,
                        suspend: None,
                    }),
                    Occurrence::Wake {
                        t_tdb_s,
                        system,
                        keep_awake,
                    } => breaks.push(HierarchyCandidate {
                        rank,
                        t_tdb_s,
                        system,
                        motif: pandora_sim::subsystem::BreakMotif::Intrusion,
                        moon: None,
                        others_unbound_ranks: 0,
                        others_hill_exit_ranks: 0,
                        suspend: Some(SuspendChange::Wake { keep: keep_awake }),
                    }),
                    Occurrence::Refreeze { t_tdb_s, system } => breaks.push(HierarchyCandidate {
                        rank,
                        t_tdb_s,
                        system,
                        motif: pandora_sim::subsystem::BreakMotif::Intrusion,
                        moon: None,
                        others_unbound_ranks: 0,
                        others_hill_exit_ranks: 0,
                        suspend: Some(SuspendChange::Refreeze),
                    }),
                    Occurrence::MoonUnbound {
                        t_tdb_s,
                        planet,
                        moon,
                        motif,
                    } => {
                        let locals = &self.engines[rank].locals;
                        if let (Some(planet), Some(moon)) = (locals.get(planet), locals.get(moon)) {
                            let candidate = MoonCandidate {
                                rank,
                                t_tdb_s,
                                planet: *planet,
                                moon: *moon,
                                motif,
                            };
                            if !self.moon_journaled(&candidate) {
                                moons.push(candidate);
                            }
                        }
                    }
                }
            }
        }
        let tidal = earliest_tidal(tidal);
        let earliest = match (best, tidal.first().map(|e| e.t_tdb_s)) {
            (Some(contact), Some(t)) if contact.contact.t_tdb_s <= t => {
                Some(Earliest::Contact(contact))
            }
            (_, Some(_)) => Some(Earliest::Tidal(tidal)),
            (Some(contact), None) => Some(Earliest::Contact(contact)),
            (None, None) => None,
        };
        // La rupture n'est retenue que si rien ne la précède strictement : contacts et entrées de Roche d'abord à instant
        // égal (ADR-0029 § 4 : la dissolution est une coupe dure, elle vient après ce que l'instant contient déjà).
        breaks.sort_by(|a, b| {
            a.t_tdb_s
                .total_cmp(&b.t_tdb_s)
                .then(a.rank.cmp(&b.rank))
                .then(a.system.cmp(&b.system))
        });
        let earliest = match (earliest, breaks.first().copied()) {
            (None, Some(b)) => Some(Earliest::Hierarchy(b)),
            (Some(Earliest::Contact(c)), Some(b)) if b.t_tdb_s < c.contact.t_tdb_s => {
                Some(Earliest::Hierarchy(b))
            }
            (Some(Earliest::Tidal(t)), Some(b)) if b.t_tdb_s < t[0].t_tdb_s => {
                Some(Earliest::Hierarchy(b))
            }
            (other, _) => other,
        };
        // Lunes du global devenues non liées (D137) : une observation, qui passe après tout ce qui change une trajectoire à
        // instant égal et avant ce qui vient strictement après.
        let moons = earliest_moons(moons);
        let earliest_t = match &earliest {
            Some(Earliest::Contact(c)) => Some(c.contact.t_tdb_s),
            Some(Earliest::Tidal(t)) => t.first().map(|e| e.t_tdb_s),
            Some(Earliest::Hierarchy(b)) => Some(b.t_tdb_s),
            Some(Earliest::Moons(_)) | None => None,
        };
        let earliest = match (moons.first().map(|m| m.t_tdb_s), earliest_t) {
            (Some(_), None) => Some(Earliest::Moons(moons)),
            (Some(t), Some(other)) if t < other => Some(Earliest::Moons(moons)),
            _ => earliest,
        };
        Ok(Scan {
            earliest,
            examined_until_tdb_s,
        })
    }

    /// Instant jusqu'où balayer pour un horizon donné ; `None` : rien à balayer.
    fn scan_end_tdb_s(&self, horizon_tdb_s: f64, inclusive: bool) -> Option<f64> {
        if horizon_tdb_s > self.time_tdb_s {
            return Some(horizon_tdb_s);
        }
        // Monde jamais propagé : l'anneau d'éphéméride est vide, il n'y a rien à balayer en place ; le premier horizon
        // strictement postérieur verra le recouvrement de départ.
        if !inclusive || self.time_tdb_s == self.anchor_tdb_s() {
            return None;
        }
        // Un contact à `h = 0` (départ en recouvrement, recouvrement créé à `t_e`) n'est vu que pour un instant demandé
        // strictement supérieur à celui de la région : à l'horizon égal on regarde un ulp au-delà et on filtre.
        Some(horizon_tdb_s.next_up())
    }

    /// L'entrée de Roche de la région `rank` en `ObjectId` (indices locaux `primary` et `secondary`).
    fn tidal_candidate(
        &self,
        rank: usize,
        t_tdb_s: f64,
        primary: usize,
        secondary: usize,
    ) -> Result<TidalCandidate, WorldError> {
        let locals = &self.engines[rank].locals;
        match (locals.get(primary), locals.get(secondary)) {
            (Some(p), Some(s)) => Ok(TidalCandidate {
                rank,
                t_tdb_s,
                primary: *p,
                secondary: *s,
            }),
            _ => Err(invalid("entrée de Roche : indice local hors de la région")),
        }
    }

    /// `(id massif ou plus petit id massif, autre id)` d'un contact (ADR-0023 point 1).
    fn contact_key_ids(
        &self,
        rank: usize,
        contact: &Contact,
    ) -> Result<(ObjectId, ObjectId), WorldError> {
        let (a, b) = self.contact_objects(rank, contact)?;
        let massive = |id: ObjectId| {
            self.store
                .get(id)
                .and_then(|o| self.categories.get(&o.category))
                .is_some_and(|c| c.dynamics_role() == DynamicsRole::Massive)
        };
        Ok(if massive(a) && massive(b) && b < a {
            (b, a)
        } else {
            (a, b)
        })
    }

    /// Amène toutes les régions à `t_tdb_s`, sans survenue, ou aucune. Les régions créées avancent d'abord, copiées une
    /// à une ; la région de rang 0 (le système solaire) avance en dernier : rien ne peut échouer après elle, elle n'est
    /// donc jamais copiée. À une seule région : aucune copie. L'ordre ne change aucun bit (aucune force entre régions).
    fn advance_all_to(&mut self, t_tdb_s: f64) -> Result<(), WorldError> {
        if t_tdb_s == self.time_tdb_s {
            return Ok(());
        }
        let mut undo = Vec::new();
        for rank in (0..self.engines.len()).rev() {
            let previous = (rank > 0).then(|| self.engines[rank].propagator.snapshot());
            if let Err(e) = self.engines[rank].propagator.advance_to(t_tdb_s) {
                for (done, snapshot) in undo {
                    let engine: &mut Engine = &mut self.engines[done];
                    engine.propagator.restore(Box::as_ref(&snapshot))?;
                    // Rayon et masse d'impact des masses-tests : au magasin, pas dans le snapshot.
                    self.sync_contact_props(done)?;
                }
                return Err(e);
            }
            if let Some(previous) = previous {
                undo.push((rank, previous));
            }
        }
        self.time_tdb_s = t_tdb_s;
        Ok(())
    }
}
