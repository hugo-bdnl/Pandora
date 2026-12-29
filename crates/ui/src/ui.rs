//! Point d'entrée de l'UI : `Ui::frame` (lots U2 à U4). Lot U2e : assemblage des panneaux (plan U2 § 2.1).

use std::collections::BTreeSet;
use std::sync::Arc;

use egui_commonmark::CommonMarkCache;
use pandora_data::StarRecord;
use pandora_events::{EventLog, Report, SystemReport};
use pandora_i18n::keys::{disruption as disruption_keys, supernova as supernova_keys, ui};
use pandora_i18n::{Catalog, Lang};
use pandora_model::{
    CategoryRegistry, EventId, MessageKey, ObjectId, ObjectStore, Region, SelectedState, Selection,
    SourceTable,
};
use pandora_navigation::CameraModeRequest;

use crate::advance::{AdvanceFeed, AdvanceProgress};
use crate::command::{ScaleMode, UiCommand};
use crate::creator::{Draft, HostFeed};
use crate::demo::{DemoDirector, DemoInput, FINAL_LEAD_S};
use crate::disruption::DisruptionFeed;
use crate::event_index::EventIndex;
use crate::events_view::{DateInput, EventLimits, EventStatusesView, SpawnPreset};
use crate::panels::event_form::{self, FormState};
use crate::panels::events::{self, EventsPanelState};
use crate::panels::impact_report::{self, ReportsState};
use crate::panels::reports::{self, ReportsPanelState};
use crate::panels::search::{self, SearchCache};
use crate::panels::view as panel_view;
use crate::panels::{credits, file_menu, inspector, notices, supernova_report, time, visitor_card};
use crate::planet_mass::PlanetMasses;
use crate::supernova::{Request as SupernovaRequest, SupernovaFeed};
use crate::visitor::{PendingFlyby, VisitorAnswer, VisitorDraft, VisitorEntry};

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
    /// A-22 : événement qui a produit la notice (`Report`, `EventApplied`, `EventSkipped`), sinon `None`.
    pub event: Option<EventId>,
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
    /// Instant présenté borné par l'hôte parce que le monde est en retard (simulation en retard).
    pub clamped: bool,
    /// L'instant présenté a atteint la fin de la plage des éphémérides (CA-138) : jamais avec `clamped`.
    pub range_end: bool,
    /// Dernier `Progress`, `None` hors recalcul.
    pub replay_fraction: Option<f64>,
    /// `state_of` : état à la date présentée (`true`) ou dernier publié.
    pub selected_state_exact: bool,
    /// Conversion TDB vers UTC fournie par `app`.
    pub utc_of: fn(f64) -> Option<UtcView>,
    /// `G` (m3 kg-1 s-2) : masse = GM / G.
    pub g_m3_per_kg_s2: f64,
    /// Masse de la planète seule des planètes à lunes (lot 3a d'E1.2), lue une fois dans les données.
    pub planet_masses: &'a PlanetMasses,
    /// Lunes des données (id, nom) : reconnaît et nomme une lune absorbée ou retirée (EF-45).
    pub moon_names: &'a crate::names::MoonNames,
    /// Corps des données (id, nom) : nomme les corps d'un impact qui ont quitté le monde.
    pub body_names: &'a crate::names::BodyNames,
    /// A-21 : journal des événements (`HostHandle::events().log`).
    pub event_log: &'a EventLog,
    /// A-21 : curseur du journal et événements ignorés.
    pub event_statuses: &'a EventStatusesView,
    /// A-21 : bornes des formulaires.
    pub event_limits: &'a EventLimits,
    /// A-21 : un préréglage par type de corps créé.
    pub spawn_presets: &'a [SpawnPreset],
    /// A-21 : lecture d'une date UTC saisie, mêmes règles que `JumpUtc` (fournie par `app`).
    pub tdb_of_text: fn(&str) -> DateInput,
    /// A-29 : état des fichiers, rempli par `app::product_file`.
    pub file: FileView,
    /// A-29 : objet que la caméra vient d'atteindre à cette image (`NavOutput::arrived`), lu par le directeur.
    pub camera_arrived: Option<ObjectId>,
    /// Marqueurs EF-11 dessinés à cette image (devant la caméra, sous 2 px, non cachés) : l'interface les libelle (lot 3c).
    pub marker_anchors: &'a [crate::marker_labels::MarkerAnchor],
    /// Corps à carte partielle : part cartographiée et source (lot 3e), calculées par `app` depuis le masque de la texture.
    pub map_coverages: &'a crate::map_coverage::MapCoverages,
    /// Ancres (pixels physiques) des libellés « non cartographié » de cette image : une par corps dont la plus grande zone
    /// non cartographiée visible couvre assez du disque (lot 3e). Seule `app` en connaît la géométrie.
    pub unmapped_anchors: &'a [crate::marker_labels::MarkerAnchor],
}

/// A-29 : ce que le menu « Fichier » doit savoir de l'hôte.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FileView {
    /// Une boîte de dialogue ou une opération de fichier est en cours : les entrées du menu sont inactives.
    pub busy: bool,
    /// La partie de démonstration livrée existe : sans elle, « Démo » est inactive.
    pub demo_available: bool,
    /// Compteur monotone des opérations de fichier réussies (enregistrement, export, chargement, import), tenu par
    /// `app` : il ne dépend pas du bandeau, borné, dont les notices sortent.
    pub completed_ops: u64,
    /// Compteur monotone des refus ou échecs d'une opération de fichier (refus de l'hôte reçu pendant l'opération, chemin
    /// protégé), tenu par `app` : le directeur de démo y reconnaît les refus qui ne sont pas ceux de son tir.
    pub refused_ops: u64,
}

/// Marge entre un panneau et le bord de la fenêtre, points.
const MARGIN: f32 = 8.0;
/// Hauteur réservée à la barre du haut, sous laquelle viennent les notices et le panneau du corps, points.
const TOP_BAR_HEIGHT: f32 = 44.0;
/// Largeur maximale du bandeau des notices, points.
const NOTICES_MAX_WIDTH: f32 = 640.0;
const INSPECTOR_WIDTH: f32 = 360.0;
/// Espace vertical laissé libre sous le panneau du corps (barre du temps), points.
const INSPECTOR_BOTTOM_RESERVE: f32 = 214.0;
const INSPECTOR_MIN_HEIGHT: f32 = 120.0;
/// Part de la hauteur de la fenêtre que le bandeau des notices peut occuper.
const NOTICES_HEIGHT_SHARE: f32 = 0.4;

/// Plus petite largeur utile du bandeau, points.
const NOTICES_MIN_WIDTH: f32 = 240.0;

/// Place du bandeau : bord gauche et largeur, points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct NoticesPlacement {
    pub left: f32,
    pub width: f32,
}

/// Surcroît d'un cadre de panneau (marge intérieure et trait de chaque côté), points : la largeur d'un panneau
/// désigne son contenu.
const FRAME_PAD: f32 = 16.0;

/// Le bandeau se centre dans l'espace laissé libre entre le panneau des événements (à gauche, s'il est ouvert) et
/// l'inspecteur (à droite, si un objet est sélectionné), de `NOTICES_MAX_WIDTH` au plus : il ne passe sous aucun des
/// deux. `left` et `width` désignent le contenu du bandeau ; son cadre déborde de `FRAME_PAD / 2` de chaque côté.
pub(crate) fn notices_placement(
    screen_width: f32,
    events_open: bool,
    inspector_open: bool,
) -> NoticesPlacement {
    let left_edge = if events_open {
        2.0 * MARGIN + events::PANEL_WIDTH + FRAME_PAD
    } else {
        0.0
    };
    let right_edge = if inspector_open {
        2.0 * MARGIN + INSPECTOR_WIDTH + FRAME_PAD
    } else {
        0.0
    };
    let free = (screen_width - left_edge - right_edge).max(NOTICES_MIN_WIDTH + FRAME_PAD);
    let width = (free - FRAME_PAD).min(NOTICES_MAX_WIDTH);
    NoticesPlacement {
        left: left_edge + (free - width - FRAME_PAD) / 2.0,
        width,
    }
}

/// `Catalog`, état des panneaux (plan U2 § 2.1). Valeurs remplacées, jamais mutées en place, sauf l'état egui.
pub struct Ui {
    catalog: Catalog,
    search_query: String,
    search_cache: SearchCache,
    date_text: String,
    dismissed: Vec<HostNoticeView>,
    /// Âge des notices `Info` affichées : elles se ferment seules après `notices::INFO_LIFETIME_S`.
    info_clock: notices::InfoClock,
    credits_open: bool,
    credits_cache: CommonMarkCache,
    events_panel: EventsPanelState,
    form: FormState,
    reports: ReportsState,
    reports_panel: ReportsPanelState,
    /// Index partagé du journal (M1) : reconstruit une fois par changement du journal.
    events: EventIndex,
    /// D83 : directeur de la démonstration en cours (`PlayDemo`), `None` hors démonstration.
    demo: Option<DemoDirector>,
    /// Libellés des marqueurs : couples groupés (hystérésis) et liste ouverte.
    marker_labels: crate::marker_labels::LabelState,
    /// TX-21 : vitesse réelle affichée.
    actual_speed: time::ActualSpeed,
    /// Avance en cours, fournie par `app` avant l'image.
    advance: Option<AdvanceProgress>,
    /// Date d'arrivée du formulaire « Avancer… » à la dernière image.
    advance_target: Option<f64>,
    /// Visiteurs des données, fournis une fois par `app`.
    visitors: Vec<VisitorEntry>,
    /// Fiche ouverte d'un visiteur absent de la partie (TX-62).
    absent_visitor: Option<visitor_card::AbsentState>,
    /// « Voir le passage » en attente de sa date.
    flyby: Option<PendingFlyby>,
}

/// Ajoute, en dernier recours du texte courant, la police à chasse fixe qu'egui embarque déjà (Hack) : elle seule a le
/// dessin du signe moins en exposant (U+207B), pour écrire « 10⁻⁸ ». Une fois par contexte ; effet à l'image suivante.
fn install_superscript_font(ctx: &egui::Context) {
    let done = egui::Id::new("ui-superscript-font");
    if ctx.data_mut(|d| std::mem::replace(d.get_temp_mut_or_default::<bool>(done), true)) {
        return;
    }
    let Some(hack) = egui::FontDefinitions::default().font_data.remove("Hack") else {
        return;
    };
    ctx.add_font(egui::epaint::text::FontInsert::new(
        "pandora-superscripts",
        hack.as_ref().clone(),
        vec![egui::epaint::text::InsertFontFamily {
            family: egui::FontFamily::Proportional,
            priority: egui::epaint::text::FontPriority::Lowest,
        }],
    ));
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
            info_clock: notices::InfoClock::default(),
            credits_open: false,
            credits_cache: CommonMarkCache::default(),
            events_panel: EventsPanelState::default(),
            form: FormState::default(),
            reports: ReportsState::default(),
            reports_panel: ReportsPanelState::default(),
            events: EventIndex::default(),
            demo: None,
            marker_labels: crate::marker_labels::LabelState::default(),
            actual_speed: time::ActualSpeed::default(),
            advance: None,
            advance_target: None,
            visitors: Vec::new(),
            absent_visitor: None,
            flyby: None,
        }
    }

    /// Ce que l'hôte fournit avant l'image, en plus de la vue : réponse à la saisie du créateur, corps sélectionné,
    /// vitesse réelle.
    pub fn set_feed(&mut self, feed: HostFeed) {
        self.form.set_feed(feed);
    }

    /// Ce que l'hôte sait de l'avance : en cours, attentes estimées. Avant `frame`.
    pub fn set_advance_feed(&mut self, feed: AdvanceFeed) {
        self.advance = feed.progress;
        self.form
            .set_advance_info(feed.estimates, feed.departure_tdb_s);
    }

    /// Visiteurs des données : une partie d'avant leur ajout les trouve encore (TX-62).
    pub fn set_visitors(&mut self, visitors: Vec<VisitorEntry>) {
        self.visitors = visitors;
    }

    /// Réponse de l'hôte à la saisie d'un visiteur. Avant `frame`.
    pub fn set_visitor_feed(&mut self, answer: Option<VisitorAnswer>, evaluator_lost: bool) {
        self.form.set_visitor_feed(answer, evaluator_lost);
    }

    /// Saisie d'un visiteur à évaluer (après `frame`).
    pub fn visitor_draft(&self) -> Option<&VisitorDraft> {
        self.form.visitor_draft()
    }

    /// Le formulaire d'un visiteur est-il ouvert (même avec un champ illisible) ?
    pub fn visitor_form_open(&self) -> bool {
        matches!(
            self.form.form(),
            Some(crate::panels::event_form::Form::Visitor(_))
        )
    }

    /// Ce que l'hôte sait de la rupture : astre qui l'offre, prévision. Avant `frame`.
    pub fn set_disruption_feed(&mut self, feed: DisruptionFeed) {
        self.form.set_disruption_feed(feed);
    }

    /// Astre dont le formulaire « Forcer la rupture » attend la prévision.
    pub fn disruption_target(&self) -> Option<ObjectId> {
        self.form.disruption_target()
    }

    /// Le formulaire ouvert demande-t-il la prévision d'un « Détruire » ?
    pub fn disruption_destroys(&self) -> bool {
        self.form.disruption_destroys()
    }

    /// Ce que l'hôte sait de la supernova : étoile qui l'offre, prévision. Avant `frame`.
    pub fn set_supernova_feed(&mut self, feed: SupernovaFeed) {
        self.form.set_supernova_feed(feed);
    }

    /// Ce que le formulaire « Forcer une supernova » demande au moteur.
    pub fn supernova_request(&self, speed_max_m_per_s: f64) -> Option<SupernovaRequest> {
        self.form.supernova_request(speed_max_m_per_s)
    }

    /// Date d'arrivée dont le formulaire « Avancer… » attend l'estimation (après `frame`).
    pub fn advance_target(&self) -> Option<f64> {
        self.advance_target
    }

    /// État des formulaires d'événement : lecture et saisie par les tests et les démonstrations.
    pub fn event_form_mut(&mut self) -> &mut FormState {
        &mut self.form
    }

    /// Le formulaire du créateur est-il ouvert (même avec un champ illisible) ?
    pub fn creator_open(&self) -> bool {
        matches!(
            self.form.form(),
            Some(crate::panels::event_form::Form::Creator(_))
        )
    }

    /// Tout formulaire s'ouvre à la place du menu des événements.
    fn creation_form_open(&self) -> bool {
        self.form.form().is_some()
    }

    /// Saisie du créateur à évaluer (après `frame`).
    pub fn creator_draft(&self) -> Option<&Draft> {
        self.form.creator_draft()
    }

    /// Retire les surveillances d'impact : `app` l'appelle quand l'hôte remplace le monde (`GameLoaded`, `Imported`).
    pub fn clear_impact_watches(&mut self) {
        self.form.clear_watches();
    }

    /// Oublie les rapports gardés : `app` l'appelle quand l'hôte remplace le monde (`GameLoaded`, `Imported`).
    pub fn clear_reports(&mut self) {
        self.reports.clear();
    }

    /// Réponse de l'hôte à `UiCommand::SystemReport`.
    pub fn show_system_report(&mut self, report: Arc<SystemReport>) {
        self.reports.show_on_demand(report);
    }

    /// Range le rapport d'un événement dès sa réception, avant que sa notice ne passe par le bandeau.
    pub fn hold_report(&mut self, event: EventId, report: &Report) {
        self.reports.hold(event, report);
    }

    /// Le rapport de cet événement est-il gardé ?
    pub fn holds_report(&self, event: EventId) -> bool {
        self.reports.is_held(event)
    }

    /// Rapport à la demande affiché.
    pub fn on_demand_report(&self) -> Option<&Arc<SystemReport>> {
        self.reports.on_demand()
    }

    /// Événements dont le journal attend un rapport de système : fourni par `app` avant l'image.
    pub fn set_expected_system_reports(&mut self, events: Arc<BTreeSet<EventId>>) {
        self.reports.set_expected(events);
    }

    /// Nombre de mises en forme d'un tableau de système (test de coût).
    pub fn system_table_builds(&self) -> u32 {
        self.reports.table_builds()
    }

    /// Démarre le directeur de démonstration : ce que fait la commande `PlayDemo` (menu « Fichier »). `app` charge la
    /// partie de démonstration ; le directeur attend `GameLoaded`.
    pub fn play_demo(&mut self) {
        self.demo = Some(DemoDirector::started());
    }

    /// Une démonstration est-elle en cours ?
    pub fn demo_running(&self) -> bool {
        self.demo.is_some()
    }

    /// Nombre de reconstructions de l'index partagé du journal depuis la création (test M1).
    pub fn event_index_builds(&self) -> u32 {
        self.events.builds()
    }

    /// Le pointeur en `pos` est-il sur un libellé de marqueur, sans panneau ni fenêtre au-dessus ? (la molette traverse alors)
    pub fn pointer_over_marker_label(&self, ctx: &egui::Context, pos: egui::Pos2) -> bool {
        self.marker_labels.pointer_over_label(ctx, pos)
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
        install_superscript_font(ctx);
        crate::advance::set_locked(ctx, self.advance.is_some());
        // U3f : les rapports sont rangés et annoncés avant le journal, qui n'offre « Voir le rapport » que pour eux.
        self.events = std::mem::take(&mut self.events).refreshed(view.event_log);
        let predates = crate::visitor::predates_visitors(view, &self.events);
        let absent: &[VisitorEntry] = if predates { &self.visitors } else { &[] };
        self.search_cache = std::mem::take(&mut self.search_cache).refreshed_with(
            view.objects,
            view.categories,
            &self.catalog,
            absent,
        );
        // Les lignes de lunes (3b) sont tirées du journal : leurs fermetures sont jugées contre elles aussi.
        let mut known = view.notices.to_vec();
        known.extend(notices::derived_notices(view, &self.events));
        self.dismissed = notices::prune(&self.dismissed, &known);
        self.reports.update(view, &self.events);
        events::publish_report_ids(ctx, self.reports.released_ids(view, &self.events));
        let mut commands = self.top_bar(ctx, view);
        commands.extend(self.notices_panel(ctx, view));
        commands.extend(self.inspector_panel(ctx, view));
        self.absent_panel(ctx, view, predates);
        commands.extend(self.time_panel(ctx, view));
        commands.extend(self.view_panel(ctx, view));
        commands.extend(crate::marker_labels::show(
            ctx,
            &mut self.marker_labels,
            view,
            &self.catalog,
        ));
        crate::map_coverage::show(ctx, view, &self.catalog);
        // Un formulaire prend la place du menu, qui revient à sa fermeture.
        if !self.creation_form_open() {
            commands.extend(events::show(
                ctx,
                &mut self.events_panel,
                view,
                &self.catalog,
            ));
            commands.extend(reports::show(
                ctx,
                &mut self.reports_panel,
                view,
                &self.events,
                &self.reports,
                &self.catalog,
            ));
        }
        // D76 : une action de l'utilisateur sur le temps retire la reprise automatique du formulaire.
        self.form.note_time_commands(&commands);
        self.form.track_watches(view, &self.events);
        commands.extend(event_form::show(ctx, &mut self.form, view, &self.catalog));
        self.advance_target = self.form.advance_target(view);
        // Q4 : pause quand la date affichée atteint l'impact d'un corps créé avec la case cochée.
        let impact_pause = self
            .reports
            .pause_at_impact(self.form.impact_watches(), view);
        // EF-20 : un objet qui a quitté `ObjectStore` n'est plus sélectionné.
        if inspector::selection_is_stale(view) {
            commands.push(UiCommand::Select(None));
        }
        commands.extend(impact_report::show(
            ctx,
            &mut self.reports,
            view,
            &self.events,
            &self.catalog,
        ));
        if self.credits_open {
            credits::show(
                ctx,
                &mut self.credits_open,
                view.credits_markdown,
                &mut self.credits_cache,
                &self.catalog,
            );
        }
        // La pause à l'impact est une commande de l'interface, pas de l'utilisateur : elle n'interrompt pas la démo.
        let demo_commands = self.demo_step(ctx, view, &commands);
        commands.extend(impact_pause);
        commands.extend(demo_commands);
        let flyby_commands = self.flyby_step(ctx, view, &commands);
        commands.extend(flyby_commands);
        self.retire_stale_confirmations(&commands, view);
        commands
    }

    /// « Voir le passage » (P4) : la demande d'une fiche, puis le suivi à l'arrivée.
    fn flyby_step(
        &mut self,
        ctx: &egui::Context,
        view: &UiView<'_>,
        user: &[UiCommand],
    ) -> Vec<UiCommand> {
        let (next, commands) = match crate::visitor::take_flyby_request(ctx) {
            Some((flyby, confirmed)) => flyby.request(view, confirmed),
            None => match self.flyby.take() {
                Some(pending) => pending.step(view, user, &self.dismissed),
                None => (None, Vec::new()),
            },
        };
        self.flyby = next;
        commands
    }

    /// Un choix de recherche qui désigne un visiteur absent ouvre sa fiche au lieu d'un vol.
    fn open_absent(&mut self, view: &UiView<'_>, chosen: Vec<UiCommand>) -> Vec<UiCommand> {
        let absent = chosen.iter().find_map(|c| match c {
            UiCommand::FlyTo(id) if view.objects.get(*id).is_none() => {
                self.visitors.iter().find(|v| v.id == *id)
            }
            _ => None,
        });
        match absent {
            Some(entry) => {
                self.absent_visitor = Some(visitor_card::AbsentState {
                    entry: entry.clone(),
                    confirming: false,
                    over: view.selected,
                });
                vec![UiCommand::Select(None)]
            }
            None => {
                if !chosen.is_empty() {
                    self.absent_visitor = None;
                }
                chosen
            }
        }
    }

    /// La fiche d'un visiteur absent prend la place de celle du corps.
    fn absent_panel(&mut self, ctx: &egui::Context, view: &UiView<'_>, predates: bool) {
        // Un autre corps sélectionné, ou les visiteurs revenus avec le vrai ciel : la fiche n'a plus d'objet.
        let over = self.absent_visitor.as_ref().and_then(|a| a.over);
        if (view.selected.is_some() && view.selected != over) || !predates {
            self.absent_visitor = None;
        }
        let Some(mut state) = self.absent_visitor.take() else {
            return;
        };
        let keep = framed(
            ctx,
            "ui-absent-visitor",
            egui::Align2::RIGHT_TOP,
            [-MARGIN, TOP_BAR_HEIGHT + MARGIN],
            |ui| {
                ui.set_width(INSPECTOR_WIDTH);
                visitor_card::show(ui, &mut state, view, &self.catalog)
            },
        );
        self.absent_visitor = keep.then_some(state);
    }

    /// D83 : `PlayDemo` démarre le directeur ; toute commande de l'utilisateur sur le temps, la caméra ou les
    /// événements l'interrompt ; sinon il avance d'une image. `user` ne contient que les commandes de l'utilisateur :
    /// celles du directeur ne l'interrompent jamais.
    fn demo_step(
        &mut self,
        ctx: &egui::Context,
        view: &UiView<'_>,
        user: &[UiCommand],
    ) -> Vec<UiCommand> {
        if user.contains(&UiCommand::PlayDemo) {
            self.play_demo();
        } else if DemoDirector::interrupted_by(user) {
            self.demo = None;
        }
        let Some(director) = self.demo.take() else {
            return Vec::new();
        };
        let input = DemoInput {
            t_tdb_s: view.t_tdb_s,
            view,
            notices: view.notices,
            index: &self.events,
            camera_arrived: view.camera_arrived,
            wall_dt_s: f64::from(ctx.input(|i| i.unstable_dt)),
            catalog: &self.catalog,
            report_open: self.reports.open_event(),
        };
        let (next, commands, watch) = director.step(&input);
        // EF-30 : la démonstration ouvre elle-même le bilan ; l'impact détecté précède au plus la date visée de
        // l'avance d'approche.
        if let Some(impact) = next.as_ref().and_then(DemoDirector::awaited_impact_tdb_s) {
            self.reports
                .open_impact_since(view, &self.events, impact - FINAL_LEAD_S);
        }
        self.demo = next;
        // A-37 : le tir du directeur est surveillé comme celui du formulaire (pause à l'impact).
        if let Some(watch) = watch {
            self.form.add_watch(watch);
        }
        commands
    }

    /// D57 : un saut ou un retour arrière émis rend obsolètes les confirmations en attente (elles visaient une
    /// date que l'utilisateur a depuis quittée) : leurs notices sont fermées. Une notice de refus identique arrivée
    /// ensuite reste visible (la fermeture ne masque que les occurrences déjà présentes).
    fn retire_stale_confirmations(&mut self, commands: &[UiCommand], view: &UiView<'_>) {
        let retired = notices::retired_by(commands, view.notices, &self.dismissed);
        self.dismissed.extend(retired);
    }

    /// Recherche à gauche ; langue et crédits à droite.
    fn top_bar(&mut self, ctx: &egui::Context, view: &UiView<'_>) -> Vec<UiCommand> {
        let chosen_hit = framed(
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
        let mut commands = self.open_absent(view, chosen_hit);
        let lang_before = self.catalog.lang();
        let mut open_credits = false;
        let mut chosen = None;
        let mut file_commands = Vec::new();
        framed(
            ctx,
            "ui-top-right",
            egui::Align2::RIGHT_TOP,
            [-MARGIN, MARGIN],
            |ui| {
                ui.horizontal(|ui| {
                    let idle = self.advance.is_none();
                    file_commands = ui
                        .add_enabled_ui(idle, |ui| file_menu::show(ui, view, &self.catalog))
                        .inner;
                    self.panel_buttons(ui);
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
        commands.extend(file_commands);
        commands
    }

    /// « Événements » puis « Rapports » : les deux panneaux ont la même place, l'un remplace l'autre.
    fn panel_buttons(&mut self, ui: &mut egui::Ui) {
        let (events_open, reports_open) =
            (self.events_panel.is_open(), self.reports_panel.is_open());
        events::top_button(ui, &mut self.events_panel, &self.catalog);
        reports::top_button(ui, &mut self.reports_panel, &self.catalog);
        if !events_open && self.events_panel.is_open() {
            self.reports_panel.close();
        } else if !reports_open && self.reports_panel.is_open() {
            self.events_panel.close();
        }
    }

    fn notices_panel(&mut self, ctx: &egui::Context, view: &UiView<'_>) -> Vec<UiCommand> {
        // La ligne d'un événement qui a quitté le journal (annulé) ne dit plus rien de vrai, rapport ou non.
        let gone = view.notices.iter().filter(|n| {
            n.event
                .is_some_and(|id| self.reports.is_gone(id, &self.events))
        });
        let hidden: Vec<HostNoticeView> = self.dismissed.iter().chain(gone).cloned().collect();
        let rows = notices::rows_indexed(view, &self.events, &hidden, &self.catalog);
        let now_s = ctx.input(|i| i.time);
        let (clock, expired) = self.info_clock.advanced(&rows, now_s);
        self.info_clock = clock;
        if let Some(wait_s) = self.info_clock.next_expiry_in_s(now_s) {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait_s.max(0.05)));
        }
        let rows: Vec<_> = rows
            .into_iter()
            .filter(|r| !expired.iter().any(|e| r.members.contains(e)))
            .collect();
        self.dismissed.extend(expired);
        if rows.is_empty() {
            return Vec::new();
        }
        let placement = notices_placement(
            ctx.content_rect().width(),
            self.events_panel.is_open() || self.reports_panel.is_open(),
            view.selected.is_some(),
        );
        let out = framed(
            ctx,
            "ui-notices",
            egui::Align2::LEFT_TOP,
            [placement.left, TOP_BAR_HEIGHT + MARGIN],
            |ui| {
                ui.set_width(placement.width);
                let height = ctx.content_rect().height() * NOTICES_HEIGHT_SHARE;
                egui::ScrollArea::vertical()
                    .max_height(height)
                    // Sans cela, la zone garde la hauteur de l'image précédente : une ligne ajoutée sous une ligne
                    // de trois lignes était rognée.
                    .min_scrolled_height(height)
                    .show(ui, |ui| notices::show(ui, &rows, &self.catalog))
                    .inner
            },
        );
        self.dismissed.extend(out.dismissed);
        out.commands
    }

    fn inspector_panel(&self, ctx: &egui::Context, view: &UiView<'_>) -> Vec<UiCommand> {
        let body = self.form.feed().body.as_ref();
        let Some(mut model) = inspector::rows_with(view, &self.catalog, body) else {
            return Vec::new();
        };
        if self.form.disruption_offered() == Some(model.object) {
            model.disrupt_label = Some(self.catalog.tr(disruption_keys::BUTTON, &[]));
        }
        if self.form.supernova_offered() == Some(model.object) {
            model.supernova_label = Some(self.catalog.tr(supernova_keys::BUTTON, &[]));
        }
        if self.form.out_of_reach() == Some(model.object) {
            model
                .notes
                .push(self.catalog.tr(supernova_keys::BEYOND_ZONE, &[]));
        }
        if supernova_report::cited_by_supernova(view, model.object) {
            model.destroy_label = Some(self.catalog.tr(supernova_keys::DESTROY, &[]));
        }
        let height =
            (ctx.content_rect().height() - INSPECTOR_BOTTOM_RESERVE).max(INSPECTOR_MIN_HEIGHT);
        framed(
            ctx,
            "ui-inspector",
            egui::Align2::RIGHT_TOP,
            [-MARGIN, TOP_BAR_HEIGHT + MARGIN],
            |ui| {
                ui.set_width(INSPECTOR_WIDTH);
                inspector::show(ui, &model, height, &self.catalog)
            },
        )
    }

    fn time_panel(&mut self, ctx: &egui::Context, view: &UiView<'_>) -> Vec<UiCommand> {
        let actual = self.form.feed().actual_warp_s_per_s;
        self.actual_speed =
            self.actual_speed
                .advanced(actual, view.warp_s_per_s, ctx.input(|i| i.time));
        let mut model = time::model(view, &self.catalog);
        model.actual_speed = self
            .actual_speed
            .shown_s_per_s
            .map(|s| crate::creator::texts::actual_speed(s, &self.catalog));
        model.advance = self
            .advance
            .map(|p| time::AdvanceRow::new(p, view.replay_fraction, view.utc_of, &self.catalog));
        let commands = framed(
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
        );
        let bar = ctx.memory(|m| m.area_rect(egui::Id::new("ui-time")));
        if let Some(bar) = bar.filter(|_| model.has_status()) {
            framed(
                ctx,
                "ui-time-status",
                egui::Align2::CENTER_BOTTOM,
                [0.0, -2.0 * MARGIN - bar.height()],
                |ui| time::show_status(ui, &model, &self.catalog),
            );
        }
        commands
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

#[cfg(test)]
mod placement_tests {
    use super::*;

    #[test]
    fn the_banner_clears_the_events_panel_and_the_inspector() {
        // 1552 px, panneau des événements ouvert, objet sélectionné : ni sous l'un ni sous l'autre.
        let p = notices_placement(1552.0, true, true);
        let outer_left = p.left;
        let outer_right = p.left + p.width + FRAME_PAD;
        assert!(outer_left >= MARGIN + events::PANEL_WIDTH + FRAME_PAD);
        assert!(outer_right <= 1552.0 - (MARGIN + INSPECTOR_WIDTH + FRAME_PAD));
        // Rien d'ouvert : centré, 640 au plus.
        let p = notices_placement(1920.0, false, false);
        assert_eq!(p.width, NOTICES_MAX_WIDTH);
        assert_eq!(p.left, (1920.0 - NOTICES_MAX_WIDTH - FRAME_PAD) / 2.0);
    }
}
