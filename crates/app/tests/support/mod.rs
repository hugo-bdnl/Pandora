//! Scène réelle des tests du lot U3d : données de `data/`, registres de `content::builtin()`, monde à 14 corps (ou avec
//! l'échantillon de masses-tests), et une `UiView` construite comme le produit la construit (`product.rs::run_ui`).

#![allow(dead_code)]

use std::path::Path;
use std::sync::Arc;

use pandora_app::product_events::{EventsCache, tdb_of_text};
use pandora_app::product_ui::utc_of;
use pandora_content::builtin;
use pandora_data::DataRoot;
use pandora_data::DataSet;
use pandora_events::Registries;
use pandora_model::galactic::solar_system_origin;
use pandora_model::{ObjectId, ObjectStore, Region, SelectedState, Selection};
use pandora_navigation::CameraModeRequest;
use pandora_sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2;
use pandora_ui::{ScaleMode, UiView};
use pandora_world::{HostHandle, SnapshotPolicy, SolarBuild, World, WorldConfig, spawn};

/// 2026-01-01 00:00:00 TDB (date de départ du produit).
pub const T0_TDB_S: f64 = 820_497_600.0;
pub const SUN: ObjectId = ObjectId(0);
pub const EARTH: ObjectId = ObjectId(3);
pub const MOON: ObjectId = ObjectId(4);
pub const MARS: ObjectId = ObjectId(5);

pub struct Fixture {
    pub root: DataRoot,
    pub data: Arc<DataSet>,
    pub registries: Arc<Registries>,
    pub planet_masses: pandora_ui::PlanetMasses,
    pub map_coverages: pandora_ui::MapCoverages,
    pub moon_names: pandora_ui::MoonNames,
    pub body_names: pandora_ui::BodyNames,
}

impl Fixture {
    pub fn load() -> Self {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let root = pandora_data::locate_root(Some(&dir), Path::new(".")).expect("racine");
        let data = Arc::new(pandora_data::load(&root).expect("données"));
        let registries = Arc::new(builtin().expect("registres"));
        Self {
            root,
            planet_masses: pandora_ui::planet_masses(&data),
            map_coverages: pandora_ui::MapCoverages::new(),
            moon_names: pandora_ui::moon_names(&data),
            body_names: pandora_ui::body_names(&data),
            data,
            registries,
        }
    }

    /// Comme [`Self::load`], avec les visiteurs interstellaires réels, comme le produit.
    pub fn load_with_visitors() -> Self {
        let base = Self::load();
        let data = pandora_data::load(&base.root)
            .expect("données")
            .with_visitors(&base.root)
            .expect("visiteurs");
        let data = Arc::new(data);
        Self {
            body_names: pandora_ui::body_names(&data),
            data,
            ..base
        }
    }

    /// Monde du produit (`ProductSource::new`) : 14 corps, et l'échantillon (ou le jeu) de masses-tests si demandé.
    pub fn world(&self, with_test_masses: bool) -> World {
        self.world_at(with_test_masses, T0_TDB_S)
    }

    /// Comme [`Self::world`], départ à `t0_tdb_s`.
    pub fn world_at(&self, with_test_masses: bool, t0_tdb_s: f64) -> World {
        let test_masses = with_test_masses.then(|| {
            Arc::new(
                pandora_data::testmasses::load_index(&self.root, &self.data.sources)
                    .expect("index des masses-tests"),
            )
        });
        let build = SolarBuild {
            root: &self.root,
            ds: &self.data,
            test_masses,
            origin: solar_system_origin(),
            cfg: WorldConfig {
                snapshot_policy: SnapshotPolicy::default(),
                threads: std::thread::available_parallelism().map_or(1, usize::from),
            },
        };
        World::new_solar(Arc::clone(&self.registries), &build, t0_tdb_s, &mut |_| {})
            .expect("monde")
    }

    /// Image publiée par `world` à `t_tdb_s` (comme `ProductSource` la lit de l'hôte) : 26 objets pour le monde du produit.
    pub fn frame_of(&self, world: &World, t_tdb_s: f64) -> pandora_world::FrameState {
        let mut frame = pandora_world::FrameState {
            t_tdb_s,
            objects: Vec::new(),
            test_mass_positions: Vec::new(),
            fidelity_by_region: Vec::new(),
        };
        world.publish(t_tdb_s, &mut frame).expect("image du monde");
        frame
    }

    /// Hôte réel sur un monde neuf (le fil de simulation tourne).
    pub fn host(&self, with_test_masses: bool) -> HostHandle {
        spawn(
            self.world(with_test_masses),
            self.root.clone(),
            Arc::clone(&self.data),
        )
        .expect("hôte")
    }

    /// Hôte réel sur un monde neuf commençant à `t0_tdb_s`.
    pub fn host_at(&self, t0_tdb_s: f64) -> HostHandle {
        spawn(
            self.world_at(false, t0_tdb_s),
            self.root.clone(),
            Arc::clone(&self.data),
        )
        .expect("hôte")
    }

    /// Hôte réel sur le monde du produit daté `t_tdb_s`, loin après 2076 (états de [`T0_TDB_S`], voir
    /// `World::new_solar_relabelled`).
    pub fn host_far(&self, t_tdb_s: f64) -> HostHandle {
        let build = SolarBuild {
            root: &self.root,
            ds: &self.data,
            test_masses: None,
            origin: solar_system_origin(),
            cfg: WorldConfig {
                snapshot_policy: SnapshotPolicy::default(),
                threads: std::thread::available_parallelism().map_or(1, usize::from),
            },
        };
        let world =
            World::new_solar_relabelled(Arc::clone(&self.registries), &build, T0_TDB_S, t_tdb_s)
                .expect("monde daté");
        spawn(world, self.root.clone(), Arc::clone(&self.data)).expect("hôte")
    }

    /// Limites et préréglages comme l'application les remplit.
    pub fn events_cache(&self) -> EventsCache {
        EventsCache::ready(&self.data)
    }
}

/// Ce que `UiView` emprunte.
pub struct Scene<'a> {
    pub fixture: &'a Fixture,
    pub objects: ObjectStore,
    pub regions: Vec<Region>,
    pub events: EventsCache,
    pub selected_state: Option<SelectedState>,
    pub t_tdb_s: f64,
    pub paused: bool,
}

impl<'a> Scene<'a> {
    pub fn new(
        fixture: &'a Fixture,
        objects: ObjectStore,
        regions: Vec<Region>,
        t_tdb_s: f64,
    ) -> Self {
        Self {
            fixture,
            objects,
            regions,
            events: fixture.events_cache(),
            selected_state: None,
            t_tdb_s,
            paused: true,
        }
    }

    /// La scène d'un monde à son instant courant, avec l'état de `selected` s'il y en a un.
    pub fn of_world(fixture: &'a Fixture, world: &World, selected: Option<ObjectId>) -> Self {
        let t = world.time_tdb_s();
        let mut scene = Self::new(
            fixture,
            world.objects().clone(),
            world.regions().to_vec(),
            t,
        );
        scene.selected_state = selected.and_then(|id| world.state_at(id, t));
        scene
    }

    pub fn view(&self, selected: Option<ObjectId>) -> UiView<'_> {
        UiView {
            objects: &self.objects,
            regions: &self.regions,
            sources: &self.fixture.data.sources,
            categories: &self.fixture.registries.categories,
            t_tdb_s: self.t_tdb_s,
            warp_s_per_s: 1.0,
            paused: self.paused,
            scale_mode: ScaleMode::Real,
            camera_mode: CameraModeRequest::Orbit,
            selected: selected.map(Selection::Object),
            selected_state: self.selected_state.as_ref().filter(|_| selected.is_some()),
            selected_star: None,
            notices: &[],
            credits_markdown: "",
            earliest_tdb_s: T0_TDB_S,
            clamped: false,
            range_end: false,
            replay_fraction: None,
            selected_state_exact: true,
            utc_of,
            g_m3_per_kg_s2: GRAVITATIONAL_CONSTANT_M3_PER_KG_S2,
            planet_masses: &self.fixture.planet_masses,
            moon_names: &self.fixture.moon_names,
            body_names: &self.fixture.body_names,
            event_log: &self.events.log,
            event_statuses: &self.events.statuses,
            event_limits: &self.events.limits,
            spawn_presets: &self.events.presets,
            tdb_of_text,
            file: pandora_ui::FileView::default(),
            camera_arrived: None,
            marker_anchors: &[],
            map_coverages: &self.fixture.map_coverages,
            unmapped_anchors: &[],
        }
    }
}
