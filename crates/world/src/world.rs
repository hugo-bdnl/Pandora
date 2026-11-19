//! Façade `World` (lots P7, P3, P4, P5, P6, P8 en chaîne).
//!
//! Lot P7 : magasin d'objets + régions indépendantes (ADR-0013) : une région = une origine `UniversePos`, un niveau
//! de fidélité, un propagateur, la liste de ses objets (indice local = rang dans `RegionSlot::locals`). Le monde
//! avance toutes les régions jusqu'au même instant, dans l'ordre de `RegionId` ; aucune région ne lit l'état d'une
//! autre (aucune force entre régions en E1.1), d'où l'indépendance bit à bit d'ENF-22.
//!
//! Lot P5a : le monde possède le journal d'événements (`log`), le curseur (`applied`), les statuts et les compteurs
//! monotones ; `advance_to` applique chaque événement à son instant exact (`world_events.rs`, ADR-0021 et ADR-0022).
//! Les scénarios (`from_scenario`, `to_scenario`, lot P8b) sont dans `world_scenario.rs`. Le temps et les snapshots
//! (lot P4 : retour arrière, saut de date, cadence des snapshots) sont dans `time_travel.rs`.

use std::collections::BTreeMap;
use std::sync::Arc;

use pandora_coords::UniversePos;
use pandora_coords::glam::{DQuat, DVec3};
use pandora_data::testmasses::TestMassIndex;
use pandora_data::{FIRST_RUNTIME_OBJECT_ID, InitialConditions};
use pandora_events::{EventKey, EventLog, Registries, Report};
use pandora_model::{
    CategoryId, CategoryRegistry, DynamicsRole, EventId, Fidelity, FileDigest, ModelError,
    ObjectId, ObjectStore, Region, RegionId, SelectedState, StateVector, keys,
};
use rayon::prelude::*;
use sha2::{Digest, Sha256};

use crate::error::WorldError;
use crate::event_status::{EventStatus, SkipReason};
use crate::frame_state::{FrameState, ObjectSample};
use crate::region::nbody::default_step_params;
use crate::region::{NBodyRegion, RegionPropagator, invalid};
use crate::snapshots::{SnapshotPolicy, SnapshotRing, WorldSnapshot};
use crate::solar_build::{SolarBuild, solar_initial_conditions};
use pandora_sim::constants::DEFAULT_EPS;
use pandora_sim::{ForceKernel, ForceModel, Ias15, Ias15Config};

/// Région du système solaire (ADR-0013 §1).
pub const SOLAR_SYSTEM_REGION: RegionId = RegionId(0);

#[derive(Debug, Clone)]
pub struct WorldConfig {
    pub snapshot_policy: SnapshotPolicy,
    pub threads: usize,
}

/// Ancre rejouable du monde (ADR-0027 points 2 et 10, A-40) : date et régions de la construction, ou du dernier saut. Une
/// partie chargée la conserve (son ancre de retour arrière est l'instant chargé, pas celle-ci) ; `to_scenario` l'exporte.
#[derive(Debug, Clone)]
pub struct Origin {
    pub t0_tdb_s: f64,
    pub regions: Arc<Vec<Region>>,
}

/// Une région avec son propagateur et ses objets, tels que `World::from_parts` les assemble.
pub struct RegionSlot {
    pub region: Region,
    pub propagator: Box<dyn RegionPropagator>,
    /// `locals[i]` est l'objet d'indice local `i` pour `RegionPropagator::state`.
    pub locals: Vec<ObjectId>,
}

/// Un corps d'une région à construire : état à l'ancre et grandeurs lues dans le magasin.
#[derive(Debug, Clone, PartialEq)]
pub struct RegionBody {
    pub id: ObjectId,
    pub role: DynamicsRole,
    pub state: StateVector,
    /// 0 si l'objet n'a pas de GM (masse-test, objet statique).
    pub gm_m3_per_s2: f64,
    /// 0 si l'objet n'a pas de rayon.
    pub radius_m: f64,
}

/// Entrée de construction d'une région dynamique par `World::new_with_factory` (le lot P3 y branche `NBodyRegion`).
/// `bodies` est dans l'ordre des indices locaux : **l'étoile primaire est à l'indice 0** (modele-dynamique.md,
/// règle 1 du primaire), les autres corps suivent dans l'ordre de `InitialConditions::objects`.
#[derive(Debug, Clone, PartialEq)]
pub struct RegionBuild {
    pub t0_tdb_s: f64,
    pub grid_epoch_tdb_s: f64,
    pub primary: Option<ObjectId>,
    pub bodies: Vec<RegionBody>,
    /// Le terme 1PN du primaire est actif tant qu'il existe (modele-dynamique.md).
    pub solar_1pn: bool,
    /// Catégories à rôle de masse-test du registre : celles d'un objet qu'un `AddObject` peut ajouter à la région.
    pub test_mass_categories: Vec<CategoryId>,
}

pub(crate) struct Engine {
    pub(crate) propagator: Box<dyn RegionPropagator>,
    /// Partagé par `Arc` avec les snapshots (ADR-0021 règle 3) : un événement qui ajoute ou retire un objet en fait une
    /// copie (`Arc::make_mut`), les snapshots antérieurs gardent l'ancienne.
    pub(crate) locals: Arc<Vec<ObjectId>>,
}

/// Magasin, régions + propagateurs, journal, snapshots, registres.
pub struct World {
    pub(crate) categories: CategoryRegistry,
    /// Registres complets (types d'événements) : utilisés par le lot P5.
    pub(crate) registries: Option<Arc<Registries>>,
    pub(crate) store: ObjectStore,
    /// Parallèle à `engines`, dans l'ordre strictement croissant des `RegionId`.
    pub(crate) regions: Arc<Vec<Region>>,
    pub(crate) engines: Vec<Engine>,
    /// Objet -> (rang de la région, indice local). Recalculé depuis `engines[..].locals` ([`Self::rebuild_index`]), jamais
    /// sauvegardé dans un snapshot.
    pub(crate) index: BTreeMap<ObjectId, (usize, usize)>,
    pub(crate) time_tdb_s: f64,
    pub(crate) cfg: WorldConfig,
    /// Snapshots (ADR-0015) : l'ancre est l'état de construction.
    pub(crate) snapshots: SnapshotRing,
    /// Index du jeu de masses-tests dont le monde a été construit (`World::new_solar`) : `jump_to` recrée les
    /// masses-tests à la date cible depuis lui. `None` : monde construit sans index (pas de reconstruction possible).
    pub(crate) test_mass_index: Option<Arc<TestMassIndex>>,
    /// Nœud de la grille Horizons auquel `state_provenance` décrit l'état (ADR-0020) : `init.grid_epoch_tdb_s`, posé à
    /// la construction (`t0_tdb_s` pour un monde assemblé par `from_parts`). Distinct de `anchor_tdb_s()` (T0, borne du
    /// retour arrière). Constant : un retour arrière ne le change pas, un `Jump` reconstruit le monde.
    pub(crate) grid_epoch_tdb_s: f64,
    /// Empreintes SHA-256 des fichiers de `data/` lus à la construction (`InitialConditions::digests`, éphémérides de la
    /// dérivation des masses-tests comprises, sans doublon de chemin). Vide pour un monde assemblé par `from_parts`.
    /// Constantes : un `Jump` reconstruit le monde, donc les renouvelle ; hors des snapshots et du hachage.
    pub(crate) data_digests: Vec<FileDigest>,
    /// Journal d'événements du monde (ADR-0021 règle 1) : passé et futur planifié. Hors des snapshots et du hachage D7 :
    /// c'est une entrée de l'état, pas un état. `Rewind` ne le change pas ; seuls `submit`, `cancel` et `jump_to` le font.
    pub(crate) log: EventLog,
    /// Clé du dernier événement traité (appliqué ou ignoré) : le curseur du journal. Dans les snapshots.
    pub(crate) applied: Option<EventKey>,
    /// Statut des événements traités, par `EventId` ; absent = en attente. Hors des snapshots : à la restauration, ceux de
    /// clé > `applied` sont effacés.
    pub(crate) statuses: BTreeMap<EventId, EventStatus>,
    /// Objet créé à l'exécution -> événement qui l'a créé (`AddObject` appliqué). Comme `statuses`, hors des snapshots et
    /// élagué avec eux : sert à omettre un objet des images antérieures à sa création, sans lire sa provenance.
    pub(crate) creations: BTreeMap<ObjectId, EventId>,
    /// Compteurs monotones : jamais restaurés par un snapshot, ni par un retour arrière (ADR-0021 règle 7).
    pub(crate) next_event_id: u64,
    pub(crate) next_seq: u64,
    pub(crate) next_runtime_object_id: u64,
    /// Compteur des `seq` des événements de simulation (ADR-0023 point 4), ajouté à `SIMULATION_SEQ_BASE` : monotone,
    /// jamais restauré par un snapshot, un retour arrière ni un rejeu.
    pub(crate) next_simulation_seq: u64,
    /// Ancre rejouable (A-40) : celle de la construction, renouvelée par un saut, conservée par une partie chargée.
    pub(crate) origin: Origin,
}

#[derive(Debug, Clone, Default)]
pub struct AdvanceReport {
    pub applied: Vec<EventId>,
    pub reports: Vec<(EventId, Report)>,
    pub contacts: Vec<EventId>,
    /// Événements devenus inapplicables, avec leur raison (ADR-0021 règle 6) : ils restent au journal.
    pub skipped: Vec<(EventId, SkipReason)>,
}

/// Position d'une masse-test du jeu (point sans allocation) lue dans les lots de régions ; `None` pour tout autre cas
/// (corps, objet absent du lot ou de l'index, catégorie inconnue) : l'appelant relit alors l'objet par le chemin général.
/// Fonction des seuls arguments : appelée en parallèle, jamais sur `World` (ses propagateurs ne sont pas `Sync`).
fn fast_point<'a>(
    index: &BTreeMap<ObjectId, (usize, usize)>,
    categories: &'a CategoryRegistry,
    batches: &[Vec<Option<UniversePos>>],
    object: &pandora_model::Object,
    role_cache: &mut Option<RoleCache<'a>>,
) -> Option<UniversePos> {
    let &(rank, local) = index.get(&object.id)?;
    let position = (*batches.get(rank)?.get(local)?)?;
    let is_test_mass = match role_cache {
        Some((id, _, is_test_mass)) if *id == object.category => *is_test_mass,
        _ => {
            let category = categories.get(&object.category)?;
            let is_test_mass = category.dynamics_role() == DynamicsRole::TestMass;
            *role_cache = Some((object.category.clone(), category, is_test_mass));
            is_test_mass
        }
    };
    is_test_mass.then_some(position)
}

/// Nombre d'objets d'une région à partir duquel `publish_reporting` répartit la lecture sur le pool rayon global (en deçà,
/// le réveil des fils coûte plus que le calcul).
pub(crate) const PARALLEL_MIN_OBJECTS: usize = 2048;

/// Dernière catégorie lue par `publish_reporting` : identifiant, catégorie et rôle masse-test.
type RoleCache<'a> = (CategoryId, &'a dyn pandora_model::Category, bool);

/// Un objet échantillonné : point (masse-test, avec son échantillon d'objet si un événement l'a créée) ou corps dessiné.
enum Sampled {
    Point(UniversePos, Option<ObjectSample>),
    Body(ObjectSample),
}

fn model_error(e: ModelError) -> WorldError {
    WorldError::Model(e)
}

impl World {
    pub fn new(
        reg: Arc<Registries>,
        init: InitialConditions,
        solar_system_origin: UniversePos,
        cfg: WorldConfig,
    ) -> Result<Self, WorldError> {
        let shards = cfg.threads;
        let mut world = Self::new_with_factory(
            reg.categories.clone(),
            init,
            solar_system_origin,
            cfg,
            move |build| solar_nbody_region(build, shards),
        )?;
        world.registries = Some(reg);
        Ok(world)
    }

    /// Constructeur de production (lot P4b) : le monde du système solaire à `t0_tdb_s` avec ses 14 corps massifs et les
    /// masses-tests de `build.test_masses`, par le chemin unique de [`solar_initial_conditions`] (le même que
    /// `jump_to`). `progress` : voir [`solar_initial_conditions`] ; rappelé avec 1 une fois le monde construit.
    ///
    /// # Errors
    /// Celles de [`solar_initial_conditions`] et de [`Self::new_with_factory`] (catégorie `test_mass` absente du
    /// registre : `UnknownCategory`).
    pub fn new_solar(
        reg: Arc<Registries>,
        build: &SolarBuild<'_>,
        t0_tdb_s: f64,
        progress: &mut dyn FnMut(f64),
    ) -> Result<Self, WorldError> {
        let mut world =
            Self::new_solar_with_categories(reg.categories.clone(), build, t0_tdb_s, progress)?;
        world.registries = Some(reg);
        Ok(world)
    }

    /// Comme [`Self::new_solar`] avec un registre de catégories seul (tests et outils sans registres d'événements).
    ///
    /// # Errors
    /// Voir [`Self::new_solar`].
    pub fn new_solar_with_categories(
        categories: CategoryRegistry,
        build: &SolarBuild<'_>,
        t0_tdb_s: f64,
        progress: &mut dyn FnMut(f64),
    ) -> Result<Self, WorldError> {
        let shards = build.cfg.threads;
        let init = solar_initial_conditions(
            build.root,
            build.ds,
            build.test_masses.as_deref(),
            t0_tdb_s,
            shards,
            progress,
        )?;
        let mut world = Self::new_with_factory(
            categories,
            init,
            build.origin,
            build.cfg.clone(),
            move |region| solar_nbody_region(region, shards),
        )?;
        world.test_mass_index = build.test_masses.clone();
        progress(1.0);
        Ok(world)
    }

    /// Empreintes des fichiers de données lus pour construire ce monde (P8b0) : sources, corps, éphémérides, et pour un
    /// monde avec masses-tests l'index, le `.bin` de l'année de T0 et les éphémérides de la dérivation. Vide pour un monde
    /// assemblé par `from_parts`.
    pub fn data_digests(&self) -> &[FileDigest] {
        &self.data_digests
    }

    /// Vrai si `jump_to` recrée les masses-tests (le monde a été construit avec un index) : le saut est alors long
    /// (dérivation des états de départ) et l'hôte annonce sa progression.
    pub fn rebuilds_test_masses(&self) -> bool {
        self.test_mass_index.is_some()
    }

    /// Construit le monde du système solaire (une région, niveau N-corps) : magasin validé par `categories`, primaire =
    /// premier corps massif de `init.objects` (le lot P2 place l'étoile primaire en tête), région 0 à
    /// `solar_system_origin`, propagateur fourni par `build` (`NBodyRegion` dès le lot P3).
    ///
    /// Erreur si l'état initial ou un objet est invalide, si le primaire n'a pas de GM strictement positif
    /// (`SimError::PrimaryWithoutMass`), si un objet n'est pas dans la région 0, ou si `build` échoue ou rend un
    /// propagateur incohérent (niveau, instant).
    pub fn new_with_factory(
        categories: CategoryRegistry,
        init: InitialConditions,
        solar_system_origin: UniversePos,
        cfg: WorldConfig,
        build: impl FnOnce(&RegionBuild) -> Result<Box<dyn RegionPropagator>, WorldError>,
    ) -> Result<Self, WorldError> {
        let t0 = init.t0_tdb_s;
        if !t0.is_finite() {
            return Err(WorldError::OutOfRange(t0));
        }
        let role_of = |o: &pandora_model::Object| {
            categories
                .get(&o.category)
                .map(|c| c.dynamics_role())
                .ok_or_else(|| model_error(ModelError::UnknownCategory(o.category.clone())))
        };
        let mut bodies = Vec::with_capacity(init.objects.len());
        for (o, state) in &init.objects {
            if o.region != SOLAR_SYSTEM_REGION {
                return Err(invalid(format!(
                    "objet {} hors de la région du système solaire",
                    o.id.0
                )));
            }
            let gm = o
                .properties
                .get(&pandora_model::PropertyKey::new(keys::GM))
                .map_or(0.0, |q| q.value_si);
            let radius = o
                .properties
                .get(&pandora_model::PropertyKey::new(keys::RADIUS))
                .map_or(0.0, |q| q.value_si);
            bodies.push(RegionBody {
                id: o.id,
                role: role_of(o)?,
                state: *state,
                gm_m3_per_s2: gm,
                radius_m: radius,
            });
        }
        // Primaire : `init.objects[0]` (règle 1 du primaire : jamais de réordonnancement silencieux, jamais déduit de
        // « le plus massif »). Des corps massifs sans primaire en tête sont refusés ; sans corps massif, pas de primaire.
        let primary = match bodies.first() {
            Some(first) if first.role == DynamicsRole::Massive => {
                let gm = first.gm_m3_per_s2;
                if !gm.is_finite() || gm <= 0.0 {
                    return Err(WorldError::Sim(pandora_sim::SimError::PrimaryWithoutMass));
                }
                Some(first.id)
            }
            _ if bodies.iter().any(|b| b.role == DynamicsRole::Massive) => {
                return Err(invalid(
                    "conditions initiales : l'étoile primaire doit être le premier objet",
                ));
            }
            _ => None,
        };
        let objects: Vec<_> = init.objects.iter().map(|(o, _)| o.clone()).collect();
        let store = ObjectStore::empty()
            .with_min_next_id(FIRST_RUNTIME_OBJECT_ID)
            .with_objects(objects, &categories)
            .map_err(model_error)?;
        let region_build = RegionBuild {
            t0_tdb_s: t0,
            grid_epoch_tdb_s: init.grid_epoch_tdb_s,
            primary,
            solar_1pn: primary.is_some(),
            bodies,
            test_mass_categories: categories
                .iter()
                .filter(|c| c.dynamics_role() == DynamicsRole::TestMass)
                .map(|c| c.id())
                .collect(),
        };
        let propagator = build(&region_build)?;
        let slot = RegionSlot {
            region: Region {
                id: SOLAR_SYSTEM_REGION,
                name: "solar-system".to_owned(),
                origin: solar_system_origin,
                fidelity: Fidelity::NBody,
                primary,
            },
            propagator,
            locals: region_build.bodies.iter().map(|b| b.id).collect(),
        };
        let mut world = Self::from_parts(categories, store, vec![slot], t0, cfg)?;
        world.grid_epoch_tdb_s = init.grid_epoch_tdb_s;
        world.data_digests = init.digests;
        Ok(world)
    }

    /// Assemble un monde depuis un magasin et des régions déjà construites (ENF-22 : régions de niveaux différents,
    /// système fictif).
    ///
    /// Le monde part à `t0_tdb_s` : c'est son ancre (retour arrière, `anchor_tdb_s`) et, faute de mieux,
    /// `grid_epoch_tdb_s`, le nœud de la grille Horizons auquel `state_provenance` décrit l'état (ADR-0020). Un appelant
    /// dont les états viennent d'une autre époque de grille (`World::new_with_factory`) l'écrase après coup ; ici il
    /// vaut donc T0 par défaut. Le journal est vide, les compteurs d'événements partent de zéro et celui des objets
    /// créés à l'exécution du prochain identifiant libre du magasin. Aucun registre d'événements : voir
    /// [`Self::with_registries`] (sans lui, `submit` est refusé).
    ///
    /// Vérifie la cohérence : régions en `RegionId` strictement croissants, niveau déclaré = niveau
    /// du propagateur, instant du propagateur = `t0_tdb_s`, primaire dans la région, chaque objet du magasin placé
    /// dans exactement une région (la sienne : `object.region`).
    pub fn from_parts(
        categories: CategoryRegistry,
        store: ObjectStore,
        slots: Vec<RegionSlot>,
        t0_tdb_s: f64,
        cfg: WorldConfig,
    ) -> Result<Self, WorldError> {
        Self::assemble(categories, store, slots, t0_tdb_s, cfg, true)
    }

    /// `from_parts` pour des propagateurs déjà restaurés d'une partie : ils portent déjà rayon et masse d'impact de
    /// leurs masses-tests, les réécrire enregistrerait des événements de bloc redondants (partie non idempotente).
    pub(crate) fn from_restored_parts(
        categories: CategoryRegistry,
        store: ObjectStore,
        slots: Vec<RegionSlot>,
        t0_tdb_s: f64,
        cfg: WorldConfig,
    ) -> Result<Self, WorldError> {
        Self::assemble(categories, store, slots, t0_tdb_s, cfg, false)
    }

    fn assemble(
        categories: CategoryRegistry,
        store: ObjectStore,
        slots: Vec<RegionSlot>,
        t0_tdb_s: f64,
        cfg: WorldConfig,
        sync_props: bool,
    ) -> Result<Self, WorldError> {
        if !t0_tdb_s.is_finite() {
            return Err(WorldError::OutOfRange(t0_tdb_s));
        }
        let mut regions = Vec::with_capacity(slots.len());
        let mut engines = Vec::with_capacity(slots.len());
        let mut index = BTreeMap::new();
        for (rank, slot) in slots.into_iter().enumerate() {
            let id = slot.region.id;
            if regions
                .last()
                .is_some_and(|previous: &Region| previous.id >= id)
            {
                return Err(invalid("régions : identifiants non strictement croissants"));
            }
            if slot.propagator.fidelity() != slot.region.fidelity {
                return Err(invalid(format!(
                    "région {} : niveau déclaré différent de celui du propagateur",
                    id.0
                )));
            }
            if slot.propagator.time_tdb_s() != t0_tdb_s {
                return Err(invalid(format!(
                    "région {} : instant du propagateur différent de celui du monde",
                    id.0
                )));
            }
            if slot
                .region
                .primary
                .is_some_and(|p| !slot.locals.contains(&p))
            {
                return Err(invalid(format!(
                    "région {} : primaire absent de ses objets",
                    id.0
                )));
            }
            if slot.propagator.fidelity() == Fidelity::Analytic {
                let declared = slot
                    .region
                    .primary
                    .and_then(|p| slot.locals.iter().position(|l| *l == p));
                if slot.propagator.primary_local() != declared || declared.is_none() {
                    return Err(invalid(format!(
                        "région {} : primaire de la région analytique différent de Region.primary",
                        id.0
                    )));
                }
            }
            for local in 0..slot.locals.len() {
                slot.propagator.state(local, t0_tdb_s).map_err(|e| {
                    invalid(format!(
                        "région {} : pas d'état pour l'indice local {local} ({e})",
                        id.0
                    ))
                })?;
            }
            for (local, object_id) in slot.locals.iter().enumerate() {
                let object = store
                    .get(*object_id)
                    .ok_or(model_error(ModelError::UnknownObject(*object_id)))?;
                if object.region != id {
                    return Err(invalid(format!(
                        "objet {} : région {} déclarée, placé dans la région {}",
                        object_id.0, object.region.0, id.0
                    )));
                }
                if index.insert(*object_id, (rank, local)).is_some() {
                    return Err(model_error(ModelError::DuplicateObject(*object_id)));
                }
            }
            regions.push(slot.region);
            engines.push(Engine {
                propagator: slot.propagator,
                locals: Arc::new(slot.locals),
            });
        }
        if let Some(orphan) = store.iter().find(|o| !index.contains_key(&o.id)) {
            return Err(invalid(format!(
                "objet {} placé dans aucune région",
                orphan.id.0
            )));
        }
        let regions = Arc::new(regions);
        let origin = Origin {
            t0_tdb_s,
            regions: Arc::clone(&regions),
        };
        let anchor = WorldSnapshot::new(
            t0_tdb_s,
            None,
            store.clone(),
            engines.iter().map(|e| Arc::clone(&e.locals)).collect(),
            Arc::clone(&regions),
            engines.iter().map(|e| e.propagator.snapshot()).collect(),
        );
        let snapshots = SnapshotRing::new(cfg.snapshot_policy, anchor);
        let next_runtime_object_id = store.next_id().0;
        let mut world = Self {
            categories,
            registries: None,
            store,
            regions,
            engines,
            index,
            time_tdb_s: t0_tdb_s,
            cfg,
            snapshots,
            test_mass_index: None,
            grid_epoch_tdb_s: t0_tdb_s,
            data_digests: Vec::new(),
            log: EventLog::empty(),
            applied: None,
            statuses: BTreeMap::new(),
            creations: BTreeMap::new(),
            next_event_id: 0,
            next_seq: 0,
            next_runtime_object_id,
            next_simulation_seq: 0,
            origin,
        };
        // Les masses-tests déjà au magasin (rayon, masse d'impact) : le propagateur détecte leurs contacts (C4).
        if sync_props {
            for rank in 0..world.engines.len() {
                world.sync_contact_props(rank)?;
            }
        }
        Ok(world)
    }

    /// Branche les registres d'événements d'un monde assemblé sans eux (`from_parts`, `new_with_factory`,
    /// `new_solar_with_categories`). Les catégories du monde ne changent pas.
    #[must_use]
    pub fn with_registries(mut self, reg: Arc<Registries>) -> Self {
        self.registries = Some(reg);
        self
    }

    /// Recalcule `index` depuis `locals` de chaque région.
    pub(crate) fn rebuild_index(&mut self) {
        self.index = self
            .engines
            .iter()
            .enumerate()
            .flat_map(|(rank, e)| {
                e.locals
                    .iter()
                    .enumerate()
                    .map(move |(local, id)| (*id, (rank, local)))
            })
            .collect();
    }

    pub fn time_tdb_s(&self) -> f64 {
        self.time_tdb_s
    }

    /// Ancre rejouable : date et régions de la construction ou du dernier saut (A-40).
    pub fn origin(&self) -> &Origin {
        &self.origin
    }

    /// Clé du dernier événement traité à l'ancre de retour arrière : tout événement de clé <= est historique (il reste
    /// visible, mais ne s'annule plus, ADR-0027 point 10). `None` : monde construit, aucun événement historique.
    pub fn history_until(&self) -> Option<EventKey> {
        self.snapshots.anchor_applied()
    }

    pub fn objects(&self) -> &ObjectStore {
        &self.store
    }

    pub fn regions(&self) -> &[Region] {
        &self.regions
    }

    /// État de l'objet dans le repère de sa région à l'instant `t_tdb_s`.
    pub(crate) fn local_state(
        &self,
        id: ObjectId,
        t_tdb_s: f64,
    ) -> Result<(usize, StateVector), WorldError> {
        let &(rank, local) = self
            .index
            .get(&id)
            .ok_or(model_error(ModelError::UnknownObject(id)))?;
        Ok((rank, self.engines[rank].propagator.state(local, t_tdb_s)?))
    }

    fn universe_position(
        &self,
        rank: usize,
        position_m: [f64; 3],
    ) -> Result<UniversePos, WorldError> {
        self.regions[rank]
            .universe_position(position_m)
            .map_err(|e| invalid(format!("position hors de la plage de l'univers : {e}")))
    }

    /// Vrai si l'objet `id` a été créé par un événement (`AddObject` appliqué) d'époque postérieure à `t_tdb_s` : il
    /// n'existe pas encore à cet instant. Lu dans `creations` (l'événement créateur), jamais dans la provenance : un
    /// objet ajouté avec une autre provenance se comporte de même.
    fn created_after(&self, id: ObjectId, t_tdb_s: f64) -> bool {
        self.creations
            .get(&id)
            .and_then(|event| self.log.get(*event))
            .is_some_and(|e| e.epoch_tdb_s > t_tdb_s)
    }

    /// Panneau de l'objet (EF-10) à l'instant courant : position dans l'univers, état par rapport au primaire de sa
    /// région (par rapport à l'origine de la région s'il n'en a pas), distance à ce primaire, provenance de l'état à
    /// l'ancre et modèle de la région. `None` si l'objet est inconnu ou si son état n'est pas calculable.
    pub fn state_of(&self, id: ObjectId) -> Option<SelectedState> {
        self.state_at(id, self.time_tdb_s)
    }

    /// Comme [`Self::state_of`] à l'instant `t_tdb_s`, lu dans les polynômes retenus (même chemin que `publish`) : le
    /// panneau d'objet et l'image montrent le même instant, celui de la date affichée, même quand le monde est en
    /// avance. `None` si l'instant n'est pas encore produit ou n'est plus retenu (l'appelant se replie alors sur
    /// l'instant courant et le signale).
    pub fn state_at(&self, id: ObjectId, t_tdb_s: f64) -> Option<SelectedState> {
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
            model: self.engines[rank].propagator.model(),
        })
    }

    /// Échantillonne les polynômes, ne coupe aucun pas.
    ///
    /// Remplit `out` en place (tampon réutilisé d'une image à l'autre : seule mutation en place du module, hors des
    /// propagateurs). Objets par `ObjectId` croissant ; les masses-tests vont dans `test_mass_positions`. Voir
    /// [`Self::publish_reporting`] pour les objets omis.
    ///
    /// # Errors
    /// L'instant n'est lisible pour aucun objet (pas encore produit ou déjà élagué, non fini) : le premier échec.
    pub fn publish(&self, t_tdb_s: f64, out: &mut FrameState) -> Result<(), WorldError> {
        self.publish_reporting(t_tdb_s, out).map(|_| ())
    }

    /// Comme [`Self::publish`], et rend les objets omis avec leur raison. Un objet qui n'existe pas encore à `t_tdb_s`
    /// (créé par un événement postérieur) est omis sans raison. Un objet dont l'état n'est pas lisible est omis et
    /// signalé, sans faire échouer l'image entière : l'échec n'est rendu que si AUCUN objet n'a pu être échantillonné
    /// (l'instant lui-même est indisponible).
    ///
    /// # Errors
    /// Voir [`Self::publish`].
    pub fn publish_reporting(
        &self,
        t_tdb_s: f64,
        out: &mut FrameState,
    ) -> Result<Vec<(ObjectId, WorldError)>, WorldError> {
        out.t_tdb_s = t_tdb_s;
        out.objects.clear();
        out.test_mass_positions.clear();
        out.fidelity_by_region.clear();
        out.fidelity_by_region
            .extend(self.regions.iter().map(|r| (r.id, r.fidelity)));
        // D93 : un objet est lu une fois, dans un lot par région (`RegionPropagator::positions_into`, puis conversion en
        // position d'univers) ; une région dont le lot échoue (un seul objet illisible) retombe sur la lecture objet par
        // objet, qui isole l'omission.
        let batches = self.region_batches(t_tdb_s);
        // Sans objet créé par un événement, ni `created_after` ni `creations.contains_key` ne peuvent être vrais.
        let plain = self.creations.is_empty();
        let mut role_cache: Option<RoleCache<'_>> = None;
        out.test_mass_positions.reserve(self.store.len());
        let objects: Vec<&pandora_model::Object> = self.store.iter().collect();
        // Cas courant (aucun objet créé par un événement) : les masses-tests du jeu, des points sans allocation, sont
        // résolues en parallèle (le coût est dans les accès mémoire, un objet par ligne de cache) ; `None` renvoie
        // l'objet au chemin général ci-dessous, qui rend le corps ou l'erreur exacte.
        let fast = if plain && objects.len() >= PARALLEL_MIN_OBJECTS {
            let (index, categories, batches) = (&self.index, &self.categories, &batches);
            objects
                .par_iter()
                .map_init(
                    || None,
                    |cache, object| fast_point(index, categories, batches, object, cache),
                )
                .collect()
        } else {
            Vec::new()
        };
        let (mut sampled, mut omitted) = (0_usize, Vec::new());
        for (rank_in_store, object) in objects.iter().copied().enumerate() {
            if let Some(Some(position)) = fast.get(rank_in_store) {
                out.test_mass_positions.push(*position);
                sampled += 1;
                continue;
            }
            // Un objet ajouté par un événement après `t_tdb_s` n'existe pas encore à cet instant (ADR-0022, preuve 9).
            if !plain && self.created_after(object.id, t_tdb_s) {
                continue;
            }
            let located = self.index.get(&object.id).copied();
            match self.sample_object(object, t_tdb_s, located, &batches, plain, &mut role_cache) {
                Ok(Sampled::Point(position, created)) => {
                    out.test_mass_positions.push(position);
                    out.objects.extend(created);
                }
                Ok(Sampled::Body(sample)) => out.objects.push(sample),
                Err(e) => {
                    omitted.push((object.id, e));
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

    /// Lot de chaque région à `t_tdb_s` : positions d'univers dans l'ordre des indices locaux. `None` : l'objet (ou sa
    /// conversion) est illisible, `sample_object` relit alors l'objet seul et rend son erreur exacte.
    fn region_batches(&self, t_tdb_s: f64) -> Vec<Vec<Option<UniversePos>>> {
        self.engines
            .iter()
            .zip(self.regions.iter())
            .map(|(engine, region)| {
                let local = engine
                    .propagator
                    .positions_into(t_tdb_s, engine.locals.len());
                let convert =
                    |p: &Option<[f64; 3]>| p.and_then(|p| region.universe_position(p).ok());
                if local.len() >= PARALLEL_MIN_OBJECTS {
                    local.par_iter().map(convert).collect()
                } else {
                    local.iter().map(convert).collect()
                }
            })
            .collect()
    }

    /// Position d'univers de l'objet : dans le lot de sa région s'il y est, sinon lecture individuelle (qui rend
    /// l'erreur exacte de l'objet).
    fn position_of(
        &self,
        id: ObjectId,
        t_tdb_s: f64,
        located: Option<(usize, usize)>,
        batches: &[Vec<Option<UniversePos>>],
    ) -> Result<(usize, UniversePos), WorldError> {
        if let Some((rank, local)) = located
            && let Some(batch) = batches.get(rank)
            && let Some(Some(position)) = batch.get(local)
        {
            return Ok((rank, *position));
        }
        let (rank, state) = self.local_state(id, t_tdb_s)?;
        Ok((rank, self.universe_position(rank, state.position_m)?))
    }

    fn sample_object<'a>(
        &'a self,
        object: &pandora_model::Object,
        t_tdb_s: f64,
        located: Option<(usize, usize)>,
        batches: &[Vec<Option<UniversePos>>],
        plain: bool,
        role_cache: &mut Option<RoleCache<'a>>,
    ) -> Result<Sampled, WorldError> {
        let (_, position) = self.position_of(object.id, t_tdb_s, located, batches)?;
        // Les objets se suivent par catégorie : la dernière recherche est réutilisée (même résultat que `get`).
        let (category, is_test_mass) = match role_cache {
            Some((id, category, is_test_mass)) if *id == object.category => {
                (*category, *is_test_mass)
            }
            _ => {
                let category = self.categories.get(&object.category).ok_or_else(|| {
                    model_error(ModelError::UnknownCategory(object.category.clone()))
                })?;
                let is_test_mass = category.dynamics_role() == DynamicsRole::TestMass;
                *role_cache = Some((object.category.clone(), category, is_test_mass));
                (category, is_test_mass)
            }
        };
        // Une masse-test créée par un événement est aussi un objet de l'image (marqueur EF-11, sélection par clic) ;
        // celles du jeu de données restent de simples points (aucune allocation par objet).
        if is_test_mass && (plain || !self.creations.contains_key(&object.id)) {
            return Ok(Sampled::Point(position, None));
        }
        let radius_m = object
            .properties
            .get(&pandora_model::PropertyKey::new(keys::RADIUS))
            .map_or(0.0, |q| q.value_si);
        let sample = ObjectSample {
            id: object.id,
            position,
            radius_m,
            orientation: DQuat::IDENTITY,
            category: object.category.clone(),
            horizons_id: object.horizons_id.clone(),
            hint: category.render_hint(object),
        };
        Ok(if is_test_mass {
            Sampled::Point(position, Some(sample))
        } else {
            Sampled::Body(sample)
        })
    }

    /// Hachage d'une région : niveau, origine, primaire, objets et état du propagateur (ENF-22 : deux mondes dont
    /// une région est identique donnent le même hachage pour elle, quelles que soient les autres régions).
    pub fn region_hash(&self, id: RegionId) -> Option<[u8; 32]> {
        let rank = self.regions.iter().position(|r| r.id == id)?;
        let (region, engine) = (&self.regions[rank], &self.engines[rank]);
        let mut h = Sha256::new();
        h.update(b"pandora-region/1");
        h.update(region.id.0.to_le_bytes());
        h.update([match region.fidelity {
            Fidelity::NBody => 0_u8,
            Fidelity::Analytic => 1,
            Fidelity::Frozen => 2,
        }]);
        for c in region.origin.cell {
            h.update(c.to_le_bytes());
        }
        for v in region.origin.offset_m.to_array() {
            h.update(v.to_bits().to_le_bytes());
        }
        h.update(region.primary.map_or(u64::MAX, |p| p.0).to_le_bytes());
        h.update((engine.locals.len() as u64).to_le_bytes());
        for id in engine.locals.iter() {
            h.update(id.0.to_le_bytes());
        }
        engine.propagator.hash_into(&mut h);
        Some(h.finalize().into())
    }

    /// Hachage de l'état du monde (D7) : instant, hachage de chaque région dans l'ordre de `RegionId`, puis les
    /// objets du magasin (identifiant, catégorie, nom, grandeurs par clé). La provenance n'y entre pas (elle est
    /// comparée par valeurs sérialisées, ENF-24).
    pub fn state_hash(&self) -> [u8; 32] {
        let mut h = Sha256::new();
        h.update(b"pandora-world/1");
        h.update(self.time_tdb_s.to_bits().to_le_bytes());
        for region in self.regions.iter() {
            if let Some(digest) = self.region_hash(region.id) {
                h.update(digest);
            }
        }
        for o in self.store.iter() {
            h.update(o.id.0.to_le_bytes());
            h.update((o.category.0.len() as u64).to_le_bytes());
            h.update(o.category.0.as_bytes());
            h.update((o.name.len() as u64).to_le_bytes());
            h.update(o.name.as_bytes());
            h.update(o.region.0.to_le_bytes());
            h.update((o.properties.len() as u64).to_le_bytes());
            for (key, q) in &o.properties {
                h.update((key.0.len() as u64).to_le_bytes());
                h.update(key.0.as_bytes());
                h.update(q.value_si.to_bits().to_le_bytes());
            }
        }
        h.finalize().into()
    }
}

/// Branchement du propagateur N-corps du système solaire : `NBodyRegion<Ias15>` construit depuis `RegionBuild`
/// (corps massifs intégrés de l'ancre à T0, masses-tests propagées sur leurs polynômes, grille ancrée en T0).
/// `shards` est le nombre de fils des masses-tests (`WorldConfig::threads`) : le résultat n'en dépend pas.
pub fn solar_nbody_region(
    build: &RegionBuild,
    shards: usize,
) -> Result<Box<dyn RegionPropagator>, WorldError> {
    let integrator = Ias15::new(Ias15Config {
        encounter_limiter: true,
        ..Ias15Config::default()
    })
    .map_err(WorldError::Sim)?;
    let forces = ForceModel {
        kernel: ForceKernel::Pairwise,
        solar_1pn: build.solar_1pn,
    };
    let params = default_step_params(build.grid_epoch_tdb_s, DEFAULT_EPS);
    let region = NBodyRegion::new(build, integrator, forces, params, shards)?;
    Ok(Box::new(region))
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
