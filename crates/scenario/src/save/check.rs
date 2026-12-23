//! Contrôles de cohérence d'un en-tête de partie (ADR-0027 point 7), communs à la lecture et à l'écriture : un fichier
//! écrit est toujours relisible. Ce que le conteneur ne sait pas (plage de dates du monde, types d'événements et
//! charges utiles, clés `MessageKey` connues, provenance contre la table des sources, existence des catégories) est
//! contrôlé par `world` (`from_game`, clés `world-save-*`).
//!
//! Les nombres sont finis par construction à la lecture (le JSON n'a ni NaN ni infini, et `serde_json` refuse `1e400`) ;
//! à l'écriture, [`check_finite`] les refuse avant que `serde_json` n'écrive `null` à leur place.

use std::collections::{BTreeMap, BTreeSet};

use pandora_events::{EventEnvelope, EventKey, EventOrigin};
use pandora_model::{DerivedInput, EventId, Object, Original, Provenance, Quantity};

use super::header::{SaveEventKey, SaveHeader};
use super::{
    MAX_SAVE_EVENTS, MAX_SAVE_OBJECTS, SAVE_FORMAT_ID, SAVE_VERSION, SAVE_VERSION_E11, SaveError,
};
use crate::format::{
    MAX_DIGESTS, MAX_EVENTS, MAX_REGIONS, MAX_TEXT_CHARS, MAX_USER_IDENTIFIER,
    QUATERNION_NORM_TOLERANCE, ViewState,
};

/// Base des `seq` des événements de simulation (ADR-0023 point 4, `world::SIMULATION_SEQ_BASE` = 2^63) : `scenario`
/// ne dépend pas de `world`.
const SIMULATION_SEQ_BASE: u64 = 1 << 63;
/// Longueur maximale du nom d'un codec de section.
const MAX_CODEC_CHARS: usize = 64;
/// Borne exclusive de `next_simulation_seq` : 2^62, comme `MAX_USER_IDENTIFIER`, pour que `SIMULATION_SEQ_BASE + n`
/// (2^63 + n) ne sature jamais.
const MAX_SIMULATION_COUNTER: u64 = 1 << 62;

fn invalid(message: impl Into<String>) -> SaveError {
    SaveError::Invalid(message.into())
}

fn finite(field: &str, value: f64) -> Result<(), SaveError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(invalid(format!("{field} : valeur non finie")))
    }
}

fn finite_all(field: &str, values: &[f64]) -> Result<(), SaveError> {
    values.iter().try_for_each(|v| finite(field, *v))
}

fn quantity_finite(q: &Quantity) -> Result<(), SaveError> {
    finite("store.properties.value_si", q.value_si)?;
    provenance_finite(&q.provenance)
}

fn provenance_finite(p: &Provenance) -> Result<(), SaveError> {
    match p {
        Provenance::Derived { inputs, .. } => {
            for input in inputs {
                match input {
                    DerivedInput::SourceState { epoch_tdb_s, .. } => {
                        finite("store.provenance.epoch_tdb_s", *epoch_tdb_s)?;
                    }
                    DerivedInput::SourceValue { value_si, .. } => {
                        finite("store.provenance.source_value", *value_si)?;
                    }
                    _ => {}
                }
            }
            Ok(())
        }
        Provenance::Modified { original, rule, .. } => {
            match original.as_ref() {
                Original::Quantity(q) => quantity_finite(q)?,
                Original::State {
                    state,
                    epoch_tdb_s,
                    provenance,
                } => {
                    finite("store.provenance.epoch_tdb_s", *epoch_tdb_s)?;
                    finite_all("store.provenance.position_m", &state.position_m)?;
                    finite_all("store.provenance.velocity_m_per_s", &state.velocity_m_per_s)?;
                    provenance_finite(provenance)?;
                }
            }
            rule.as_deref().map_or(Ok(()), provenance_finite)
        }
        _ => Ok(()),
    }
}

fn object_finite(o: &Object) -> Result<(), SaveError> {
    provenance_finite(&o.provenance)?;
    provenance_finite(&o.state_provenance)?;
    o.properties.values().try_for_each(quantity_finite)
}

fn view_finite(v: &ViewState) -> Result<(), SaveError> {
    finite_all("view.camera.offset_m", &v.camera.offset_m.to_array())?;
    finite_all("view.orientation_xyzw", &v.orientation_xyzw)?;
    let norm = v.orientation_xyzw.iter().map(|c| c * c).sum::<f64>().sqrt();
    if (norm - 1.0).abs() > QUATERNION_NORM_TOLERANCE {
        return Err(invalid(format!(
            "view.orientation_xyzw : norme {norm} au lieu de 1"
        )));
    }
    Ok(())
}

/// Tous les `f64` de l'en-tête sont finis.
pub(super) fn check_finite(h: &SaveHeader) -> Result<(), SaveError> {
    finite("present_tdb_s", h.present_tdb_s)?;
    finite("origin.t0_tdb_s", h.origin.t0_tdb_s)?;
    finite("grid_epoch_tdb_s", h.grid_epoch_tdb_s)?;
    finite("settings.warp_s_per_s", h.settings.warp_s_per_s)?;
    if let Some(view) = &h.view {
        view_finite(view)?;
    }
    if let Some(key) = &h.applied {
        finite("applied.epoch_tdb_s", key.epoch_tdb_s)?;
    }
    for r in h.regions.iter().chain(&h.origin.regions) {
        finite_all("regions.origin.offset_m", &r.origin.offset_m.to_array())?;
    }
    for e in &h.events {
        finite("events.epoch_tdb_s", e.epoch_tdb_s)?;
    }
    h.store.iter().try_for_each(object_finite)
}

fn too_long(text: &str, max: usize) -> bool {
    // `nth` s'arrête au caractère max + 1 : le coût ne dépend pas de la longueur d'un texte hostile.
    text.chars().nth(max).is_some()
}

/// Bornes de taille des listes, contrôlées AVANT tout parcours qui en dépende (revue U4, point 3) : les événements de
/// l'utilisateur comme ceux d'un scénario (`MAX_EVENTS`, ADR-0014, cohérent avec l'export), le journal complet et les
/// statuts (`MAX_SAVE_EVENTS`, dérivée de la limite d'en-tête : les événements de simulation traités, nombreux dans une
/// partie riche en impacts, ne comptent pas dans `MAX_EVENTS`), le magasin et les créations (`MAX_SAVE_OBJECTS`).
fn check_list_bounds(h: &SaveHeader) -> Result<(), SaveError> {
    let user = h
        .events
        .iter()
        .filter(|e| e.origin == EventOrigin::User)
        .count();
    for (what, n, max) in [
        ("events (utilisateur)", user, MAX_EVENTS),
        ("events", h.events.len(), MAX_SAVE_EVENTS),
        ("statuses", h.statuses.len(), MAX_SAVE_EVENTS),
        ("store", h.store.len(), MAX_SAVE_OBJECTS),
        ("creations", h.creations.len(), MAX_SAVE_OBJECTS),
    ] {
        if n > max {
            return Err(invalid(format!("{what} : au plus {max}, {n} présents")));
        }
    }
    Ok(())
}

fn check_texts_and_counts(h: &SaveHeader) -> Result<(), SaveError> {
    if h.data_digests.len() > MAX_DIGESTS {
        return Err(invalid(format!("data_digests : au plus {MAX_DIGESTS}")));
    }
    for (what, n) in [
        ("regions", h.regions.len()),
        ("origin.regions", h.origin.regions.len()),
    ] {
        if n > MAX_REGIONS {
            return Err(invalid(format!("{what} : au plus {MAX_REGIONS}")));
        }
    }
    let texts = [&h.app_version, &h.build_id]
        .into_iter()
        .chain(h.data_digests.iter().map(|d| &d.path))
        .chain(h.regions.iter().map(|r| &r.name))
        .chain(h.origin.regions.iter().map(|r| &r.name));
    if texts.into_iter().any(|t| too_long(t, MAX_TEXT_CHARS)) {
        return Err(invalid(format!(
            "texte de plus de {MAX_TEXT_CHARS} caractères"
        )));
    }
    Ok(())
}

/// Version d'un fichier : 0 et les versions futures sont refusées ; une version plus ancienne passerait par les
/// migrations successives, et une migration qui ne peut pas produire un état exact refuse avec `StateObsolete`.
/// L'étape « E1.1 vers E1.2 » (version 1) refuse toujours, avec `PreMoons` (D108) : la disposition d'état d'E1.1 ne porte ni
/// lunes, ni sous-systèmes, ni champ zonal, et aucune migration exacte n'existe. Elle est jouée avant la lecture de l'en-tête
/// JSON, dont les champs ont pu changer.
pub(super) fn check_version(version: u32) -> Result<(), SaveError> {
    match version {
        0 => Err(SaveError::VersionUnsupported(0)),
        v if v > SAVE_VERSION => Err(SaveError::VersionUnsupported(v)),
        SAVE_VERSION_E11 => Err(SaveError::PreMoons(SAVE_VERSION_E11)),
        v if v < SAVE_VERSION => Err(SaveError::StateObsolete(v)),
        _ => Ok(()),
    }
}

fn strictly_increasing<T, K: PartialOrd>(items: &[T], key: impl Fn(&T) -> K) -> bool {
    items.windows(2).all(|w| key(&w[0]) < key(&w[1]))
}

fn check_regions_and_objects(h: &SaveHeader) -> Result<(), SaveError> {
    if !strictly_increasing(&h.regions, |r| r.id) {
        return Err(invalid(
            "regions : identifiants strictement croissants attendus",
        ));
    }
    if h.locals.len() != h.regions.len() || h.sections.len() != h.regions.len() {
        return Err(invalid(
            "regions, locals et sections : une entrée par région exigée",
        ));
    }
    if h.sections
        .iter()
        .zip(&h.regions)
        .any(|(s, r)| s.region != r.id)
    {
        return Err(invalid("sections : l'ordre des régions n'est pas respecté"));
    }
    if !strictly_increasing(&h.store, |o| o.id) {
        return Err(invalid(
            "store : identifiants strictement croissants attendus",
        ));
    }
    let mut placed = BTreeSet::new();
    for (region, locals) in h.regions.iter().zip(&h.locals) {
        for id in locals {
            let object = h
                .store
                .binary_search_by_key(id, |o| o.id)
                .ok()
                .map(|i| &h.store[i])
                .ok_or_else(|| {
                    invalid(format!("locals : l'objet {} n'est pas au magasin", id.0))
                })?;
            if object.region != region.id {
                return Err(invalid(format!(
                    "locals : l'objet {} est dans la région {}, il se déclare dans la {}",
                    id.0, region.id.0, object.region.0
                )));
            }
            if !placed.insert(*id) {
                return Err(invalid(format!(
                    "locals : l'objet {} figure plus d'une fois",
                    id.0
                )));
            }
        }
        if let Some(primary) = region.primary
            && h.store.binary_search_by_key(&primary, |o| o.id).is_err()
        {
            return Err(invalid(format!(
                "regions : le primaire {} n'est pas au magasin",
                primary.0
            )));
        }
    }
    if placed.len() != h.store.len() {
        return Err(invalid(
            "store : chaque objet doit figurer dans exactement un locals",
        ));
    }
    Ok(())
}

fn key_of(e: &EventEnvelope) -> EventKey {
    EventKey::from(e)
}

fn applied_key(h: &SaveHeader) -> Option<EventKey> {
    h.applied
        .map(|SaveEventKey { epoch_tdb_s, seq }| EventKey::new(epoch_tdb_s, seq))
}

/// Les événements par identifiant, avec leur clé d'ordre : l'index des contrôles de statuts et de créations (un
/// parcours du journal par élément serait quadratique).
type EventIndex = BTreeMap<EventId, EventKey>;

/// Les compteurs du monde sont sous leur borne (un compteur à `u64::MAX` ferait saturer, donc répéter, les identifiants).
/// Refus, jamais écrêtage. `next_seq` et `next_runtime_object_id` valent au plus `MAX_USER_IDENTIFIER`
/// (borne INCLUSIVE : un identifiant importé à `MAX_USER_IDENTIFIER - 1`, légal, porte le compteur à 2^62 ; `World::submit`
/// refuse ensuite toute attribution) ; `next_event_id` va jusqu'à 2^63 inclus (marge des identifiants d'événements de
/// simulation, voir ci-dessous) ; `next_simulation_seq` reste sous 2^62 (borne exclusive).
fn check_counters(h: &SaveHeader) -> Result<(), SaveError> {
    for (name, value, last) in [
        // Les événements de simulation tirent leur identifiant du même compteur que ceux de l'utilisateur, sans jamais être
        // refusés (la physique ne dépend pas du compteur) : après un import à 2^62 - 1, un impact porte le compteur à 2^62 + 1.
        // Le compteur monte donc jusqu'à `SIMULATION_SEQ_BASE` (2^63, 2^62 identifiants de simulation de marge, inatteignable) ;
        // `World::submit` refuse l'utilisateur dès 2^62.
        ("next_event_id", h.next_event_id, SIMULATION_SEQ_BASE),
        ("next_seq", h.next_seq, MAX_USER_IDENTIFIER),
        (
            "next_runtime_object_id",
            h.next_runtime_object_id,
            MAX_USER_IDENTIFIER,
        ),
        (
            "next_simulation_seq",
            h.next_simulation_seq,
            MAX_SIMULATION_COUNTER - 1,
        ),
    ] {
        if value > last {
            return Err(invalid(format!("{name} {value} : au plus {last}")));
        }
    }
    Ok(())
}

fn check_events(h: &SaveHeader) -> Result<EventIndex, SaveError> {
    check_counters(h)?;
    let applied = applied_key(h);
    if !strictly_increasing(&h.events, key_of) {
        return Err(invalid("events : clés strictement croissantes attendues"));
    }
    let mut index = EventIndex::new();
    for e in &h.events {
        if index.insert(e.id, key_of(e)).is_some() {
            return Err(invalid(format!(
                "events : identifiant {} en double",
                e.id.0
            )));
        }
        if e.id.0 >= h.next_event_id {
            return Err(invalid(format!(
                "next_event_id {} : doit dépasser l'événement {}",
                h.next_event_id, e.id.0
            )));
        }
        match e.origin {
            EventOrigin::User => {
                if e.seq >= SIMULATION_SEQ_BASE || e.seq >= h.next_seq {
                    return Err(invalid(format!(
                        "next_seq {} : doit dépasser le seq {} d'un événement de l'utilisateur",
                        h.next_seq, e.seq
                    )));
                }
            }
            EventOrigin::Simulation => {
                if e.seq < SIMULATION_SEQ_BASE
                    || e.seq - SIMULATION_SEQ_BASE >= h.next_simulation_seq
                {
                    return Err(invalid(format!(
                        "next_simulation_seq {} : doit dépasser le seq {} d'un événement de simulation",
                        h.next_simulation_seq, e.seq
                    )));
                }
                if applied.is_none_or(|a| key_of(e) > a) {
                    return Err(invalid(format!(
                        "events : l'événement de simulation {} suit le curseur applied",
                        e.id.0
                    )));
                }
            }
        }
    }
    Ok(index)
}

fn check_treated_references(h: &SaveHeader, events: &EventIndex) -> Result<(), SaveError> {
    let applied = applied_key(h);
    let treated = |event: EventId| {
        events
            .get(&event)
            .is_some_and(|key| applied.is_some_and(|a| *key <= a))
    };
    if !strictly_increasing(&h.statuses, |s| s.event) {
        return Err(invalid(
            "statuses : identifiants strictement croissants attendus",
        ));
    }
    for s in &h.statuses {
        if !treated(s.event) {
            return Err(invalid(format!(
                "statuses : l'événement {} n'est pas un événement traité du journal",
                s.event.0
            )));
        }
        if let super::header::SaveStatus::Skipped { key, .. } = &s.status
            && (key.is_empty() || too_long(key, MAX_TEXT_CHARS))
        {
            return Err(invalid("statuses : clé de motif vide ou trop longue"));
        }
    }
    if !strictly_increasing(&h.creations, |c| c.object) {
        return Err(invalid(
            "creations : objets strictement croissants attendus",
        ));
    }
    for c in &h.creations {
        if h.store.binary_search_by_key(&c.object, |o| o.id).is_err() || !treated(c.event) {
            return Err(invalid(format!(
                "creations : l'objet {} ou l'événement {} est inconnu ou n'est pas traité",
                c.object.0, c.event.0
            )));
        }
    }
    if let Some(max) = h.store.last()
        && max.id.0 >= h.next_runtime_object_id
    {
        return Err(invalid(format!(
            "next_runtime_object_id {} : doit dépasser l'objet {}",
            h.next_runtime_object_id, max.id.0
        )));
    }
    Ok(())
}

fn check_sections(h: &SaveHeader) -> Result<(), SaveError> {
    for s in &h.sections {
        let name_ok = !s.codec.is_empty()
            && !too_long(&s.codec, MAX_CODEC_CHARS)
            && s.codec
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if !name_ok || s.codec_version == 0 {
            return Err(SaveError::Section { what: "codec" });
        }
    }
    Ok(())
}

/// Tous les contrôles d'un en-tête décodé (ADR-0027 point 7, ceux qui ne dépendent que du fichier).
pub(super) fn check_header(h: &SaveHeader) -> Result<(), SaveError> {
    check_version(h.version)?;
    if h.format != SAVE_FORMAT_ID {
        return Err(invalid(format!(
            "format {:?} au lieu de {SAVE_FORMAT_ID:?}",
            h.format
        )));
    }
    check_list_bounds(h)?;
    check_finite(h)?;
    check_texts_and_counts(h)?;
    if h.settings.warp_s_per_s <= 0.0 {
        return Err(invalid(format!(
            "settings.warp_s_per_s : {} n'est pas strictement positif",
            h.settings.warp_s_per_s
        )));
    }
    if h.origin.t0_tdb_s > h.present_tdb_s {
        return Err(invalid("origin.t0_tdb_s : postérieur à present_tdb_s"));
    }
    if !strictly_increasing(&h.origin.regions, |r| r.id) {
        return Err(invalid(
            "origin.regions : identifiants strictement croissants attendus",
        ));
    }
    check_regions_and_objects(h)?;
    let events = check_events(h)?;
    check_treated_references(h, &events)?;
    check_sections(h)
}

/// Les noms et versions de codec des sections sont tous dans `known` : `Section { what: "codec" }` sinon (ADR-0027
/// point 7, « codec et version de codec connus »). Appelé par `world`, seul à connaître ses codecs.
///
/// # Errors
/// `SaveError::Section { what: "codec" }`.
pub fn check_known_codecs(file: &super::SaveFile, known: &[(&str, u32)]) -> Result<(), SaveError> {
    let all_known = file
        .header
        .sections
        .iter()
        .all(|s| known.contains(&(s.codec.as_str(), s.codec_version)));
    if all_known {
        Ok(())
    } else {
        Err(SaveError::Section { what: "codec" })
    }
}
