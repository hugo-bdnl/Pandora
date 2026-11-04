//! Façade `World` (lots P7, P3, P4, P5, P6, P8 en chaîne).
//!
//! Lot P7 : magasin d'objets + régions indépendantes (ADR-0013) : une région = une origine `UniversePos`, un niveau
//! de fidélité, un propagateur, la liste de ses objets (indice local = rang dans `RegionSlot::locals`). Le monde
//! avance toutes les régions jusqu'au même instant, dans l'ordre de `RegionId` ; aucune région ne lit l'état d'une
//! autre (aucune force entre régions en E1.1), d'où l'indépendance bit à bit d'ENF-22.
//!
//! Les méthodes des lots suivants (événements P5, scénarios P8) restent `unimplemented!()`. Le temps et les snapshots
//! (lot P4 : retour arrière, saut de date, cadence des snapshots) sont dans `time_travel.rs`.
#![expect(unused_variables)]

use std::collections::BTreeMap;
use std::sync::Arc;

use pandora_coords::UniversePos;
use pandora_coords::glam::{DQuat, DVec3};
use pandora_data::testmasses::TestMassIndex;
use pandora_data::{DataRoot, DataSet, FIRST_RUNTIME_OBJECT_ID, InitialConditions};
use pandora_events::{EventKind, Registries, Report};
use pandora_model::{
    CategoryId, CategoryRegistry, DynamicsRole, EventId, Fidelity, ModelError, ObjectId,
    ObjectStore, Region, RegionId, SelectedState, StateVector, keys,
};
use pandora_scenario::Scenario;
use sha2::{Digest, Sha256};

use crate::error::WorldError;
use crate::frame_state::{FrameState, ObjectSample};
use crate::region::nbody::default_step_params;
use crate::region::{NBodyRegion, RegionPropagator, check_advance, invalid};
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
    pub(crate) locals: Vec<ObjectId>,
}

/// Magasin, régions + propagateurs, journal, snapshots, registres.
pub struct World {
    pub(crate) categories: CategoryRegistry,
    /// Registres complets (types d'événements) : utilisés par le lot P5.
    pub(crate) registries: Option<Arc<Registries>>,
    pub(crate) store: ObjectStore,
    /// Parallèle à `engines`, dans l'ordre strictement croissant des `RegionId`.
    pub(crate) regions: Vec<Region>,
    pub(crate) engines: Vec<Engine>,
    /// Objet -> (rang de la région, indice local).
    index: BTreeMap<ObjectId, (usize, usize)>,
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
}

#[derive(Debug, Clone)]
pub struct AdvanceReport {
    pub applied: Vec<EventId>,
    pub reports: Vec<(EventId, Report)>,
    pub contacts: Vec<EventId>,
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
        Ok(world)
    }

    /// Assemble un monde depuis un magasin et des régions déjà construites (ENF-22 : régions de niveaux différents,
    /// système fictif). Vérifie la cohérence : régions en `RegionId` strictement croissants, niveau déclaré = niveau
    /// du propagateur, instant du propagateur = `t0_tdb_s`, primaire dans la région, chaque objet du magasin placé
    /// dans exactement une région (la sienne : `object.region`).
    pub fn from_parts(
        categories: CategoryRegistry,
        store: ObjectStore,
        slots: Vec<RegionSlot>,
        t0_tdb_s: f64,
        cfg: WorldConfig,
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
                locals: slot.locals,
            });
        }
        if let Some(orphan) = store.iter().find(|o| !index.contains_key(&o.id)) {
            return Err(invalid(format!(
                "objet {} placé dans aucune région",
                orphan.id.0
            )));
        }
        let anchor = WorldSnapshot::new(
            t0_tdb_s,
            store.clone(),
            engines.iter().map(|e| e.propagator.snapshot()).collect(),
        );
        let snapshots = SnapshotRing::new(cfg.snapshot_policy, anchor);
        Ok(Self {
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
        })
    }

    /// EF-31.
    pub fn from_scenario(
        reg: Arc<Registries>,
        root: &DataRoot,
        ds: &DataSet,
        s: &Scenario,
        cfg: WorldConfig,
    ) -> Result<Self, WorldError> {
        unimplemented!("lot P8")
    }

    pub fn to_scenario(&self) -> Scenario {
        unimplemented!("lot P8")
    }

    pub fn time_tdb_s(&self) -> f64 {
        self.time_tdb_s
    }

    /// Avance toutes les régions jusqu'à `t_tdb_s`, dans l'ordre de `RegionId`. Erreur si `t_tdb_s` n'est pas fini
    /// ou précède l'instant courant (le retour en arrière passe par `rewind_to`, `time_travel.rs`).
    ///
    /// Lot P7 : ni événement appliqué (lot P5) ni contact converti en événement (lot P6) ; le rapport est vide. Si un
    /// propagateur échoue, les régions déjà avancées restent à `t_tdb_s` : l'appelant restaure un snapshot (P4).
    pub fn advance_to(&mut self, t_tdb_s: f64) -> Result<AdvanceReport, WorldError> {
        check_advance(self.time_tdb_s, t_tdb_s)?;
        for engine in &mut self.engines {
            engine.propagator.advance_to(t_tdb_s)?;
        }
        self.time_tdb_s = t_tdb_s;
        Ok(AdvanceReport {
            applied: Vec::new(),
            reports: Vec::new(),
            contacts: Vec::new(),
        })
    }

    pub fn submit(
        &mut self,
        kind: EventKind,
        epoch_tdb_s: f64,
        payload: serde_json::Value,
    ) -> Result<EventId, WorldError> {
        unimplemented!("lot P5")
    }

    /// EF-15.
    pub fn cancel(&mut self, id: EventId) -> Result<(), WorldError> {
        unimplemented!("lot P5")
    }

    pub fn objects(&self) -> &ObjectStore {
        &self.store
    }

    pub fn regions(&self) -> &[Region] {
        &self.regions
    }

    /// État de l'objet dans le repère de sa région à l'instant `t_tdb_s`.
    fn local_state(&self, id: ObjectId, t_tdb_s: f64) -> Result<(usize, StateVector), WorldError> {
        let &(rank, local) = self
            .index
            .get(&id)
            .ok_or(model_error(ModelError::UnknownObject(id)))?;
        Ok((rank, self.engines[rank].propagator.state(local, t_tdb_s)?))
    }

    fn universe_position(
        &self,
        rank: usize,
        state: &StateVector,
    ) -> Result<UniversePos, WorldError> {
        self.regions[rank]
            .universe_position(state.position_m)
            .map_err(|e| invalid(format!("position hors de la plage de l'univers : {e}")))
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
        let (rank, state) = self.local_state(id, t).ok()?;
        let object = self.store.get(id)?;
        let reference = match self.regions[rank].primary {
            Some(primary) => self.local_state(primary, t).ok()?.1,
            None => StateVector {
                position_m: [0.0; 3],
                velocity_m_per_s: [0.0; 3],
            },
        };
        let heliocentric = StateVector {
            position_m: [0, 1, 2].map(|k| state.position_m[k] - reference.position_m[k]),
            velocity_m_per_s: [0, 1, 2]
                .map(|k| state.velocity_m_per_s[k] - reference.velocity_m_per_s[k]),
        };
        let distance_to_sun_m = DVec3::from_array(heliocentric.position_m).length();
        Some(SelectedState {
            position: self.universe_position(rank, &state).ok()?,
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
    /// propagateurs). Objets par `ObjectId` croissant ; les masses-tests vont dans `test_mass_positions`.
    pub fn publish(&self, t_tdb_s: f64, out: &mut FrameState) -> Result<(), WorldError> {
        out.t_tdb_s = t_tdb_s;
        out.objects.clear();
        out.test_mass_positions.clear();
        out.fidelity_by_region.clear();
        out.fidelity_by_region
            .extend(self.regions.iter().map(|r| (r.id, r.fidelity)));
        for object in self.store.iter() {
            let (rank, state) = self.local_state(object.id, t_tdb_s)?;
            let position = self.universe_position(rank, &state)?;
            let category = self
                .categories
                .get(&object.category)
                .ok_or_else(|| model_error(ModelError::UnknownCategory(object.category.clone())))?;
            if category.dynamics_role() == DynamicsRole::TestMass {
                out.test_mass_positions.push(position);
                continue;
            }
            let radius_m = object
                .properties
                .get(&pandora_model::PropertyKey::new(keys::RADIUS))
                .map_or(0.0, |q| q.value_si);
            out.objects.push(ObjectSample {
                id: object.id,
                position,
                radius_m,
                orientation: DQuat::IDENTITY,
                category: object.category.clone(),
                horizons_id: object.horizons_id.clone(),
                hint: category.render_hint(object),
            });
        }
        Ok(())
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
        for id in &engine.locals {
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
        for region in &self.regions {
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
    let integrator = Ias15::new(Ias15Config::default()).map_err(WorldError::Sim)?;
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
