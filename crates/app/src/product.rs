//! Source de frames du produit (sans `Driver`) : données, `World`, hôte de simulation, caméra, UI, commandes. La
//! caméra (`navigation`, lot U1) est branchée : entrées de la fenêtre, vue de départ sur la Terre (D67), altitude et
//! mode affichés. Le démarrage du produit s'arrête encore sur les bouchons de l'interface : d'abord `Catalog::new`
//! (`pandora-i18n`, première instruction de `ProductSource::new`), puis `Ui::new` et `Ui::frame` (`pandora-ui`), tous
//! du lot U2 ; il ne va pas jusqu'à `CameraRig::new` tant que U2 (ou son bouchon U1g, D69) n'est pas livré.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use egui_winit::egui;
use pandora_coords::{CameraView, DEFAULT_FOV_Y_RAD, UniversePos, glam::DQuat, glam::DVec3};
use pandora_data::DataSet;
use pandora_data::testmasses::{SampleFallback, TestMassSet};
use pandora_events::Registries;
use pandora_i18n::{Catalog, Lang};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{MessageKey, ObjectId};
use pandora_navigation::{
    CameraMode, CameraModeRequest, CameraRig, ECLIPTIC_NORTH_ICRF, NavTarget, min_altitude_m,
};
use pandora_render::{Renderer, UiPaint};
use pandora_ui::{HostNoticeView, NoticeSeverity, Ui, UiView};
use pandora_world::{
    FrameState, HostHandle, HostNotice, ObjectSample, SnapshotPolicy, SolarBuild, World,
    WorldConfig, spawn,
};
use winit::event::WindowEvent;
use winit::window::Window;

use crate::bridge::{bridge, radius_scale};
use crate::dispatch::{CameraAction, DispatchState, dispatch};
use crate::driver::DriverContext;
use crate::nav_input::{InputAccumulator, from_winit};
use crate::paths;
use crate::shell::{FrameSource, SourceFrame};

/// 2026-01-01 00:00:00 TDB en secondes depuis J2000 TDB : date de départ (époque de la scène `r1` du prototype).
const DEFAULT_T0_TDB_S: f64 = 820_497_600.0;
/// Distance de la vue provisoire à l'origine (m), regard vers l'origine : gardée jusqu'à la première image qui
/// contient la Terre (la vue de départ est alors posée par `initial_rig`).
const INITIAL_CAMERA_DISTANCE_M: f64 = 4.0e11;
const MAX_NOTICES: usize = 64;

pub struct ProductSource {
    host: Option<HostHandle>,
    data: Arc<DataSet>,
    registries: Arc<Registries>,
    rig: CameraRig,
    /// Vrai une fois la vue de départ (Terre, D67) posée ; avant, la vue provisoire est gardée.
    started: bool,
    /// Dernière altitude finie fournie par la caméra (m) : 0 tant qu'aucune image n'a eu de cible.
    last_altitude_m: f64,
    input: InputAccumulator,
    /// Objets de rayon invalide déjà journalisés (une fois chacun).
    warned_invalid: HashSet<ObjectId>,
    ui: Ui,
    egui_ctx: egui::Context,
    egui_state: egui_winit::State,
    state: DispatchState,
    user_dir: PathBuf,
    notices: Vec<HostNoticeView>,
    credits: String,
    t_present_tdb_s: f64,
    last_frame: Option<Instant>,
    /// Jeu de masses-tests réellement chargé (ADR-0019 point 4), consigné dans `run.json`.
    test_mass_set: TestMassSet,
}

impl ProductSource {
    /// Étape 5 du démarrage, sans `Driver` : données, `World`, hôte.
    pub fn new(
        window: &Window,
        _renderer: &Renderer,
        root: PathBuf,
        exe_dir: &Path,
    ) -> Result<Self, String> {
        let catalog = Catalog::new(Lang::En).map_err(|e| e.to_string())?;
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        let (user_dir, note) = paths::ensure_user_dir(exe_dir, local.as_deref())?;
        if let Some(note) = note {
            log::warn!("{note}");
        }
        let data_root =
            pandora_data::locate_root(Some(&root), exe_dir).map_err(|e| e.to_string())?;
        let data = Arc::new(pandora_data::load(&data_root).map_err(|e| e.to_string())?);
        // ADR-0019 point 4 : jeu complet s'il existe, sinon l'échantillon AVEC avertissement, que l'on journalise et
        // affiche (bandeau) : le harnais refuse un `Sample` pour les mesures officielles (`run.json`, `testMassSet`).
        let test_mass_index = pandora_data::testmasses::load_index(&data_root, &data.sources)
            .map_err(|e| e.to_string())?;
        let mut notices = Vec::new();
        if let Some(fallback) = &test_mass_index.fallback {
            log::warn!(
                "masses-tests : jeu complet absent ({}), repli sur l'échantillon",
                fallback.missing_path
            );
            notices.push(sample_fallback_notice(fallback));
        }
        let test_mass_set = test_mass_index.set;
        let registries = Arc::new(pandora_content::builtin().map_err(|e| e.to_string())?);
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        let config = WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads,
        };
        // Constructeur de production unique (lot P4b) : 14 corps massifs et masses-tests du jeu choisi ci-dessus, par le
        // même chemin que `World::jump_to`. Jeu illisible ou altéré : erreur de démarrage, jamais un monde sans
        // masse-test.
        let build = SolarBuild {
            root: &data_root,
            ds: &data,
            test_masses: Some(Arc::new(test_mass_index)),
            origin: solar_system_origin(),
            cfg: config,
        };
        let world = World::new_solar(
            Arc::clone(&registries),
            &build,
            DEFAULT_T0_TDB_S,
            &mut |fraction| log::info!("construction du monde : {:.0} %", 100.0 * fraction),
        )
        .map_err(|e| format!("{e:?}"))?;
        let host = spawn(world, data_root, Arc::clone(&data)).map_err(|e| format!("{e:?}"))?;
        let initial = CameraView::looking_along(
            // Les positions sont exprimées dans l'univers (origine : Sgr A*, ADR-0013) : la caméra initiale est
            // posée relativement à l'origine du système solaire.
            solar_system_origin()
                .try_add(DVec3::new(INITIAL_CAMERA_DISTANCE_M, 0.0, 0.0))
                .map_err(|e| e.to_string())?,
            DVec3::NEG_X,
            DVec3::Z,
            DEFAULT_FOV_Y_RAD,
        );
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
        Ok(Self {
            host: Some(host),
            data,
            registries,
            rig: CameraRig::new(initial),
            started: false,
            last_altitude_m: 0.0,
            input: InputAccumulator::new(),
            warned_invalid: HashSet::new(),
            ui: Ui::new(catalog),
            egui_ctx,
            egui_state,
            state: DispatchState::default(),
            user_dir,
            notices,
            credits,
            t_present_tdb_s: DEFAULT_T0_TDB_S,
            last_frame: None,
            test_mass_set,
        })
    }

    fn host(&self) -> Result<&HostHandle, String> {
        self.host
            .as_ref()
            .ok_or_else(|| "hôte de simulation arrêté".to_owned())
    }

    /// Journalise une fois par objet un rayon invalide (la caméra l'ignore).
    fn warn_invalid_once(&mut self, invalid: &[ObjectId]) {
        for id in invalid {
            if self.warned_invalid.insert(*id) {
                log::warn!("caméra : objet {id:?} de rayon invalide, ignoré");
            }
        }
    }

    fn collect_notices(&mut self, host: &HostHandle) {
        self.notices
            .extend(host.notices().into_iter().filter_map(notice_view));
        let excess = self.notices.len().saturating_sub(MAX_NOTICES);
        self.notices.drain(..excess);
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
    }
}

/// Conversion pure d'une notice de l'hôte en message de bandeau ; la clé et les arguments sont relayés tels quels (l'UI
/// traduit, jamais de texte ici). `None` : notice sans clé à afficher (`EventApplied`, `Progress` : en attente de
/// U2/U3 ; `Imported`, `Exported` : hors périmètre de S5).
fn notice_view(notice: HostNotice) -> Option<HostNoticeView> {
    let (key, args, severity, report) = match notice {
        HostNotice::Rejected { key, args } => (key, args, NoticeSeverity::Warning, None),
        HostNotice::EventSkipped { key, args, .. } => (key, args, NoticeSeverity::Warning, None),
        HostNotice::Fatal { key, args } => (key, args, NoticeSeverity::Error, None),
        HostNotice::Notice { key, args } => (key, args, NoticeSeverity::Info, None),
        HostNotice::Report(_, report) => (
            report.title.clone(),
            Vec::new(),
            NoticeSeverity::Info,
            Some(report),
        ),
        HostNotice::EventApplied(_)
        | HostNotice::Imported(_)
        | HostNotice::Exported(_)
        | HostNotice::Progress { .. } => return None,
    };
    Some(HostNoticeView {
        key,
        args,
        severity,
        report,
    })
}

/// Catégorie dont le premier objet éclaire la scène : même règle que `bridge.rs` (sa constante est privée).
const STAR_CATEGORY: &str = "star";
/// Identifiant Horizons de la Terre (JPL), repère de la vue de départ ; `min_altitude_m` de `navigation` le connaît aussi.
const EARTH_HORIZONS_ID: &str = "399";
/// Angle entre la direction du Soleil et celle de la caméra, vus de la Terre (plan U1, Q3 A) : 30° côté jour.
const INITIAL_SUN_ANGLE_RAD: f64 = std::f64::consts::FRAC_PI_6;
/// Demi-angle sous lequel on voit le centre à la limite du disque de la Terre au départ : `fov / 6` = 10° (plan U1,
/// Q3 A : la Terre occupe environ le tiers de la hauteur de l'écran).
const INITIAL_EARTH_ANGLE_RAD: f64 = DEFAULT_FOV_Y_RAD / 6.0;

/// Cibles de la caméra : les objets de rayon fini et > 0 seulement ; les autres sont rendus à part pour être
/// journalisés (la caméra les ignorerait de toute façon, sans bruit).
///
/// Le rayon d'une cible est le rayon **affiché** : `radius_m × radius_scale` (le rendu agrandit chaque corps autour de
/// son centre, `displayed_radius_m`). `min_altitude_m` (D39) reste calculé sur le rayon réel. Seule la première étoile,
/// dans l'ordre de `bridge.rs`, est source de lumière : le suivi (D66) et l'éclairage partent de la même étoile.
fn nav_targets(state: &FrameState, radius_scale: f64) -> (Vec<NavTarget>, Vec<ObjectId>) {
    let (valid, invalid): (Vec<&ObjectSample>, Vec<&ObjectSample>) = state
        .objects
        .iter()
        .partition(|o| o.radius_m.is_finite() && o.radius_m > 0.0);
    let first_star = state
        .objects
        .iter()
        .find(|o| o.category.0 == STAR_CATEGORY)
        .map(|o| o.id);
    let targets = valid
        .into_iter()
        .map(|o| NavTarget {
            id: o.id,
            position: o.position,
            radius_m: o.radius_m * radius_scale,
            min_altitude_m: min_altitude_m(o.horizons_id.as_deref(), o.radius_m),
            is_light_source: Some(o.id) == first_star,
        })
        .collect();
    (targets, invalid.into_iter().map(|o| o.id).collect())
}

/// Caméra de départ (Q3 A, D67) : en orbite autour de la Terre, du côté du Soleil tourné de 30° autour du nord de
/// l'écliptique, à `R / tan(10°)` du centre, regard vers la Terre. `None` sans Terre dans l'image (ou position
/// inutilisable, rayon de la Terre non fini ou <= 0) : l'appelant garde alors la vue provisoire. La distance se base
/// sur le rayon affiché (`radius_scale`).
fn initial_rig(state: &FrameState, radius_scale: f64) -> Option<CameraRig> {
    let earth = state
        .objects
        .iter()
        .find(|o| o.horizons_id.as_deref() == Some(EARTH_HORIZONS_ID))?;
    // Sans étoile dans l'image : la lumière vient de l'origine du système solaire, comme dans `bridge.rs`.
    let sun = state
        .objects
        .iter()
        .find(|o| o.category.0 == STAR_CATEGORY)
        .map_or_else(solar_system_origin, |o| o.position);
    let to_sun = UniversePos::delta_m(earth.position, sun);
    // Soleil confondu avec la Terre (donnée aberrante) : direction de repli, l'axe X de l'ICRF.
    let to_sun = to_sun.try_normalize().unwrap_or(DVec3::X);
    let side = DQuat::from_axis_angle(ECLIPTIC_NORTH_ICRF, INITIAL_SUN_ANGLE_RAD) * to_sun;
    if !(earth.radius_m.is_finite() && earth.radius_m > 0.0) {
        return None;
    }
    let distance_m = earth.radius_m * radius_scale / INITIAL_EARTH_ANGLE_RAD.tan();
    let position = earth.position.try_add(side * distance_m).ok()?;
    let view = CameraView::looking_along(position, -side, ECLIPTIC_NORTH_ICRF, DEFAULT_FOV_Y_RAD);
    Some(CameraRig::new(view).with_mode(CameraModeRequest::Orbit))
}

/// Vue de départ, ou rig courant. `started` : vue de départ déjà posée, ou demande de vol ou de mode reçue pendant la
/// vue provisoire (ce rig la porte : la remplacer la perdrait). Rend le nouvel état de `started` et le rig.
fn start_view(
    started: bool,
    state: &FrameState,
    radius_scale: f64,
    rig: &CameraRig,
) -> (bool, CameraRig) {
    if started {
        return (true, rig.clone());
    }
    match initial_rig(state, radius_scale) {
        Some(initial) => (true, initial),
        None => (false, rig.clone()),
    }
}

/// `started` après une commande : toute action de caméra reçue pendant la vue provisoire la verrouille. Elle est
/// portée par le rig provisoire (`fly_to` et `with_mode` sont résolus au `update` suivant, avec les cibles) ;
/// `navigation` ne permet pas de la reporter sur la vue de départ.
fn started_after(started: bool, action: Option<&CameraAction>) -> bool {
    started || action.is_some()
}

/// Altitude à écrire (`frames.csv`, le harnais refuse tout non-fini) : celle de l'image si elle est finie, sinon la
/// dernière altitude finie connue (0 avant la première).
fn held_altitude_m(current: Option<f64>, previous_m: f64) -> f64 {
    current.filter(|a| a.is_finite()).unwrap_or(previous_m)
}

/// Mode de la demande à afficher : celui du rig, sauf pendant un vol où l'on garde la demande précédente.
fn shown_camera_mode(mode: CameraMode, previous: CameraModeRequest) -> CameraModeRequest {
    match mode {
        CameraMode::Orbit { .. } => CameraModeRequest::Orbit,
        CameraMode::Follow { .. } => CameraModeRequest::Follow,
        CameraMode::Free => CameraModeRequest::Free,
        CameraMode::FlyTo { .. } => previous,
    }
}

impl FrameSource for ProductSource {
    fn next(&mut self, ctx: &DriverContext, window: &Window) -> Result<SourceFrame, String> {
        let now = Instant::now();
        let dt_s = self
            .last_frame
            .replace(now)
            .map_or(0.0, |t| now.duration_since(t).as_secs_f64());
        // Une seule autorité pour le temps : l'horloge de l'hôte (EF-05 à EF-08), lue à chaque image ; les ordres de
        // cette frame ne jouent qu'à la suivante.
        let host = self.host.take().ok_or("hôte de simulation arrêté")?;
        let (t_present, clamped) = host.present_tdb_s();
        let t_frame_tdb_s = t_present;
        let mut frame_state = FrameState {
            t_tdb_s: t_frame_tdb_s,
            objects: Vec::new(),
            test_mass_positions: Vec::new(),
            fidelity_by_region: Vec::new(),
        };
        let published = host.latest_into(t_frame_tdb_s, &mut frame_state);
        // Date réellement publiée : si l'instant voulu n'est pas disponible (hôte en retard, retour arrière en cours),
        // l'image porte l'instant publié et c'est celui que l'on affiche, pas la date voulue.
        let shown_tdb_s = frame_state.t_tdb_s;
        self.t_present_tdb_s = shown_tdb_s;
        self.collect_notices(&host);
        self.host = Some(host);
        let (input, accumulator) = self.input.take_frame(ctx.viewport_px);
        self.input = accumulator;
        let scale = radius_scale(self.state.scale_mode);
        let (targets, invalid) = nav_targets(&frame_state, scale);
        self.warn_invalid_once(&invalid);
        (self.started, self.rig) = start_view(self.started, &frame_state, scale, &self.rig);
        let (rig, nav) = self.rig.update(&input, &targets, &[], dt_s);
        let host = self.host()?;
        let mut next_state = DispatchState {
            selected: nav.picked.or(self.state.selected),
            ..self.state.clone()
        };
        // UI : construite avant le rendu, les commandes sont traitées à la frame suivante de l'hôte.
        let objects = host.objects();
        let regions = host.regions();
        let selected_state = match next_state.selected {
            Some(pandora_model::Selection::Object(id)) => {
                host.state_of(id, shown_tdb_s).map(|(state, _)| state)
            }
            _ => None,
        };
        let raw = self.egui_state.take_egui_input(window);
        let mut commands = Vec::new();
        let output = self.egui_ctx.run_ui(raw, |ui| {
            let view = UiView {
                objects: &objects,
                regions: &regions,
                sources: &self.data.sources,
                categories: &self.registries.categories,
                t_tdb_s: self.t_present_tdb_s,
                warp_s_per_s: next_state.warp_s_per_s,
                paused: next_state.paused,
                scale_mode: next_state.scale_mode,
                camera_mode: next_state.camera_mode,
                selected: next_state.selected,
                selected_state: selected_state.as_ref(),
                selected_star: None,
                notices: &self.notices,
                credits_markdown: &self.credits,
            };
            commands = self.ui.frame(ui.ctx(), &view);
        });
        self.egui_state
            .handle_platform_output(window, output.platform_output);
        let pixels_per_point = output.pixels_per_point;
        let paint = UiPaint {
            primitives: self.egui_ctx.tessellate(output.shapes, pixels_per_point),
            textures_delta: output.textures_delta,
            pixels_per_point,
        };
        let mut rig = rig;
        for command in commands {
            let done = dispatch(&next_state, command, &self.user_dir);
            for order in done.host {
                // L'hôte est l'autorité : il applique ou refuse l'ordre, la présentation relit son horloge.
                self.host()?.send(order).map_err(|e| format!("{e:?}"))?;
            }
            self.started = started_after(self.started, done.camera.as_ref());
            match done.camera {
                Some(CameraAction::FlyTo(id)) => rig = rig.fly_to(id),
                Some(CameraAction::Mode(mode)) => rig = rig.with_mode(mode),
                None => {}
            }
            if done.state.lang != next_state.lang {
                self.ui = Ui::new(Catalog::new(done.state.lang).map_err(|e| e.to_string())?);
            }
            next_state = done.state;
        }
        self.rig = rig;
        self.last_altitude_m = held_altitude_m(nav.altitude_m, self.last_altitude_m);
        next_state.camera_mode = shown_camera_mode(self.rig.mode(), next_state.camera_mode);
        self.state = next_state;
        let mut view = self.rig.view();
        view.exposure_bias_ev = self.state.exposure_bias_ev;
        if !published {
            log::debug!(
                "état voulu à t = {t_frame_tdb_s} s indisponible, publié à t = {shown_tdb_s} s"
            );
        }
        Ok(SourceFrame {
            camera: view,
            bridged: bridge(&frame_state),
            extra_bodies: Vec::new(),
            radius_scale: radius_scale(self.state.scale_mode),
            selected: match self.state.selected {
                Some(pandora_model::Selection::Object(id)) => Some(id),
                _ => None,
            },
            t_tdb_s: shown_tdb_s,
            cam_altitude_m: self.last_altitude_m,
            clamped,
            capture: None,
            ui: Some(paint),
            done: false,
        })
    }

    fn on_window_event(&mut self, window: &Window, event: &WindowEvent) {
        // Priorité à egui : l'événement qu'il consomme n'atteint pas la navigation (sauf les relâchements, que
        // l'accumulateur applique toujours).
        let response = self.egui_state.on_window_event(window, event);
        if let Some(raw) = from_winit(event) {
            self.input = self.input.apply(raw, response.consumed);
        }
    }

    fn finish(&mut self, _out_dir: Option<&Path>) -> Result<(), String> {
        match self.host.take() {
            Some(host) => host.stop().map_err(|e| format!("{e:?}")),
            None => Ok(()),
        }
    }

    fn quit_requested(&self) -> bool {
        self.state.quit
    }

    fn test_mass_set(&self) -> Option<TestMassSet> {
        Some(self.test_mass_set)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pandora_events::Report;
    use pandora_model::EventId;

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
        };
        let view = notice_view(HostNotice::Report(EventId(1), report.clone())).expect("report");
        assert_eq!(view.key, report.title);
        assert_eq!(view.severity, NoticeSeverity::Info);
        assert_eq!(view.report, Some(report));
    }

    #[test]
    fn notices_without_a_key_to_show_are_not_converted() {
        assert!(notice_view(HostNotice::EventApplied(EventId(1))).is_none());
        assert!(
            notice_view(HostNotice::Progress {
                replay_fraction: 0.5
            })
            .is_none()
        );
        assert!(notice_view(HostNotice::Imported(Vec::new())).is_none());
        assert!(notice_view(HostNotice::Exported(PathBuf::from("a.json"))).is_none());
    }

    // --- Caméra (U1e2) ---------------------------------------------------------------------------------------

    use crate::nav_input::{NavKey, RawInput};
    use pandora_model::{CategoryId, ObjectId, RenderHint};

    const EARTH_RADIUS_M: f64 = 6.371e6;
    const SUN: ObjectId = ObjectId(1);
    const EARTH: ObjectId = ObjectId(399);
    const MOON: ObjectId = ObjectId(301);
    const MARS: ObjectId = ObjectId(499);
    const VIEWPORT_PX: [u32; 2] = [1600, 900];

    fn object(
        id: ObjectId,
        category: &str,
        horizons: Option<&str>,
        x: f64,
        r: f64,
    ) -> ObjectSample {
        ObjectSample {
            id,
            position: solar_system_origin()
                .try_add(DVec3::new(x, 0.0, 0.0))
                .expect("position finie"),
            radius_m: r,
            orientation: DQuat::IDENTITY,
            category: CategoryId(category.to_owned()),
            horizons_id: horizons.map(str::to_owned),
            hint: RenderHint::Point,
        }
    }

    fn frame(objects: Vec<ObjectSample>) -> FrameState {
        FrameState {
            t_tdb_s: 0.0,
            objects,
            test_mass_positions: Vec::new(),
            fidelity_by_region: Vec::new(),
        }
    }

    fn solar_frame() -> FrameState {
        frame(vec![
            object(SUN, "star", Some("10"), 0.0, 6.957e8),
            object(EARTH, "planet", Some("399"), 1.496e11, EARTH_RADIUS_M),
            object(MOON, "moon", Some("301"), 1.496e11 + 3.844e8, 1.7374e6),
            object(MARS, "planet", Some("499"), 2.28e11, 3.3895e6),
        ])
    }

    #[test]
    fn nav_targets_mark_the_star_as_light_source_and_apply_d39() {
        let mut state = solar_frame();
        state
            .objects
            .push(object(ObjectId(7), "asteroid", None, 3.0e11, f64::NAN));
        state
            .objects
            .push(object(ObjectId(8), "asteroid", None, 3.0e11, 0.0));
        let (targets, dropped) = nav_targets(&state, 1.0);
        assert_eq!(dropped, vec![ObjectId(7), ObjectId(8)]);
        assert_eq!(targets.len(), 4);
        let lit: Vec<ObjectId> = targets
            .iter()
            .filter(|t| t.is_light_source)
            .map(|t| t.id)
            .collect();
        assert_eq!(lit, vec![SUN]);
        let by_id = |id| targets.iter().find(|t| t.id == id).expect("cible");
        assert_eq!(by_id(EARTH).min_altitude_m, 400_000.0);
        assert_eq!(by_id(MOON).min_altitude_m, 0.1 * 1.7374e6);
        assert_eq!(by_id(SUN).radius_m, 6.957e8);
    }

    #[test]
    fn only_the_first_star_is_the_light_source() {
        let mut state = solar_frame();
        // Seconde étoile, listée après tout le reste : l'éclairage du rendu et le suivi partent de la première.
        state
            .objects
            .push(object(ObjectId(9), "star", Some("11"), 4.0e16, 7.0e8));
        let (targets, _) = nav_targets(&state, 1.0);
        let lit: Vec<ObjectId> = targets
            .iter()
            .filter(|t| t.is_light_source)
            .map(|t| t.id)
            .collect();
        assert_eq!(lit, vec![SUN]);
    }

    #[test]
    fn initial_rig_needs_a_usable_earth_radius() {
        for radius in [f64::NAN, f64::INFINITY, 0.0, -1.0] {
            let mut state = solar_frame();
            state.objects[1].radius_m = radius;
            assert!(initial_rig(&state, 1.0).is_none(), "{radius}");
        }
    }

    #[test]
    fn the_altitude_written_is_the_last_finite_one_and_zero_before_any() {
        // Avant toute altitude connue : 0 (le harnais refuse un NaN dans `frames.csv`).
        assert_eq!(held_altitude_m(None, 0.0), 0.0);
        assert_eq!(held_altitude_m(Some(1.5e7), 0.0), 1.5e7);
        // Image sans cible valide après des images avec cible : la valeur précédente, finie.
        let held = held_altitude_m(None, 1.5e7);
        assert_eq!(held, 1.5e7);
        assert!(held.is_finite());
        assert_eq!(held_altitude_m(Some(f64::NAN), 1.5e7), 1.5e7);
        assert_eq!(held_altitude_m(Some(f64::INFINITY), 1.5e7), 1.5e7);
    }

    #[test]
    fn enlarged_mode_scales_the_target_radii_but_not_the_d39_floor() {
        let state = solar_frame();
        let scale = radius_scale(pandora_ui::ScaleMode::Enlarged);
        assert_eq!(scale, 20.0);
        let (real, _) = nav_targets(&state, 1.0);
        let (enlarged, _) = nav_targets(&state, scale);
        for (r, e) in real.iter().zip(&enlarged) {
            assert_eq!(e.radius_m, 20.0 * r.radius_m, "{:?}", r.id);
            assert_eq!(e.min_altitude_m, r.min_altitude_m, "{:?}", r.id);
        }
        // Vue de départ : 20 fois la distance au centre de la Terre.
        let distance = |scale| {
            let rig = initial_rig(&state, scale).expect("Terre");
            UniversePos::delta_m(state.objects[1].position, rig.view().position).length()
        };
        let ratio = distance(scale) / distance(1.0);
        assert!((ratio - 20.0).abs() < 1.0e-9, "{ratio}");
    }

    #[test]
    fn a_request_received_during_the_provisional_view_is_kept() {
        let state = solar_frame();
        let provisional = CameraRig::new(CameraView::looking_along(
            solar_system_origin(),
            DVec3::NEG_X,
            DVec3::Z,
            DEFAULT_FOV_Y_RAD,
        ));
        // Aucune demande : la vue de départ remplace la vue provisoire dès que la Terre est là.
        let (started, rig) = start_view(false, &state, 1.0, &provisional);
        assert!(started);
        assert_ne!(rig.view(), provisional.view());
        // Une demande de vol reçue avant : le rig provisoire, avec sa demande, est gardé.
        let asked = provisional.fly_to(MARS);
        let started = started_after(false, Some(&CameraAction::FlyTo(MARS)));
        assert!(started);
        let (still, kept) = start_view(started, &state, 1.0, &asked);
        assert!(still);
        assert_eq!(kept.view(), provisional.view());
        assert_eq!(kept.mode(), CameraMode::FlyTo { target: MARS });
        // Sans demande et sans Terre : on attend encore.
        let sun_only = frame(vec![object(SUN, "star", Some("10"), 0.0, 6.957e8)]);
        assert!(!start_view(false, &sun_only, 1.0, &provisional).0);
        assert!(!started_after(false, None));
        assert!(started_after(true, None));
        for mode in [
            CameraModeRequest::Orbit,
            CameraModeRequest::Follow,
            CameraModeRequest::Free,
        ] {
            assert!(started_after(false, Some(&CameraAction::Mode(mode))));
        }
    }

    fn neutral_input() -> pandora_navigation::NavInput {
        InputAccumulator::new().take_frame(VIEWPORT_PX).0
    }

    #[test]
    fn initial_rig_orbits_earth_from_the_day_side() {
        let state = solar_frame();
        let rig = initial_rig(&state, 1.0).expect("la Terre est dans l'image");
        let (targets, _) = nav_targets(&state, 1.0);
        let (rig, _) = rig.update(&neutral_input(), &targets, &[], 0.0);
        assert_eq!(rig.mode(), CameraMode::Orbit { target: EARTH });
        let earth = state.objects[1].position;
        let sun = state.objects[0].position;
        let to_camera = pandora_coords::UniversePos::delta_m(earth, rig.view().position);
        let to_sun = pandora_coords::UniversePos::delta_m(earth, sun);
        let expected = EARTH_RADIUS_M / 10f64.to_radians().tan();
        let distance_error = (to_camera.length() / expected - 1.0).abs();
        let angle = to_camera.angle_between(to_sun);
        println!(
            "p2 distance = {} m (attendu {expected} m, écart relatif {distance_error:e}), angle = {} deg",
            to_camera.length(),
            angle.to_degrees()
        );
        assert!(distance_error < 1.0e-9, "{distance_error:e}");
        assert!((angle - 30f64.to_radians()).abs() < 1.0e-9, "{angle}");
        let without_earth = frame(vec![object(SUN, "star", Some("10"), 0.0, 6.957e8)]);
        assert!(initial_rig(&without_earth, 1.0).is_none());
    }

    fn step(
        rig: &CameraRig,
        input: &pandora_navigation::NavInput,
    ) -> (CameraRig, Option<ObjectId>) {
        let (targets, _) = nav_targets(&solar_frame(), 1.0);
        let (next, out) = rig.update(input, &targets, &[], 0.05);
        (next, out.arrived)
    }

    #[test]
    fn camera_mode_shown_follows_the_rig() {
        let orbiting = initial_rig(&solar_frame(), 1.0).expect("Terre");
        let (orbiting, _) = step(&orbiting, &neutral_input());
        let requested = CameraModeRequest::Orbit;
        // Vol en cours : on garde la demande précédente.
        let (mut flying, _) = step(&orbiting.fly_to(MARS), &neutral_input());
        assert_eq!(flying.mode(), CameraMode::FlyTo { target: MARS });
        assert_eq!(shown_camera_mode(flying.mode(), requested), requested);
        assert_eq!(
            shown_camera_mode(flying.mode(), CameraModeRequest::Follow),
            CameraModeRequest::Follow
        );
        // Arrivée : suivi.
        let mut arrived = None;
        for _ in 0..400 {
            let (next, a) = step(&flying, &neutral_input());
            flying = next;
            if a.is_some() {
                arrived = a;
                break;
            }
        }
        assert_eq!(arrived, Some(MARS));
        assert_eq!(
            shown_camera_mode(flying.mode(), requested),
            CameraModeRequest::Follow
        );
        // Interruption : libre.
        let (flying, _) = step(&orbiting.fly_to(MARS), &neutral_input());
        let escape = InputAccumulator::new()
            .apply(
                RawInput::Key {
                    key: NavKey::Escape,
                    pressed: true,
                },
                false,
            )
            .take_frame(VIEWPORT_PX)
            .0;
        let (interrupted, _) = step(&flying, &escape);
        assert_eq!(interrupted.mode(), CameraMode::Free);
        assert_eq!(
            shown_camera_mode(interrupted.mode(), requested),
            CameraModeRequest::Free
        );
        assert_eq!(
            shown_camera_mode(CameraMode::Orbit { target: EARTH }, CameraModeRequest::Free),
            CameraModeRequest::Orbit
        );
    }
}
