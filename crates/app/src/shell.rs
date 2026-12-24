//! Démarrage, fenêtre et boucle de frame (lot R0), ordre de `contrat-api-e1.1.md` § app.
//! Ordre de démarrage : textes intégrés (aucun fichier lu) ; racine des données ; `render::probe_adapter` ; fenêtre
//! puis `Renderer::new` ; sans `Driver` : données, `World`, hôte (`product.rs`) ; avec `Driver` : ni données, ni
//! `World`, ni hôte, la boucle lit `Driver::frame_state` et `Driver::update`.
//!
//! L'exécutable n'a pas de console : toute erreur de démarrage passe par la boîte de dialogue (injectable : les tests
//! n'ouvrent jamais de vraie boîte modale). Un run avec `Driver` (`pandora-lab`, console) écrit ses erreurs sur
//! `stderr` plutôt que de bloquer sur une boîte modale.

use std::collections::HashMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use pandora_coords::CameraView;
use pandora_data::testmasses::TestMassSet;
use pandora_render::StarDraw;
use pandora_render::timestamps::GpuSample;
use pandora_render::{
    BodyDraw, PresentModeRequest, RenderError, RenderFrame, Renderer, RendererConfig, UiPaint,
    probe_adapter, validation,
};
use pandora_win_dialog::DialogKind;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

use crate::bridge::{Bridged, ShapeTable, bridge};
use crate::driver::{Driver, DriverContext};
use crate::e21_scene::E21Variant;
use crate::messages;
use crate::metrics::{self, FrameRow};
use crate::preview_bridge::{PreviewSource, preview_draw};
use crate::{AppConfig, paths, phase_log, product, sky};

/// Zone client imposée aux runs de mesure (1920 x 1080).
pub const MEASURE_CLIENT_SIZE: [u32; 2] = [1920, 1080];

/// Variable d'environnement qui impose `MEASURE_CLIENT_SIZE` au produit interactif (mesures de performance, R3 en 1080p) ;
/// sans elle, la fenêtre garde sa taille par défaut.
const MEASURE_SIZE_ENV: &str = "PANDORA_MEASURE_SIZE";

/// Taille intérieure (pixels physiques) quand le moniteur est inconnu.
const FALLBACK_WINDOW_SIZE: [u32; 2] = [1600, 900];

/// Part de la taille physique du moniteur occupée par la fenêtre du produit : laisse la place de la barre des tâches
/// et du cadre de la fenêtre (winit ne donne pas la zone de travail). `monitor.size()` est déjà physique : le facteur
/// d'échelle est pris en compte.
const WINDOW_MONITOR_FRACTION: f64 = 0.8;

/// Taille minimale plausible d'un moniteur (pixels physiques) : en dessous, la mesure est jugée fausse (moniteur
/// virtuel ou de taille nulle) et le repli est utilisé.
const MIN_MONITOR_SIZE: [u32; 2] = [640, 480];

/// Marge entre le haut du moniteur et le haut de la fenêtre, part de la hauteur du moniteur.
const WINDOW_TOP_MARGIN_FRACTION: f64 = 0.03;

/// Hauteur du titre de la fenêtre et de la barre des tâches (pixels physiques à l'échelle 1) : winit ne donne pas la
/// zone de travail, ces valeurs de Windows 11 servent à garder le bas de la fenêtre visible.
const TITLE_BAR_PX: f64 = 31.0;
const TASKBAR_PX: f64 = 48.0;

/// Marge haute (pixels physiques) entre le haut du moniteur et celui de la fenêtre.
fn window_top_margin_px(monitor_height_px: u32) -> u32 {
    (f64::from(monitor_height_px) * WINDOW_TOP_MARGIN_FRACTION).floor() as u32
}

/// Taille intérieure initiale de la fenêtre du produit pour un moniteur de `monitor_px` pixels physiques et un
/// facteur d'échelle `scale` (le titre et la barre des tâches grandissent avec lui). Moniteur inconnu ou plus petit
/// que [`MIN_MONITOR_SIZE`] : [`FALLBACK_WINDOW_SIZE`].
pub fn product_window_size(monitor_px: Option<[u32; 2]>, scale: f64) -> [u32; 2] {
    let Some([w, h]) =
        monitor_px.filter(|[w, h]| *w >= MIN_MONITOR_SIZE[0] && *h >= MIN_MONITOR_SIZE[1])
    else {
        return FALLBACK_WINDOW_SIZE;
    };
    let scale = if scale.is_finite() && scale >= 1.0 {
        scale
    } else {
        1.0
    };
    let part = |v: u32| (f64::from(v) * WINDOW_MONITOR_FRACTION).floor();
    let room =
        f64::from(h) - f64::from(window_top_margin_px(h)) - (TITLE_BAR_PX + TASKBAR_PX) * scale;
    let height = part(h).min(room.floor()).max(1.0);
    [part(w) as u32, height as u32]
}

/// Coin haut gauche (pixels physiques) d'une fenêtre de `window_px` sur un moniteur placé en `monitor_pos_px` et de
/// taille `monitor_px` : centrée horizontalement, le haut à une petite marge fixe du bord haut. Centrée verticalement,
/// elle laissait le bas sous la barre des tâches dès l'échelle 140 %.
pub fn product_window_origin(
    monitor_pos_px: [i32; 2],
    monitor_px: [u32; 2],
    window_px: [u32; 2],
) -> [i32; 2] {
    let shifted = |pos: i32, margin: i64| i32::try_from(i64::from(pos) + margin).unwrap_or(pos);
    let side = (i64::from(monitor_px[0]) - i64::from(window_px[0])).max(0) / 2;
    [
        shifted(monitor_pos_px[0], side),
        shifted(
            monitor_pos_px[1],
            i64::from(window_top_margin_px(monitor_px[1])),
        ),
    ]
}
/// Marge murale (s) ajoutée à `warmup + duration` avant d'abandonner un run de mesure bloqué.
pub const STARTUP_GRACE_S: f64 = 30.0;

/// Boîte de dialogue injectable.
pub type Dialog<'a> = &'a dyn Fn(DialogKind, &str, &str);

/// Ce qu'une source fournit pour une frame.
pub struct SourceFrame {
    pub camera: CameraView,
    pub bridged: Bridged,
    pub extra_bodies: Vec<BodyDraw>,
    pub radius_scale: f64,
    /// Objet sélectionné (marqueur agrandi, EF-11) ; `None` hors produit.
    pub selected: Option<pandora_model::ObjectId>,
    pub t_tdb_s: f64,
    pub cam_altitude_m: f64,
    pub clamped: bool,
    /// Colonne `sim_stale` (D93) : l'image n'affiche pas l'instant voulu (voir `metrics::is_stale`).
    pub stale: bool,
    pub capture: Option<String>,
    pub ui: Option<UiPaint>,
    pub done: bool,
}

/// Origine de l'état affiché : `Driver` (mesures) ou produit (hôte de simulation).
pub trait FrameSource {
    fn next(&mut self, ctx: &DriverContext, window: &Window) -> Result<SourceFrame, String>;
    fn on_window_event(&mut self, _window: &Window, _event: &WindowEvent) {}
    /// Masses-tests de la dernière image de `next`, lues sans copie ; `None` : celles de `SourceFrame::bridged`.
    fn points(&self) -> Option<&[pandora_coords::UniversePos]> {
        None
    }
    /// Positions retardées de la frame pour les ombres (lot 2e d'E1.2) ; `None` : positions géométriques (mesures du lab).
    fn light_time(&self) -> Option<&dyn pandora_render::shadows::LightTimeSource> {
        None
    }
    /// Aperçu d'orbite du créateur (EF-49) à dessiner sur cette image ; `None` : aucun.
    fn orbit_preview(&self) -> Option<PreviewSource<'_>> {
        None
    }
    fn finish(&mut self, out_dir: Option<&Path>) -> Result<(), String>;
    /// Vrai quand l'utilisateur a demandé à quitter (commande `Quit`).
    fn quit_requested(&self) -> bool {
        false
    }
    /// Jeu de masses-tests réellement chargé (ADR-0019 point 4) ; `None` pour une source sans masses-tests (lab).
    fn test_mass_set(&self) -> Option<TestMassSet> {
        None
    }
    /// Scène de charge chargée (`--load-scene`) : décomptes pour `run.json` ; `None` hors de ce mode.
    fn load_scene(&self) -> Option<LoadSceneCounts> {
        None
    }
    /// Scène du banc d'entrée d'E2.1 (`--e21-scene`) : décomptes pour `run.json` ; `None` hors de ce mode.
    fn e21_scene(&self) -> Option<E21SceneCounts> {
        None
    }
}

struct DriverSource {
    driver: Box<dyn Driver>,
}

impl FrameSource for DriverSource {
    fn next(&mut self, ctx: &DriverContext, _window: &Window) -> Result<SourceFrame, String> {
        let state = self.driver.frame_state(ctx)?;
        let frame = self.driver.update(ctx)?;
        Ok(SourceFrame {
            camera: frame.camera,
            bridged: bridge(&state, &ShapeTable::default()),
            extra_bodies: frame.extra_bodies,
            radius_scale: 1.0,
            selected: None,
            t_tdb_s: self.driver.fixed_time_tdb_s().unwrap_or(state.t_tdb_s),
            cam_altitude_m: frame.cam_altitude_m,
            clamped: frame.clamped,
            stale: false,
            capture: frame.capture,
            ui: None,
            done: frame.done,
        })
    }

    fn finish(&mut self, out_dir: Option<&Path>) -> Result<(), String> {
        match out_dir {
            Some(dir) => self.driver.finish(dir),
            None => Err("un run de mesure exige --metrics (dossier de sortie)".to_owned()),
        }
    }
}

/// Point d'entrée : voir `lib.rs`.
pub fn run_with(
    cfg: AppConfig,
    driver: Option<Box<dyn Driver>>,
    dialog: Dialog<'_>,
    exe_dir: &Path,
) -> i32 {
    pandora_render::profiling::start();
    let measuring = driver.is_some();
    // T-E3 : journal de phase et chien de garde AVANT toute initialisation GPU : un blocage du chargeur Vulkan ou du
    // pilote pendant la sonde de l'adaptateur doit lui aussi laisser une trace (le prototype démarrait le chien de
    // garde après `create_instance`).
    if let Some(dir) = &cfg.metrics_dir
        && let Err(e) = phase_log::open_journal(dir)
    {
        eprintln!("avertissement : journal de phase indisponible : {e}");
    }
    phase_log::enter("startup");
    let (scenario, warmup_s, duration_s) = driver.as_ref().map_or((None, 0.0, 0.0), |d| {
        let info = d.info();
        (Some(info.scenario), info.warmup_s, info.duration_s)
    });
    // Pas de chien de garde sans adaptateur (sonde forcée à l'échec, tests) : le processus rend la main tout de suite.
    let deadline = (measuring && !cfg.force_no_adapter)
        .then(|| Instant::now() + Duration::from_secs_f64(warmup_s + duration_s + STARTUP_GRACE_S));
    if let Some(deadline) = deadline {
        spawn_watchdog(deadline);
    }
    let fail = |text: String| -> i32 {
        // Avant la boîte de dialogue, qui attend l'utilisateur ; `stderr` peut être fermé, sans conséquence.
        phase_log::journal_incident("error", &text);
        let _ = writeln!(std::io::stderr(), "erreur : {text}");
        if !measuring {
            dialog(DialogKind::Error, messages::TITLE, &text);
        }
        1
    };
    // 2. racine des données (produit seulement : un `Driver` n'en lit pas).
    let root = if measuring {
        cfg.root.clone()
    } else {
        match paths::resolve_root(cfg.root.as_deref(), exe_dir) {
            Some(root) => Some(root),
            None => {
                let searched = cfg.root.as_deref().unwrap_or(exe_dir);
                return fail(messages::data_not_found(&searched.display().to_string()));
            }
        }
    };
    // 3. adaptateur, AVANT toute fenêtre (EF-34b, CA-66).
    let renderer_cfg = RendererConfig {
        present_mode: cfg.present_mode,
        validation: cfg.validation,
        force_no_adapter: cfg.force_no_adapter,
    };
    phase_log::enter("adapter");
    if let Err(e) = probe_adapter(&renderer_cfg) {
        return fail(messages::render_error(&e));
    }
    phase_log::enter("event_loop");
    // 4. et 5. fenêtre, rendu, source de frames.
    let event_loop = match EventLoop::new() {
        Ok(l) => l,
        Err(e) => {
            return fail(messages::startup_failure(&format!(
                "boucle d'événements : {e}"
            )));
        }
    };
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App {
        cfg: renderer_cfg,
        metrics_dir: cfg.metrics_dir,
        root,
        exe_dir: exe_dir.to_path_buf(),
        driver,
        scenario,
        warmup_s,
        duration_s,
        deadline,
        load_scene: cfg.load_scene,
        e21_scene: cfg.e21_scene,
        running: None,
        outcome: None,
    };
    if let Err(e) = event_loop.run_app(&mut app) {
        return fail(messages::startup_failure(&format!(
            "boucle d'événements : {e}"
        )));
    }
    phase_log::enter("exit");
    match app.outcome {
        Some(Err(text)) => fail(text),
        _ => 0,
    }
}

/// Période du battement du chien de garde dans le journal de phase.
const HEARTBEAT_PERIOD: Duration = Duration::from_secs(1);

/// Chien de garde des runs de mesure : un blocage GPU ou pilote dans `redraw` n'est pas visible de la boucle
/// d'événements ; à l'échéance murale le processus journalise la dernière phase, écrit sur `stderr` et abandonne le processus (`abort`, code non nul différent de 1).
/// Il bat aussi le journal de phase chaque seconde (CA-13) : un processus tué de l'extérieur laisse ainsi la dernière
/// phase et le dernier numéro de frame atteints.
fn spawn_watchdog(deadline: Instant) {
    let spawned = std::thread::Builder::new()
        .name("watchdog".into())
        .spawn(move || {
            let mut next_beat = Instant::now() + HEARTBEAT_PERIOD;
            loop {
                let now = Instant::now();
                if now >= deadline {
                    expire();
                }
                if now >= next_beat {
                    phase_log::heartbeat();
                    next_beat = now + HEARTBEAT_PERIOD;
                }
                let next = deadline.min(next_beat);
                std::thread::sleep(
                    next.saturating_duration_since(now)
                        .clamp(Duration::from_millis(10), Duration::from_millis(500)),
                );
            }
        });
    if let Err(e) = spawned {
        let _ = writeln!(
            std::io::stderr(),
            "avertissement : chien de garde non démarré : {e}"
        );
    }
}

/// Code de sortie du processus à l'échéance du chien de garde : `abort` sous Windows = échec rapide
/// `STATUS_STACK_BUFFER_OVERRUN`, 0xC0000409 (3221226505 non signé). Le harnais le lit comme un arrêt (code != 0).
pub const WATCHDOG_EXIT_CODE_WINDOWS: u32 = 0xC000_0409;

/// Échéance dépassée : `stderr` d'abord, puis journal (`try_lock`), puis `abort`. `writeln!` et non `eprintln!` :
/// celui-ci panique si `stderr` est fermé, ce qui tuerait le fil du chien de garde sans sortie du processus.
/// Pas de `process::exit` : sous Windows il appelle `ExitProcess`, qui arrête les autres fils puis exécute les
/// `DLL_PROCESS_DETACH` ; un pilote bloqué au détachement laisse le processus suspendu (le symptôme E3) et aucun fil de
/// secours ne survit pour l'achever. `abort` termine le processus sans détachement des DLL.
fn expire() -> ! {
    let snap = phase_log::watchdog_snapshot();
    let _ = writeln!(
        std::io::stderr(),
        "erreur : échéance murale dépassée (blocage détecté par le chien de garde ; dernière phase : {})",
        snap.fields()
    );
    phase_log::journal_watchdog(&snap);
    std::process::abort()
}

struct App {
    cfg: RendererConfig,
    metrics_dir: Option<PathBuf>,
    root: Option<PathBuf>,
    exe_dir: PathBuf,
    driver: Option<Box<dyn Driver>>,
    scenario: Option<String>,
    warmup_s: f64,
    duration_s: f64,
    deadline: Option<Instant>,
    /// `--load-scene` : le produit charge la scène de charge (ENF-26).
    load_scene: bool,
    /// `--e21-scene` : banc d'entrée d'E2.1 (CA-169).
    e21_scene: Option<E21Variant>,
    running: Option<Running>,
    /// `Some(Err(texte))` : échec à afficher ; `Some(Ok(()))` : fin normale.
    outcome: Option<Result<(), String>>,
}

struct Running {
    window: Arc<Window>,
    renderer: Renderer,
    source: Box<dyn FrameSource>,
    rows: Vec<FrameRow>,
    gpu_samples: HashMap<u64, GpuSample>,
    t_start: Option<Instant>,
    /// Capture demandée par une frame qui a été sautée (fenêtre masquée) : reportée à la frame suivante.
    pending_capture: Option<String>,
    /// Maximum, sur la fenêtre mesurée (après la chauffe), des participants du plan d'ombres construit (`shadows.participants`).
    shadow_participants_max: usize,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.running.is_some() {
            return;
        }
        match self.init(event_loop) {
            Ok(running) => {
                running.window.request_redraw();
                self.running = Some(running);
            }
            Err(text) => self.stop(event_loop, Err(text)),
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(running) = self.running.as_mut() else {
            return;
        };
        running.source.on_window_event(&running.window, &event);
        match event {
            WindowEvent::CloseRequested if self.driver.is_some() => self.stop(
                event_loop,
                Err("fenêtre fermée avant la fin du run".to_owned()),
            ),
            WindowEvent::CloseRequested => self.end_run(event_loop),
            WindowEvent::Resized(size) => running.renderer.resize(size.width, size.height),
            WindowEvent::RedrawRequested => match self.redraw() {
                Ok(true) => self.end_run(event_loop),
                Ok(false) => {}
                Err(text) => self.stop(event_loop, Err(text)),
            },
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.deadline.is_some_and(|d| Instant::now() > d) {
            self.stop(
                event_loop,
                Err("échéance murale dépassée : aucune frame menée à terme à temps".to_owned()),
            );
            return;
        }
        if let Some(running) = &self.running {
            running.window.request_redraw();
        }
    }
}

/// Chargements du démarrage qui ne dépendent ni de la fenêtre ni du GPU, chacun sur son fil.
struct Preload {
    world: JoinHandle<Result<product::LoadedWorld, String>>,
    stars: JoinHandle<Result<Vec<StarDraw>, String>>,
}

impl Preload {
    fn start(
        root: &Path,
        exe_dir: &Path,
        load_scene: bool,
        e21: Option<E21Variant>,
    ) -> Result<Self, String> {
        let (world_root, stars_root) = (root.to_path_buf(), root.to_path_buf());
        let exe_dir = exe_dir.to_path_buf();
        Ok(Self {
            world: named_thread("startup-world", move || {
                product::LoadedWorld::load(&world_root, &exe_dir, load_scene, e21)
            })?,
            stars: named_thread("startup-stars", move || sky::load_draws(&stars_root))?,
        })
    }
}

fn named_thread<T: Send + 'static>(
    name: &str,
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<JoinHandle<T>, String> {
    std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(work)
        .map_err(|e| messages::startup_failure(&format!("fil {name} : {e}")))
}

/// Résultat d'un fil de démarrage ; une erreur ou une panique devient l'erreur de démarrage affichée à l'utilisateur.
fn joined<T>(handle: JoinHandle<Result<T, String>>) -> Result<T, String> {
    handle
        .join()
        .unwrap_or_else(|_| Err("un chargement du démarrage s'est interrompu".to_owned()))
        .map_err(|e| messages::startup_failure(&e))
}

impl App {
    fn stop(&mut self, event_loop: &ActiveEventLoop, outcome: Result<(), String>) {
        self.outcome = Some(outcome);
        event_loop.exit();
    }

    /// Fin normale : écrit les sorties, puis quitte.
    fn end_run(&mut self, event_loop: &ActiveEventLoop) {
        let result = self.finish();
        self.stop(event_loop, result);
    }

    fn init(&mut self, event_loop: &ActiveEventLoop) -> Result<Running, String> {
        let measuring = self.driver.is_some() || std::env::var_os(MEASURE_SIZE_ENV).is_some();
        let mut attributes = Window::default_attributes().with_title("Pandora");
        attributes = if measuring {
            attributes
                .with_inner_size(PhysicalSize::new(
                    MEASURE_CLIENT_SIZE[0],
                    MEASURE_CLIENT_SIZE[1],
                ))
                .with_resizable(false)
        } else {
            let monitor = event_loop
                .primary_monitor()
                .or_else(|| event_loop.available_monitors().next());
            let monitor_px = monitor.as_ref().map(|m| [m.size().width, m.size().height]);
            let scale = monitor.as_ref().map_or(1.0, |m| m.scale_factor());
            let [width, height] = product_window_size(monitor_px, scale);
            let attributes = attributes.with_inner_size(PhysicalSize::new(width, height));
            match (monitor.as_ref(), monitor_px) {
                (Some(m), Some(size)) => {
                    let pos = m.position();
                    let [x, y] = product_window_origin([pos.x, pos.y], size, [width, height]);
                    attributes.with_position(winit::dpi::PhysicalPosition::new(x, y))
                }
                _ => attributes,
            }
        };
        // Données, monde et ciel du produit, préparés pendant la création de la fenêtre et du renderer (CA-192). Une
        // erreur de fenêtre ou de renderer est rendue sans attendre ces fils : le processus se termine.
        let preload = match &self.driver {
            Some(_) => None,
            None => {
                let root = self.root.clone().ok_or("racine des données absente")?;
                Some(Preload::start(
                    &root,
                    &self.exe_dir,
                    self.load_scene,
                    self.e21_scene,
                )?)
            }
        };
        phase_log::enter("window");
        let window =
            Arc::new(event_loop.create_window(attributes).map_err(|e| {
                messages::startup_failure(&format!("création de la fenêtre : {e}"))
            })?);
        let assets = self
            .root
            .as_deref()
            .map_or_else(PathBuf::new, |r| r.join("assets"));
        phase_log::enter("renderer");
        let mut renderer = Renderer::new(Arc::clone(&window), self.cfg, &assets)
            .map_err(|e: RenderError| messages::render_error(&e))?;
        // CA-14 : le repli est journalisé dès la création de la swapchain, pas seulement en fin de run.
        if let Some(reason) = renderer.present_fallback_reason() {
            eprintln!("PANDORA_PRESENT_FALLBACK {reason}");
        }
        phase_log::enter("source");
        let source: Box<dyn FrameSource> = match self.driver.take() {
            Some(driver) => Box::new(DriverSource { driver }),
            None => {
                let root = self.root.clone().ok_or("racine des données absente")?;
                let Preload { world, stars } = preload.ok_or("données du démarrage absentes")?;
                let loaded = joined(world)?;
                let source =
                    product::ProductSource::new(&window, &renderer, root, &self.exe_dir, loaded)
                        .map_err(|e| messages::startup_failure(&e))?;
                // R3 : le ciel réel, téléversé une seule fois ; un catalogue absent ou corrompu est une erreur de démarrage.
                phase_log::enter("sky");
                sky::install(&mut renderer, &joined(stars)?);
                Box::new(source)
            }
        };
        Ok(Running {
            window,
            renderer,
            source,
            rows: Vec::new(),
            gpu_samples: HashMap::new(),
            t_start: None,
            pending_capture: None,
            shadow_participants_max: 0,
        })
    }

    /// Une frame. `Ok(true)` quand le run est terminé.
    fn redraw(&mut self) -> Result<bool, String> {
        let frame_start = Instant::now();
        let total_s = self.warmup_s + self.duration_s;
        let measuring = self.scenario.is_some();
        let out_dir = self.metrics_dir.clone();
        let running = self.running.as_mut().ok_or("rendu sans fenêtre")?;
        let t_start = *running.t_start.get_or_insert(frame_start);
        let wall_s = frame_start.duration_since(t_start).as_secs_f64();
        if running.source.quit_requested() || (measuring && wall_s >= total_s) {
            return Ok(true);
        }
        let size = running.renderer.size_px();
        let frame_index = running.renderer.frames_rendered();
        phase_log::frame(frame_index);
        let skipped_before = running.renderer.frames_skipped();
        let recoveries_before = running.renderer.surface_recoveries();
        let mut sf = running.source.next(
            &DriverContext {
                frame_index,
                wall_s,
                viewport_px: size,
            },
            &running.window,
        )?;
        let mut bodies = sf.bridged.bodies;
        bodies.extend(sf.extra_bodies);
        // EF-11 : marqueurs des objets de moins de 2 px ; calculés ici car ils dépendent de la caméra et de la taille.
        let markers = crate::bridge::markers(
            &sf.camera,
            size,
            sf.radius_scale,
            &sf.bridged.marker_sources,
            sf.selected,
        );
        let render_frame = RenderFrame {
            camera: sf.camera,
            lights: &sf.bridged.lights,
            bodies: &bodies,
            points: running.source.points().unwrap_or(&sf.bridged.points),
            markers: &markers,
            radius_scale: sf.radius_scale,
            t_tdb_s: sf.t_tdb_s,
            light_time: running.source.light_time(),
        };
        let preview = running
            .source
            .orbit_preview()
            .and_then(|source| preview_draw(&source, &sf.bridged.marker_sources));
        running.renderer.set_orbit_preview(preview.as_ref());
        let capture = sf
            .capture
            .clone()
            .or_else(|| running.pending_capture.take());
        if capture.is_some() {
            running.renderer.request_capture();
        }
        let timings = running
            .renderer
            .render(&render_frame, sf.ui.as_mut())
            .map_err(|e| e.to_string())?;
        let recoveries = running.renderer.surface_recoveries();
        if recoveries != recoveries_before {
            phase_log::journal_incident(
                "surface",
                &format!(
                    "recréation n° {recoveries} : {}",
                    running.renderer.surface_loss_cause()
                ),
            );
        }
        if running.renderer.frames_skipped() != skipped_before {
            running.pending_capture = capture;
            return Ok(false);
        }
        if let Some(name) = &capture {
            save_capture(&mut running.renderer, out_dir.as_deref(), name)?;
        }
        let cpu_frame_ms = frame_start.elapsed().as_secs_f64() * 1000.0;
        for sample in running.renderer.take_gpu_samples() {
            running.gpu_samples.insert(sample.frame, sample);
        }
        if wall_s >= self.warmup_s {
            running.shadow_participants_max = running
                .shadow_participants_max
                .max(running.renderer.shadow_participants());
        }
        running.rows.push(FrameRow {
            frame: frame_index,
            t_wall_s: wall_s,
            cpu_frame_ms,
            cpu_wait_ms: running.renderer.last_cpu_wait_ms().min(cpu_frame_ms),
            cpu_submit_ms: timings.cpu_record_ms + timings.cpu_submit_ms,
            gpu: None,
            sim_t_tdb_s: sf.t_tdb_s,
            sim_clamped: sf.clamped,
            sim_stale: sf.stale,
            cam_altitude_m: sf.cam_altitude_m,
        });
        if frame_index == 0 {
            println!("PANDORA_FIRST_FRAME");
            let _ = std::io::stdout().flush();
        }
        Ok(sf.done)
    }

    /// Fin de run : résultats GPU, fichiers de la source, destruction ordonnée des ressources GPU, PUIS instantané de
    /// validation (les messages émis à la destruction comptent), `run.json` et `PANDORA_DONE`.
    fn finish(&mut self) -> Result<(), String> {
        phase_log::enter("finish.begin");
        let Running {
            window,
            mut renderer,
            mut source,
            mut rows,
            mut gpu_samples,
            shadow_participants_max,
            ..
        } = self.running.take().ok_or("fin de run sans fenêtre")?;
        phase_log::enter("finish.drain_gpu");
        for sample in renderer.drain_gpu_samples() {
            gpu_samples.insert(sample.frame, sample);
        }
        for row in &mut rows {
            row.gpu = gpu_samples.remove(&row.frame);
        }
        let out_dir = self.metrics_dir.clone();
        phase_log::enter("finish.source");
        let source_result = match &out_dir {
            Some(dir) => std::fs::create_dir_all(dir)
                .map_err(|e| format!("création de {} : {e}", dir.display()))
                .and_then(|()| source.finish(Some(dir))),
            None => source.finish(None),
        };
        let display_refresh_hz = metrics::refresh_hz_from_millihertz(
            window
                .current_monitor()
                .and_then(|m| m.refresh_rate_millihertz()),
        );
        let adapter = renderer.adapter_info();
        let requested = self.cfg.present_mode;
        let obtained = renderer.present_mode_obtained();
        let fallback = renderer.present_fallback_reason().map(str::to_owned);
        let layer_active = renderer.validation_layer_active();
        let skipped = renderer.frames_skipped();
        let resolution = renderer.size_px();
        let test_mass_set = source.test_mass_set();
        let load_scene = source.load_scene();
        let e21_scene = source.e21_scene();
        let shadows_enabled = renderer.shadows_enabled();

        // Destruction explicite, des ressources dérivées vers le device.
        phase_log::enter("finish.drop_source");
        drop(source);
        phase_log::enter("finish.drop_renderer");
        drop(renderer);
        phase_log::enter("finish.drop_window");
        drop(window);
        phase_log::enter("finish.write_outputs");
        let snapshot = validation::snapshot();
        source_result?;
        if let Some(dir) = out_dir {
            let run_json = run_json(&RunMeta {
                scenario: self.scenario.clone(),
                warmup_s: self.warmup_s,
                duration_s: self.duration_s,
                requested,
                obtained,
                fallback,
                resolution,
                display_refresh_hz,
                validation_requested: self.cfg.validation,
                layer_active,
                snapshot: &snapshot,
                adapter: &adapter,
                rows: &rows,
                skipped,
                test_mass_set,
                load_scene,
                e21_scene,
                shadows_enabled,
                shadow_participants: shadow_participants_max,
            });
            metrics::write_outputs(&dir, &rows, &run_json)?;
        }
        println!("PANDORA_DONE");
        let _ = std::io::stdout().flush();
        phase_log::enter("finish.done");
        Ok(())
    }
}

fn save_capture(renderer: &mut Renderer, out_dir: Option<&Path>, name: &str) -> Result<(), String> {
    let dir = out_dir.ok_or("capture demandée sans dossier de sortie (--metrics)")?;
    let capture = renderer
        .take_capture()
        .map_err(|e| e.to_string())?
        .ok_or("capture demandée mais aucune image relue")?;
    std::fs::create_dir_all(dir).map_err(|e| format!("création de {} : {e}", dir.display()))?;
    let path = dir.join(name);
    crate::png::write_rgba(&path, capture.size[0], capture.size[1], &capture.rgba)?;
    println!("PANDORA_CAPTURE {}", path.display());
    Ok(())
}

/// Données de `run.json` (schéma `pandora-run/2`, lu par `tools/harness`).
pub struct RunMeta<'a> {
    pub scenario: Option<String>,
    pub warmup_s: f64,
    pub duration_s: f64,
    pub requested: PresentModeRequest,
    pub obtained: PresentModeRequest,
    pub fallback: Option<String>,
    pub resolution: [u32; 2],
    /// Fréquence de l'écran de la fenêtre (Hz), `None` si le système ne la donne pas.
    pub display_refresh_hz: Option<f64>,
    pub validation_requested: bool,
    pub layer_active: bool,
    pub snapshot: &'a validation::ValidationSnapshot,
    pub adapter: &'a pandora_render::AdapterInfo,
    pub rows: &'a [FrameRow],
    pub skipped: u64,
    /// Jeu de masses-tests chargé : exigé `Full` par le harnais pour ENF-01 / ENF-03.
    pub test_mass_set: Option<TestMassSet>,
    /// Scène de charge (`--load-scene`) : corps chargés et publiés. `None` : produit normal, `run.json` inchangé.
    pub load_scene: Option<LoadSceneCounts>,
    /// Banc d'entrée d'E2.1 (`--e21-scene`). `None` : `run.json` inchangé.
    pub e21_scene: Option<E21SceneCounts>,
    /// Valeur réelle de `PostSettings::shadows_enabled` au moment de la mesure (`shadows.enabled`, CA-150, CA-152).
    pub shadows_enabled: bool,
    /// Maximum, sur la fenêtre mesurée, des participants du plan d'ombres réellement construit (0 : plan inactif).
    pub shadow_participants: usize,
}

/// Décomptes de la scène de charge consignés dans `run.json` (`loadScene`) : `massive` et `test_masses` chargés dans le monde, les
/// deux suivants lus dans la dernière image publiée (preuve que le monde publie bien tout).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoadSceneCounts {
    pub massive: usize,
    pub test_masses: usize,
    pub published_massive: usize,
    pub published_test_masses: usize,
}

/// Banc d'entrée d'E2.1 dans `run.json` (`e21Scene`) : décomptes chargés puis publiés, comme `loadScene`, plus le nombre
/// d'astres posés et la longueur du journal à la fin du run (un événement de simulation en plus des poses est un parasite :
/// collision, dissolution de sous-système...).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct E21SceneCounts {
    pub variant: E21Variant,
    pub counts: LoadSceneCounts,
    pub created: usize,
    pub journal_events: usize,
}

/// Valeur de `testMassSet` dans `run.json` (`tools/README.md`) : `"Full"` ou `"Sample"`.
pub fn test_mass_set_name(set: TestMassSet) -> &'static str {
    match set {
        TestMassSet::Full => "Full",
        TestMassSet::Sample => "Sample",
    }
}

/// Construit `run.json`.
pub fn run_json(m: &RunMeta<'_>) -> serde_json::Value {
    let mut json = serde_json::json!({
        "schema": metrics::RUN_SCHEMA,
        "build": if cfg!(debug_assertions) { "debug" } else { "release" },
        "profiling": cfg!(feature = "profiling"),
        "gitCommit": metrics::GIT_COMMIT,
        "adapter": {
            "name": m.adapter.name,
            "vendor": m.adapter.vendor_id,
            "device": m.adapter.device_id,
            "deviceType": m.adapter.device_type,
            "backend": m.adapter.backend,
        },
        "driver": { "name": m.adapter.driver, "info": m.adapter.driver_info },
        "presentModeRequested": m.requested.as_str(),
        "presentModeObtained": m.obtained.as_str(),
        "resolution": m.resolution,
        "displayRefreshHz": m.display_refresh_hz,
        "warmupS": m.warmup_s,
        "durationS": m.duration_s,
        "scenario": m.scenario,
        "validation": {
            "requested": m.validation_requested,
            "layerActive": m.layer_active,
            "errors": m.snapshot.errors,
            "warnings": m.snapshot.warnings,
            "firstMessages": m.snapshot.first_messages,
        },
        "passes": pandora_render::frame_graph::PASS_NAMES,
        "frames": m.rows.len(),
        "skippedFrames": m.skipped,
        "framesWithGpuTimes": m.rows.iter().filter(|r| r.gpu.is_some()).count(),
        "lastPhase": phase_log::last(),
        "shadows": { "enabled": m.shadows_enabled, "participants": m.shadow_participants },
    });
    if let Some(set) = m.test_mass_set {
        json["testMassSet"] = serde_json::Value::from(test_mass_set_name(set));
    }
    if let Some(c) = m.load_scene {
        json["loadScene"] = serde_json::json!({
            "massive": c.massive,
            "testMasses": c.test_masses,
            "publishedMassive": c.published_massive,
            "publishedTestMasses": c.published_test_masses,
        });
    }
    if let Some(e) = m.e21_scene {
        json["e21Scene"] = serde_json::json!({
            "scene": e.variant.name(),
            "massive": e.counts.massive,
            "testMasses": e.counts.test_masses,
            "publishedMassive": e.counts.published_massive,
            "publishedTestMasses": e.counts.published_test_masses,
            "created": e.created,
            "journalEvents": e.journal_events,
        });
    }
    if m.requested != m.obtained {
        json["presentFallbackReason"] = serde_json::Value::from(
            m.fallback
                .clone()
                .unwrap_or_else(|| "mode de présentation différent du mode demandé".to_owned()),
        );
    }
    json
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn the_product_window_keeps_its_bottom_visible_at_every_scale() {
        // 1920 x 1080 physiques ; titre 31 px et barre des tâches 48 px à l'échelle 1, proportionnels à l'échelle.
        for scale in [1.0_f64, 1.5, 2.0] {
            let [w, h] = product_window_size(Some([1920, 1080]), scale);
            let [x, y] = product_window_origin([0, 0], [1920, 1080], [w, h]);
            let bottom = f64::from(y) + 31.0 * scale + f64::from(h);
            assert!(
                bottom <= 1080.0 - 48.0 * scale,
                "échelle {scale} : bas à {bottom}"
            );
            assert!(y >= 0 && x >= 0 && w > 0 && h > 0);
            assert_eq!(x, (1920 - i32::try_from(w).unwrap()) / 2, "centrée en x");
            assert_eq!(y, 32, "haut à 3 % de la hauteur");
        }
        assert_eq!(product_window_size(Some([1920, 1080]), 1.0), [1536, 864]);
        assert_eq!(product_window_size(Some([2560, 1440]), 1.5), [2048, 1152]);
        assert_eq!(
            product_window_origin([1920, 0], [1920, 1080], [1536, 864]),
            [2112, 32]
        );
        assert_eq!(
            product_window_origin([0, 0], [800, 600], [1600, 900]),
            [0, 18],
            "jamais hors du moniteur à gauche"
        );
    }

    #[test]
    fn an_unknown_or_degenerate_monitor_uses_the_fallback_size() {
        assert_eq!(product_window_size(None, 1.0), [1600, 900]);
        for monitor in [[0, 0], [1, 1], [639, 1080], [1920, 479], [0, 1080]] {
            assert_eq!(product_window_size(Some(monitor), 1.0), [1600, 900]);
        }
        assert_eq!(product_window_size(Some([640, 480]), 1.0), [512, 384]);
        // Échelle non finie : traitée comme 1.
        assert_eq!(
            product_window_size(Some([1920, 1080]), f64::NAN),
            [1536, 864]
        );
    }

    fn config(force_no_adapter: bool, root: Option<PathBuf>) -> AppConfig {
        AppConfig {
            root,
            metrics_dir: None,
            present_mode: PresentModeRequest::Fifo,
            force_no_adapter,
            validation: false,
            load_scene: false,
            e21_scene: None,
        }
    }

    fn make_root(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pandora-shell-{name}-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("data")).expect("data/");
        std::fs::write(dir.join(paths::ROOT_MARKER), "{}").expect("marqueur");
        dir
    }

    /// CA-66 : aucun adaptateur compatible (forcé par `--force-no-adapter`) -> boîte de dialogue d'erreur FR et EN
    /// avec la marche à suivre, code de sortie non nul, et AUCUNE fenêtre ni `Renderer` créés (la boucle
    /// d'événements n'est jamais atteinte : sinon ce test ouvrirait une fenêtre). La boîte est injectée : pas de
    /// vraie boîte modale.
    #[test]
    fn ca66_no_compatible_adapter_shows_the_dialog_and_exits_cleanly() {
        let root = make_root("ca66");
        let shown = RefCell::new(Vec::new());
        let dialog = |kind: DialogKind, title: &str, body: &str| {
            shown
                .borrow_mut()
                .push((kind, title.to_owned(), body.to_owned()));
        };
        let code = run_with(config(true, Some(root.clone())), None, &dialog, &root);
        assert_ne!(code, 0);
        let shown = shown.into_inner();
        assert_eq!(shown.len(), 1, "une seule boîte attendue : {shown:?}");
        let (kind, title, body) = &shown[0];
        assert_eq!(*kind, DialogKind::Error);
        assert_eq!(title, messages::TITLE);
        assert!(body.contains("No compatible graphics adapter"), "{body}");
        assert!(
            body.contains("Aucun adaptateur graphique compatible"),
            "{body}"
        );
        assert!(
            body.contains("--force-no-adapter"),
            "raison absente : {body}"
        );
        assert!(
            body.contains("driver") && body.contains("pilote"),
            "marche à suivre absente : {body}"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    /// Données introuvables : boîte de dialogue FR / EN, code non nul, avant la sonde de l'adaptateur.
    #[test]
    fn missing_data_shows_the_dialog_before_probing_the_adapter() {
        let empty =
            std::env::temp_dir().join(format!("pandora-shell-empty-{}", std::process::id()));
        std::fs::create_dir_all(&empty).expect("dossier vide");
        let shown = RefCell::new(Vec::new());
        let dialog = |_: DialogKind, _: &str, body: &str| shown.borrow_mut().push(body.to_owned());
        let code = run_with(config(true, Some(empty.clone())), None, &dialog, &empty);
        assert_ne!(code, 0);
        let shown = shown.into_inner();
        assert_eq!(shown.len(), 1);
        assert!(shown[0].contains("Data folder not found") && shown[0].contains("introuvable"));
        assert!(
            !shown[0].contains("graphics adapter"),
            "la sonde ne devait pas avoir lieu"
        );
        let _ = std::fs::remove_dir_all(empty);
    }

    /// Avec un `Driver`, l'absence d'adaptateur n'ouvre pas de boîte modale (console) : `stderr` et code non nul.
    #[test]
    fn a_driver_run_never_opens_a_modal_dialog() {
        struct Never;
        impl Driver for Never {
            fn info(&self) -> crate::driver::DriverInfo {
                crate::driver::DriverInfo {
                    scenario: "t".into(),
                    warmup_s: 0.0,
                    duration_s: 1.0,
                }
            }
            fn fixed_time_tdb_s(&self) -> Option<f64> {
                None
            }
            fn frame_state(
                &mut self,
                _: &DriverContext,
            ) -> Result<pandora_world::FrameState, String> {
                Err("non appelé".into())
            }
            fn update(&mut self, _: &DriverContext) -> Result<crate::driver::DriverFrame, String> {
                Err("non appelé".into())
            }
            fn finish(&mut self, _: &Path) -> Result<(), String> {
                Ok(())
            }
        }
        let dialog = |_: DialogKind, _: &str, _: &str| panic!("boîte modale interdite");
        let code = run_with(
            config(true, None),
            Some(Box::new(Never)),
            &dialog,
            Path::new("."),
        );
        assert_ne!(code, 0);
    }

    #[test]
    fn run_json_reports_the_present_mode_fallback_only_when_it_differs() {
        let adapter = pandora_render::AdapterInfo {
            name: "gpu".into(),
            driver: "d".into(),
            backend: "Vulkan".into(),
            vendor_id: 1,
            device_id: 2,
            device_type: "DiscreteGpu".into(),
            driver_info: "i".into(),
        };
        let snapshot = validation::ValidationSnapshot {
            errors: 0,
            warnings: 0,
            first_messages: vec![],
        };
        let meta = |obtained| RunMeta {
            scenario: Some("path".into()),
            warmup_s: 1.0,
            duration_s: 2.0,
            requested: PresentModeRequest::Immediate,
            obtained,
            fallback: Some("raison".into()),
            resolution: [1920, 1080],
            display_refresh_hz: Some(144.0),
            validation_requested: false,
            layer_active: false,
            snapshot: &snapshot,
            adapter: &adapter,
            rows: &[],
            skipped: 0,
            test_mass_set: Some(TestMassSet::Full),
            load_scene: None,
            e21_scene: None,
            shadows_enabled: true,
            shadow_participants: 25,
        };
        let same = run_json(&meta(PresentModeRequest::Immediate));
        assert_eq!(same["testMassSet"], "Full", "jeu chargé, ADR-0019 point 4");
        assert!(same.get("presentFallbackReason").is_none());
        assert!(
            same.get("loadScene").is_none(),
            "sans --load-scene, run.json est inchangé"
        );
        let loaded = run_json(&RunMeta {
            test_mass_set: None,
            load_scene: Some(LoadSceneCounts {
                massive: 300,
                test_masses: 10_000,
                published_massive: 300,
                published_test_masses: 10_000,
            }),
            ..meta(PresentModeRequest::Immediate)
        });
        assert!(
            same.get("e21Scene").is_none(),
            "sans --e21-scene, run.json est inchangé"
        );
        let e21 = run_json(&RunMeta {
            e21_scene: Some(E21SceneCounts {
                variant: E21Variant::Tight,
                counts: LoadSceneCounts {
                    massive: 37,
                    test_masses: 10_000,
                    published_massive: 37,
                    published_test_masses: 10_000,
                },
                created: 11,
                journal_events: 11,
            }),
            ..meta(PresentModeRequest::Immediate)
        });
        assert_eq!(e21["e21Scene"]["scene"], "tight");
        assert_eq!(e21["e21Scene"]["publishedMassive"], 37);
        assert_eq!(e21["e21Scene"]["journalEvents"], 11);
        assert_eq!(e21["testMassSet"], "Full", "monde du produit");
        assert_eq!(loaded["loadScene"]["massive"], 300);
        assert_eq!(loaded["loadScene"]["testMasses"], 10_000);
        assert_eq!(loaded["loadScene"]["publishedTestMasses"], 10_000);
        assert!(loaded.get("testMassSet").is_none());
        assert_eq!(
            same["shadows"]["enabled"], true,
            "ombres actives : preuve CA-150"
        );
        assert_eq!(
            same["shadows"]["participants"], 25,
            "participants du plan d'ombres, lus sur le rendu"
        );
        let off = run_json(&RunMeta {
            shadows_enabled: false,
            shadow_participants: 0,
            ..meta(PresentModeRequest::Immediate)
        });
        assert_eq!(
            off["shadows"]["enabled"], false,
            "valeur réelle, jamais un défaut"
        );
        assert_eq!(off["shadows"]["participants"], 0);
        assert_eq!(same["schema"], "pandora-run/2");
        assert_eq!(same["scenario"], "path");
        assert_eq!(same["displayRefreshHz"], 144.0);
        let sample = run_json(&RunMeta {
            test_mass_set: Some(TestMassSet::Sample),
            ..meta(PresentModeRequest::Immediate)
        });
        assert_eq!(sample["testMassSet"], "Sample");
        let driver_run = run_json(&RunMeta {
            test_mass_set: None,
            ..meta(PresentModeRequest::Immediate)
        });
        assert!(
            driver_run.get("testMassSet").is_none(),
            "lab : pas de masses-tests"
        );
        let unknown = run_json(&RunMeta {
            display_refresh_hz: None,
            ..meta(PresentModeRequest::Immediate)
        });
        assert!(unknown["displayRefreshHz"].is_null());
        assert_eq!(same["presentModeRequested"], "immediate");
        assert_eq!(same["presentModeObtained"], "immediate");
        let differs = run_json(&meta(PresentModeRequest::Fifo));
        assert_eq!(differs["presentFallbackReason"], "raison");
        for key in [
            "build",
            "profiling",
            "gitCommit",
            "adapter",
            "driver",
            "resolution",
            "warmupS",
            "durationS",
            "validation",
        ] {
            assert!(same.get(key).is_some(), "{key}");
        }
    }
}
