//! Événements de classe `Massif` (lot P5b ; evenements-corps-massifs.md § 2, § 5, ADR-0022 point 3) : méthodes de
//! [`World`], fichier séparé de `world_events.rs`.
//!
//! Séquence de `process_massive` : (0) plan et refus AVANT toute coupe ; snapshot « événement » ; (1) `apply_massive` de
//! la région (coupe exacte, nouvel état, intégrateur et masses-tests reconstruits) ; (6) magasin, `locals`, index,
//! régions, provenance ; changements de masses-tests de l'événement ; recouvrement à `t_e` (exact, après la coupe) ;
//! marquage « hors domaine ». Au moindre échec, retour au snapshot pris avant (ADR-0021 règle 6) : l'événement est
//! ignoré et le monde intact.
//!
//! Lot P5c : un changement de masse écrit, dans le même événement, les grandeurs qu'il entraîne (rayon selon la loi
//! choisie, luminosité et température d'une étoile : `content`) ; `gm` et `radius` passent par le propagateur, les
//! grandeurs d'affichage (`luminosity`, `effective_temperature`) par le seul magasin. Le rayon écrit est contrôlé comme
//! tout rayon (recouvrement à `t_e`, refus atomique).
//!
//! Lot P6c2 : l'apparition d'un corps massif (`AddObject` d'un corps massif, EF-21) devient `MassiveEdit::Add` (en fin
//! d'état massif ; le primaire ne change jamais) ; le refus de recouvrement de la décision O-2 est levé : un recouvrement
//! créé par l'événement est un contact à `t_e`, que la boucle d'avance (`world_advance.rs`) détecte au tour suivant et
//! convertit en impact. Un `RemoveObject` en double est dédoublonné. Les corps ajoutés ne sont pas « modifiés » pour
//! `massive_warnings` (C8 : `spawn-body` émet ses propres avertissements). `SetFidelity` (lot P5d) a son propre chemin
//! (`world_fidelity.rs`).

use std::collections::BTreeSet;
use std::sync::Arc;

use pandora_events::{
    ADVANCED_PROPERTY, Change, DEBRIS_PROPERTY, EventEnvelope, EventOutcome, OFF_MODEL_PROPERTY,
    REMNANT_PROPERTY,
};
use pandora_model::{
    CategoryId, DynamicsRole, EmissionModel, Fidelity, Object, ObjectId, Original, PropertyKey,
    Provenance, StateVector, keys,
};
use pandora_sim::BodyState;
use pandora_sim::codec::MAX_MASSIVE_BODIES;
use pandora_sim::constants::{
    GM_SUN_M3_PER_S2, GM_SUN_NOMINAL_M3_PER_S2, MASSIVE_GM_MIN_M3_PER_S2, SPEED_OF_LIGHT_M_PER_S,
};

use crate::error::WorldError;
use crate::event_status::SkipReason;
use crate::region::{MassiveEdit, invalid};
use crate::world::World;
use crate::world_events::{Processed, recorded_quantity};
use crate::world_report::merge_warnings;

/// Clés des avertissements « hors domaine » (D27, evenements-corps-massifs.md § 5.2), non bloquants.
pub mod warning {
    /// 1. Étoile hors de 0,179 à 31 M☉ (EF-19).
    pub const STAR_MASS_RANGE: &str = "event-warning-star-mass-range";
    /// 2. `max_i mu_i / mu_0 > 1e-2` : termes 1PN omis non petits.
    pub const PN_TERMS_OMITTED: &str = "event-warning-1pn-terms-omitted";
    /// 3. `max(mu_0 / (c^2 r), v^2 / c^2) > 1e-3` : hors domaine 1PN.
    pub const PN_OUT_OF_DOMAIN: &str = "event-warning-1pn-out-of-domain";
    /// 4. Rayon sous `2 mu / c^2`.
    pub const RADIUS_BELOW_SCHWARZSCHILD: &str = "event-warning-radius-below-schwarzschild";
    /// 5. Corps non stellaire de masse > 0,179 M☉.
    pub const NONSTELLAR_GIANT: &str = "event-warning-nonstellar-giant";
    /// 6. Primaire à GM > 2 GM☉ nominal : précision des masses-tests non garantie (D56).
    pub const TEST_MASS_ACCURACY: &str = "event-warning-test-mass-accuracy";
    /// 7. Région passée à l'analytique ou au figé (`set-fidelity`, P5d) : limites de modele-dynamique.md.
    pub const FIDELITY_NOT_MODELLED: &str = "event-warning-fidelity-not-modelled";
    /// Avec [`FIDELITY_NOT_MODELLED`], quand la région a des visiteurs réels.
    pub const FIDELITY_NON_GRAVITY: &str = "event-warning-fidelity-non-gravity";
}

/// Bornes stellaires d'etoiles.md « Domaines de validité » : 0,179 à 31 M☉, la masse étant `M = μ / (GM)☉ᴺ`.
/// Même jugement que `pandora_content::stellar::domain_of` (test `p5c_world`, EF-19 aux bornes exactes).
const STAR_MASS_MIN_SOLAR: f64 = 0.179;
const STAR_MASS_MAX_SOLAR: f64 = 31.0;
/// Seuils du § 5.2.
const PN_OMITTED_RATIO: f64 = 1.0e-2;
const PN_DOMAIN_LIMIT: f64 = 1.0e-3;
/// D56 : au-delà de deux fois le GM nominal du Soleil, `TOL-53` n'est plus garantie.
const PRIMARY_ACCURACY_LIMIT_SOLAR: f64 = 2.0;

/// Un corps modifié par l'événement, tel qu'il est après lui. Le noyau ne nomme aucune catégorie (ENF-25) : une
/// « étoile » est le primaire de la région (`index == primary`), tout autre corps est non stellaire.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChangedBody {
    /// Indice dans l'état massif de l'après-événement.
    pub index: usize,
    /// Étoile (primaire de la région) : relations stellaires applicables.
    pub is_star: bool,
    /// Reste de supernova : ni relations stellaires ni corps géant ; le rayon de Schwarzschild reste contrôlé.
    pub is_remnant: bool,
}

/// Marquage « hors domaine » des conditions 1 à 6 sur l'état `bodies` d'après l'événement (primaire `primary`).
/// Fonction pure : vraie ou fausse pour chaque condition, jamais bloquante.
pub fn massive_warnings(
    bodies: &[BodyState],
    primary: Option<usize>,
    changed: &[ChangedBody],
) -> Vec<&'static str> {
    let c2 = SPEED_OF_LIGHT_M_PER_S * SPEED_OF_LIGHT_M_PER_S;
    let mut out = Vec::new();
    let norm = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    // 1, 4, 5 : corps modifiés.
    let mut star_range = false;
    let mut schwarzschild = false;
    let mut giant = false;
    for ch in changed {
        let Some(b) = bodies.get(ch.index) else {
            continue;
        };
        let solar = b.gm_m3_per_s2 / GM_SUN_NOMINAL_M3_PER_S2;
        if !ch.is_remnant
            && ch.is_star
            && !(STAR_MASS_MIN_SOLAR..=STAR_MASS_MAX_SOLAR).contains(&solar)
        {
            star_range = true;
        }
        if !ch.is_remnant && !ch.is_star && solar > STAR_MASS_MIN_SOLAR {
            giant = true;
        }
        if b.radius_m < 2.0 * b.gm_m3_per_s2 / c2 {
            schwarzschild = true;
        }
    }
    if star_range {
        out.push(warning::STAR_MASS_RANGE);
    }
    // 2, 3, 6 : état global, avec primaire.
    let mut omitted = false;
    let mut out_of_domain = false;
    let mut accuracy = false;
    if let Some(p) = primary.and_then(|p| bodies.get(p).map(|b| (p, b))) {
        let (p, sun) = p;
        accuracy = sun.gm_m3_per_s2 > PRIMARY_ACCURACY_LIMIT_SOLAR * GM_SUN_M3_PER_S2;
        for (i, b) in bodies.iter().enumerate() {
            if i == p {
                continue;
            }
            if b.gm_m3_per_s2 / sun.gm_m3_per_s2 > PN_OMITTED_RATIO {
                omitted = true;
            }
            let r = norm(std::array::from_fn(|k| b.position_m[k] - sun.position_m[k]));
            let v = norm(std::array::from_fn(|k| {
                b.velocity_m_per_s[k] - sun.velocity_m_per_s[k]
            }));
            if sun.gm_m3_per_s2 / (c2 * r) > PN_DOMAIN_LIMIT || v * v / c2 > PN_DOMAIN_LIMIT {
                out_of_domain = true;
            }
        }
    }
    if omitted {
        out.push(warning::PN_TERMS_OMITTED);
    }
    if out_of_domain {
        out.push(warning::PN_OUT_OF_DOMAIN);
    }
    if schwarzschild {
        out.push(warning::RADIUS_BELOW_SCHWARZSCHILD);
    }
    if giant {
        out.push(warning::NONSTELLAR_GIANT);
    }
    if accuracy {
        out.push(warning::TEST_MASS_ACCURACY);
    }
    out
}

/// Plan d'un événement `Massif`, validé avant toute coupe.
struct MassivePlan {
    rank: usize,
    edits: Vec<MassiveEdit>,
    /// Cibles des `SetState` massifs, dans l'ordre des `edits`.
    state_targets: Vec<ObjectId>,
    /// Cibles des `Kick` massifs, dans l'ordre des `edits` : leurs états précédents suivent ceux des `SetState`.
    kick_targets: Vec<ObjectId>,
    removed: Vec<ObjectId>,
    /// Corps massifs qui deviennent des amas, avec leur catégorie.
    categories: Vec<(ObjectId, CategoryId)>,
    /// Grandeurs massives à écrire au magasin.
    properties: Vec<(ObjectId, Change)>,
    /// Changements de masses-tests (ou d'autres régions), appliqués après la coupe dans l'ordre de l'événement.
    others: Vec<Change>,
    /// Corps massifs ajoutés (`MassiveEdit::Add`), dans l'ordre de l'événement.
    added: Vec<Object>,
}

/// Grandeur écrite sur un corps massif : `gm` et `radius` modifient le propagateur (et testent le recouvrement pour le
/// rayon) ; `luminosity`, `effective_temperature` (EF-18) et les grandeurs d'un astre créé (ADR-0032), sans effet
/// dynamique, vont au seul magasin. Toute autre clé est refusée.
fn plan_massive_property(
    plan: &mut MassivePlan,
    local: usize,
    key: &PropertyKey,
    value: f64,
) -> Result<(), WorldError> {
    let out_of_bounds = |quantity: &str| {
        WorldError::Event(pandora_events::EventError::OutOfBounds {
            quantity: quantity.to_owned(),
            value,
        })
    };
    match key.0.as_str() {
        keys::GM => {
            if !(value.is_finite() && value >= MASSIVE_GM_MIN_M3_PER_S2) {
                return Err(out_of_bounds(keys::GM));
            }
            plan.edits.push(MassiveEdit::SetGm {
                local,
                gm_m3_per_s2: value,
            });
        }
        keys::RADIUS => {
            if !(value.is_finite() && value > 0.0) {
                return Err(out_of_bounds(keys::RADIUS));
            }
            plan.edits.push(MassiveEdit::SetRadius {
                local,
                radius_m: value,
            });
        }
        // Zéro : un trou noir n'émet rien. La catégorie de l'objet refuse ce zéro pour les autres.
        keys::LUMINOSITY | keys::EFFECTIVE_TEMPERATURE => {
            if !(value.is_finite() && value >= 0.0) {
                return Err(out_of_bounds(&key.0));
            }
        }
        DEBRIS_PROPERTY | OFF_MODEL_PROPERTY | ADVANCED_PROPERTY | REMNANT_PROPERTY => {}
        // E2.1 : grandeurs d'un astre créé, sans effet dynamique ; leurs bornes sont celles de la catégorie.
        keys::BOND_ALBEDO
        | keys::ICE_FRACTION
        | keys::GAS_FRACTION
        | keys::ROTATION_PERIOD
        | keys::OBLIQUITY
        | keys::POLE_RIGHT_ASCENSION
        | keys::POLE_DECLINATION
        | keys::PRIME_MERIDIAN_J2000 => {
            if !value.is_finite() {
                return Err(out_of_bounds(&key.0));
            }
        }
        other => {
            return Err(invalid(format!(
                "la grandeur {other} d'un corps massif n'est pas modifiable"
            )));
        }
    }
    Ok(())
}

/// Le corps massif que la région ajoute : état saisi, GM et rayon du magasin (rayon 0 sans rayon : point de masse).
fn added_body(object: &Object, state: &StateVector) -> BodyState {
    let quantity = |key: &str| {
        object
            .properties
            .get(&PropertyKey::new(key))
            .map_or(0.0, |q| q.value_si)
    };
    BodyState {
        position_m: state.position_m,
        velocity_m_per_s: state.velocity_m_per_s,
        gm_m3_per_s2: quantity(keys::GM),
        radius_m: quantity(keys::RADIUS),
    }
}

impl World {
    /// Rôle et position (rang de région, indice local) d'un corps massif d'une région N-corps.
    fn massive_target(&self, id: ObjectId) -> Option<(usize, usize)> {
        let &(rank, local) = self.index.get(&id)?;
        let object = self.store.get(id)?;
        let massive = self
            .categories
            .get(&object.category)
            .is_some_and(|c| c.dynamics_role() == DynamicsRole::Massive);
        (massive && self.regions[rank].fidelity == Fidelity::NBody).then_some((rank, local))
    }

    /// Étape 0 : `Ok(None)` si l'événement relève d'un autre lot (ignoré avec `world-event-massive-unsupported`),
    /// `Err` pour un refus. Ne modifie rien.
    fn plan_massive(&self, changes: &[Change]) -> Result<Option<MassivePlan>, WorldError> {
        let mut plan = MassivePlan {
            rank: usize::MAX,
            edits: Vec::new(),
            state_targets: Vec::new(),
            kick_targets: Vec::new(),
            removed: Vec::new(),
            categories: Vec::new(),
            properties: Vec::new(),
            others: Vec::new(),
            added: Vec::new(),
        };
        let bind = |plan: &mut MassivePlan, rank: usize| -> bool {
            if plan.rank == usize::MAX {
                plan.rank = rank;
            }
            plan.rank == rank
        };
        for change in changes {
            match change {
                // Aiguillé vers `process_fidelity` avant `plan_massive` ; seul un autre appelant l'atteindrait ici.
                Change::SetFidelity { .. } | Change::AddRegion { .. } | Change::Suspend { .. } => {
                    return Ok(None);
                }
                Change::AddObject { object, state } => {
                    let role = self
                        .categories
                        .get(&object.category)
                        .map(|c| c.dynamics_role());
                    let rank = self
                        .regions
                        .iter()
                        .position(|r| r.id == object.region && r.fidelity == Fidelity::NBody);
                    match (rank, role) {
                        (Some(rank), Some(DynamicsRole::Massive)) => {
                            if !bind(&mut plan, rank) {
                                return Ok(None);
                            }
                            let state = state.ok_or_else(|| {
                                invalid("corps massif ajouté sans état : un état est exigé")
                            })?;
                            plan.edits.push(MassiveEdit::Add {
                                body: added_body(object, &state),
                            });
                            plan.added.push(object.clone());
                        }
                        (Some(_), role) if role != Some(DynamicsRole::TestMass) => {
                            return Ok(None);
                        }
                        _ => plan.others.push(change.clone()),
                    }
                }
                Change::SetCategory { id, category } => match self.massive_target(*id) {
                    Some((rank, local)) => {
                        if !bind(&mut plan, rank) {
                            return Ok(None);
                        }
                        plan.edits.push(MassiveEdit::PointMass { local });
                        plan.categories.push((*id, category.clone()));
                    }
                    None => return Ok(None),
                },
                Change::RemoveObject { id } => match self.massive_target(*id) {
                    Some((rank, local)) => {
                        if !bind(&mut plan, rank) {
                            return Ok(None);
                        }
                        // Un retrait en double d'un même corps est un seul retrait.
                        if !plan.removed.contains(id) {
                            plan.edits.push(MassiveEdit::Remove { local });
                            plan.removed.push(*id);
                        }
                    }
                    None if plan.others.contains(change) => {}
                    None => plan.others.push(change.clone()),
                },
                Change::SetState { id, state } => match self.massive_target(*id) {
                    Some((rank, local)) => {
                        if !bind(&mut plan, rank) {
                            return Ok(None);
                        }
                        plan.edits.push(MassiveEdit::SetState {
                            local,
                            state: *state,
                        });
                        plan.state_targets.push(*id);
                    }
                    None => plan.others.push(change.clone()),
                },
                Change::Kick {
                    id,
                    velocity_change_m_per_s,
                } => match self.massive_target(*id) {
                    Some((rank, local)) => {
                        if !bind(&mut plan, rank) {
                            return Ok(None);
                        }
                        plan.edits.push(MassiveEdit::Kick {
                            local,
                            velocity_change_m_per_s: *velocity_change_m_per_s,
                        });
                        plan.kick_targets.push(*id);
                    }
                    None => plan.others.push(change.clone()),
                },
                Change::SetProperty { id, key, quantity } => match self.massive_target(*id) {
                    Some((rank, local)) => {
                        if !bind(&mut plan, rank) {
                            return Ok(None);
                        }
                        plan_massive_property(&mut plan, local, key, quantity.value_si)?;
                        plan.properties.push((*id, change.clone()));
                    }
                    None => plan.others.push(change.clone()),
                },
            }
        }
        if plan.rank == usize::MAX {
            // Aucun corps massif visé (changement d'une autre région seulement) : rien à couper ici.
            return Ok(None);
        }
        // Dernier corps massif de la région.
        let massive_total = self.engines[plan.rank]
            .locals
            .iter()
            .filter(|id| self.massive_target(**id).is_some())
            .count();
        if !plan.removed.is_empty() && plan.removed.len() >= massive_total {
            return Err(WorldError::EventRemovesLastMassive(plan.removed[0]));
        }
        // Plafond par région, avant tout snapshot (audit 2026-12-08 (1), m1) : un refus ne coûte ni `capture` ni
        // `restore_snapshot`. Pire cas après dissolution (`massive_body_bound`).
        // `saturating_sub` : une région qui garde le défaut du trait (0) ne fait pas déborder le calcul.
        let after = self.engines[plan.rank]
            .propagator
            .massive_body_bound()
            .saturating_sub(plan.removed.len())
            + plan.added.len();
        if after > MAX_MASSIVE_BODIES {
            return Err(invalid(format!(
                "région N-corps : {after} corps massifs, au plus {MAX_MASSIVE_BODIES}"
            )));
        }
        Ok(Some(plan))
    }

    /// Applique `outcome` (classe `Massif`) à `t_e`, le monde y est déjà.
    pub(crate) fn process_massive(
        &mut self,
        envelope: &EventEnvelope,
        outcome: EventOutcome,
        t_e: f64,
    ) -> Result<Processed, WorldError> {
        let plan = match self.plan_massive(&outcome.changes) {
            Ok(Some(plan)) => plan,
            Ok(None) => {
                return Ok(Processed::Skipped(SkipReason::massive_unsupported(
                    envelope.id.0,
                )));
            }
            Err(e) => return Ok(Processed::Skipped(SkipReason::of(&e))),
        };
        // Snapshot « événement » : curseur avant E, en un point de synchronisation (ADR-0022 point 3.3).
        let before = Arc::new(self.capture());
        self.snapshots.record_event_shared(Arc::clone(&before));
        match self.apply_plan(&plan, envelope, t_e) {
            Ok(warnings) => Ok(Processed::Applied(merge_warnings(outcome.report, warnings))),
            Err(e) => {
                self.restore_snapshot(&before)?;
                Ok(Processed::Skipped(SkipReason::of(&e)))
            }
        }
    }

    /// Indices, dans l'état massif de la région `rank`, des étoiles du créateur (elles émettent).
    fn created_stars(&self, rank: usize) -> BTreeSet<usize> {
        self.store
            .iter()
            .filter(|o| {
                o.horizons_id.is_none()
                    && o.properties
                        .contains_key(&PropertyKey::new(keys::ROTATION_PERIOD))
                    && EmissionModel::of(o).is_some()
            })
            .filter_map(|o| {
                let &(r, local) = self.index.get(&o.id)?;
                (r == rank)
                    .then(|| self.engines[r].propagator.massive_index(local))
                    .flatten()
            })
            .collect()
    }

    fn apply_plan(
        &mut self,
        plan: &MassivePlan,
        envelope: &EventEnvelope,
        t_e: f64,
    ) -> Result<Vec<&'static str>, WorldError> {
        let rank = plan.rank;
        // Les indices locaux de la région sont ceux d'avant l'événement : le couple de chaque lune observée en dépend (D137).
        self.set_moon_watches();
        let applied = self.engines[rank]
            .propagator
            .apply_massive(t_e, &plan.edits)?;
        // Dissolutions causées par l'événement (retrait de la planète ou de la dernière lune, lot 1f) : la lune en cause est lue
        // AVANT le retrait des indices locaux.
        let dissolutions: Vec<crate::world_advance::HierarchyCandidate> = applied
            .dissolved
            .iter()
            .map(|d| crate::world_advance::HierarchyCandidate {
                rank,
                t_tdb_s: t_e,
                system: d.system,
                motif: d.motif,
                moon: d
                    .member_local
                    .and_then(|local| self.engines[rank].locals.get(local).copied()),
                others_unbound_ranks: 0,
                others_hill_exit_ranks: 0,
                suspend: None,
            })
            .collect();
        // Lunes du global rendues non liées par l'événement (D137) : lues AVANT le retrait des indices locaux.
        let moons_unbound: Vec<(ObjectId, ObjectId, pandora_sim::subsystem::BreakMotif)> = applied
            .moons_unbound
            .iter()
            .filter_map(|m| {
                let locals = &self.engines[rank].locals;
                Some((
                    *locals.get(m.planet_local)?,
                    *locals.get(m.moon_local)?,
                    m.motif,
                ))
            })
            .collect();
        // Étape 6 : magasin (états et grandeurs), `locals`, régions, index.
        let mut store = self.store.clone();
        let targets = plan.state_targets.iter().chain(&plan.kick_targets);
        for (id, (_, previous)) in targets.zip(&applied.previous_states) {
            let object = store.get(*id).ok_or(WorldError::Model(
                pandora_model::ModelError::UnknownObject(*id),
            ))?;
            // ADR-0020 : la provenance d'origine survit dans `Original::State` ; l'état lu est EXACT (coupe).
            let replaced = Original::State {
                state: StateVector { ..*previous },
                epoch_tdb_s: t_e,
                provenance: Box::new(object.state_provenance.clone()),
            };
            let provenance = Provenance::modified(envelope.id, replaced, None);
            store = store.with_state_provenance(*id, provenance)?;
        }
        // Avant les grandeurs : la nouvelle catégorie les valide.
        for (id, category) in &plan.categories {
            let mut object = store
                .get(*id)
                .ok_or(WorldError::Model(pandora_model::ModelError::UnknownObject(
                    *id,
                )))?
                .clone();
            object.category = category.clone();
            store = store.without(*id)?.with_object(object, &self.categories)?;
        }
        for (id, change) in &plan.properties {
            if let Change::SetProperty { key, quantity, .. } = change {
                // ADR-0024 : même règle que `apply_change` (origine et loi d'une grandeur recalculée).
                let recorded = recorded_quantity(&store, *id, key, quantity, envelope.id);
                store = store.with_property(*id, key.clone(), recorded, &self.categories)?;
            }
        }
        for id in &plan.removed {
            store = store.without(*id)?;
        }
        for object in &plan.added {
            store = store.with_object(object.clone(), &self.categories)?;
        }
        if applied.added_locals.len() != plan.added.len() {
            return Err(invalid(
                "région N-corps : nombre de corps ajoutés différent de celui demandé",
            ));
        }
        {
            let locals = Arc::make_mut(&mut self.engines[rank].locals);
            for local in applied.removed_locals.iter().rev() {
                locals.remove(*local);
            }
            // Les corps ajoutés viennent en fin d'état massif, donc en fin de `locals` (même ordre que la région).
            for (object, local) in plan.added.iter().zip(&applied.added_locals) {
                if *local != locals.len() {
                    return Err(invalid(
                        "région N-corps : indice local d'un corps ajouté inattendu",
                    ));
                }
                locals.push(object.id);
            }
        }
        if applied.primary_removed {
            Arc::make_mut(&mut self.regions)[rank].primary = None;
        }
        self.store = store;
        for object in &plan.added {
            self.creations.insert(object.id, envelope.id);
            // Un `AddObject` rejoué ou importé porte le compteur à max(valeur, id + 1) (ADR-0021 règle 7).
            self.next_runtime_object_id = self
                .next_runtime_object_id
                .max(object.id.0.saturating_add(1));
        }
        self.rebuild_index();
        for change in &plan.others {
            self.apply_change(change, envelope, t_e)?;
        }
        // Marquage « hors domaine ».
        let massive_len = applied.bodies_after.len();
        let changed: Vec<ChangedBody> = applied
            .changed_after
            .iter()
            .copied()
            .chain(
                applied
                    .changed_members_after
                    .iter()
                    .map(|k| massive_len + k),
            )
            .map(|index| ChangedBody {
                index,
                is_star: applied.primary_after == Some(index),
                is_remnant: false,
            })
            .collect();
        // Les membres édités viennent derrière les corps massifs, pour les seuls avertissements (M1 de la revue du lot 1e).
        let all: Vec<BodyState> = applied
            .bodies_after
            .iter()
            .chain(&applied.members_after)
            .cloned()
            .collect();
        // Une étoile créée n'est pas le primaire : sans cela elle serait « corps non stellaire géant ».
        let created_stars = self.created_stars(rank);
        let remnants = self.marked_indices(rank, REMNANT_PROPERTY);
        let changed: Vec<ChangedBody> = changed
            .into_iter()
            .map(|c| ChangedBody {
                is_star: c.is_star || created_stars.contains(&c.index),
                is_remnant: remnants.contains(&c.index),
                ..c
            })
            .collect();
        // Journal : « HierarchyBreak, puis dissolve-subsystem, datés de t_e » (ADR-0029 § 4). Le système est déjà replié par
        // l'événement lui-même : l'événement de simulation journalisé le constate (`process_dissolve`). En dernier, pour qu'un
        // échec plus haut ne laisse rien au journal.
        for candidate in &dissolutions {
            self.record_hierarchy(candidate)?;
        }
        for (planet, moon, motif) in moons_unbound {
            // Déjà au journal à cet instant (un balayage inclusif qui s'est arrêté à `t_e`) : pas de doublon.
            let known = crate::world_advance::MoonCandidate {
                rank,
                t_tdb_s: t_e,
                planet,
                moon,
                motif,
            };
            if !self.moon_journaled(&known) {
                self.record_moon_notice(t_e, planet, moon, motif)?;
            }
        }
        Ok(massive_warnings(&all, applied.primary_after, &changed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pandora_model::MessageKey;
    use pandora_sim::constants::AU_M;

    fn body(gm: f64, x: f64, vy: f64, radius_m: f64) -> BodyState {
        BodyState {
            position_m: [x, 0.0, 0.0],
            velocity_m_per_s: [0.0, vy, 0.0],
            gm_m3_per_s2: gm,
            radius_m,
        }
    }

    /// Soleil nominal et une planète tranquille (Terre : domaine 1PN respecté, rayon grand).
    fn quiet() -> Vec<BodyState> {
        vec![
            body(GM_SUN_M3_PER_S2, 0.0, 0.0, 6.957e8),
            body(3.986e14, AU_M, 29_780.0, 6.371e6),
        ]
    }

    fn star(index: usize) -> ChangedBody {
        ChangedBody {
            index,
            is_star: true,
            is_remnant: false,
        }
    }

    fn rock(index: usize) -> ChangedBody {
        ChangedBody {
            index,
            is_star: false,
            is_remnant: false,
        }
    }

    #[test]
    fn a_quiet_state_raises_nothing() {
        assert!(massive_warnings(&quiet(), Some(0), &[star(0), rock(1)]).is_empty());
        assert!(massive_warnings(&quiet(), Some(0), &[]).is_empty());
    }

    #[test]
    fn condition_1_a_star_outside_0_179_to_31_solar_masses() {
        let mut s = quiet();
        s[0].gm_m3_per_s2 = 0.1 * GM_SUN_M3_PER_S2;
        assert!(massive_warnings(&s, Some(0), &[star(0)]).contains(&warning::STAR_MASS_RANGE));
        s[0].gm_m3_per_s2 = 40.0 * GM_SUN_M3_PER_S2;
        assert!(massive_warnings(&s, Some(0), &[star(0)]).contains(&warning::STAR_MASS_RANGE));
        // Les bornes se jugent sur `M = mu / (GM)☉ᴺ` (nominal) : 31 M☉ exacts et 0,179 M☉ exacts sont dans le domaine.
        s[0].gm_m3_per_s2 = 31.0 * GM_SUN_NOMINAL_M3_PER_S2;
        assert!(!massive_warnings(&s, Some(0), &[star(0)]).contains(&warning::STAR_MASS_RANGE));
        s[0].gm_m3_per_s2 = 0.179 * GM_SUN_NOMINAL_M3_PER_S2;
        assert!(!massive_warnings(&s, Some(0), &[star(0)]).contains(&warning::STAR_MASS_RANGE));
        s[0].gm_m3_per_s2 = 0.178 * GM_SUN_NOMINAL_M3_PER_S2;
        assert!(massive_warnings(&s, Some(0), &[star(0)]).contains(&warning::STAR_MASS_RANGE));
        s[0].gm_m3_per_s2 = 31.1 * GM_SUN_NOMINAL_M3_PER_S2;
        assert!(massive_warnings(&s, Some(0), &[star(0)]).contains(&warning::STAR_MASS_RANGE));
        // Non marqué si le corps n'est pas l'étoile modifiée.
        s[0].gm_m3_per_s2 = 0.1 * GM_SUN_M3_PER_S2;
        assert!(!massive_warnings(&s, Some(0), &[rock(1)]).contains(&warning::STAR_MASS_RANGE));
    }

    #[test]
    fn condition_2_a_body_above_one_percent_of_the_primary() {
        let mut s = quiet();
        s[1].gm_m3_per_s2 = 0.011 * GM_SUN_M3_PER_S2;
        assert!(massive_warnings(&s, Some(0), &[]).contains(&warning::PN_TERMS_OMITTED));
        s[1].gm_m3_per_s2 = 0.009 * GM_SUN_M3_PER_S2;
        assert!(!massive_warnings(&s, Some(0), &[]).contains(&warning::PN_TERMS_OMITTED));
        // Sans primaire : sans objet.
        s[1].gm_m3_per_s2 = 0.5 * GM_SUN_M3_PER_S2;
        assert!(massive_warnings(&s, None, &[]).is_empty());
    }

    #[test]
    fn condition_3_the_1pn_domain() {
        let mut s = quiet();
        // v^2/c^2 > 1e-3 : v > 9,5e6 m/s.
        s[1].velocity_m_per_s[1] = 1.0e7;
        assert!(massive_warnings(&s, Some(0), &[]).contains(&warning::PN_OUT_OF_DOMAIN));
        s[1].velocity_m_per_s[1] = 9.0e6;
        assert!(!massive_warnings(&s, Some(0), &[]).contains(&warning::PN_OUT_OF_DOMAIN));
        // mu/(c^2 r) > 1e-3 : r < 1,5e6 m pour le Soleil (mu/c^2 = 1,48 km).
        let mut t = quiet();
        t[1].position_m[0] = 1.0e6;
        assert!(massive_warnings(&t, Some(0), &[]).contains(&warning::PN_OUT_OF_DOMAIN));
    }

    #[test]
    fn condition_4_a_radius_below_two_mu_over_c_squared() {
        let mut s = quiet();
        // 2 mu / c^2 pour la Terre : 8,9 mm.
        s[1].radius_m = 0.005;
        assert!(
            massive_warnings(&s, Some(0), &[rock(1)])
                .contains(&warning::RADIUS_BELOW_SCHWARZSCHILD)
        );
        s[1].radius_m = 0.02;
        assert!(
            !massive_warnings(&s, Some(0), &[rock(1)])
                .contains(&warning::RADIUS_BELOW_SCHWARZSCHILD)
        );
        // Un corps non modifié n'est pas marqué.
        s[1].radius_m = 0.005;
        assert!(!massive_warnings(&s, Some(0), &[]).contains(&warning::RADIUS_BELOW_SCHWARZSCHILD));
    }

    #[test]
    fn condition_5_a_nonstellar_body_above_0_179_solar_masses() {
        let mut s = quiet();
        s[1].gm_m3_per_s2 = 0.2 * GM_SUN_M3_PER_S2;
        assert!(massive_warnings(&s, Some(0), &[rock(1)]).contains(&warning::NONSTELLAR_GIANT));
        assert!(!massive_warnings(&s, Some(0), &[star(1)]).contains(&warning::NONSTELLAR_GIANT));
        s[1].gm_m3_per_s2 = 0.1 * GM_SUN_M3_PER_S2;
        assert!(!massive_warnings(&s, Some(0), &[rock(1)]).contains(&warning::NONSTELLAR_GIANT));
    }

    #[test]
    fn condition_6_a_primary_above_twice_the_nominal_sun() {
        let mut s = quiet();
        s[0].gm_m3_per_s2 = 2.0 * GM_SUN_M3_PER_S2;
        assert!(!massive_warnings(&s, Some(0), &[]).contains(&warning::TEST_MASS_ACCURACY));
        s[0].gm_m3_per_s2 = 2.01 * GM_SUN_M3_PER_S2;
        assert!(massive_warnings(&s, Some(0), &[]).contains(&warning::TEST_MASS_ACCURACY));
        assert!(!massive_warnings(&s, None, &[]).contains(&warning::TEST_MASS_ACCURACY));
    }

    #[test]
    fn warnings_extend_a_report_or_create_one() {
        assert!(merge_warnings(None, Vec::new()).is_none());
        let r = merge_warnings(None, vec![warning::STAR_MASS_RANGE]).unwrap();
        assert_eq!(
            r.warnings,
            vec![MessageKey::from_static(warning::STAR_MASS_RANGE)]
        );
    }
}
