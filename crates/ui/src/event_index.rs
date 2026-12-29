//! Index partagé du journal des événements (revue U3, M1) : `EventLog::get` et `contains` sont linéaires ; les rapports,
//! les notices, le journal et la surveillance des impacts les appelaient à chaque image, une fois par rapport. L'index
//! est reconstruit une seule fois par changement du journal (longueur et condensé des `(id, seq)`), puis lu en
//! O(log n) par chaque panneau.
//!
//! `EventLog` n'expose ni révision ni identité d'`Arc` : le condensé O(n) de [`log_digest`] détecte tout remplacement,
//! y compris au milieu du journal à longueur et extrémités égales.

use std::collections::BTreeMap;

use pandora_events::{EventEnvelope, EventLog, EventOrigin};
use pandora_model::EventId;
use serde_json::Value;

use crate::names::is_catalog_body;
use crate::panels::event_form::kinds;

/// Type d'événement des avertissements de marée (`content::events::tidal_warning::KIND`).
pub const KIND_TIDAL_WARNING: &str = "tidal-warning";

/// Type de l'événement de simulation d'un impact (`content::events::impact::KIND`).
pub const KIND_IMPACT: &str = "impact";
/// Type de l'événement de simulation d'une dissolution de sous-système (natif de `world`, lot 1d d'E1.2).
pub const KIND_DISSOLVE: &str = "dissolve-subsystem";
/// Motifs d'une lune que sa planète ne retient plus (`sim::subsystem::BreakMotif::label`) : `unbound` ou `hill-exit`
/// (`lunes-et-aplatissement.md` § 6, « Lune non liée ») ; les seuls qui donnent une notification.
pub const MOTIF_UNBOUND: &str = "unbound";
pub const MOTIF_HILL_EXIT: &str = "hill-exit";
/// Champ d'une dissolution qui n'est qu'une notification (lot 3h : lune du global, ou autre lune libérée au même instant).
pub const FIELD_NOTICE: &str = "notice";
/// Type affiché dans le journal pour une telle notification (`ui-event-kind-moon-unbound`).
pub const KIND_MOON_UNBOUND_NOTICE: &str = "moon-unbound";

/// Vrai pour une dissolution qui ne replie rien et signale seulement une lune libérée (lot 3h).
pub fn is_moon_notice(envelope: &EventEnvelope) -> bool {
    envelope.kind.0 == KIND_DISSOLVE
        && envelope.payload.get(FIELD_NOTICE).and_then(Value::as_bool) == Some(true)
}

/// Paire (primaire, secondaire) d'un avertissement de marée.
pub type Pair = (u64, u64);

/// Ce qui arrive à une lune et que l'interface annonce (EF-45).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MoonEventKind {
    /// Lune non liée à sa planète (motif `unbound` ou `hill-exit`).
    Unbound,
    /// Lune percutée, ou qui s'écrase sur un corps (événement d'impact, côté cible ou côté projectile).
    Collision,
}

/// Un événement de simulation qui touche une lune.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoonEvent {
    pub epoch_tdb_s: f64,
    pub id: EventId,
    /// Planète du système dissous (`Unbound` seulement).
    pub planet: Option<u64>,
}

/// Paire d'un événement de marée ; `None` pour tout autre type ou une charge utile incomplète.
pub fn tidal_pair(envelope: &EventEnvelope) -> Option<Pair> {
    if envelope.kind.0 != KIND_TIDAL_WARNING {
        return None;
    }
    let field = |name: &str| envelope.payload.get(name).and_then(Value::as_u64);
    Some((field("primary")?, field("secondary")?))
}

/// (astre touché, projectile du catalogue) d'un impact ; `None` pour tout autre événement.
fn catalog_impact(envelope: &EventEnvelope) -> Option<u64> {
    if envelope.kind.0 != KIND_IMPACT {
        return None;
    }
    let field = |name: &str| envelope.payload.get(name).and_then(Value::as_u64);
    field("projectile")
        .is_some_and(is_catalog_body)
        .then(|| field("target"))?
}

/// Ce que les panneaux lisent d'un événement.
#[derive(Debug, Clone, PartialEq)]
pub struct EventFacts {
    pub epoch_tdb_s: f64,
    pub kind: String,
    pub origin: EventOrigin,
    /// Paire de marée, pour un avertissement de marée.
    pub pair: Option<Pair>,
    /// Astre nommé par la charge utile (`object`).
    pub object: Option<u64>,
    /// Impact d'un corps du catalogue : ni fenêtre ouverte seule, ni notice à lui.
    pub catalog_projectile: bool,
    /// Date d'impact d'un `spawn-body` visé (`trajectory.impact_epoch_tdb_s`), si la charge utile la porte.
    pub impact_epoch_tdb_s: Option<f64>,
}

/// Ce qu'un événement de simulation fait aux lunes : `(type, identifiant de la lune, planète)`. Une dissolution de
/// motif `unbound` ou `hill-exit` nomme sa lune (`member`) ; un impact touche la cible et le projectile (la classification « lune »
/// se fait à l'affichage, sur la table d'objets). Les autres motifs et les événements de l'utilisateur : rien.
fn moon_touches(envelope: &EventEnvelope) -> Vec<(MoonEventKind, u64, Option<u64>)> {
    if envelope.origin != EventOrigin::Simulation {
        return Vec::new();
    }
    let field = |name: &str| envelope.payload.get(name).and_then(Value::as_u64);
    match envelope.kind.0.as_str() {
        KIND_DISSOLVE
            if matches!(
                envelope.payload.get("motif").and_then(Value::as_str),
                Some(MOTIF_UNBOUND | MOTIF_HILL_EXIT)
            ) =>
        {
            field("member")
                .map(|moon| (MoonEventKind::Unbound, moon, field("system")))
                .into_iter()
                .collect()
        }
        KIND_IMPACT => ["target", "projectile"]
            .iter()
            .filter_map(|name| field(name))
            .map(|moon| (MoonEventKind::Collision, moon, None))
            .collect(),
        _ => Vec::new(),
    }
}

/// Clé de validité de l'index : longueur et condensé des `(id, seq)` de tout le journal.
#[derive(Debug, Clone, PartialEq, Eq)]
struct IndexKey {
    len: usize,
    digest: u64,
}

/// Index du journal, reconstruit seulement quand `IndexKey` change.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EventIndex {
    key: Option<IndexKey>,
    facts: BTreeMap<EventId, EventFacts>,
    /// Rang (base 1) de chaque événement dans le journal : le numéro que montrent le journal, le bandeau et le rapport.
    ranks: BTreeMap<EventId, usize>,
    /// Époques des entrées de marée de chaque paire, dans l'ordre du journal (donc croissantes).
    tidal: BTreeMap<Pair, Vec<f64>>,
    /// Événements par type et par astre nommé, dans l'ordre du journal : les répétitions d'un rapport de système.
    by_object: BTreeMap<(String, u64), Vec<(f64, EventId)>>,
    /// Corps créés par l'utilisateur, par nom : (époque, événement).
    spawns: BTreeMap<String, Vec<(f64, EventId)>>,
    /// Impacts de corps du catalogue par astre touché : (époque, événement), dans l'ordre du journal.
    absorbed: BTreeMap<u64, Vec<(f64, EventId)>>,
    /// Événements de simulation par type et par lune (EF-45), dans l'ordre du journal.
    moons: BTreeMap<(MoonEventKind, u64), Vec<MoonEvent>>,
    /// Le journal cite-t-il un visiteur réel (objet, cible ou projectile) ?
    names_visitor: bool,
    builds: u32,
}

fn key_of(log: &EventLog) -> IndexKey {
    IndexKey {
        len: log.len(),
        digest: log_digest(log),
    }
}

/// Multiplicateur de mélange (constante de SplitMix64) ; le condensé n'est pas cryptographique : il détecte un
/// changement de contenu, pas une attaque.
const MIX: u64 = 0x9E37_79B9_7F4A_7C15;

/// Condensé O(n) des `(id, seq)` du journal, dans l'ordre. `EventLog` n'expose ni révision ni identité d'`Arc` : un
/// rejeu qui retire puis redétecte des événements (nouveaux `EventId`) en une publication garde longueur et extrémités,
/// mais change ce condensé (revue U3, seconde relecture, constat 2).
pub fn log_digest(log: &EventLog) -> u64 {
    log.iter().fold(0_u64, |acc, e| {
        let step = (acc ^ e.id.0).wrapping_mul(MIX);
        (step.rotate_left(29) ^ e.seq).wrapping_mul(MIX)
    })
}

impl EventIndex {
    /// Index à jour pour `log` : gardé s'il est valide, reconstruit sinon. Valeur remplacée, jamais mutée.
    pub fn refreshed(self, log: &EventLog) -> Self {
        let key = key_of(log);
        if self.key.as_ref() == Some(&key) {
            return self;
        }
        let mut facts = BTreeMap::new();
        let mut ranks = BTreeMap::new();
        let mut tidal: BTreeMap<Pair, Vec<f64>> = BTreeMap::new();
        let mut spawns: BTreeMap<String, Vec<(f64, EventId)>> = BTreeMap::new();
        let mut moons: BTreeMap<(MoonEventKind, u64), Vec<MoonEvent>> = BTreeMap::new();
        let mut absorbed: BTreeMap<u64, Vec<(f64, EventId)>> = BTreeMap::new();
        let mut by_object: BTreeMap<(String, u64), Vec<(f64, EventId)>> = BTreeMap::new();
        let mut names_visitor = false;
        for (index, envelope) in log.iter().enumerate() {
            names_visitor |= ["object", "target", "projectile"].iter().any(|key| {
                let id = envelope.payload.get(key).and_then(Value::as_u64);
                id.is_some_and(crate::visitor::is_real_id)
            });
            ranks.insert(envelope.id, index + 1);
            let pair = tidal_pair(envelope);
            if let Some(pair) = pair {
                tidal.entry(pair).or_default().push(envelope.epoch_tdb_s);
            }
            if envelope.kind.0 == kinds::SPAWN_BODY
                && envelope.origin == EventOrigin::User
                && let Some(name) = envelope.payload.get("name").and_then(Value::as_str)
            {
                spawns
                    .entry(name.to_owned())
                    .or_default()
                    .push((envelope.epoch_tdb_s, envelope.id));
            }
            for (kind, moon, planet) in moon_touches(envelope) {
                moons.entry((kind, moon)).or_default().push(MoonEvent {
                    epoch_tdb_s: envelope.epoch_tdb_s,
                    id: envelope.id,
                    planet,
                });
            }
            if let Some(target) = catalog_impact(envelope) {
                absorbed
                    .entry(target)
                    .or_default()
                    .push((envelope.epoch_tdb_s, envelope.id));
            }
            let object = envelope.payload.get("object").and_then(Value::as_u64);
            if let Some(object) = object {
                by_object
                    .entry((envelope.kind.0.clone(), object))
                    .or_default()
                    .push((envelope.epoch_tdb_s, envelope.id));
            }
            facts.insert(
                envelope.id,
                EventFacts {
                    epoch_tdb_s: envelope.epoch_tdb_s,
                    kind: envelope.kind.0.clone(),
                    origin: envelope.origin,
                    pair,
                    object,
                    catalog_projectile: catalog_impact(envelope).is_some(),
                    impact_epoch_tdb_s: envelope
                        .payload
                        .pointer("/trajectory/impact_epoch_tdb_s")
                        .and_then(Value::as_f64),
                },
            );
        }
        Self {
            key: Some(key),
            facts,
            ranks,
            tidal,
            by_object,
            spawns,
            absorbed,
            moons,
            names_visitor,
            builds: self.builds + 1,
        }
    }

    /// Vrai si le journal cite un visiteur réel : un visiteur supprimé ou absorbé y figure.
    pub(crate) fn names_real_visitor(&self) -> bool {
        self.names_visitor
    }

    /// Index d'un journal, construit d'un coup (tests et appels isolés).
    pub fn of(log: &EventLog) -> Self {
        Self::default().refreshed(log)
    }

    /// Les événements du journal et ce que les panneaux en lisent.
    pub fn iter(&self) -> impl Iterator<Item = (EventId, &EventFacts)> {
        self.facts.iter().map(|(id, facts)| (*id, facts))
    }

    pub fn get(&self, id: EventId) -> Option<&EventFacts> {
        self.facts.get(&id)
    }

    /// Numéro d'affichage (rang base 1 au journal) de l'événement `id` ; `None` s'il n'est pas au journal.
    pub fn rank_of(&self, id: EventId) -> Option<usize> {
        self.ranks.get(&id).copied()
    }

    pub fn contains(&self, id: EventId) -> bool {
        self.facts.contains_key(&id)
    }

    /// Paire de marée de l'événement `id`, s'il est au journal et de ce type.
    pub fn pair_of(&self, id: EventId) -> Option<Pair> {
        self.facts.get(&id)?.pair
    }

    /// Entrées de marée de `pair` d'époque `<= t_tdb_s` : leur nombre et l'époque de la dernière (D75).
    pub fn tidal_until(&self, pair: Pair, t_tdb_s: f64) -> Option<(usize, f64)> {
        let epochs = self.tidal.get(&pair)?;
        let count = epochs.partition_point(|e| *e <= t_tdb_s);
        let last = count.checked_sub(1).map(|i| epochs[i])?;
        Some((count, last))
    }

    /// Événements de même type et de même astre que `id` (lui compris), dans l'ordre du journal ; vide s'il n'en nomme
    /// pas.
    pub fn same_object(&self, id: EventId) -> &[(f64, EventId)] {
        self.facts
            .get(&id)
            .and_then(|f| self.by_object.get(&(f.kind.clone(), f.object?)))
            .map_or(&[], Vec::as_slice)
    }

    /// Corps créés par l'utilisateur sous ce nom : (époque, événement), dans l'ordre du journal.
    pub fn user_spawns(&self, name: &str) -> &[(f64, EventId)] {
        self.spawns.get(name).map_or(&[], Vec::as_slice)
    }

    /// Lunes qui ont au moins un événement de ce type au journal (éventuellement futur), par identifiant croissant.
    pub fn moons_with(&self, kind: MoonEventKind) -> impl Iterator<Item = u64> + '_ {
        self.moons
            .range((kind, 0)..=(kind, u64::MAX))
            .map(|((_, moon), _)| *moon)
    }

    /// Événements de ce type pour cette lune, dans l'ordre du journal (donc d'époque croissante).
    pub fn moon_events(&self, kind: MoonEventKind, moon: u64) -> &[MoonEvent] {
        self.moons.get(&(kind, moon)).map_or(&[], Vec::as_slice)
    }

    /// Astres qui ont absorbé au moins un corps du catalogue (éventuellement plus tard), par identifiant croissant.
    pub fn absorbing_bodies(&self) -> impl Iterator<Item = u64> + '_ {
        self.absorbed.keys().copied()
    }

    /// Corps du catalogue absorbés par `target` jusqu'à `t_tdb_s` : leur nombre, l'époque et l'événement du dernier.
    pub fn absorbed_until(&self, target: u64, t_tdb_s: f64) -> Option<(usize, f64, EventId)> {
        let impacts = self.absorbed.get(&target)?;
        let count = impacts.partition_point(|(epoch, _)| *epoch <= t_tdb_s);
        let (epoch, id) = impacts[count.checked_sub(1)?];
        Some((count, epoch, id))
    }

    /// Nombre de reconstructions depuis la création (test M1).
    pub fn builds(&self) -> u32 {
        self.builds
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pandora_events::EventKind;
    use serde_json::json;

    fn envelope(id: u64, epoch: f64, kind: &str, payload: Value) -> EventEnvelope {
        EventEnvelope {
            id: EventId(id),
            seq: id,
            epoch_tdb_s: epoch,
            kind: EventKind(kind.to_owned()),
            schema_version: 1,
            origin: EventOrigin::User,
            payload,
        }
    }

    fn log(envelopes: Vec<EventEnvelope>) -> EventLog {
        EventLog::from_envelopes(envelopes).expect("journal")
    }

    #[test]
    fn rank_is_the_one_based_journal_position() {
        let a = log(vec![
            envelope(0, 1.0, "modify-body", Value::Null),
            envelope(5, 2.0, "modify-body", Value::Null),
        ]);
        let index = EventIndex::of(&a);
        assert_eq!(index.rank_of(EventId(0)), Some(1));
        assert_eq!(index.rank_of(EventId(5)), Some(2));
        assert_eq!(index.rank_of(EventId(9)), None);
    }

    #[test]
    fn the_index_is_rebuilt_only_when_the_log_changes() {
        let a = log(vec![envelope(1, 1.0, "modify-body", Value::Null)]);
        let index = EventIndex::of(&a);
        assert_eq!(index.builds(), 1);
        let index = index.refreshed(&a).refreshed(&a.clone());
        assert_eq!(index.builds(), 1, "même journal : aucune reconstruction");
        let b = a
            .with(envelope(2, 2.0, "modify-body", Value::Null))
            .expect("ajout");
        let index = index.refreshed(&b);
        assert_eq!(index.builds(), 2);
        assert!(index.contains(EventId(2)) && !index.contains(EventId(3)));
        let index = index.refreshed(&b.without(EventId(1)));
        assert_eq!(index.builds(), 3);
        assert!(!index.contains(EventId(1)));
    }

    #[test]
    fn tidal_entries_are_counted_up_to_a_date() {
        let pair = json!({"primary": 5, "secondary": 6});
        let l = log(vec![
            envelope(1, 10.0, KIND_TIDAL_WARNING, pair.clone()),
            envelope(2, 20.0, KIND_TIDAL_WARNING, pair.clone()),
            envelope(3, 30.0, KIND_TIDAL_WARNING, pair),
        ]);
        let index = EventIndex::of(&l);
        assert_eq!(index.pair_of(EventId(2)), Some((5, 6)));
        assert_eq!(index.tidal_until((5, 6), 25.0), Some((2, 20.0)));
        assert_eq!(index.tidal_until((5, 6), 30.0), Some((3, 30.0)));
        assert_eq!(index.tidal_until((5, 6), 5.0), None);
        assert_eq!(index.tidal_until((1, 2), 99.0), None);
    }

    #[test]
    fn user_spawns_are_found_by_name() {
        let l = log(vec![
            envelope(1, 10.0, kinds::SPAWN_BODY, json!({"name": "Rock"})),
            envelope(2, 12.0, kinds::SPAWN_BODY, json!({"name": "Rock"})),
            envelope(3, 11.0, kinds::SPAWN_BODY, json!({"name": "Other"})),
        ]);
        let index = EventIndex::of(&l);
        assert_eq!(
            index.user_spawns("Rock"),
            &[(10.0, EventId(1)), (12.0, EventId(2))]
        );
        assert!(index.user_spawns("none").is_empty());
    }
}
