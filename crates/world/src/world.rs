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
use std::sync::{Arc, Mutex};

use pandora_coords::UniversePos;
use pandora_data::testmasses::TestMassIndex;
use pandora_data::{FIRST_RUNTIME_OBJECT_ID, InitialConditions};
use pandora_events::{EventKey, EventLog, Registries, Report};
use pandora_model::{
    CategoryId, CategoryRegistry, DynamicsRole, EventId, Fidelity, FileDigest, ModelError, Object,
    ObjectId, ObjectStore, Region, RegionId, SelectedState, StateVector, keys,
};
use sha2::{Digest, Sha256};

use crate::error::WorldError;
use crate::event_status::{EventStatus, SkipReason};
use crate::frame_state::FrameState;
use crate::orientation::OrientationTable;
use crate::publish_view::{LiveRead, PublishView, ReadPlan, Reading, ViewParts};
use crate::region::nbody::default_step_params;
use crate::region::{NBodyRegion, RegionPropagator, invalid};
use crate::snapshots::{SnapshotPolicy, SnapshotRing, WorldSnapshot};
use crate::solar_build::{SolarBuild, solar_initial_conditions_of};
use crate::time::check_sim_range_tdb_s;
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
    /// Corps aplatis de la région (J2 / J4, lot 1b d'E1.2), indices de l'état massif ; `None` : aucun terme zonal (scène
    /// d'E1.1, régions de test). Construit par [`crate::zonal::zonal_field_for`].
    pub zonal: Option<Arc<pandora_sim::ZonalField>>,
    /// Sous-systèmes planétocentriques (lot 1d d'E1.2, ADR-0029) : les barycentres remplacent les planètes à lunes dans
    /// `bodies`. `None` : région d'un seul bloc (scène d'E1.1, régions de test, chemin de référence).
    pub systems: Option<Arc<crate::solar_systems::SystemsBuild>>,
    /// Planètes aplaties SANS système vivant (Terre, Mars, Mercure ; lot 1h) : leur ellipsoïde de collision, tenu par la région
    /// que des sous-systèmes existent ou non. Vide : aucune forme (scène d'E1.1, régions de test).
    pub flat_planets: Arc<Vec<crate::solar_systems::FlatPlanet>>,
    /// Forces non gravitationnelles des visiteurs réels, par objet (§ 3.1) ; vide : gravité seule.
    pub non_gravity: Vec<(ObjectId, pandora_sim::testmass::NonGravity)>,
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
    /// Corps aplatis du jeu de données (J2 / J4, lot 1b d'E1.2) : vide dans la scène d'E1.1. Constantes sourcées, non
    /// recalculées après un événement ; lues par `zonal_constants`, `zonal_pole` et les reconstructions de région.
    pub(crate) oblate: Arc<Vec<pandora_data::OblateBody>>,
    /// Constantes des sous-systèmes planétocentriques (lot 1d d'E1.2) ; `None` : un seul bloc (scène d'E1.1, tests).
    pub(crate) systems: Option<Arc<crate::solar_systems::SystemsContext>>,
    /// Planètes aplaties sans système (lot 1h) : transmises aux régions reconstruites (niveau, saut, chargement).
    pub(crate) flat_planets: Arc<Vec<crate::solar_systems::FlatPlanet>>,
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
    /// Prochain `RegionId` d'une région créée (ADR-0030 point 2) : monotone, jamais restauré.
    pub(crate) next_region_id: u32,
    /// Ancre rejouable (A-40) : celle de la construction, renouvelée par un saut, conservée par une partie chargée.
    pub(crate) origin: Origin,
    /// Plan de lecture du magasin et de l'index (ADR-0028) : calculé à la demande, effacé par `invalidate_read_plan`.
    /// Hors des snapshots et du hachage.
    pub(crate) read_plan: Mutex<Option<Arc<ReadPlan>>>,
    /// Éléments de rotation de chaque corps du jeu de données (lot 3g d'E1.2, D136) : lus par le plan de lecture pour publier
    /// l'orientation à l'instant de l'image. Constantes sourcées, hors des snapshots, du hachage et des événements ; vide pour
    /// un monde assemblé sans jeu de données (tous les corps en identité).
    pub(crate) orientations: Arc<OrientationTable>,
    /// Avance longue en cours (ADR-0033 § 3) ; `None` hors de sa période.
    pub(crate) suspension: Option<Arc<crate::world_suspend::Suspension>>,
    /// Fin de l'avance longue effacée par le dernier retour arrière, pour la notice (TX-32).
    pub(crate) erased_advance: Option<f64>,
    /// Le monde au départ de la partie (ou au dernier chargement), pour le rapport de système à la demande (EF-66).
    /// Lecture : hors des snapshots, du hachage et de la partie enregistrée.
    pub(crate) system_baseline: Option<Arc<pandora_events::SystemSnapshot>>,
    /// Effets déclarés des événements appliqués (absorbé, détruit, rompu), même statut hors état que la base.
    pub(crate) system_fates: BTreeMap<EventId, Vec<(ObjectId, pandora_events::BodyFate)>>,
}

#[derive(Debug, Clone, Default)]
pub struct AdvanceReport {
    pub applied: Vec<EventId>,
    pub reports: Vec<(EventId, Report)>,
    pub contacts: Vec<EventId>,
    /// Événements devenus inapplicables, avec leur raison (ADR-0021 règle 6) : ils restent au journal.
    pub skipped: Vec<(EventId, SkipReason)>,
}

fn model_error(e: ModelError) -> WorldError {
    WorldError::Model(e)
}

/// Ce que la construction du système solaire embarque au-delà des corps massifs et du catalogue.
#[derive(Debug, Clone, Copy)]
struct Parts {
    subsystems: bool,
    visitors: bool,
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
        Self::new_solar_inner(
            categories,
            build,
            t0_tdb_s,
            progress,
            Parts {
                subsystems: true,
                visitors: true,
            },
            Vec::new(),
            None,
        )
    }

    /// Le monde qu'un scénario rejoue : sans les visiteurs réels quand le monde exporté ne les avait pas (scénario
    /// d'avant E2.2a, PO-5), son état restant alors celui d'alors au bit près.
    pub(crate) fn new_solar_replayed(
        reg: Arc<Registries>,
        build: &SolarBuild<'_>,
        t0_tdb_s: f64,
        progress: &mut dyn FnMut(f64),
        with_visitors: bool,
    ) -> Result<Self, WorldError> {
        let mut world = Self::new_solar_inner(
            reg.categories.clone(),
            build,
            t0_tdb_s,
            progress,
            Parts {
                subsystems: true,
                visitors: with_visitors,
            },
            Vec::new(),
            None,
        )?;
        world.registries = Some(reg);
        Ok(world)
    }

    /// Comme [`Self::new_solar_single_block`] (UN SEUL bloc, sans sous-système) avec des objets de plus dans la région, ajoutés AUX
    /// conditions initiales de `build` : mode de mesure « scène de charge » du produit (lot 4c d'E1.2, ENF-26), jamais le démarrage
    /// normal. Un seul bloc parce que le schéma planétocentrique P-B des masses-tests refuse plus de 64 corps massifs
    /// (`crates/sim/src/testmass/pb.rs`, `validate`) : 300 corps massifs et des sous-systèmes ne coexistent pas. `extras` suit l'ordre
    /// exigé par la région :
    /// les corps massifs d'abord, puis les masses-tests ; leurs identifiants ne doivent entrer en collision ni avec les corps de
    /// `data/` ni avec ceux de `build.test_masses`. Un `jump_to` ultérieur reconstruit le monde SANS eux.
    ///
    /// # Errors
    /// Voir [`Self::new_solar`] ; un objet de `extras` invalide ou en double est refusé comme à la construction.
    pub fn new_solar_with_extras(
        reg: Arc<Registries>,
        build: &SolarBuild<'_>,
        t0_tdb_s: f64,
        progress: &mut dyn FnMut(f64),
        extras: Vec<(Object, StateVector)>,
    ) -> Result<Self, WorldError> {
        let mut world = Self::new_solar_inner(
            reg.categories.clone(),
            build,
            t0_tdb_s,
            progress,
            Parts {
                subsystems: false,
                visitors: true,
            },
            extras,
            None,
        )?;
        world.registries = Some(reg);
        Ok(world)
    }

    /// Fiction réservée aux tests des dates lointaines (CA-214, CA-215), jamais le produit : le monde de [`Self::new_solar`]
    /// aux états de `data_t0_tdb_s`, DATÉ `epoch_tdb_s`. L'origine reste `data_t0_tdb_s` (plage de départ), la partie
    /// enregistrée reste donc lisible ; atteindre la même date en calculant prendrait environ une heure avec les lunes.
    ///
    /// # Errors
    /// Voir [`Self::new_solar`] ; `OutOfRange` : `epoch_tdb_s` hors de la plage de simulation.
    #[doc(hidden)]
    pub fn new_solar_relabelled(
        reg: Arc<Registries>,
        build: &SolarBuild<'_>,
        data_t0_tdb_s: f64,
        epoch_tdb_s: f64,
    ) -> Result<Self, WorldError> {
        check_sim_range_tdb_s(epoch_tdb_s)?;
        let mut world = Self::new_solar_inner(
            reg.categories.clone(),
            build,
            data_t0_tdb_s,
            &mut |_| {},
            Parts {
                subsystems: true,
                visitors: true,
            },
            Vec::new(),
            Some(epoch_tdb_s),
        )?;
        world.origin.t0_tdb_s = data_t0_tdb_s;
        // La région est déjà construite ; le fichier de partie, lui, n'admet aucune ancre après l'origine.
        world.grid_epoch_tdb_s = data_t0_tdb_s;
        world.registries = Some(reg);
        Ok(world)
    }

    /// Comme [`Self::new_solar`] mais en UN SEUL bloc de 26 corps (sans sous-système) : le chemin d'avant le lot 1d d'E1.2,
    /// conservé comme référence indépendante (CA-106 : trajectoires comparées à celles d'un bloc parti du même état ;
    /// ENF-05 : débit comparé à celui du bloc) et pour les tests qui ne portent pas sur les lunes.
    ///
    /// # Errors
    /// Voir [`Self::new_solar`].
    pub fn new_solar_single_block(
        reg: Arc<Registries>,
        build: &SolarBuild<'_>,
        t0_tdb_s: f64,
        progress: &mut dyn FnMut(f64),
    ) -> Result<Self, WorldError> {
        let mut world = Self::new_solar_inner(
            reg.categories.clone(),
            build,
            t0_tdb_s,
            progress,
            Parts {
                subsystems: false,
                visitors: true,
            },
            Vec::new(),
            None,
        )?;
        world.registries = Some(reg);
        Ok(world)
    }

    /// [`Self::new_solar_single_block`] avec un registre de catégories seul (tests de la construction de référence).
    ///
    /// # Errors
    /// Voir [`Self::new_solar`].
    pub fn new_solar_single_block_with_categories(
        categories: CategoryRegistry,
        build: &SolarBuild<'_>,
        t0_tdb_s: f64,
        progress: &mut dyn FnMut(f64),
    ) -> Result<Self, WorldError> {
        Self::new_solar_inner(
            categories,
            build,
            t0_tdb_s,
            progress,
            Parts {
                subsystems: false,
                visitors: true,
            },
            Vec::new(),
            None,
        )
    }

    fn new_solar_inner(
        categories: CategoryRegistry,
        build: &SolarBuild<'_>,
        t0_tdb_s: f64,
        progress: &mut dyn FnMut(f64),
        parts: Parts,
        extras: Vec<(Object, StateVector)>,
        relabel_tdb_s: Option<f64>,
    ) -> Result<Self, WorldError> {
        let shards = build.cfg.threads;
        let mut init = solar_initial_conditions_of(
            build.root,
            build.ds,
            build.test_masses.as_deref(),
            t0_tdb_s,
            shards,
            progress,
            parts.visitors,
        )?;
        init.objects.extend(extras);
        if let Some(epoch_tdb_s) = relabel_tdb_s {
            // L'ancre suit T0 : la région intègre de l'ancre à T0 en gardant ses polynômes, soit 10 000 ans et toute la
            // mémoire si l'ancre restait à la date des données.
            init.grid_epoch_tdb_s += epoch_tdb_s - init.t0_tdb_s;
            init.t0_tdb_s = epoch_tdb_s;
        }
        // Sous-systèmes (lot 1d, ADR-0029) : les planètes à lunes membres sont portées par leur barycentre. Absents du jeu de
        // données (scène d'E1.1) : un seul bloc, comme avant.
        let systems_ctx = if parts.subsystems {
            crate::solar_systems::systems_context(build.ds)?
        } else {
            None
        };
        // Formes des planètes aplaties sans système : celles du contexte COMPLET des données, que `subsystems` soit demandé ou non
        // (un monde à un seul bloc garde la Terre, Mars et Mercure aplaties ; Jupiter à Neptune y restent sphériques, comme dans
        // le monde rechargé de son fichier, qui lit le même contexte).
        let flat_planets = crate::solar_systems::flat_planets_for(
            build.ds,
            crate::solar_systems::systems_context(build.ds)?.as_deref(),
        )?;
        let region_flat = Arc::clone(&flat_planets);
        let systems_build = systems_ctx
            .as_ref()
            .map(|ctx| crate::solar_systems::systems_build(ctx, &init).map(Arc::new))
            .transpose()?;
        let mut world = Self::new_with_factory(
            categories,
            init,
            build.origin,
            build.cfg.clone(),
            move |region| {
                let mut with_systems = region.clone();
                with_systems.systems.clone_from(&systems_build);
                with_systems.flat_planets = region_flat;
                solar_nbody_region(&with_systems, shards)
            },
        )?;
        world.systems = systems_ctx;
        world.flat_planets = flat_planets;
        world.set_orientations(Arc::new(OrientationTable::from_dataset(build.ds)?));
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
        let zonal = crate::zonal::zonal_field_for(&bodies, &init.oblate)?;
        let region_build = RegionBuild {
            flat_planets: Default::default(),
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
            zonal,
            systems: None,
            non_gravity: crate::visitors::non_gravity_of(
                init.objects.iter().map(|(o, _)| o),
                primary.and_then(|id| store.get(id)),
            ),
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
        world.oblate = Arc::new(init.oblate);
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
        let next_region_id = regions.last().map_or(1, |r| r.id.0.saturating_add(1));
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
            oblate: Arc::new(Vec::new()),
            systems: None,
            flat_planets: Arc::default(),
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
            next_region_id,
            origin,
            read_plan: Mutex::new(None),
            orientations: Arc::default(),
            suspension: None,
            erased_advance: None,
            system_baseline: None,
            system_fates: BTreeMap::new(),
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

    /// Les constantes des sous-systèmes d'un monde construit par `new_with_factory` avec une région à sous-systèmes (lot 1d
    /// d'E1.2) : requises pour journaliser une dissolution et pour restaurer les snapshots qui en portent.
    #[must_use]
    pub fn with_systems_context(mut self, ctx: Arc<crate::solar_systems::SystemsContext>) -> Self {
        self.flat_planets = Arc::clone(&ctx.flat_planets);
        self.systems = Some(ctx);
        self
    }

    /// Recalcule `index` depuis `locals` de chaque région.
    pub(crate) fn rebuild_index(&mut self) {
        self.invalidate_read_plan();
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

    /// Fils réellement employés par le noyau massif, maximum sur les régions (1 : séquentiel) : diagnostic et tests, sans
    /// effet sur la simulation (lot 0 d'E2.1).
    pub fn massive_force_threads(&self) -> usize {
        self.engines
            .iter()
            .map(|e| e.propagator.massive_force_threads())
            .max()
            .unwrap_or(1)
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

    /// Lecture du monde (chemin unique avec `PublishView`, voir `publish_view.rs`) : la région vivante est la source.
    fn with_reading<T>(
        &self,
        plan: Arc<ReadPlan>,
        f: impl FnOnce(&Reading<'_, LiveRead<'_>>) -> T,
    ) -> T {
        let readers: Vec<LiveRead<'_>> = self
            .engines
            .iter()
            .map(|e| LiveRead(e.propagator.as_ref()))
            .collect();
        let creations = self.creation_epochs();
        let births = self.region_births();
        f(&Reading {
            store: &self.store,
            regions: &self.regions,
            readers: &readers,
            plan: &plan,
            creations: &creations,
            births: &births,
            grid_epoch_tdb_s: self.grid_epoch_tdb_s,
        })
    }

    /// Objets créés par un événement, avec l'époque de l'événement créateur (`None` : absent du journal).
    pub(crate) fn creation_epochs(&self) -> BTreeMap<ObjectId, Option<f64>> {
        self.creations
            .iter()
            .map(|(id, event)| (*id, self.log.get(*event).map(|e| e.epoch_tdb_s)))
            .collect()
    }

    /// Plan de lecture du magasin et de l'index courants : calculé une fois, gardé jusqu'à `invalidate_read_plan`.
    pub(crate) fn read_plan(&self) -> Arc<ReadPlan> {
        let mut cache = self
            .read_plan
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(plan) = cache.as_ref() {
            return Arc::clone(plan);
        }
        let plan = Arc::new(self.build_read_plan());
        *cache = Some(Arc::clone(&plan));
        plan
    }

    /// Comme `read_plan`, et en profil de test vérifie qu'un plan gardé est celui qu'on calculerait maintenant : un oubli
    /// d'`invalidate_read_plan` à une mutation du magasin, de l'index ou des objets créés échoue ici. Appelé par
    /// `publish_reporting` et `publication_view` (pas par `state_at`, appelé par objet).
    fn checked_read_plan(&self) -> Arc<ReadPlan> {
        let plan = self.read_plan();
        debug_assert!(*plan == self.build_read_plan(), "plan de lecture périmé");
        plan
    }

    /// Pose les éléments de rotation du jeu de données (construction et chargement) ; le plan de lecture les porte.
    pub(crate) fn set_orientations(&mut self, orientations: Arc<OrientationTable>) {
        self.orientations = orientations;
        self.invalidate_read_plan();
    }

    fn build_read_plan(&self) -> ReadPlan {
        ReadPlan::build(
            &self.store,
            &self.categories,
            &self.orientations,
            &self.index,
            self.engines.iter().map(|e| e.locals.len()).collect(),
            |id| self.creations.contains_key(&id),
        )
    }

    /// À appeler à toute mutation du magasin, de l'index, des listes locales ou des objets créés.
    pub(crate) fn invalidate_read_plan(&mut self) {
        *self
            .read_plan
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    }

    /// Vue de publication immuable du monde à son état présent (ADR-0028, D94), à prendre sous le verrou du monde entre
    /// deux opérations complètes : lisible sans ce verrou, depuis un autre fil, elle rend les bits que `publish_reporting`
    /// et `state_at` rendent maintenant. `None` si une région n'a pas de vue (`RegionPropagator::read_view`).
    pub fn publication_view(&self) -> Option<Arc<PublishView>> {
        let views = self
            .engines
            .iter()
            .map(|e| e.propagator.read_view())
            .collect::<Option<Vec<_>>>()?;
        Some(Arc::new(PublishView::new(ViewParts {
            time_tdb_s: self.time_tdb_s,
            earliest_readable_tdb_s: self.earliest_readable_tdb_s(),
            grid_epoch_tdb_s: self.grid_epoch_tdb_s,
            store: self.store.clone(),
            regions: Arc::clone(&self.regions),
            views,
            creations: self.creation_epochs(),
            births: self.region_births(),
            stats: self.snapshots.stats(),
            plan: self.checked_read_plan(),
            systems: self.live_moon_systems(),
        })))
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
        self.with_reading(self.read_plan(), |r| r.state_at(id, t_tdb_s))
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
        self.with_reading(self.checked_read_plan(), |r| {
            r.publish_reporting(t_tdb_s, out)
        })
    }

    /// Nombre de sous-systèmes planétocentriques vivants de la région `id` (lot 1d d'E1.2, diagnostic) ; `None` : région inconnue.
    pub fn live_subsystems(&self, id: RegionId) -> Option<usize> {
        let rank = self.regions.iter().position(|r| r.id == id)?;
        Some(self.engines[rank].propagator.live_subsystems())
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
