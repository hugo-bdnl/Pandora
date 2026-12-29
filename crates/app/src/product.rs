//! Source de frames du produit (sans `Driver`) : données, `World`, hôte de simulation, caméra, UI, commandes. La
//! caméra (`navigation`, lot U1) est branchée : entrées de la fenêtre, vue de départ sur la Terre (D67), altitude et
//! mode affichés (logique dans `product_camera.rs`). Lot U2d : `UiView` complet (horloge de l'hôte, début de
//! l'historique, progression, état sélectionné en cache, conversion UTC), notices locales de `dispatch` au bandeau,
//! langue changée sans recréer `Ui` (logique pure dans `product_ui.rs`).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use egui_winit::egui;
use pandora_data::testmasses::{SampleFallback, TestMassSet};
use pandora_data::{DataRoot, DataSet};
use pandora_events::Registries;
use pandora_i18n::keys::ui as ui_keys;
use pandora_i18n::{Arg, Catalog, Lang};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{MessageKey, ObjectId};
use pandora_navigation::CameraRig;
use pandora_render::{Renderer, UiPaint};
use pandora_sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2;
use pandora_ui::panels::notices::is_advance_offer;
use pandora_ui::{HostNoticeView, NoticeSeverity, Ui, UiView};
use pandora_world::time::SIM_MAX_TDB_S;
use pandora_world::{
    FrameState, HostCommand, HostHandle, HostNotice, SnapshotPolicy, SolarBuild, World,
    WorldConfig, spawn,
};
use winit::event::WindowEvent;
use winit::window::Window;

use crate::advance_host::AdvanceHost;
use crate::bridge::{ShapeTable, bridge_without_points, label_anchors, radius_scale};
use crate::creator_host::{CreatorHost, FrameInput};
use crate::dispatch::{CameraAction, DispatchState, TimeContext, dispatch};
use crate::driver::DriverContext;
use crate::e21_scene::{self, E21Variant};
use crate::file_dialog::{self, DialogKind};
use crate::light_time::ViewLight;
use crate::load_scene;
use crate::metrics::is_stale;
use crate::nav_input::{InputAccumulator, from_winit, ui_keeps};
use crate::paths;
use crate::product_camera::{
    held_altitude_m, nav_targets_with, provisional_view, restored_rig, shown_camera_mode,
    start_view, started_after, view_state_of, warn_invalid_once,
};
use crate::product_events::{EventsCache, tdb_of_text};
use crate::product_file::{
    DEMO_GAME_PATH, FileCounters, FileFlow, LastDirs, days_since_epoch_now, dialog_kind_of,
    file_name, file_notice_views, filter_key, is_file_command, replaces_world, scenario_config,
    title_key,
};
use crate::product_ui::{KeptSelection, SelectedCache, progress_after, utc_of};
use crate::shell::{E21SceneCounts, FrameSource, LoadSceneCounts, SourceFrame};
use crate::surfaces::{self, SurfaceManager};
use crate::survivor::{hand_over, lost_body};
use crate::visitor_line::{VisitorLine, framed_rig};
use crate::visitor_scene::{add_visitor_samples, remove_visitor_samples};

/// 2026-01-01 00:00:00 TDB en secondes depuis J2000 TDB : date de départ (époque de la scène `r1` du prototype).
const DEFAULT_T0_TDB_S: f64 = 820_497_600.0;
use crate::notice_queue;

/// Zone Tracy d'une étape de `ProductSource::next` (D93) : même mécanisme que `pandora_render::profiling::zone`
/// (fonctionnalité `profiling` seulement, sans effet sans client Tracy), mais nommée par étape, ce que l'énumération
/// `Zone` du rendu ne permet pas. Se ferme à la destruction.
struct StepZone {
    #[cfg(feature = "profiling")]
    _span: Option<tracy_client::Span>,
}

#[cfg(feature = "profiling")]
fn step_zone(name: &'static str) -> StepZone {
    StepZone {
        _span: tracy_client::Client::running()
            .map(|client| client.span_alloc(Some(name), "product", file!(), line!(), 0)),
    }
}

#[cfg(not(feature = "profiling"))]
fn step_zone(_name: &'static str) -> StepZone {
    StepZone {}
}

/// Ce que le produit lit de l'hôte à chaque image (`fetch_frame`) : l'instant voulu et les colonnes `sim_clamped` et
/// `sim_stale`. L'image elle-même est dans la `FrameState` du produit.
pub struct HostFrame {
    /// Instant voulu, celui de la demande de l'image précédente (déjà borné).
    pub wanted_tdb_s: f64,
    /// L'instant voulu a été borné (`sim_clamped`).
    pub clamped: bool,
    /// Retour de `TakenFrame::exact` : l'image est à l'instant voulu exact.
    pub published: bool,
    /// Le fil de rendu a attendu l'échantillonnage (ou l'a fait lui-même) : CPU actif.
    pub late: bool,
    /// Colonne `sim_stale` ([`is_stale`]) : l'instant de l'image diffère du voulu.
    pub stale: bool,
}

/// CA-138 : fin de la simulation (ADR-0033 § 2), lue sur la date PUBLIÉE de l'image (jamais sur l'instant voulu : un monde en
/// retard ou figé après un `Fatal` publie en deçà de la borne). La pause de l'horloge est faite par l'hôte (`Worker::produce`).
pub fn at_range_end(published_tdb_s: f64) -> bool {
    published_tdb_s >= SIM_MAX_TDB_S
}

/// Image vide : tampon de départ de `ProductSource::frame` (l'hôte l'échange à chaque `take_frame`).
fn empty_frame() -> FrameState {
    FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    }
}

/// Lecture de l'image par le produit (pipeline d'une image, D95) : `take_frame` récupère l'image demandée à la fin de
/// l'image précédente, d'où `sim_clamped` et `sim_stale`. Séparée de `fetch_frame` (qui exige une fenêtre) pour être
/// testée sans GPU. `frame` est gardée d'une image à l'autre et n'est pas modifiée entre deux appels.
pub fn read_host_frame(host: &HostHandle, frame: &mut FrameState) -> HostFrame {
    let info = {
        let _zone = step_zone("next.take_frame");
        host.take_frame(frame)
    };
    HostFrame {
        wanted_tdb_s: info.wanted_tdb_s,
        clamped: info.clamped,
        published: info.exact,
        late: info.late,
        stale: !info.exact || is_stale(info.wanted_tdb_s, frame.t_tdb_s),
    }
}

/// `read_host_frame`, puis la source des positions retardées de CETTE image (lot 2e d'E1.2) : la vue sur laquelle l'hôte l'a
/// échantillonnée (`HostHandle::frame_view`), posée avant que la demande suivante ne la remplace. Séparée de `fetch_frame` pour
/// être testée sans fenêtre, sur un hôte réel.
pub fn read_host_frame_with_light(
    host: &HostHandle,
    frame: &mut FrameState,
    light: &mut ViewLight,
) -> HostFrame {
    let read = read_host_frame(host, frame);
    light.set_frame(host.frame_view(), frame);
    read
}

/// Demande l'image de la suivante à l'instant présenté par l'hôte ; l'échantillonnage tourne pendant la synchronisation.
pub fn request_next_frame(host: &HostHandle) {
    let _zone = step_zone("next.request_frame");
    let (t_tdb_s, clamped) = host.present_tdb_s();
    host.request_frame(t_tdb_s, clamped);
}

pub struct ProductSource {
    host: Option<HostHandle>,
    data: Arc<DataSet>,
    /// Masse de la planète seule des planètes à lunes (lot 3a d'E1.2), lue une fois dans les données.
    planet_masses: pandora_ui::PlanetMasses,
    /// Cartes partielles des lunes et de Pluton (lot 3e d'E1.2) : parts lues dans les masques des textures, une fois.
    map_table: crate::unmapped::MapTable,
    /// Libellés « non cartographié » affichés à l'image précédente (hystérésis).
    unmapped: crate::unmapped::UnmappedTracker,
    moon_names: pandora_ui::MoonNames,
    body_names: pandora_ui::BodyNames,
    /// Formes aplaties des corps (lot 2c d'E1.2), lues une fois dans les données.
    shapes: ShapeTable,
    /// Surfaces générées des planètes créées (lot 4 d'E2.1).
    surfaces: SurfaceManager,
    /// Positions retardées de l'image courante pour les ombres (lot 2e d'E1.2) : vue et instant de l'image.
    light: ViewLight,
    registries: Arc<Registries>,
    rig: CameraRig,
    visitor_line: VisitorLine,
    /// Vrai une fois la vue de départ (Terre, D67) posée ; avant, la vue provisoire est gardée.
    started: bool,
    /// Dernière altitude finie fournie par la caméra (m) : 0 tant qu'aucune image n'a eu de cible.
    last_altitude_m: f64,
    input: InputAccumulator,
    /// Objets de rayon invalide déjà journalisés (une fois chacun).
    warned_invalid: HashSet<ObjectId>,
    /// Astre visé ou sélectionné absent de la dernière image : le journal n'est relu qu'à son apparition.
    lost_body: Option<ObjectId>,
    /// L'objet sélectionné, gardé tant que l'image le montre (`KeptSelection`).
    kept_selection: KeptSelection,
    ui: Ui,
    egui_ctx: egui::Context,
    egui_state: egui_winit::State,
    state: DispatchState,
    /// Dernier dossier de chaque type de fichier (défaut : `user/saves`, `user/scenarios`), gardé en session.
    last_dirs: LastDirs,
    /// Racine des données : partie de démonstration livrée, chemins protégés.
    root: PathBuf,
    /// Textes des boîtes natives (`ui` garde le sien) ; la langue est celle de `state`.
    catalog: Catalog,
    /// Opération de fichier en cours (A-32).
    file_flow: FileFlow,
    /// Issues de fichier comptées depuis le départ (`FileView`) : indépendantes du bandeau, borné.
    file_counters: FileCounters,
    /// La partie de démonstration livrée existe (lue une fois au démarrage).
    demo_available: bool,
    /// Objet atteint par la caméra à la dernière image (`NavOutput::arrived`).
    camera_arrived: Option<ObjectId>,
    notices: Vec<HostNoticeView>,
    credits: String,
    t_present_tdb_s: f64,
    /// Image courante, gardée d'une image à l'autre (tampon échangé par `take_frame`, jamais modifié entre deux).
    frame: FrameState,
    /// Instant présenté borné par l'hôte (« simulation en retard »), relevé à chaque image.
    clamped: bool,
    /// Fin de la plage des éphémérides atteinte (CA-138) ; exclusif de `clamped`.
    range_end: bool,
    /// Dernière fraction de recalcul (`HostNotice::Progress`), `None` hors recalcul.
    replay_fraction: Option<f64>,
    /// Dernier état de l'objet sélectionné (l'hôte rend `None` quand le fil physique tient le verrou).
    selected_cache: SelectedCache,
    last_frame: Option<Instant>,
    /// Jeu de masses-tests réellement chargé (ADR-0019 point 4), consigné dans `run.json`.
    test_mass_set: Option<TestMassSet>,
    /// Scène de charge chargée (`--load-scene`) : décomptes du monde construit ; `None` hors de ce mode.
    load_scene: Option<(usize, usize)>,
    /// Banc d'entrée d'E2.1 (`--e21-scene`) ; `None` hors de ce mode.
    e21_scene: Option<E21Loaded>,
    /// Journal, statuts, limites et préréglages empruntés par `UiView` (lot U3).
    events: EventsCache,
    /// Évaluation et aperçu du créateur d'astres (E2.1).
    creator: CreatorHost,
    /// Avance jusqu'à une date (E2.2a).
    advance: AdvanceHost,
}

/// Ce que le banc d'entrée d'E2.1 a chargé ; `journal_events` est relu à la fin du run.
#[derive(Debug, Clone, Copy)]
struct E21Loaded {
    variant: E21Variant,
    massive: usize,
    test_masses: usize,
    created: usize,
    journal_events: usize,
}

/// Données et monde du démarrage : rien ici ne dépend de la fenêtre ni du GPU, `shell` les prépare donc sur un autre fil
/// pendant la création du renderer (démarrage de 5 s au plus, CA-192).
pub struct LoadedWorld {
    data_root: DataRoot,
    data: Arc<DataSet>,
    registries: Arc<Registries>,
    world: World,
    notices: Vec<HostNoticeView>,
    test_mass_set: Option<TestMassSet>,
    t0_tdb_s: f64,
    load_scene: Option<(usize, usize)>,
    e21_scene: Option<E21Loaded>,
}

impl LoadedWorld {
    pub fn load(
        root: &Path,
        exe_dir: &Path,
        load_scene: bool,
        e21: Option<E21Variant>,
    ) -> Result<Self, String> {
        let data_root =
            pandora_data::locate_root(Some(root), exe_dir).map_err(|e| e.to_string())?;
        let loaded = pandora_data::load(&data_root).map_err(|e| e.to_string())?;
        // Visiteurs interstellaires réels (EF-38). Pas dans les bancs de mesure : leurs scènes restent comparables aux
        // campagnes passées.
        let data = Arc::new(if load_scene || e21.is_some() {
            loaded
        } else {
            loaded
                .with_visitors(&data_root)
                .map_err(|e| e.to_string())?
        });
        // ADR-0019 point 4 : jeu complet s'il existe, sinon l'échantillon AVEC avertissement, que l'on journalise et
        // affiche (bandeau) : le harnais refuse un `Sample` pour les mesures officielles (`run.json`, `testMassSet`).
        // Mode de mesure `--load-scene` : ni jeu ni repli, les masses-tests sont celles de la scène de charge.
        let mut notices = Vec::new();
        let (test_masses, test_mass_set) = if load_scene {
            (None, None)
        } else {
            let test_mass_index = pandora_data::testmasses::load_index(&data_root, &data.sources)
                .map_err(|e| e.to_string())?;
            if let Some(fallback) = &test_mass_index.fallback {
                log::warn!(
                    "masses-tests : jeu complet absent ({}), repli sur l'échantillon",
                    fallback.missing_path
                );
                notices.push(sample_fallback_notice(fallback));
            }
            let set = test_mass_index.set;
            (Some(Arc::new(test_mass_index)), Some(set))
        };
        let t0_tdb_s = if load_scene {
            load_scene::T0_TDB_S
        } else if e21.is_some() {
            e21_scene::T0_TDB_S
        } else {
            DEFAULT_T0_TDB_S
        };
        let registries = Arc::new(pandora_content::builtin().map_err(|e| e.to_string())?);
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        let config = WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads,
        };
        // Constructeur de production unique (lot P4b) : 14 corps massifs et masses-tests du jeu choisi ci-dessus, par le
        // même chemin que `World::jump_to`. Jeu illisible ou altéré : erreur de démarrage, jamais un monde sans
        // masse-test.
        // `--load-scene` : le monde est construit sur la scène d'E1.1 (14 corps, planètes au barycentre de leur système), comme la scène
        // du prototype ; l'interface et le rendu gardent le jeu de données complet.
        let scene_ds = if load_scene {
            Some(pandora_data::load_e11_scene(&data_root).map_err(|e| e.to_string())?)
        } else {
            None
        };
        let world_ds: &DataSet = scene_ds.as_ref().unwrap_or(&data);
        let build = SolarBuild {
            root: &data_root,
            ds: world_ds,
            test_masses,
            origin: solar_system_origin(),
            cfg: config,
        };
        let mut progress =
            |fraction: f64| log::info!("construction du monde : {:.0} %", 100.0 * fraction);
        let mut world = if load_scene {
            let scene = load_scene::for_dataset(&data_root, world_ds, t0_tdb_s)?;
            World::new_solar_with_extras(
                Arc::clone(&registries),
                &build,
                t0_tdb_s,
                &mut progress,
                scene.extras,
            )
        } else {
            World::new_solar(Arc::clone(&registries), &build, t0_tdb_s, &mut progress)
        }
        .map_err(|e| format!("{e:?}"))?;
        let load_scene_counts = load_scene.then(|| load_scene::count_in(&world));
        // `--e21-scene` : le monde du produit, construit ci-dessus, reçoit les astres AVANT que l'hôte ne démarre.
        let e21_loaded = match e21 {
            Some(variant) => {
                let created = e21_scene::place(&mut world, variant)?;
                let (massive, test_masses) = load_scene::count_in(&world);
                Some(E21Loaded {
                    variant,
                    massive,
                    test_masses,
                    created,
                    journal_events: world.event_log().len(),
                })
            }
            None => None,
        };
        Ok(Self {
            data_root,
            data,
            registries,
            world,
            notices,
            test_mass_set,
            t0_tdb_s,
            load_scene: load_scene_counts,
            e21_scene: e21_loaded,
        })
    }
}

impl ProductSource {
    /// Étape 5 du démarrage, sans `Driver` : l'hôte sur le monde déjà construit, l'interface.
    pub fn new(
        window: &Window,
        renderer: &Renderer,
        root: PathBuf,
        exe_dir: &Path,
        loaded: LoadedWorld,
    ) -> Result<Self, String> {
        let LoadedWorld {
            data_root,
            data,
            registries,
            world,
            notices,
            test_mass_set,
            t0_tdb_s,
            load_scene,
            e21_scene,
        } = loaded;
        let catalog = Catalog::new(Lang::En).map_err(|e| e.to_string())?;
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        let (user_dir, note) = paths::ensure_user_dir(exe_dir, local.as_deref())?;
        if let Some(note) = note {
            log::warn!("{note}");
        }
        let host = spawn(world, data_root, Arc::clone(&data)).map_err(|e| format!("{e:?}"))?;
        // A-35 : avant toute commande, sinon un fichier citant une clé de message est refusé et `build_id` vaut
        // `unknown`.
        host.set_scenario_config(scenario_config());
        let creator = CreatorHost::new(Arc::clone(&registries));
        let initial = provisional_view()?;
        let egui_ctx = egui::Context::default();
        let egui_state = egui_winit::State::new(
            egui_ctx.clone(),
            egui::ViewportId::ROOT,
            window,
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );
        // Crédits (EF-34) : `assets/LICENSES.md`, lu tel quel ; absent, le panneau est vide.
        let credits =
            std::fs::read_to_string(root.join("assets").join("LICENSES.md")).unwrap_or_default();
        let map_table =
            crate::unmapped::MapTable::load(&root.join("assets").join("textures"), &credits);
        let mut interface = Ui::new(catalog.clone());
        interface.set_visitors(pandora_ui::visitor::catalog(&data));
        Ok(Self {
            map_table,
            unmapped: crate::unmapped::UnmappedTracker::default(),
            host: Some(host),
            shapes: ShapeTable::from_data(&data),
            surfaces: SurfaceManager::new(renderer.surface_hub(), surfaces::MEMORY_BUDGET_BYTES),
            planet_masses: pandora_ui::planet_masses(&data),
            moon_names: pandora_ui::moon_names(&data),
            body_names: pandora_ui::body_names(&data),
            light: ViewLight::default(),
            data,
            registries,
            rig: CameraRig::new(initial),
            visitor_line: VisitorLine::default(),
            started: false,
            last_altitude_m: 0.0,
            input: InputAccumulator::new(),
            warned_invalid: HashSet::new(),
            lost_body: None,
            kept_selection: KeptSelection::default(),
            ui: interface,
            egui_ctx,
            egui_state,
            state: DispatchState::default(),
            last_dirs: LastDirs::new(&user_dir),
            catalog,
            demo_available: root.join(DEMO_GAME_PATH).is_file(),
            root,
            file_flow: FileFlow::Idle,
            file_counters: FileCounters::default(),
            camera_arrived: None,
            notices,
            credits,
            t_present_tdb_s: t0_tdb_s,
            frame: empty_frame(),
            clamped: false,
            range_end: false,
            replay_fraction: None,
            selected_cache: SelectedCache::default(),
            last_frame: None,
            test_mass_set,
            load_scene,
            e21_scene,
            events: EventsCache::default(),
            creator,
            advance: AdvanceHost::default(),
        })
    }

    fn host(&self) -> Result<&HostHandle, String> {
        self.host
            .as_ref()
            .ok_or_else(|| "hôte de simulation arrêté".to_owned())
    }

    fn collect_notices(&mut self, host: &HostHandle) {
        let incoming = host.notices();
        self.events = std::mem::take(&mut self.events).refreshed(host, &self.data, &incoming);
        self.replay_fraction = incoming.iter().fold(self.replay_fraction, progress_after);
        for notice in incoming {
            // A-30 : les notices de fichier portent le nom du fichier en cours ; l'opération se termine avec elles.
            let files = file_notice_views(&notice, self.file_flow.file());
            self.file_counters = self
                .file_counters
                .after(&notice, self.file_flow.file().is_some());
            self.file_flow = std::mem::replace(&mut self.file_flow, FileFlow::Idle).after(&notice);
            if replaces_world(&notice) {
                self.world_replaced(host);
            }
            notice_queue::route(
                &mut self.ui,
                &mut self.advance,
                &mut self.notices,
                &self.events.log,
                files,
                &notice,
            );
        }
    }

    /// § 2.4 : après `Imported` ou `GameLoaded`, et seulement là, la vue enregistrée est restaurée (sans vue, la
    /// caméra ne bouge pas), la sélection est vidée et les surveillances d'impact retirées. Un refus ne passe jamais
    /// ici : rien ne change.
    fn world_replaced(&mut self, host: &HostHandle) {
        let objects = host.objects();
        let saved = host.imported_view();
        let (rig, restored) =
            restored_rig(&self.rig, saved.as_ref(), |id| objects.get(id).is_some());
        self.rig = rig;
        // La vue de départ (Terre) ne doit pas remplacer une caméra restaurée à la première image.
        self.started = self.started || restored;
        self.state.selected = None;
        self.ui.clear_impact_watches();
        // Les numéros d'événement du monde chargé peuvent reprendre ceux de l'ancien : ni ses rapports ni ses lignes
        // ne doivent leur être attribués.
        self.ui.clear_reports();
        self.notices = without_event_notices(std::mem::take(&mut self.notices));
        self.notices.retain(|n| !is_advance_offer(n));
    }

    /// Un pas du flux de fichier (une fois par image) : sonde la boîte ouverte, refuse localement, envoie l'ordre.
    fn step_file_flow(&mut self, window: &Window) -> Result<(), String> {
        if self.file_flow.is_idle() || self.file_flow.file().is_some() {
            return Ok(());
        }
        let catalog = self.catalog.with_lang(self.state.lang);
        let stepped = std::mem::replace(&mut self.file_flow, FileFlow::Idle).step(
            &self.root,
            |kind, path| {
                let title = DialogKind::Save {
                    kind,
                    suggested: String::new(),
                };
                let name = file_name(path);
                file_dialog::confirm(
                    window,
                    &catalog.tr(title_key(&title), &[]),
                    &catalog.tr(ui_keys::FILE_OVERWRITE, &[("file", Arg::Str(&name))]),
                )
            },
        );
        self.file_flow = stepped.flow;
        self.file_counters = self.file_counters.refused_locally(stepped.notices.len());
        self.push_notices(stepped.notices);
        if let Some(order) = stepped.order {
            self.last_dirs = self.last_dirs.clone().after(&order);
            let view = view_state_of(&self.rig);
            self.host()?
                .send(order.command(Some(view)))
                .map_err(|e| format!("{e:?}"))?;
        }
        Ok(())
    }

    /// Ouvre la boîte d'une commande de fichier ; sans effet si une opération est en cours (c5).
    fn open_dialog(&mut self, command: &pandora_ui::UiCommand, window: &Window) {
        let Some(kind) = dialog_kind_of(command, days_since_epoch_now()) else {
            return;
        };
        let catalog = self.catalog.with_lang(self.state.lang);
        let start_dir = self.last_dirs.of(kind.kind()).to_path_buf();
        self.file_flow = std::mem::replace(&mut self.file_flow, FileFlow::Idle).begun(|| {
            let title = catalog.tr(title_key(&kind), &[]);
            let filter = catalog.tr(filter_key(kind.kind()), &[]);
            file_dialog::open(kind.clone(), &start_dir, window, &title, &filter)
        });
    }

    /// Ajoute au bandeau (`notice_queue::enqueue`).
    fn push_notices(&mut self, new: impl IntoIterator<Item = HostNoticeView>) {
        notice_queue::enqueue(&mut self.ui, &mut self.notices, new, &self.events.log);
    }
}

/// Bandeau d'avertissement du repli sur l'échantillon de masses-tests (ADR-0019 point 4) : clé et argument fournis par
/// `pandora-data`, traduits par l'UI.
fn sample_fallback_notice(fallback: &SampleFallback) -> HostNoticeView {
    HostNoticeView {
        key: MessageKey(std::borrow::Cow::Borrowed(fallback.message_key())),
        args: fallback.message_args(),
        severity: NoticeSeverity::Warning,
        report: None,
        event: None,
    }
}

/// Les notices qui survivent au remplacement du monde : celles qui ne portent ni événement ni rapport.
fn without_event_notices(notices: Vec<HostNoticeView>) -> Vec<HostNoticeView> {
    notices
        .into_iter()
        .filter(|n| n.event.is_none() && n.report.is_none())
        .collect()
}

/// Conversion pure d'une notice de l'hôte en message de bandeau ; la clé et les arguments sont relayés tels quels (l'UI
/// traduit, jamais de texte ici). `EventApplied` devient une notice d'information `ui-notice-event-applied`.
/// `None` : notice sans clé à afficher (`Progress` : va dans `UiView::replay_fraction` ; `Imported`, `Exported`, `GameSaved`,
/// `GameLoaded` : `product_file::file_notice_views`).
pub(crate) fn notice_view(notice: HostNotice) -> Option<HostNoticeView> {
    let (key, args, severity, report, event) = match notice {
        HostNotice::Rejected { key, args } => (key, args, NoticeSeverity::Warning, None, None),
        HostNotice::EventSkipped { event, key, args } => {
            (key, args, NoticeSeverity::Warning, None, Some(event))
        }
        HostNotice::Fatal { key, args } => (key, args, NoticeSeverity::Error, None, None),
        HostNotice::Notice { key, args } => (key, args, NoticeSeverity::Info, None, None),
        HostNotice::Report(id, report) => (
            report.title.clone(),
            Vec::new(),
            NoticeSeverity::Info,
            Some(report),
            Some(id),
        ),
        HostNotice::EventApplied(id) => (
            MessageKey(std::borrow::Cow::Borrowed(ui_keys::NOTICE_EVENT_APPLIED)),
            vec![("event".to_owned(), id.0.to_string())],
            NoticeSeverity::Info,
            None,
            Some(id),
        ),
        HostNotice::Imported(_)
        | HostNotice::Exported(_)
        | HostNotice::GameSaved(_)
        | HostNotice::GameLoaded(_)
        // Rapport à la demande (EF-66) : affiché par le lot A2b.
        | HostNotice::SystemReport(_)
        | HostNotice::Progress { .. } => return None,
    };
    Some(HostNoticeView {
        key,
        args,
        severity,
        report,
        event,
    })
}

impl ProductSource {
    /// Image demandée à la fin de l'image précédente (`take_frame`), notices collectées. Rend l'image (sortie de
    /// `self.frame`, à remettre avec `restore_frame`), `clamped` et `stale` (colonne `sim_stale`, voir
    /// `metrics::is_stale`).
    fn fetch_frame(&mut self) -> Result<(FrameState, bool, bool), String> {
        // Une seule autorité pour le temps : l'horloge de l'hôte (EF-05 à EF-08), lue à la demande ; les ordres de
        // cette frame ne jouent qu'à la suivante.
        let host = self.host.take().ok_or("hôte de simulation arrêté")?;
        let mut frame_state = std::mem::replace(&mut self.frame, empty_frame());
        let HostFrame {
            wanted_tdb_s: t_present,
            clamped,
            published,
            stale,
            ..
        } = read_host_frame_with_light(&host, &mut frame_state, &mut self.light);
        // Date réellement publiée : si l'instant voulu n'est pas disponible (hôte en retard, retour arrière en cours),
        // l'image porte l'instant publié et c'est celui que l'on affiche, pas la date voulue.
        self.t_present_tdb_s = frame_state.t_tdb_s;
        // CA-138 : la fin de plage se lit sur l'image PUBLIÉE (l'hôte met l'horloge en pause lui-même, `Worker::produce`). Un
        // instant voulu borné alors que l'image publiée n'a pas atteint la borne est un monde en retard.
        self.range_end = at_range_end(frame_state.t_tdb_s);
        self.clamped = clamped && !self.range_end;
        {
            let _zone = step_zone("next.collect_notices");
            self.collect_notices(&host);
        }
        self.host = Some(host);
        if !published {
            log::debug!(
                "état voulu à t = {t_present} s indisponible, publié à t = {} s",
                frame_state.t_tdb_s
            );
        }
        Ok((frame_state, clamped, stale))
    }

    /// Entrées de la fenêtre, cibles, vue de départ puis mise à jour de la caméra.
    fn update_camera(
        &mut self,
        frame_state: &FrameState,
        ctx: &DriverContext,
        dt_s: f64,
    ) -> (CameraRig, pandora_navigation::NavOutput) {
        let (input, accumulator) = self.input.take_frame(ctx.viewport_px);
        self.input = accumulator;
        let scale = radius_scale(self.state.scale_mode);
        let (targets, invalid) = nav_targets_with(frame_state, scale, &self.shapes);
        warn_invalid_once(&mut self.warned_invalid, &invalid);
        (self.started, self.rig) = start_view(self.started, frame_state, scale, &self.rig);
        // Un astre suivi ou sélectionné qu'un impact vient d'absorber : son survivant prend sa place.
        let lost = lost_body(&self.rig, self.state.selected, frame_state);
        if lost != self.lost_body
            && lost.is_some()
            && let Some(host) = self.host.as_ref()
        {
            self.events = std::mem::take(&mut self.events).reread(host, &self.data);
        }
        self.lost_body = lost;
        let (rig, selected) = hand_over(
            &self.rig,
            self.state.selected,
            frame_state,
            &targets,
            &self.events.log,
            &self.events.statuses,
        );
        self.rig = rig;
        self.state = DispatchState {
            selected,
            ..self.state.clone()
        };
        self.rig.update(&input, &targets, &[], dt_s)
    }

    /// UI : construite avant le rendu ; rend le dessin et les commandes (traitées à la frame suivante de l'hôte).
    fn run_ui(
        &mut self,
        window: &Window,
        next_state: &DispatchState,
        frame_state: &FrameState,
        marker_anchors: &[pandora_ui::MarkerAnchor],
        unmapped_anchors: &[pandora_ui::MarkerAnchor],
    ) -> Result<(UiPaint, Vec<pandora_ui::UiCommand>), String> {
        let shown_tdb_s = frame_state.t_tdb_s;
        // Emprunt du seul champ : la suite modifie les caches et le créateur.
        let host = self
            .host
            .as_ref()
            .ok_or_else(|| "hôte de simulation arrêté".to_owned())?;
        let (kept, objects) = std::mem::take(&mut self.kept_selection).resolve(
            host.objects(),
            &self.registries.categories,
            next_state.selected,
            frame_state,
        );
        self.kept_selection = kept;
        let regions = host.regions();
        // Autorité de l'hôte pour le temps (§ 2.1) : facteur et pause relus dans son horloge.
        let clock = host.clock();
        let earliest_tdb_s = host.earliest_tdb_s();
        let fetched = match next_state.selected {
            Some(pandora_model::Selection::Object(id)) => host.state_of(id, shown_tdb_s),
            _ => None,
        };
        let (cache, selected) =
            std::mem::take(&mut self.selected_cache).resolve(next_state.selected, fetched);
        self.selected_cache = cache;
        let (selected_state, selected_state_exact) = match selected {
            Some((state, exact)) => (Some(state), exact),
            None => (None, true),
        };
        let creator_input = FrameInput {
            view: host.view(),
            t_tdb_s: self.t_present_tdb_s,
            selected: next_state.selected,
            log: &self.events.log,
            statuses: &self.events.statuses,
        };
        let actual_warp = (!clock.is_paused()).then(|| clock.actual_warp_s_per_s());
        self.creator
            .before_ui(&mut self.ui, &creator_input, actual_warp);
        let target = self.ui.advance_target();
        self.ui
            .set_advance_feed(self.advance.feed(host, target, self.t_present_tdb_s));
        self.ui
            .set_expected_system_reports(Arc::clone(&self.events.expected_reports));
        let raw = self.egui_state.take_egui_input(window);
        let mut commands = Vec::new();
        let output = self.egui_ctx.run_ui(raw, |ui| {
            let view = UiView {
                objects: &objects,
                regions: &regions,
                sources: &self.data.sources,
                categories: &self.registries.categories,
                t_tdb_s: self.t_present_tdb_s,
                warp_s_per_s: clock.warp_s_per_s(),
                paused: clock.is_paused() || self.range_end,
                scale_mode: next_state.scale_mode,
                camera_mode: next_state.camera_mode,
                selected: next_state.selected,
                selected_state: selected_state.as_ref(),
                selected_star: None,
                notices: &self.notices,
                credits_markdown: &self.credits,
                earliest_tdb_s,
                clamped: self.clamped,
                range_end: self.range_end,
                replay_fraction: self.replay_fraction,
                selected_state_exact,
                utc_of,
                g_m3_per_kg_s2: GRAVITATIONAL_CONSTANT_M3_PER_KG_S2,
                planet_masses: &self.planet_masses,
                moon_names: &self.moon_names,
                body_names: &self.body_names,
                event_log: &self.events.log,
                event_statuses: &self.events.statuses,
                event_limits: &self.events.limits,
                spawn_presets: &self.events.presets,
                tdb_of_text,
                file: self
                    .file_counters
                    .view_of(&self.file_flow, self.demo_available),
                camera_arrived: self.camera_arrived,
                marker_anchors,
                map_coverages: self.map_table.coverages(),
                unmapped_anchors,
            };
            commands = self.ui.frame(ui.ctx(), &view);
        });
        self.creator.after_ui(&self.ui, &creator_input);
        // La trajectoire du visiteur sélectionné ; un formulaire de création garde la ligne pour lui.
        self.visitor_line.update(
            host,
            creator_input.log,
            next_state.selected,
            shown_tdb_s,
            self.ui.creator_open() || self.ui.visitor_form_open(),
        );
        self.egui_state
            .handle_platform_output(window, output.platform_output);
        let pixels_per_point = output.pixels_per_point;
        let paint = UiPaint {
            primitives: self.egui_ctx.tessellate(output.shapes, pixels_per_point),
            textures_delta: output.textures_delta,
            pixels_per_point,
        };
        Ok((paint, commands))
    }

    /// Aperçu d'orbite à tracer (contrat commun avec le rendu), `None` hors saisie admise.
    pub fn orbit_preview(&self) -> Option<&crate::creator_preview::OrbitPreview> {
        self.creator.preview()
    }

    /// Traite les commandes de l'UI : ordres à l'hôte, actions de caméra, changement de langue.
    fn apply_commands(
        &mut self,
        window: &Window,
        commands: Vec<pandora_ui::UiCommand>,
        mut next_state: DispatchState,
        mut rig: CameraRig,
    ) -> Result<(DispatchState, CameraRig), String> {
        let time = TimeContext {
            present_tdb_s: self.t_present_tdb_s,
            earliest_tdb_s: self.host()?.earliest_tdb_s(),
        };
        for command in commands {
            // c5 : pendant une boîte ou un travail de l'hôte, les commandes de fichier sont ignorées.
            if is_file_command(&command) && !self.file_flow.is_idle() {
                continue;
            }
            if command == pandora_ui::UiCommand::PlayDemo {
                self.file_flow = std::mem::replace(&mut self.file_flow, FileFlow::Idle)
                    .demo_begun(file_name(Path::new(DEMO_GAME_PATH)));
            }
            self.open_dialog(&command, window);
            let done = dispatch(&next_state, command, &self.root, &time);
            self.push_notices(done.notices);
            for order in done.host {
                if let HostCommand::Rewind(t) = order {
                    self.advance.note_rewind(t);
                }
                // L'hôte est l'autorité : il applique ou refuse l'ordre, la présentation relit son horloge.
                self.host()?.send(order).map_err(|e| format!("{e:?}"))?;
            }
            self.started = started_after(self.started, done.camera.as_ref());
            match done.camera {
                Some(CameraAction::FlyTo(id)) => rig = rig.fly_to(id),
                Some(CameraAction::FrameVisitor(id)) => {
                    let t = self.t_present_tdb_s;
                    let host = self.host.as_ref().ok_or("hôte de simulation arrêté")?;
                    rig = framed_rig(&rig, host, &self.events.log, id, t);
                }
                Some(CameraAction::Mode(mode)) => rig = rig.with_mode(mode),
                None => {}
            }
            // Langue : `Ui` bascule son catalogue lui-même (U2e) ; l'état des panneaux survit, `Ui` n'est pas recréé.
            next_state = done.state;
        }
        Ok((next_state, rig))
    }
}

impl FrameSource for ProductSource {
    fn orbit_preview(&self) -> Option<crate::preview_bridge::PreviewSource<'_>> {
        ProductSource::orbit_preview(self)
            .or_else(|| self.visitor_line.preview())
            .map(|p| crate::preview_bridge::preview_source(p, self.host.as_ref()))
    }

    fn next(&mut self, ctx: &DriverContext, window: &Window) -> Result<SourceFrame, String> {
        let now = Instant::now();
        let dt_s = self
            .last_frame
            .replace(now)
            .map_or(0.0, |t| now.duration_since(t).as_secs_f64());
        let _next = step_zone("next");
        {
            let _zone = step_zone("next.file_flow");
            self.step_file_flow(window)?;
        }
        let (mut frame_state, clamped, stale) = {
            let _zone = step_zone("next.fetch_frame");
            self.fetch_frame()?
        };
        // Retirés avant de rendre l'image à l'hôte.
        let visitors = add_visitor_samples(&mut frame_state, self.host()?);
        let shown_tdb_s = frame_state.t_tdb_s;
        let (rig, nav) = {
            let _zone = step_zone("next.update_camera");
            self.update_camera(&frame_state, ctx, dt_s)
        };
        self.camera_arrived = nav.arrived;
        let next_state = DispatchState {
            selected: nav.picked.or(self.state.selected),
            ..self.state.clone()
        };
        let bridged = {
            let _zone = step_zone("next.bridge");
            bridge_without_points(&frame_state, &self.shapes)
        };
        // Surfaces générées : décidées ici, calculées sur leurs fils.
        self.surfaces.update(
            &bridged.surfaces,
            &rig.view(),
            ctx.viewport_px[1],
            radius_scale(next_state.scale_mode),
        );
        // Libellés (lot 3c) : les marqueurs que le rendu dessinera, vus par la caméra de cette image.
        let marker_anchors = {
            let _zone = step_zone("next.marker_anchors");
            label_anchors(
                &rig.view(),
                ctx.viewport_px,
                radius_scale(next_state.scale_mode),
                &bridged.marker_sources,
                &bridged.bodies,
            )
        };
        // Libellés « non cartographié » (lot 3e) : seulement pour un corps à carte partielle assez grand à l'écran.
        let unmapped_anchors = {
            let _zone = step_zone("next.unmapped");
            self.map_table.note_bodies(&bridged.bodies);
            let camera = rig.view();
            let view = crate::unmapped::ScreenView {
                camera: &camera,
                viewport_px: ctx.viewport_px,
                scale: radius_scale(next_state.scale_mode),
                sun: bridged.sun,
            };
            self.unmapped
                .update(&view, &bridged.bodies, &self.map_table)
        };
        let (paint, commands) = {
            let _zone = step_zone("next.run_ui");
            self.run_ui(
                window,
                &next_state,
                &frame_state,
                &marker_anchors,
                &unmapped_anchors,
            )?
        };
        let (mut next_state, rig) = {
            let _zone = step_zone("next.apply_commands");
            self.apply_commands(window, commands, next_state, rig)?
        };
        self.rig = rig;
        self.last_altitude_m = held_altitude_m(nav.altitude_m, self.last_altitude_m);
        next_state.camera_mode = shown_camera_mode(self.rig.mode(), next_state.camera_mode);
        self.state = next_state;
        let mut view = self.rig.view();
        view.exposure_bias_ev = self.state.exposure_bias_ev;
        // Pipeline d'une image : la suivante est demandée maintenant, l'échantillonnage tourne pendant la
        // synchronisation. `frame_state` revient intacte dans `self.frame` (même tampons).
        remove_visitor_samples(&mut frame_state, &visitors);
        self.frame = frame_state;
        request_next_frame(self.host()?);
        Ok(SourceFrame {
            camera: view,
            bridged,
            extra_bodies: Vec::new(),
            radius_scale: radius_scale(self.state.scale_mode),
            selected: match self.state.selected {
                Some(pandora_model::Selection::Object(id)) => Some(id),
                _ => None,
            },
            t_tdb_s: shown_tdb_s,
            cam_altitude_m: self.last_altitude_m,
            clamped,
            stale,
            capture: None,
            ui: Some(paint),
            done: false,
        })
    }

    fn points(&self) -> Option<&[pandora_coords::UniversePos]> {
        Some(&self.frame.test_mass_positions)
    }

    fn light_time(&self) -> Option<&dyn pandora_render::shadows::LightTimeSource> {
        self.light.source()
    }

    fn on_window_event(&mut self, window: &Window, event: &WindowEvent) {
        // Priorité à egui : l'événement qu'il consomme n'atteint pas la navigation (sauf les relâchements, que
        // l'accumulateur applique toujours).
        let response = self.egui_state.on_window_event(window, event);
        if let Some(raw) = from_winit(event) {
            // La molette traverse les libellés de marqueurs (lot 3c, m3) : le pointeur est sur un libellé, rien au-dessus.
            let over_label = self
                .egui_ctx
                .pointer_latest_pos()
                .is_some_and(|p| self.ui.pointer_over_marker_label(&self.egui_ctx, p));
            self.input = self
                .input
                .apply(raw, ui_keeps(&raw, response.consumed, over_label));
        }
    }

    fn finish(&mut self, _out_dir: Option<&Path>) -> Result<(), String> {
        if let (Some(e21), Some(host)) = (self.e21_scene.as_mut(), self.host.as_ref()) {
            // `events` et non `event_log` : celui-ci attend le verrou du monde, que le fil de simulation d'un monde en
            // retard reprend sans cesse (arrêt bloqué plus de 30 s, campagne n° 1 du banc).
            e21.journal_events = host.events().log.len();
        }
        match self.host.take() {
            Some(host) => host.stop().map_err(|e| format!("{e:?}")),
            None => Ok(()),
        }
    }

    fn quit_requested(&self) -> bool {
        self.state.quit
    }

    fn test_mass_set(&self) -> Option<TestMassSet> {
        self.test_mass_set
    }

    fn load_scene(&self) -> Option<LoadSceneCounts> {
        self.load_scene
            .map(|(massive, test_masses)| LoadSceneCounts {
                massive,
                test_masses,
                published_massive: self.frame.objects.len(),
                published_test_masses: self.frame.test_mass_positions.len(),
            })
    }

    fn e21_scene(&self) -> Option<E21SceneCounts> {
        self.e21_scene.map(|e| E21SceneCounts {
            variant: e.variant,
            counts: LoadSceneCounts {
                massive: e.massive,
                test_masses: e.test_masses,
                published_massive: self.frame.objects.len(),
                published_test_masses: self.frame.test_mass_positions.len(),
            },
            created: e.created,
            journal_events: e.journal_events,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pandora_events::Report;
    use pandora_model::EventId;

    #[test]
    fn the_reports_and_event_lines_of_a_replaced_world_are_dropped() {
        let report = Report {
            title: MessageKey::from_static("event-report-impact"),
            items: Vec::new(),
            warnings: Vec::new(),
            system: None,
        };
        let kept = notice_view(HostNotice::Notice {
            key: MessageKey::from_static("ui-notice-game-loaded"),
            args: Vec::new(),
        });
        let stale = [
            notice_view(HostNotice::Report(EventId(1), report)),
            notice_view(HostNotice::EventApplied(EventId(2))),
        ];
        let all: Vec<_> = stale.into_iter().chain([kept.clone()]).flatten().collect();
        assert_eq!(
            without_event_notices(all),
            kept.into_iter().collect::<Vec<_>>()
        );
    }

    #[test]
    fn the_sample_fallback_becomes_a_warning_banner_with_the_missing_path() {
        let notice = sample_fallback_notice(&SampleFallback {
            missing_path: "data/testmasses/full/index.json".to_owned(),
        });
        assert_eq!(notice.key.0, "data-testmasses-sample-fallback");
        assert_eq!(notice.severity, NoticeSeverity::Warning);
        assert_eq!(
            notice.args,
            vec![(
                "path".to_owned(),
                "data/testmasses/full/index.json".to_owned()
            )]
        );
        assert!(notice.report.is_none());
    }

    fn key(text: &'static str) -> MessageKey {
        MessageKey(std::borrow::Cow::Borrowed(text))
    }

    fn args() -> Vec<(String, String)> {
        vec![("mass".to_owned(), "0.5".to_owned())]
    }

    #[test]
    fn keyed_host_notices_keep_their_key_and_arguments_with_the_right_severity() {
        let cases = [
            (
                HostNotice::Rejected {
                    key: key("world-event-before-present"),
                    args: args(),
                },
                NoticeSeverity::Warning,
            ),
            (
                HostNotice::EventSkipped {
                    event: EventId(7),
                    key: key("event-mass-below-minimum"),
                    args: args(),
                },
                NoticeSeverity::Warning,
            ),
            (
                HostNotice::Fatal {
                    key: key("world-replay-stopped"),
                    args: args(),
                },
                NoticeSeverity::Error,
            ),
            (
                HostNotice::Notice {
                    key: key("world-jump-lost"),
                    args: args(),
                },
                NoticeSeverity::Info,
            ),
        ];
        for (notice, severity) in cases {
            let expected_key = match &notice {
                HostNotice::Rejected { key, .. }
                | HostNotice::EventSkipped { key, .. }
                | HostNotice::Fatal { key, .. }
                | HostNotice::Notice { key, .. } => key.clone(),
                _ => unreachable!(),
            };
            let view = notice_view(notice).expect("notice with a key");
            assert_eq!(view.key, expected_key);
            assert_eq!(view.args, args());
            assert_eq!(view.severity, severity);
            assert!(view.report.is_none());
        }
    }

    #[test]
    fn a_report_becomes_an_info_banner_titled_by_the_report_and_carrying_it() {
        let report = Report {
            title: key("report-impact-title"),
            items: Vec::new(),
            warnings: Vec::new(),
            system: None,
        };
        let view = notice_view(HostNotice::Report(EventId(1), report.clone())).expect("report");
        assert_eq!(view.key, report.title);
        assert_eq!(view.severity, NoticeSeverity::Info);
        assert_eq!(view.report, Some(report));
    }

    #[test]
    fn progress_and_event_applied_reach_the_ui() {
        // Progress : la fraction va dans `replay_fraction` (voir `product_ui::progress_after`), pas dans le bandeau.
        let applied =
            notice_view(HostNotice::EventApplied(EventId(4))).expect("notice d'information");
        assert_eq!(applied.key.0, "ui-notice-event-applied");
        assert_eq!(applied.args, vec![("event".to_owned(), "4".to_owned())]);
        assert_eq!(applied.severity, NoticeSeverity::Info);
        assert!(applied.report.is_none());
    }

    #[test]
    fn notice_view_keeps_the_event_id() {
        let report = Report {
            title: key("report-impact-title"),
            items: Vec::new(),
            warnings: Vec::new(),
            system: None,
        };
        let with_id = [
            HostNotice::Report(EventId(4), report),
            HostNotice::EventApplied(EventId(4)),
            HostNotice::EventSkipped {
                event: EventId(4),
                key: key("event-mass-below-minimum"),
                args: args(),
            },
        ];
        for notice in with_id {
            let view = notice_view(notice).expect("notice");
            assert_eq!(view.event, Some(EventId(4)));
        }
        let without_id = [
            HostNotice::Rejected {
                key: key("world-event-before-present"),
                args: args(),
            },
            HostNotice::Fatal {
                key: key("world-replay-stopped"),
                args: args(),
            },
            HostNotice::Notice {
                key: key("world-jump-lost"),
                args: args(),
            },
        ];
        for notice in without_id {
            assert_eq!(notice_view(notice).expect("notice").event, None);
        }
    }

    #[test]
    fn notices_without_a_key_to_show_are_not_converted() {
        assert!(
            notice_view(HostNotice::Progress {
                replay_fraction: 0.5
            })
            .is_none()
        );
        // A-30 (exception de E3) : les quatre notices de fichier passent par `product_file::file_notice_views`.
        assert!(notice_view(HostNotice::Imported(Vec::new())).is_none());
        assert!(notice_view(HostNotice::Exported(PathBuf::from("a.json"))).is_none());
        assert!(notice_view(HostNotice::GameSaved(PathBuf::from("a.pandora-save"))).is_none());
        assert!(notice_view(HostNotice::GameLoaded(Vec::new())).is_none());
    }
}
