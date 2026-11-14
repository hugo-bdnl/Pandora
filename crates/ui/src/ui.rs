//! Point d'entrée de l'UI : `Ui::frame` (lots U2 à U4). Lot U2e : assemblage des panneaux (plan U2 § 2.1).

use egui_commonmark::CommonMarkCache;
use pandora_data::StarRecord;
use pandora_events::Report;
use pandora_i18n::keys::ui;
use pandora_i18n::{Catalog, Lang};
use pandora_model::{
    CategoryRegistry, MessageKey, ObjectStore, Region, SelectedState, Selection, SourceTable,
};
use pandora_navigation::CameraModeRequest;

use crate::command::{ScaleMode, UiCommand};
use crate::panels::search::{self, SearchCache};
use crate::panels::view as panel_view;
use crate::panels::{credits, inspector, notices, time};

/// Étoile sélectionnée : source via `record.source` (EF-44).
#[derive(Debug, Clone, Copy)]
pub struct StarView<'a> {
    pub record: &'a StarRecord,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoticeSeverity {
    Info,
    Warning,
    Error,
}

/// Construit par `app` depuis `HostNotice`.
#[derive(Debug, Clone, PartialEq)]
pub struct HostNoticeView {
    pub key: MessageKey,
    pub args: Vec<(String, String)>,
    pub severity: NoticeSeverity,
    pub report: Option<Report>,
}

/// Date civile UTC (A-5), convertie par `app` (`world::tdb_s_to_utc`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UtcView {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: f64,
}

pub struct UiView<'a> {
    pub objects: &'a ObjectStore,
    pub regions: &'a [Region],
    pub sources: &'a SourceTable,
    pub categories: &'a CategoryRegistry,
    pub t_tdb_s: f64,
    pub warp_s_per_s: f64,
    pub paused: bool,
    pub scale_mode: ScaleMode,
    pub camera_mode: CameraModeRequest,
    pub selected: Option<Selection>,
    pub selected_state: Option<&'a SelectedState>,
    pub selected_star: Option<StarView<'a>>,
    pub notices: &'a [HostNoticeView],
    pub credits_markdown: &'a str,
    /// `HostHandle::earliest_tdb_s` : plus ancien instant de `Rewind`.
    pub earliest_tdb_s: f64,
    /// Instant présenté borné par l'hôte (simulation en retard).
    pub clamped: bool,
    /// Dernier `Progress`, `None` hors recalcul.
    pub replay_fraction: Option<f64>,
    /// `state_of` : état à la date présentée (`true`) ou dernier publié.
    pub selected_state_exact: bool,
    /// Conversion TDB vers UTC fournie par `app`.
    pub utc_of: fn(f64) -> Option<UtcView>,
    /// `G` (m3 kg-1 s-2) : masse = GM / G.
    pub g_m3_per_kg_s2: f64,
}

/// Marge entre un panneau et le bord de la fenêtre, points.
const MARGIN: f32 = 8.0;
/// Hauteur réservée à la barre du haut, sous laquelle viennent les notices et le panneau du corps, points.
const TOP_BAR_HEIGHT: f32 = 44.0;
/// Largeur maximale du bandeau des notices, points.
const NOTICES_MAX_WIDTH: f32 = 640.0;
const INSPECTOR_WIDTH: f32 = 360.0;
/// Espace vertical laissé libre sous le panneau du corps (barre du temps), points.
const INSPECTOR_BOTTOM_RESERVE: f32 = 190.0;
const INSPECTOR_MIN_HEIGHT: f32 = 120.0;
/// Part de la hauteur de la fenêtre que le bandeau des notices peut occuper.
const NOTICES_HEIGHT_SHARE: f32 = 0.4;

/// `Catalog`, état des panneaux (plan U2 § 2.1). Valeurs remplacées, jamais mutées en place, sauf l'état egui.
pub struct Ui {
    catalog: Catalog,
    search_query: String,
    search_cache: SearchCache,
    date_text: String,
    dismissed: Vec<HostNoticeView>,
    credits_open: bool,
    credits_cache: CommonMarkCache,
}

/// Dessine `add` dans un cadre flottant ancré au bord de la fenêtre.
fn framed<R>(
    ctx: &egui::Context,
    id: &str,
    anchor: egui::Align2,
    offset: [f32; 2],
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    egui::Area::new(egui::Id::new(id))
        .anchor(anchor, offset)
        .movable(false)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::window(ui.style()).show(ui, add).inner
        })
        .inner
}

impl Ui {
    pub fn new(catalog: Catalog) -> Self {
        Self {
            catalog,
            search_query: String::new(),
            search_cache: SearchCache::new(),
            date_text: String::new(),
            dismissed: Vec::new(),
            credits_open: false,
            credits_cache: CommonMarkCache::default(),
        }
    }

    /// Texte du champ de recherche (conservé à la bascule de langue).
    pub fn search_text(&self) -> &str {
        &self.search_query
    }

    /// Langue courante du catalogue.
    pub fn lang(&self) -> Lang {
        self.catalog.lang()
    }

    /// Une image d'interface : dessine les panneaux de `view` et rend les commandes de l'utilisateur, que l'hôte
    /// applique à l'image suivante.
    pub fn frame(&mut self, ctx: &egui::Context, view: &UiView<'_>) -> Vec<UiCommand> {
        self.search_cache = std::mem::take(&mut self.search_cache).refreshed(
            view.objects,
            view.categories,
            &self.catalog,
        );
        self.dismissed = notices::prune(&self.dismissed, view.notices);
        let mut commands = self.top_bar(ctx, view);
        commands.extend(self.notices_panel(ctx, view));
        commands.extend(self.inspector_panel(ctx, view));
        commands.extend(self.time_panel(ctx, view));
        commands.extend(self.view_panel(ctx, view));
        if self.credits_open {
            credits::show(
                ctx,
                &mut self.credits_open,
                view.credits_markdown,
                &mut self.credits_cache,
                &self.catalog,
            );
        }
        self.retire_stale_confirmations(&commands, view);
        commands
    }

    /// D57 : un saut ou un retour arrière émis rend obsolètes les confirmations en attente (elles visaient une
    /// date que l'utilisateur a depuis quittée) : leurs notices sont fermées. Une notice de refus identique arrivée
    /// ensuite reste visible (la fermeture ne masque que les occurrences déjà présentes).
    fn retire_stale_confirmations(&mut self, commands: &[UiCommand], view: &UiView<'_>) {
        let moves = commands.iter().any(|c| {
            matches!(
                c,
                UiCommand::JumpUtc(_) | UiCommand::JumpUtcConfirmed(_) | UiCommand::Rewind(_)
            )
        });
        if moves {
            let visible = notices::visible_indices(view.notices, &self.dismissed);
            let pending = notices::pending_confirmations(view.notices);
            self.dismissed.extend(
                visible
                    .into_iter()
                    .map(|i| &view.notices[i])
                    .filter(|n| pending.contains(n))
                    .cloned(),
            );
        }
    }

    /// Recherche à gauche ; langue et crédits à droite.
    fn top_bar(&mut self, ctx: &egui::Context, view: &UiView<'_>) -> Vec<UiCommand> {
        let mut commands = framed(
            ctx,
            "ui-search",
            egui::Align2::LEFT_TOP,
            [MARGIN, MARGIN],
            |ui| {
                search::show(
                    ui,
                    &mut self.search_query,
                    &self.search_cache,
                    view.objects,
                    &self.catalog,
                )
            },
        );
        let lang_before = self.catalog.lang();
        let mut open_credits = false;
        let mut chosen = None;
        framed(
            ctx,
            "ui-top-right",
            egui::Align2::RIGHT_TOP,
            [-MARGIN, MARGIN],
            |ui| {
                ui.horizontal(|ui| {
                    for (lang, key) in [(Lang::En, ui::LANG_EN), (Lang::Fr, ui::LANG_FR)] {
                        let button = ui
                            .selectable_label(lang_before == lang, self.catalog.tr(key, &[]))
                            .on_hover_text(self.catalog.tr(ui::LANG_HINT, &[]));
                        if button.clicked() && lang_before != lang {
                            chosen = Some(lang);
                        }
                    }
                    ui.separator();
                    open_credits = ui
                        .button(self.catalog.tr(ui::CREDITS_BUTTON, &[]))
                        .clicked();
                });
            },
        );
        if let Some(lang) = chosen {
            // Bascule à chaud : mêmes paquets Fluent, autre langue ; l'état des panneaux survit.
            self.catalog = self.catalog.with_lang(lang);
            commands.push(UiCommand::SetLang(lang));
        }
        self.credits_open = self.credits_open || open_credits;
        commands
    }

    fn notices_panel(&mut self, ctx: &egui::Context, view: &UiView<'_>) -> Vec<UiCommand> {
        let rows = notices::rows(view, &self.dismissed, &self.catalog);
        if rows.is_empty() {
            return Vec::new();
        }
        let out = framed(
            ctx,
            "ui-notices",
            egui::Align2::CENTER_TOP,
            [0.0, TOP_BAR_HEIGHT + MARGIN],
            |ui| {
                ui.set_max_width(NOTICES_MAX_WIDTH);
                egui::ScrollArea::vertical()
                    .max_height(ctx.content_rect().height() * NOTICES_HEIGHT_SHARE)
                    .show(ui, |ui| notices::show(ui, &rows, &self.catalog))
                    .inner
            },
        );
        self.dismissed.extend(out.dismissed);
        out.commands
    }

    fn inspector_panel(&self, ctx: &egui::Context, view: &UiView<'_>) -> Vec<UiCommand> {
        let Some(model) = inspector::rows(view, &self.catalog) else {
            return Vec::new();
        };
        let height =
            (ctx.content_rect().height() - INSPECTOR_BOTTOM_RESERVE).max(INSPECTOR_MIN_HEIGHT);
        framed(
            ctx,
            "ui-inspector",
            egui::Align2::RIGHT_TOP,
            [-MARGIN, TOP_BAR_HEIGHT + MARGIN],
            |ui| {
                ui.set_width(INSPECTOR_WIDTH);
                egui::ScrollArea::vertical()
                    .max_height(height)
                    .show(ui, |ui| inspector::show(ui, &model))
                    .inner
            },
        )
    }

    fn time_panel(&mut self, ctx: &egui::Context, view: &UiView<'_>) -> Vec<UiCommand> {
        let model = time::model(view, &self.catalog);
        framed(
            ctx,
            "ui-time",
            egui::Align2::CENTER_BOTTOM,
            [0.0, -MARGIN],
            |ui| {
                time::show(
                    ui,
                    &model,
                    view.warp_s_per_s,
                    &mut self.date_text,
                    &self.catalog,
                )
            },
        )
    }

    fn view_panel(&self, ctx: &egui::Context, view: &UiView<'_>) -> Vec<UiCommand> {
        let model = panel_view::model(view, &self.catalog);
        framed(
            ctx,
            "ui-view",
            egui::Align2::LEFT_BOTTOM,
            [MARGIN, -MARGIN],
            |ui| panel_view::show(ui, &model),
        )
    }
}
