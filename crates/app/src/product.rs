//! Source de frames du produit (sans `Driver`) : données, `World`, hôte de simulation, caméra, UI, commandes. Câblé
//! en R0 sur les stubs du contrat (`data`, `world`, `navigation`, `ui`, `i18n`) : il ne fonctionne qu'une fois P2, P4,
//! P7, U1 et U2 livrés ; jusque-là, le démarrage du produit s'arrête sur le premier `unimplemented!` de ces lots.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use egui_winit::egui;
use pandora_coords::{CameraView, DEFAULT_FOV_Y_RAD, glam::DVec3};
use pandora_data::DataSet;
use pandora_data::testmasses::{SampleFallback, TestMassSet};
use pandora_events::Registries;
use pandora_i18n::{Catalog, Lang};
use pandora_model::MessageKey;
use pandora_model::galactic::solar_system_origin;
use pandora_navigation::{KeyState, NavInput, NavTarget, min_altitude_m};
use pandora_render::{Renderer, UiPaint};
use pandora_ui::{HostNoticeView, NoticeSeverity, Ui, UiView};
use pandora_world::{
    FrameState, HostHandle, HostNotice, SnapshotPolicy, SolarBuild, World, WorldConfig, spawn,
};
use winit::event::WindowEvent;
use winit::window::Window;

use crate::bridge::{bridge, radius_scale};
use crate::dispatch::{CameraAction, DispatchState, dispatch};
use crate::driver::DriverContext;
use crate::paths;
use crate::shell::{FrameSource, SourceFrame};

/// 2026-01-01 00:00:00 TDB en secondes depuis J2000 TDB : date de départ (époque de la scène `r1` du prototype).
const DEFAULT_T0_TDB_S: f64 = 820_497_600.0;
/// Distance de la caméra initiale à l'origine (m), regard vers l'origine : provisoire jusqu'à U1.
const INITIAL_CAMERA_DISTANCE_M: f64 = 4.0e11;
const MAX_NOTICES: usize = 64;

pub struct ProductSource {
    host: Option<HostHandle>,
    data: Arc<DataSet>,
    registries: Arc<Registries>,
    rig: pandora_navigation::CameraRig,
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
            rig: pandora_navigation::CameraRig::new(initial),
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

fn nav_targets(state: &FrameState) -> Vec<NavTarget> {
    state
        .objects
        .iter()
        .map(|o| NavTarget {
            id: o.id,
            position: o.position,
            radius_m: o.radius_m,
            min_altitude_m: min_altitude_m(o.horizons_id.as_deref(), o.radius_m),
            // Repère du suivi : renseigné par le lot U1e2.
            is_light_source: false,
        })
        .collect()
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
        let host = self.host()?;
        // Navigation : les entrées souris et clavier sont mappées par U1 / U2 (R0 : entrée neutre).
        let input = NavInput {
            drag_px: [0.0; 2],
            pan_px: [0.0; 2],
            scroll: 0.0,
            keys: KeyState::default(),
            click_px: None,
            viewport_px: ctx.viewport_px,
            cancel: false,
        };
        let (rig, nav) = self
            .rig
            .update(&input, &nav_targets(&frame_state), &[], dt_s);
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
        self.state = next_state;
        let mut view = self.rig.view();
        view.exposure_bias_ev = self.state.exposure_bias_ev;
        let radius_scale = radius_scale(self.state.scale_mode);
        if !published {
            log::debug!(
                "état voulu à t = {t_frame_tdb_s} s indisponible, publié à t = {shown_tdb_s} s"
            );
        }
        Ok(SourceFrame {
            camera: view,
            bridged: bridge(&frame_state),
            extra_bodies: Vec::new(),
            radius_scale,
            selected: match self.state.selected {
                Some(pandora_model::Selection::Object(id)) => Some(id),
                _ => None,
            },
            t_tdb_s: shown_tdb_s,
            cam_altitude_m: 0.0,
            clamped,
            capture: None,
            ui: Some(paint),
            done: false,
        })
    }

    fn on_window_event(&mut self, window: &Window, event: &WindowEvent) {
        let _ = self.egui_state.on_window_event(window, event);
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
}
