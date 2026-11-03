//! Source de frames du produit (sans `Driver`) : données, `World`, hôte de simulation, caméra, UI, commandes. Câblé
//! en R0 sur les stubs du contrat (`data`, `world`, `navigation`, `ui`, `i18n`) : il ne fonctionne qu'une fois P2, P4,
//! P7, U1 et U2 livrés ; jusque-là, le démarrage du produit s'arrête sur le premier `unimplemented!` de ces lots.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use egui_winit::egui;
use pandora_coords::{CameraView, DEFAULT_FOV_Y_RAD, glam::DVec3};
use pandora_data::testmasses::{SampleFallback, TestMassSet};
use pandora_data::{DataSet, T0_MAX_TDB_S, T0_MIN_TDB_S, initial_conditions};
use pandora_events::Registries;
use pandora_i18n::{Catalog, Lang};
use pandora_model::MessageKey;
use pandora_model::galactic::solar_system_origin;
use pandora_navigation::{KeyState, NavInput, NavTarget, min_altitude_m};
use pandora_render::{Renderer, UiPaint};
use pandora_ui::{HostNoticeView, NoticeSeverity, Ui, UiView};
use pandora_world::{
    FrameState, HostCommand, HostHandle, HostNotice, SnapshotPolicy, World, WorldConfig, spawn,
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
        let init =
            initial_conditions(&data_root, &data, DEFAULT_T0_TDB_S).map_err(|e| e.to_string())?;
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
        let world = World::new(Arc::clone(&registries), init, solar_system_origin(), config)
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
        for notice in host.notices() {
            let (key, args, severity, report) = match notice {
                HostNotice::Rejected { key, args } => (key, args, NoticeSeverity::Warning, None),
                HostNotice::Fatal { key, args } => (key, args, NoticeSeverity::Error, None),
                HostNotice::Report(_, report) => (
                    report.title.clone(),
                    Vec::new(),
                    NoticeSeverity::Info,
                    Some(report),
                ),
                _ => continue,
            };
            self.notices.push(HostNoticeView {
                key,
                args,
                severity,
                report,
            });
        }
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

/// Borne `t` à la plage de temps de l'hôte (T0 de 1976 à 2076, D42) ; le booléen est vrai si `t` a été borné.
fn clamp_present(t_tdb_s: f64) -> (f64, bool) {
    let clamped = t_tdb_s.clamp(T0_MIN_TDB_S, T0_MAX_TDB_S);
    (clamped, clamped != t_tdb_s)
}

/// Avance l'horloge de présentation de `warp_s_per_s * dt_s` (sauf en pause) et la borne à la plage de l'hôte.
fn advance_present(t_tdb_s: f64, paused: bool, warp_s_per_s: f64, dt_s: f64) -> (f64, bool) {
    let next = if paused {
        t_tdb_s
    } else {
        t_tdb_s + warp_s_per_s * dt_s
    };
    clamp_present(next)
}

/// Nouvel instant de présentation imposé par un ordre à l'hôte : `Jump(t)` et `Rewind(t)` dans la plage (EF-07). Hors
/// plage, ou non fini, l'hôte refuse l'ordre (notice `Rejected`) : l'horloge de présentation ne bouge pas.
fn present_after(order: &HostCommand) -> Option<f64> {
    match order {
        HostCommand::Jump(t) | HostCommand::Rewind(t) if t.is_finite() => {
            let (bounded, clamped) = clamp_present(*t);
            (!clamped).then_some(bounded)
        }
        _ => None,
    }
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
        let (t_present, clamped) = advance_present(
            self.t_present_tdb_s,
            self.state.paused,
            self.state.warp_s_per_s,
            dt_s,
        );
        self.t_present_tdb_s = t_present;
        // Instant présenté à l'hôte et au rendu de CETTE frame : les sauts de la frame ne jouent qu'à la suivante.
        let t_frame_tdb_s = self.t_present_tdb_s;
        let mut frame_state = FrameState {
            t_tdb_s: t_frame_tdb_s,
            objects: Vec::new(),
            test_mass_positions: Vec::new(),
            fidelity_by_region: Vec::new(),
        };
        let host = self.host.take().ok_or("hôte de simulation arrêté")?;
        let published = host.latest_into(t_frame_tdb_s, &mut frame_state);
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
            Some(pandora_model::Selection::Object(id)) => host.state_of(id),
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
                // EF-07 : saut ou retour accepté par l'hôte => l'horloge de présentation repart de cet instant.
                if let Some(t) = present_after(&order) {
                    self.t_present_tdb_s = t;
                }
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
            log::debug!("aucun état publié par l'hôte à t = {t_frame_tdb_s} s");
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
            t_tdb_s: t_frame_tdb_s,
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

    #[test]
    fn the_present_clock_advances_with_the_warp_unless_paused() {
        assert_eq!(
            advance_present(DEFAULT_T0_TDB_S, false, 86_400.0, 0.5),
            (DEFAULT_T0_TDB_S + 43_200.0, false)
        );
        assert_eq!(
            advance_present(DEFAULT_T0_TDB_S, true, 86_400.0, 0.5),
            (DEFAULT_T0_TDB_S, false)
        );
    }

    #[test]
    fn the_present_clock_is_bounded_by_the_host_range_and_reports_it() {
        assert_eq!(
            advance_present(T0_MAX_TDB_S - 1.0, false, 10.0, 1.0),
            (T0_MAX_TDB_S, true)
        );
        assert_eq!(
            advance_present(T0_MIN_TDB_S + 1.0, false, -10.0, 1.0),
            (T0_MIN_TDB_S, true)
        );
        // Exactement sur la borne : pas de bornage signalé.
        assert_eq!(
            advance_present(T0_MAX_TDB_S - 1.0, false, 1.0, 1.0),
            (T0_MAX_TDB_S, false)
        );
    }

    #[test]
    fn jump_and_rewind_reset_the_present_clock() {
        assert_eq!(present_after(&HostCommand::Jump(1.0e8)), Some(1.0e8));
        assert_eq!(present_after(&HostCommand::Rewind(-5.0e7)), Some(-5.0e7));
        assert_eq!(
            present_after(&HostCommand::Jump(T0_MIN_TDB_S)),
            Some(T0_MIN_TDB_S)
        );
    }

    #[test]
    fn out_of_range_or_non_finite_orders_leave_the_clock_alone() {
        for t in [
            T0_MAX_TDB_S + 1.0,
            T0_MIN_TDB_S - 1.0,
            f64::NAN,
            f64::INFINITY,
        ] {
            assert_eq!(present_after(&HostCommand::Jump(t)), None, "{t}");
            assert_eq!(present_after(&HostCommand::Rewind(t)), None, "{t}");
        }
        assert_eq!(present_after(&HostCommand::SetWarp(2.0)), None);
        assert_eq!(present_after(&HostCommand::Pause(true)), None);
    }

    #[test]
    fn the_default_start_date_is_inside_the_host_range() {
        assert_eq!(clamp_present(DEFAULT_T0_TDB_S), (DEFAULT_T0_TDB_S, false));
    }
}
