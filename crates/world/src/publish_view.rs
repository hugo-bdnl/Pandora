//! Vue de publication immuable et chemin de lecture unique (ADR-0028, étape 3 ; D94).
//!
//! [`PublishView`] est ce que l'hôte publie à la fin de chaque tranche et de chaque commande : une copie logique du
//! monde, prise sous son verrou entre deux opérations complètes, que le fil de rendu lit SANS ce verrou. Elle rend les
//! bits que le monde rendait au moment de la prise (empreintes `GOLDEN` de `tests/d93_publish_state.rs`).
//!
//! # Un seul chemin
//!
//! `World::publish_reporting` et `World::state_at` d'un côté, `PublishView::publish_reporting` et
//! `PublishView::state_at` de l'autre appellent les mêmes fonctions de [`Reading`] ; seule la source des lectures de
//! région change ([`RegionRead`] : le propagateur vivant ou sa vue). Les bits sont les mêmes par construction.
//!
//! # Plan de lecture
//!
//! Ce qui ne change qu'avec le magasin et l'index ([`ReadPlan`]) est calculé une fois : ordre de sortie (`ObjectId`
//! croissant), `(rang, local)` de chaque objet, rôle (point ou corps dessiné), échantillon statique des corps (rayon,
//! catégorie, indice de rendu, modèle d'orientation). Le monde le garde (`World::read_plan`, invalidé là où le magasin, l'index ou les
//! objets créés changent) ; chaque vue en porte un `Arc`. Une image ne fait donc ni recherche d'index ni recherche de
//! catégorie.

use std::collections::BTreeMap;
use std::sync::Arc;

use pandora_coords::UniversePos;
use pandora_coords::glam::{DQuat, DVec3};
use pandora_model::{
    CategoryId, CategoryRegistry, DynamicsRole, EmissionModel, ModelError, ModelId, ObjectId,
    ObjectStore, Region, RegionId, SelectedState, StateVector, UniformTint, keys,
};
use pandora_sim::IauPole;
use rayon::prelude::*;

use crate::error::WorldError;
use crate::frame_state::{FrameState, ObjectSample};
use crate::orientation::{OrientationTable, created_pole, orientation_at};
use crate::region::{PositionReader, RegionPropagator, RegionReadView, invalid};
use crate::snapshots::SnapshotStats;
use crate::view_states::ViewStates;

/// Nombre d'objets à partir duquel la lecture est répartie sur le pool rayon global (en deçà, le réveil des fils coûte
/// plus que le calcul).
pub(crate) const PARALLEL_MIN_OBJECTS: usize = 2048;

/// Taille des plages de points de la passe unique, réparties sur le pool rayon.
const DIRECT_CHUNK: usize = 512;

fn model_error(e: ModelError) -> WorldError {
    WorldError::Model(e)
}

// ---------------------------------------------------------------------------------------------------------
// Sources de lecture d'une région

/// Ce que la lecture du monde demande à une région : la région vivante ou sa vue rendent les mêmes bits.
pub(crate) trait RegionRead {
    fn state(&self, local: usize, t_tdb_s: f64) -> Result<StateVector, WorldError>;
    fn positions_into(&self, t_tdb_s: f64, n_locals: usize) -> Vec<Option<[f64; 3]>>;
    fn model(&self) -> ModelId;
    /// Lecteur de position locale, une passe et sans lot (D94, étape A) ; `None` : lot habituel.
    fn position_reader(&self, t_tdb_s: f64, n_locals: usize) -> Option<PositionReader<'_>>;
}

/// Lecture de la région vivante (sous le verrou du monde).
pub(crate) struct LiveRead<'a>(pub(crate) &'a dyn RegionPropagator);

impl RegionRead for LiveRead<'_> {
    fn state(&self, local: usize, t_tdb_s: f64) -> Result<StateVector, WorldError> {
        self.0.state(local, t_tdb_s)
    }
    fn positions_into(&self, t_tdb_s: f64, n_locals: usize) -> Vec<Option<[f64; 3]>> {
        self.0.positions_into(t_tdb_s, n_locals)
    }
    fn model(&self) -> ModelId {
        self.0.model()
    }
    /// La région vivante garde le lot : le lecteur direct n'existe que sur les vues (`region/nbody.rs`, hors du
    /// périmètre de l'étape A).
    fn position_reader(&self, _t_tdb_s: f64, _n_locals: usize) -> Option<PositionReader<'_>> {
        None
    }
}

/// Lecture de la vue d'une région (sans verrou).
pub(crate) struct ViewRead(pub(crate) Arc<dyn RegionReadView>);

impl RegionRead for ViewRead {
    fn state(&self, local: usize, t_tdb_s: f64) -> Result<StateVector, WorldError> {
        self.0.state(local, t_tdb_s)
    }
    fn positions_into(&self, t_tdb_s: f64, n_locals: usize) -> Vec<Option<[f64; 3]>> {
        self.0.positions_into(t_tdb_s, n_locals)
    }
    fn model(&self) -> ModelId {
        self.0.model()
    }
    fn position_reader(&self, t_tdb_s: f64, n_locals: usize) -> Option<PositionReader<'_>> {
        self.0.position_reader(t_tdb_s, n_locals)
    }
}

// ---------------------------------------------------------------------------------------------------------
// Plan de lecture

/// Rôle d'un objet dans l'image.
#[derive(Debug, PartialEq)]
enum Class {
    /// Masse-test du jeu : un simple point de `test_mass_positions`.
    Point,
    /// Masse-test créée par un événement : point et échantillon d'objet (marqueur EF-11, sélection par clic).
    CreatedPoint(Box<ObjectSample>),
    /// Corps dessiné : échantillon d'objet.
    Body(Box<ObjectSample>),
    /// Catégorie absente du registre : l'objet est omis avec cette erreur (une fois sa position lue).
    UnknownCategory(CategoryId),
}

#[derive(Debug, PartialEq)]
struct Entry {
    id: ObjectId,
    /// `(rang de la région, indice local)` ; `None` : objet absent de l'index.
    located: Option<(usize, usize)>,
    class: Class,
    /// Éléments de rotation du corps dessiné : par son numéro Horizons (lot 3g, D136), ou tirés des grandeurs d'un astre de
    /// `create-body` (E2.1). `None` : sans élément : orientation `IDENTITY` (`orientation-corps.md` § 7).
    pole: Option<Arc<IauPole>>,
    /// Modèle d'émission du corps dessiné, tiré de ses grandeurs (ADR-0031 point 2) ; `None` : il n'émet pas.
    emission: Option<EmissionModel>,
}

/// L'échantillon d'un corps dessiné à `position` et à l'instant `t_tdb_s` : orientation par [`orientation_at`] (l'identité
/// sans éléments) et émission par [`EmissionModel::at`], fonctions pures de `t`, sans état ni allocation.
fn body_sample(
    sample: &ObjectSample,
    entry: &Entry,
    position: UniversePos,
    t_tdb_s: f64,
) -> ObjectSample {
    ObjectSample {
        position,
        orientation: entry
            .pole
            .as_ref()
            .map_or(DQuat::IDENTITY, |p| orientation_at(p, t_tdb_s)),
        emission: entry.emission.map(|m| m.at(t_tdb_s)),
        ..ObjectSample::clone(sample)
    }
}

/// Plan de lecture : une entrée par objet du magasin, par `ObjectId` croissant (l'ordre de sortie).
#[derive(Debug, PartialEq)]
pub(crate) struct ReadPlan {
    entries: Vec<Entry>,
    /// Nombre d'objets locaux de chaque région (taille du lot de `positions_into`).
    n_locals: Vec<usize>,
    /// Chemin direct (une passe, sans lot) : seulement si tout objet est localisé, de catégorie connue, point du jeu
    /// ou corps dessiné.
    direct: Option<DirectPlan>,
}

/// Ce que la passe unique lit : les points dans l'ordre de `test_mass_positions`, les corps dans l'ordre de `objects`.
#[derive(Debug, PartialEq)]
struct DirectPlan {
    /// `(rang de la région, indice local)` de chaque point.
    points: Vec<(u32, u32)>,
    /// `(indice de l'entrée, rang, indice local)` de chaque corps.
    bodies: Vec<(usize, usize, usize)>,
}

impl DirectPlan {
    fn of(entries: &[Entry]) -> Option<Self> {
        let (mut points, mut bodies) = (Vec::new(), Vec::new());
        for (k, entry) in entries.iter().enumerate() {
            let (rank, local) = entry.located?;
            match &entry.class {
                Class::Point => {
                    points.push((u32::try_from(rank).ok()?, u32::try_from(local).ok()?))
                }
                Class::Body(_) => bodies.push((k, rank, local)),
                Class::CreatedPoint(_) | Class::UnknownCategory(_) => return None,
            }
        }
        Some(Self { points, bodies })
    }

    fn bytes(&self) -> usize {
        self.points.capacity() * std::mem::size_of::<(u32, u32)>()
            + self.bodies.capacity() * std::mem::size_of::<(usize, usize, usize)>()
    }
}

fn position_placeholder() -> UniversePos {
    UniversePos {
        cell: [0; 3],
        offset_m: DVec3::ZERO,
    }
}

impl ReadPlan {
    /// Plan du magasin `store` : `index` (objet -> rang, local), `n_locals` par région, `creations` (objets créés par un
    /// événement), `categories` pour le rôle et l'indice de rendu, `orientations` pour l'orientation des corps réels.
    pub(crate) fn build(
        store: &ObjectStore,
        categories: &CategoryRegistry,
        orientations: &OrientationTable,
        index: &BTreeMap<ObjectId, (usize, usize)>,
        n_locals: Vec<usize>,
        creations: impl Fn(ObjectId) -> bool,
    ) -> Self {
        let entries: Vec<Entry> = store
            .iter()
            .map(|object| {
                let class = match categories.get(&object.category) {
                    None => Class::UnknownCategory(object.category.clone()),
                    Some(category) => {
                        let is_test_mass = category.dynamics_role() == DynamicsRole::TestMass;
                        let created = creations(object.id);
                        if is_test_mass && !created {
                            Class::Point
                        } else {
                            let sample = ObjectSample {
                                id: object.id,
                                position: position_placeholder(),
                                radius_m: object
                                    .properties
                                    .get(&pandora_model::PropertyKey::new(keys::RADIUS))
                                    .map_or(0.0, |q| q.value_si),
                                orientation: DQuat::IDENTITY,
                                category: object.category.clone(),
                                horizons_id: object.horizons_id.clone(),
                                hint: category.render_hint(object),
                                emission: None,
                                tint: UniformTint::of(object),
                            };
                            // Boîté : une entrée reste petite, le parcours d'une image lit 10⁴ entrées de suite.
                            if is_test_mass {
                                Class::CreatedPoint(Box::new(sample))
                            } else {
                                Class::Body(Box::new(sample))
                            }
                        }
                    }
                };
                // Corps dessiné : éléments de rotation du jeu de données (jamais pour un objet créé, § 7), ou pôle et méridien
                // du magasin d'un astre de `create-body` (CRA § 5).
                let pole = match &class {
                    Class::Body(_) if object.horizons_id.is_none() => {
                        created_pole(object).map(Arc::new)
                    }
                    Class::Body(_) if !creations(object.id) => object
                        .horizons_id
                        .as_deref()
                        .and_then(|h| orientations.get(h))
                        .cloned(),
                    _ => None,
                };
                let emission = match &class {
                    Class::Body(_) => EmissionModel::of(object),
                    _ => None,
                };
                Entry {
                    id: object.id,
                    located: index.get(&object.id).copied(),
                    class,
                    pole,
                    emission,
                }
            })
            .collect();
        let direct = DirectPlan::of(&entries);
        Self {
            entries,
            n_locals,
            direct,
        }
    }

    /// `(rang, local)` de l'objet (recherche dichotomique : les entrées suivent l'ordre du magasin).
    pub(crate) fn locate(&self, id: ObjectId) -> Option<(usize, usize)> {
        let k = self.entries.binary_search_by_key(&id, |e| e.id).ok()?;
        self.entries[k].located
    }

    pub(crate) fn bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.entries.capacity() * std::mem::size_of::<Entry>()
            + self.n_locals.capacity() * std::mem::size_of::<usize>()
            + self.direct.as_ref().map_or(0, DirectPlan::bytes)
    }
}

// ---------------------------------------------------------------------------------------------------------
// Lecture (chemin unique)

/// Une lecture du monde : magasin, régions, sources de lecture des régions, plan et objets créés. Emprunte tout ; ne
/// possède rien (le monde et la vue la construisent à chaque appel).
pub(crate) struct Reading<'a, R> {
    pub(crate) store: &'a ObjectStore,
    pub(crate) regions: &'a [Region],
    pub(crate) readers: &'a [R],
    pub(crate) plan: &'a ReadPlan,
    /// Objets créés par un événement, avec l'époque de leur événement créateur (`None` : événement absent du journal).
    pub(crate) creations: &'a BTreeMap<ObjectId, Option<f64>>,
    /// Instant de création de chaque région créée à l'exécution : avant lui, elle est omise de l'image.
    pub(crate) births: &'a BTreeMap<RegionId, f64>,
    pub(crate) grid_epoch_tdb_s: f64,
}

impl<R: RegionRead> Reading<'_, R> {
    /// Vrai si l'objet `id` a été créé par un événement d'époque postérieure à `t_tdb_s` : il n'existe pas encore à cet
    /// instant.
    pub(crate) fn created_after(&self, id: ObjectId, t_tdb_s: f64) -> bool {
        self.creations
            .get(&id)
            .is_some_and(|epoch| epoch.is_some_and(|e| e > t_tdb_s))
    }

    pub(crate) fn local_state(
        &self,
        id: ObjectId,
        t_tdb_s: f64,
    ) -> Result<(usize, StateVector), WorldError> {
        let (rank, local) = self
            .plan
            .locate(id)
            .ok_or(model_error(ModelError::UnknownObject(id)))?;
        Ok((rank, self.readers[rank].state(local, t_tdb_s)?))
    }

    pub(crate) fn universe_position(
        &self,
        rank: usize,
        position_m: [f64; 3],
    ) -> Result<UniversePos, WorldError> {
        self.regions[rank]
            .universe_position(position_m)
            .map_err(|e| invalid(format!("position hors de la plage de l'univers : {e}")))
    }

    /// Panneau de l'objet (EF-10) à `t_tdb_s` : voir `World::state_at`.
    pub(crate) fn state_at(&self, id: ObjectId, t_tdb_s: f64) -> Option<SelectedState> {
        let t = t_tdb_s;
        let object = self.store.get(id)?;
        if self.created_after(id, t) {
            return None;
        }
        let (rank, state) = self.local_state(id, t).ok()?;
        // Sans primaire (Soleil retiré, E5) : ni état ni distance « héliocentriques », jamais rapportés à l'origine.
        let (heliocentric, distance_to_sun_m) = match self.regions[rank].primary {
            Some(primary) => {
                let reference = self.local_state(primary, t).ok()?.1;
                let rel = StateVector {
                    position_m: [0, 1, 2].map(|k| state.position_m[k] - reference.position_m[k]),
                    velocity_m_per_s: [0, 1, 2]
                        .map(|k| state.velocity_m_per_s[k] - reference.velocity_m_per_s[k]),
                };
                let distance = DVec3::from_array(rel.position_m).length();
                (Some(rel), Some(distance))
            }
            None => (None, None),
        };
        Some(SelectedState {
            position: self.universe_position(rank, state.position_m).ok()?,
            local: state,
            heliocentric,
            distance_to_sun_m,
            provenance: object.state_provenance.clone(),
            state_anchor_tdb_s: self.grid_epoch_tdb_s,
            model: self.readers[rank].model(),
        })
    }

    /// Lot de chaque région à `t_tdb_s` (positions locales dans l'ordre des indices locaux) : un objet est lu une fois.
    fn region_batches(&self, t_tdb_s: f64) -> Vec<Vec<Option<[f64; 3]>>> {
        self.readers
            .iter()
            .zip(&self.plan.n_locals)
            .map(|(reader, n)| reader.positions_into(t_tdb_s, *n))
            .collect()
    }

    /// Position d'univers de chaque entrée du plan dans son lot ; `None` : illisible (lecture individuelle ensuite).
    fn converted(&self, batches: &[Vec<Option<[f64; 3]>>]) -> Vec<Option<UniversePos>> {
        let regions = self.regions;
        let convert = |entry: &Entry| {
            let (rank, local) = entry.located?;
            let p = (*batches.get(rank)?.get(local)?)?;
            regions[rank].universe_position(p).ok()
        };
        if self.plan.entries.len() >= PARALLEL_MIN_OBJECTS {
            self.plan.entries.par_iter().map(convert).collect()
        } else {
            self.plan.entries.iter().map(convert).collect()
        }
    }

    /// Position d'un objet absent du lot : lecture individuelle, qui rend l'erreur exacte de l'objet.
    fn position_alone(&self, entry: &Entry, t_tdb_s: f64) -> Result<UniversePos, WorldError> {
        let (rank, state) = self.local_state(entry.id, t_tdb_s)?;
        self.universe_position(rank, state.position_m)
    }

    /// Passe unique (D94, étape A) : les points sont évalués et convertis directement dans `test_mass_positions`
    /// (tampon de l'appelant, réécrit en place : aucun lot temporaire), les corps lus en série. Chaque position est
    /// calculée par la même expression que le lot, donc les mêmes bits. Rend `false`, sans rien garantir de `out`,
    /// dès qu'un objet est illisible ou qu'une région n'offre pas de lecteur direct : l'appelant refait alors l'image
    /// par le chemin du lot, qui garde l'ordre des erreurs et les objets omis.
    fn publish_direct(&self, direct: &DirectPlan, t_tdb_s: f64, out: &mut FrameState) -> bool {
        let Some(readers) = self
            .readers
            .iter()
            .zip(&self.plan.n_locals)
            .map(|(reader, n)| reader.position_reader(t_tdb_s, *n))
            .collect::<Option<Vec<_>>>()
        else {
            return false;
        };
        let regions = self.regions;
        let read = |rank: usize, local: usize| -> Option<UniversePos> {
            let position_m = (readers.get(rank)?)(local)?;
            regions[rank].universe_position(position_m).ok()
        };
        for &(k, rank, local) in &direct.bodies {
            let entry = &self.plan.entries[k];
            let (Some(position), Class::Body(sample)) = (read(rank, local), &entry.class) else {
                return false;
            };
            out.objects
                .push(body_sample(sample, entry, position, t_tdb_s));
        }
        let points = &direct.points;
        let slots = &mut out.test_mass_positions;
        // Réutilisation du tampon : au régime établi, la longueur est déjà bonne et rien n'est réécrit avant la passe.
        if slots.len() != points.len() {
            slots.resize(points.len(), position_placeholder());
        }
        let fill = |slots: &mut [UniversePos], points: &[(u32, u32)]| {
            for (slot, &(rank, local)) in slots.iter_mut().zip(points) {
                match read(rank as usize, local as usize) {
                    Some(p) => *slot = p,
                    None => return false,
                }
            }
            true
        };
        if points.len() >= PARALLEL_MIN_OBJECTS {
            slots
                .par_chunks_mut(DIRECT_CHUNK)
                .zip(points.par_chunks(DIRECT_CHUNK))
                .all(|(slots, points)| fill(slots, points))
        } else {
            fill(slots, points)
        }
    }

    /// Échantillonne les polynômes, ne coupe aucun pas : voir `World::publish_reporting`.
    ///
    /// # Errors
    /// L'instant n'est lisible pour aucun objet : le premier échec.
    pub(crate) fn publish_reporting(
        &self,
        t_tdb_s: f64,
        out: &mut FrameState,
    ) -> Result<Vec<(ObjectId, WorldError)>, WorldError> {
        out.t_tdb_s = t_tdb_s;
        out.objects.clear();
        out.fidelity_by_region.clear();
        out.fidelity_by_region.extend(
            self.regions
                .iter()
                .filter(|r| self.births.get(&r.id).is_none_or(|born| *born <= t_tdb_s))
                .map(|r| (r.id, r.fidelity)),
        );
        // Sans objet créé, tout lisible : une seule passe (étape A) ; sinon, ou au premier échec, le lot.
        if self.creations.is_empty()
            && let Some(direct) = &self.plan.direct
        {
            if self.publish_direct(direct, t_tdb_s, out) {
                return Ok(Vec::new());
            }
            out.objects.clear();
        }
        // Chemin du lot : il repart d'un tampon vide (le chemin direct, lui, réécrit en place sans effacer).
        out.test_mass_positions.clear();
        let batches = self.region_batches(t_tdb_s);
        let positions = self.converted(&batches);
        // Sans objet créé par un événement, `created_after` ne peut pas être vrai.
        let plain = self.creations.is_empty();
        out.test_mass_positions.reserve(self.plan.entries.len());
        let (mut sampled, mut omitted) = (0_usize, Vec::new());
        for (entry, position) in self.plan.entries.iter().zip(positions) {
            // Un objet ajouté par un événement après `t_tdb_s` n'existe pas encore à cet instant (ADR-0022, preuve 9).
            if !plain && self.created_after(entry.id, t_tdb_s) {
                continue;
            }
            let position = match position {
                Some(p) => p,
                None => match self.position_alone(entry, t_tdb_s) {
                    Ok(p) => p,
                    Err(e) => {
                        omitted.push((entry.id, e));
                        continue;
                    }
                },
            };
            match &entry.class {
                Class::Point => out.test_mass_positions.push(position),
                Class::CreatedPoint(sample) => {
                    out.test_mass_positions.push(position);
                    out.objects.push(ObjectSample {
                        position,
                        ..ObjectSample::clone(sample)
                    });
                }
                Class::Body(sample) => out
                    .objects
                    .push(body_sample(sample, entry, position, t_tdb_s)),
                Class::UnknownCategory(category) => {
                    omitted.push((
                        entry.id,
                        model_error(ModelError::UnknownCategory(category.clone())),
                    ));
                    continue;
                }
            }
            sampled += 1;
        }
        if sampled == 0 && !omitted.is_empty() {
            return Err(omitted.swap_remove(0).1);
        }
        Ok(omitted)
    }
}

// ---------------------------------------------------------------------------------------------------------
// Vue de publication

/// Copie logique immuable du monde à un instant de l'hôte, lisible sans le verrou du monde (`Send + Sync`).
///
/// Une vue se lit comme la région dont elle vient : les masses-tests sont lisibles de [`Self::earliest_readable_tdb_s`]
/// jusqu'à l'instant validé, le corps massif peut courir plus loin (voir `RegionReadView`) ; [`Self::time_tdb_s`] est
/// l'instant du monde. Une lecture hors de la fenêtre échoue ou omet l'objet, exactement comme le monde au moment de
/// la prise.
pub struct PublishView {
    time_tdb_s: f64,
    earliest_readable_tdb_s: Option<f64>,
    grid_epoch_tdb_s: f64,
    store: ObjectStore,
    regions: Arc<Vec<Region>>,
    views: Vec<Arc<dyn RegionReadView>>,
    /// Les mêmes lecteurs, prêts pour `Reading` (construits une fois : une lecture ne crée aucun tableau, M2 de la revue du lot 1e).
    readers: Vec<ViewRead>,
    creations: BTreeMap<ObjectId, Option<f64>>,
    births: BTreeMap<RegionId, f64>,
    stats: SnapshotStats,
    plan: Arc<ReadPlan>,
    /// Systèmes de lunes vivants `(planète, lunes)` à la prise (TX-10).
    systems: Vec<(ObjectId, Vec<ObjectId>)>,
}

const fn assert_send_sync<T: Send + Sync>() {}
const _: () = assert_send_sync::<PublishView>();

/// Ce que `World::publication_view` prend sous le verrou du monde pour construire une [`PublishView`].
pub(crate) struct ViewParts {
    pub(crate) time_tdb_s: f64,
    pub(crate) earliest_readable_tdb_s: Option<f64>,
    pub(crate) grid_epoch_tdb_s: f64,
    pub(crate) store: ObjectStore,
    pub(crate) regions: Arc<Vec<Region>>,
    pub(crate) views: Vec<Arc<dyn RegionReadView>>,
    pub(crate) creations: BTreeMap<ObjectId, Option<f64>>,
    pub(crate) births: BTreeMap<RegionId, f64>,
    pub(crate) stats: SnapshotStats,
    pub(crate) plan: Arc<ReadPlan>,
    pub(crate) systems: Vec<(ObjectId, Vec<ObjectId>)>,
}

impl PublishView {
    /// Pris par `World::publication_view`, sous le verrou du monde.
    pub(crate) fn new(parts: ViewParts) -> Self {
        Self {
            time_tdb_s: parts.time_tdb_s,
            earliest_readable_tdb_s: parts.earliest_readable_tdb_s,
            grid_epoch_tdb_s: parts.grid_epoch_tdb_s,
            store: parts.store,
            regions: parts.regions,
            readers: parts
                .views
                .iter()
                .map(|v| ViewRead(Arc::clone(v)))
                .collect(),
            views: parts.views,
            creations: parts.creations,
            births: parts.births,
            stats: parts.stats,
            plan: parts.plan,
            systems: parts.systems,
        }
    }

    /// Lecture des états à `t_tdb_s` pour l'aperçu et l'évaluation du créateur : le `states` d'un `EventContext`.
    pub fn states_at(&self, t_tdb_s: f64) -> ViewStates<'_> {
        ViewStates {
            view: self,
            t_tdb_s,
        }
    }

    /// Modèle de pôle du corps dessiné.
    pub(crate) fn pole_of(&self, id: ObjectId) -> Option<&IauPole> {
        let k = self.plan.entries.binary_search_by_key(&id, |e| e.id).ok()?;
        self.plan.entries[k].pole.as_deref()
    }

    pub(crate) fn live_systems(&self) -> &[(ObjectId, Vec<ObjectId>)] {
        &self.systems
    }

    pub(crate) fn with_reading<T>(&self, f: impl FnOnce(&Reading<'_, ViewRead>) -> T) -> T {
        f(&Reading {
            store: &self.store,
            regions: &self.regions,
            readers: &self.readers,
            plan: &self.plan,
            creations: &self.creations,
            births: &self.births,
            grid_epoch_tdb_s: self.grid_epoch_tdb_s,
        })
    }

    /// Instant du monde à la prise de la vue, s TDB.
    pub fn time_tdb_s(&self) -> f64 {
        self.time_tdb_s
    }

    /// Plus ancien instant lisible dans toutes les régions à la prise (`World::earliest_readable_tdb_s`) ; `None` : pas
    /// de limite.
    pub fn earliest_readable_tdb_s(&self) -> Option<f64> {
        self.earliest_readable_tdb_s
    }

    /// Magasin d'objets à la prise (copie `Arc`).
    pub fn objects(&self) -> &ObjectStore {
        &self.store
    }

    pub fn regions(&self) -> &[Region] {
        &self.regions
    }

    /// Mesure des snapshots à la prise (`run.json`).
    pub fn snapshot_stats(&self) -> SnapshotStats {
        self.stats
    }

    /// Comme `World::publish`, sur la vue.
    ///
    /// # Errors
    /// Voir `World::publish`.
    pub fn publish(&self, t_tdb_s: f64, out: &mut FrameState) -> Result<(), WorldError> {
        self.publish_reporting(t_tdb_s, out).map(|_| ())
    }

    /// Comme `World::publish_reporting`, sur la vue : mêmes bits, sans le verrou du monde.
    ///
    /// # Errors
    /// Voir `World::publish_reporting`.
    pub fn publish_reporting(
        &self,
        t_tdb_s: f64,
        out: &mut FrameState,
    ) -> Result<Vec<(ObjectId, WorldError)>, WorldError> {
        self.with_reading(|r| r.publish_reporting(t_tdb_s, out))
    }

    /// Comme `World::state_at`, sur la vue.
    pub fn state_at(&self, id: ObjectId, t_tdb_s: f64) -> Option<SelectedState> {
        self.with_reading(|r| r.state_at(id, t_tdb_s))
    }

    /// Comme `World::state_of` : état à l'instant du monde à la prise.
    pub fn state_of(&self, id: ObjectId) -> Option<SelectedState> {
        self.state_at(id, self.time_tdb_s)
    }

    /// Octets que la vue COPIE à chaque prise (ADR-0028 I5) : elle-même et les copies des vues de région (anneau,
    /// indices locaux). Le plan de lecture ([`Self::plan_bytes`]) et la sortie dense ([`Self::shared_bytes`]) sont
    /// partagés par `Arc`.
    pub fn bytes(&self) -> usize {
        // Boucles, pas `sum` : D4 interdit `sum` et `reduce` dans un fichier qui contient `par_` (diagnostic ici).
        let mut bytes = std::mem::size_of::<Self>() + self.creations.len() * 24;
        for view in &self.views {
            bytes += view.bytes();
        }
        bytes
    }

    /// Octets du plan de lecture, partagé par toutes les vues tant que le magasin et l'index ne changent pas.
    pub fn plan_bytes(&self) -> usize {
        self.plan.bytes()
    }

    /// Octets de sortie dense des masses-tests que la vue partage avec le propagateur (compté deux fois si on additionne
    /// aux octets du propagateur) : ce qu'elle retient de plus quand le propagateur a élagué ou remplacé un bloc.
    pub fn shared_bytes(&self) -> usize {
        let mut bytes = 0;
        for view in &self.views {
            bytes += view.shared_bytes();
        }
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pandora_data::subsystem_bodies::Pole;
    use pandora_model::{
        Category, EventId, MessageKey, Object, PropertySpec, Provenance, RegionId, RenderHint,
    };

    struct Massive;

    impl Category for Massive {
        fn id(&self) -> CategoryId {
            CategoryId::new("massive-test")
        }
        fn label(&self) -> MessageKey {
            MessageKey::from_static("massive-test")
        }
        fn properties(&self) -> &[PropertySpec] {
            &[]
        }
        fn dynamics_role(&self) -> DynamicsRole {
            DynamicsRole::Massive
        }
        fn render_hint(&self, _: &Object) -> RenderHint {
            RenderHint::Sphere { texture: None }
        }
    }

    fn object(id: u64, horizons_id: Option<&str>) -> Object {
        Object {
            id: ObjectId(id),
            category: CategoryId::new("massive-test"),
            name: "Earth".into(),
            horizons_id: horizons_id.map(str::to_owned),
            region: RegionId(0),
            provenance: Provenance::Created { event: EventId(0) },
            state_provenance: Provenance::Created { event: EventId(0) },
            properties: Default::default(),
        }
    }

    /// Lot 3g : seul un corps NON créé, dont le numéro Horizons a des éléments, reçoit un modèle d'orientation ; un objet créé
    /// (même s'il portait le numéro de la Terre, par un fichier de scénario ou de partie) et un objet sans élément n'en ont pas.
    #[test]
    fn only_a_real_body_with_elements_gets_an_orientation_model() {
        let categories = CategoryRegistry::new().register(Arc::new(Massive)).unwrap();
        let store = ObjectStore::empty()
            .with_objects(
                vec![
                    object(1, Some("399")),
                    object(2, Some("399")),
                    object(3, Some("1234")),
                    object(4, None),
                ],
                &categories,
            )
            .unwrap();
        let earth = Pole {
            alpha0_deg_poly: [0.0; 3],
            delta0_deg_poly: [90.0, 0.0, 0.0],
            angles: Vec::new(),
            alpha_sin_terms_deg: Vec::new(),
            delta_cos_terms_deg: Vec::new(),
            pm_deg_poly: Some([190.147, 360.985_623_5, 0.0]),
            pm_sin_terms_deg: Vec::new(),
            source: 1,
            origin: "test".into(),
        };
        let table = OrientationTable::from_poles([("399", &earth)]).unwrap();
        let index: BTreeMap<ObjectId, (usize, usize)> = (1..=4)
            .map(|i| (ObjectId(i), (0, usize::try_from(i).unwrap() - 1)))
            .collect();
        let plan = ReadPlan::build(&store, &categories, &table, &index, vec![4], |id| {
            id == ObjectId(2)
        });
        let has_pole: Vec<bool> = plan.entries.iter().map(|e| e.pole.is_some()).collect();
        assert_eq!(has_pole, [true, false, false, false]);
        // Sans table : personne.
        let bare = ReadPlan::build(
            &store,
            &categories,
            &OrientationTable::empty(),
            &index,
            vec![4],
            |_| false,
        );
        assert!(bare.entries.iter().all(|e| e.pole.is_none()));
    }
}
