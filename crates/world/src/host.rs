//! Fil de simulation (ENF-20), jamais bloqué par la présentation (lot P4).
//!
//! Le monde vit derrière un `Mutex` que seul le fil de simulation prend pour travailler. Il avance par tranches bornées
//! en temps simulé (`SLICE_MAX_S`), pour rester en avance de `LEAD_S` secondes murales sur l'horloge de simulation
//! ([`SimClock`]).
//!
//! D94 (ADR-0028) : à la fin de chaque tranche et de chaque commande, sous le verrou du monde, le fil de simulation publie
//! une [`PublishView`] immuable (`Shared::view`). La présentation (`latest_into`, `state_of`, `objects`, `regions`,
//! `snapshot_stats`) clone l'`Arc` de la vue (le verrou de la vue n'est tenu que le temps d'un clone) et échantillonne
//! SANS le verrou du monde : elle n'attend jamais le fil de simulation, et l'image de secours, `refresh` et
//! `PRESENTER_PATIENCE` ne servent plus. Les vues retirées restent dans `Worker::retired` jusqu'à ce que plus personne ne
//! les tienne : c'est le fil de simulation qui les libère, jamais le fil de rendu.
//!
//! Amendement 1 d'ADR-0028 (D95, pipeline d'une image) : `request_frame` (fin de l'image N) demande l'image de l'instant
//! d'horloge voulu ; le fil `pandora-sampler` (`host/sampler.rs`) l'échantillonne sur la vue courante pendant l'attente de
//! synchronisation ; `take_frame` (début de l'image N+1) la récupère par échange de tampons. Mêmes bits que `latest_into`.
//! `latest_into` reste le chemin synchrone (repli, tests, bancs).
//!
//! Sans vue (un monde dont une région n'a pas de `RegionPropagator::read_view`, doublures de test), le chemin d'avant
//! D94 est gardé : la présentation échantillonne avec `try_lock` et, verrou pris, attend au plus `PRESENTER_PATIENCE`
//! puis reçoit la dernière image publiée par le fil de simulation.
//!
//! L'horloge de simulation ([`SimClock`]) a UNE autorité : l'hôte. Il la publie à chaque changement et la présentation
//! la lit à chaque image ([`HostHandle::present_tdb_s`]) au lieu de rejouer les ordres : un ordre refusé, en retard ou
//! précédé d'un retour arrière long ne peut pas faire diverger les deux.
//!
//! D163 (CA-202) : quand le calcul ne tient pas le facteur demandé, le temps présenté ralentit au débit que le calcul
//! tient, sans jamais dépasser l'instant publié ni reculer (`host/pacing.rs`). La vitesse réelle se lit sur
//! [`SimClock::actual_warp_s_per_s`], sans le verrou du monde. Le monde, lui, calcule les mêmes pas : seule la
//! présentation change.
//!
//! Ce fichier est le seul du noyau à lire l'heure murale (`Instant`) : exemption D5 explicite de
//! `crates/lab/tests/static_rules.rs`. L'heure murale ne sert qu'à la cadence de production et à la mesure du temps de
//! calcul (cadence des snapshots, ADR-0015) ; l'état produit n'en dépend pas, les pas étant naturels et jamais coupés
//! par la cible (ADR-0009).

mod advance;
mod events;
mod pacing;
mod report;
mod sampler;
mod save;
mod scenario;

pub use advance::{AdvanceStatus, NOTICE_ADVANCE_ERASED, NOTICE_ADVANCE_STOPPED};
pub use sampler::TakenFrame;

use std::borrow::Cow;
use std::collections::{BTreeSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use pandora_data::{DataRoot, DataSet};
use pandora_events::{EventKey, EventKind, EventLog, Report, SystemReport};
use pandora_model::{EventId, MessageKey, ObjectId, ObjectStore, Region, SelectedState};
use pandora_scenario::{ImportWarning, ViewState};

use crate::error::WorldError;
use crate::frame_state::FrameState;
use crate::publish_view::PublishView;
use crate::snapshots::SnapshotStats;
use crate::time::{SIM_MAX_TDB_S, SimClock, check_start_range_tdb_s};
use crate::world::{AdvanceReport, World};
use crate::world_events::EventsView;

/// Plus grande tranche d'avance sous un même verrou : le bloc de masses-tests de 32 jours (ADR-0009), pour que le fil
/// de présentation ne soit jamais retenu plus que le calcul d'un bloc.
pub(crate) const SLICE_MAX_S: f64 = 32.0 * 86_400.0;
/// Temps maximal que la présentation laisse au fil de simulation pour lâcher le verrou (un quart d'image à 60 Hz).
const PRESENTER_PATIENCE: Duration = Duration::from_millis(4);
/// Pause du fil de simulation quand la présentation l'attend.
const YIELD_TO_PRESENTER: Duration = Duration::from_micros(200);
/// Période minimale de rafraîchissement de l'image de secours pendant la production.
const CACHE_REFRESH: Duration = Duration::from_millis(50);
/// Avance maximale du monde sur la date présentée : le bloc de masses-tests de 32 jours. Elle est en plus bornée par la
/// fenêtre relisible, qui suit `dt_max` (3 blocs gardés : 6 jours avec `dt_max` = 2 j), voir `pacing`.
const MAX_LEAD_S: f64 = 32.0 * 86_400.0;
/// Nombre maximal de notices en attente de lecture.
const MAX_PENDING_NOTICES: usize = 256;

#[derive(Debug, Clone, PartialEq)]
pub enum HostCommand {
    /// EF-06 : facteur en secondes simulées par seconde réelle, de 1 s/s à `WARP_MAX_S_PER_S`, sens avant.
    SetWarp(f64),
    /// EF-05.
    Pause(bool),
    /// EF-14 : événement à l'époque `epoch_tdb_s`. Époque >= instant du monde : ajout au journal seul ; entre la date
    /// présentée et l'instant du monde : rejeu par tranches (horloge figée, `Progress`, arrêt possible) ; avant la date
    /// présentée : refusé (`world-event-before-present`, ADR-0021 point 5).
    Submit {
        kind: EventKind,
        epoch_tdb_s: f64,
        payload: serde_json::Value,
    },
    /// Événement immédiat (ADR-0022 point 5). En marche, `t_e` = instant courant du monde (au plus 32 j après la date
    /// présentée), ajout au journal seul, aucune invalidation. En pause, `t_e` = date présentée, par rejeu si le monde
    /// est en avance sur l'image figée.
    SubmitNow {
        kind: EventKind,
        payload: serde_json::Value,
    },
    /// EF-15 : annule un événement de l'utilisateur ; un événement déjà traité est rejoué par tranches comme `Submit`.
    Cancel(EventId),
    /// EF-08 : retour à `t` par snapshot, `t` entre l'ancre et l'instant courant du monde. Aller vers le futur est
    /// refusé (`world-rewind-to-future`) : le futur passe par l'horloge ou par `Jump`.
    Rewind(f64),
    /// EF-07 : saut à une date TDB de la plage, nouvelle ancre. Le saut repart des données Horizons : s'il perdrait des
    /// événements ou des objets ajoutés à l'exécution, il est REJETÉ (`world-jump-drops-runtime-objects`, qui nomme ce
    /// qui serait perdu), le monde inchangé. `JumpConfirmed` le confirme (D57).
    Jump(f64),
    /// EF-07 avec confirmation explicite (D57) : comme `Jump`, mais le journal et les objets ajoutés sont abandonnés ;
    /// une notice (`HostNotice::Notice`, clé `world-jump-changes-dropped`, mêmes arguments) nomme ce qui a été perdu.
    JumpConfirmed(f64),
    /// EF-31 : enregistre le monde courant dans le fichier `path`, sans vue (voir `ExportWithView`).
    Export(PathBuf),
    /// EF-31 avec la vue de l'utilisateur (caméra, cible), que le fichier garde pour `HostHandle::imported_view`.
    ExportWithView {
        path: PathBuf,
        view: ViewState,
    },
    /// EF-31, EF-32 : charge le fichier et remplace le monde courant SEULEMENT si l'import réussit entièrement (le
    /// monde neuf est construit et rejoué hors du verrou). Un refus laisse monde, journal, horloge et cache intacts.
    Import(PathBuf),
    /// EF-31b, D82 : enregistre l'univers tel qu'il est (partie instantanée, ADR-0027) dans `path`, avec la vue de
    /// l'utilisateur. `GameSaved` ou `Rejected` (A-38).
    SaveGame {
        path: PathBuf,
        view: Option<ViewState>,
    },
    /// EF-31b, D82 : charge une partie et remplace le monde SEULEMENT si le chargement réussit (ADR-0027 point 6).
    /// `GameSaved` ou `Rejected` (A-38).
    LoadGame(PathBuf),
    /// EF-63 : avance jusqu'à `t_tdb_s` (après la date présentée, au plus `SIM_MAX_TDB_S`) sans montrer les étapes,
    /// puis temps en pause. Progression : `Progress` et `HostHandle::advance_status`. Pendant l'avance, seuls
    /// `StopAdvance` et `Shutdown` sont acceptés (`world-advance-in-progress`).
    AdvanceTo {
        t_tdb_s: f64,
        /// Case « suivre aussi les lunes » au-delà de 100 ans : lue à partir d'A1.4, ici tout est suivi.
        follow_moons: bool,
    },
    /// EF-66 : rapport de système à la demande, du départ de la partie (ou du dernier chargement) à la date présentée.
    /// Réponse : `HostNotice::SystemReport`.
    SystemReport,
    /// Arrête l'avance à la date atteinte (`world-advance-stopped`) ou le rejeu d'un import (`world-replay-stopped`).
    StopAdvance,
    Shutdown,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HostNotice {
    EventApplied(EventId),
    Report(EventId, Report),
    /// Réponse à `HostCommand::SystemReport`. Le rapport d'un événement, lui, est dans `Report::system`.
    SystemReport(Arc<SystemReport>),
    /// Un événement du journal est devenu inapplicable (ADR-0021 règle 6) : il reste au journal, l'état est celui d'avant
    /// lui. `key` et `args` : le motif (`SkipReason`).
    EventSkipped {
        event: EventId,
        key: MessageKey,
        args: Vec<(String, String)>,
    },
    /// Information sans refus (ex. ce qu'un saut confirmé a perdu).
    Notice {
        key: MessageKey,
        args: Vec<(String, String)>,
    },
    Imported(Vec<ImportWarning>),
    Exported(PathBuf),
    /// Une partie a été enregistrée dans ce fichier (A-38).
    GameSaved(PathBuf),
    /// Une partie a été chargée ; avertissements comme `Imported` (A-38).
    GameLoaded(Vec<ImportWarning>),
    Progress {
        replay_fraction: f64,
    },
    /// `MessageKey(Cow::Borrowed(err.message_key()))`, `err.message_args()`.
    Rejected {
        key: MessageKey,
        args: Vec<(String, String)>,
    },
    Fatal {
        key: MessageKey,
        args: Vec<(String, String)>,
    },
}

/// Ce que l'hôte ne peut pas connaître seul pour l'export et l'import d'un scénario (plan P8, écart E9) : `world` ne
/// dépend ni de `i18n` ni du commit du build. L'application l'installe au démarrage (`HostHandle::set_scenario_config`).
#[derive(Debug, Clone)]
pub struct ScenarioConfig {
    pub app_version: String,
    /// Commit du build courant ; sert à `ImportWarning::OtherBuild`.
    pub build_id: String,
    /// `i18n::keys::ALL` côté application ; vide : aucune clé de message n'est acceptée dans un fichier.
    pub known_message_keys: &'static [&'static str],
    /// Générateurs connus avec leur version courante ; vide : tout fichier qui en cite un est refusé.
    pub known_generators: Vec<(String, u32)>,
}

impl Default for ScenarioConfig {
    fn default() -> Self {
        Self {
            app_version: env!("CARGO_PKG_VERSION").to_owned(),
            build_id: "unknown".to_owned(),
            known_message_keys: &[],
            known_generators: Vec::new(),
        }
    }
}

/// Dernière sortie publiée par le fil de simulation, servie quand le monde est occupé.
struct Cache {
    frame: FrameState,
    objects: ObjectStore,
    regions: Vec<Region>,
    stats: SnapshotStats,
}

/// Mémoire des vues de publication (ADR-0028 I5), mesurée par l'hôte (diagnostic, bancs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ViewDiagnostics {
    /// Vues retirées encore tenues (par la présentation ou en attente de libération) à la dernière publication.
    pub retired_now: usize,
    /// Plus grand nombre de vues retirées tenues en même temps depuis le démarrage.
    pub retired_peak: usize,
    /// Octets que copie la dernière vue publiée (`PublishView::bytes`).
    pub view_bytes: usize,
    /// Octets de sortie dense qu'elle partage avec le propagateur (`PublishView::shared_bytes`).
    pub view_shared_bytes: usize,
    /// Vues publiées dont le premier instant lisible dépassait la date présentée : une image prise avant que l'horloge
    /// ne soit relevée montrerait l'instant du monde, la suivante un instant plus ancien.
    pub unreadable_publications: usize,
}

struct Shared {
    world: Mutex<World>,
    retired_now: AtomicUsize,
    retired_peak: AtomicUsize,
    view_bytes: AtomicUsize,
    view_shared_bytes: AtomicUsize,
    unreadable_publications: AtomicUsize,
    /// Dernière vue de publication (D94), prise sous le verrou du monde ; `None` : le monde n'a pas de vue (doublures).
    /// Verrou tenu le temps d'un clone d'`Arc` ou d'un remplacement.
    view: Mutex<Option<Arc<PublishView>>>,
    /// Créneau du fil `pandora-sampler` (amendement 1 d'ADR-0028) : demande, résultat et tampon échangé.
    sampler: sampler::Slot,
    cache: Mutex<Cache>,
    /// Vue du journal et des statuts (A-23), publiée à chaque changement ; verrou distinct du cache de l'image, que
    /// `refresh` garde le temps d'un échantillonnage : `events()` ne l'attend donc jamais.
    events: Mutex<EventsView>,
    notices: Mutex<Vec<HostNotice>>,
    /// Omissions déjà signalées (objet ou `None` pour l'échec total, clé de la cause) : une notice par couple.
    reported: Mutex<BTreeSet<(Option<u64>, &'static str)>>,
    /// Dernier instant demandé par la présentation (`latest_into`), bits d'un `f64`.
    present_bits: AtomicU64,
    /// Instant de l'ancre (T0 ou dernier saut), bits d'un `f64` : le retour arrière ne va pas avant.
    earliest_bits: AtomicU64,
    stop: AtomicBool,
    /// Avance en cours, publiée par le fil de simulation (`HostHandle::advance_status`).
    advance: Mutex<Option<AdvanceStatus>>,
    /// Horloge de simulation publiée par l'hôte (autorité unique), lue par la présentation.
    clock: Mutex<SimClock>,
    /// Origine de l'heure murale de l'horloge.
    started: Instant,
    /// La présentation attend le monde : le fil de simulation lui laisse la main après sa tranche.
    presenter_waiting: AtomicBool,
    /// Configuration d'export et d'import (l'application la remplace au démarrage).
    scenario_config: Mutex<ScenarioConfig>,
    /// Vue du dernier import ou chargement de partie réussi (`HostHandle::imported_view`) ; un refus ne la change pas.
    imported_view: Mutex<Option<ViewState>>,
    /// Limite de l'historique du monde (A-40) : clé du dernier événement traité à l'ancre, publiée avec la vue du journal.
    history_until: Mutex<Option<EventKey>>,
}

/// Canaux + verrou partagé avec le fil de simulation.
pub struct HostHandle {
    commands: Sender<HostCommand>,
    shared: Arc<Shared>,
    join: Option<JoinHandle<()>>,
    /// Fil d'échantillonnage (`request_frame` / `take_frame`), joint à l'arrêt de l'hôte.
    sampler_join: Option<JoinHandle<()>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // Un fil mort pendant qu'il tenait le verrou laisse un monde cohérent (chaque opération est atomique vis-à-vis des
    // erreurs : restauration ou avance complète) ; on poursuit.
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn try_lock<T>(m: &Mutex<T>) -> Option<MutexGuard<'_, T>> {
    match m.try_lock() {
        Ok(g) => Some(g),
        Err(TryLockError::Poisoned(p)) => Some(p.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

/// Clé de la notice `Info` d'un saut confirmé qui a perdu des changements (A-25) : mêmes arguments que le refus
/// `world-jump-drops-runtime-objects`, qui garde sa clé et sa sévérité `Warning`.
pub const NOTICE_JUMP_CHANGES_DROPPED: &str = "world-jump-changes-dropped";
/// Clé de notice : un objet de l'image publiée est omis (instant illisible pour lui seul).
pub const NOTICE_PUBLISH_OBJECT_OMITTED: &str = "world-publish-object-omitted";
/// Clé de notice : l'image n'a pu être publiée pour aucun objet, même à l'instant du monde (image vide).
pub const NOTICE_PUBLISH_FAILED: &str = "world-publish-failed";

/// Pousse une notice en file (bornée à `MAX_PENDING_NOTICES`, les plus anciennes tombent).
fn push_shared(shared: &Shared, notice: HostNotice) {
    let mut pending = lock(&shared.notices);
    pending.push(notice);
    let excess = pending.len().saturating_sub(MAX_PENDING_NOTICES);
    pending.drain(..excess);
}

/// Les notices d'un rapport d'avance, dans l'ordre d'annonce.
fn report_notices(report: &AdvanceReport) -> impl Iterator<Item = HostNotice> + '_ {
    let applied = report
        .applied
        .iter()
        .map(|id| HostNotice::EventApplied(*id));
    let reports = report
        .reports
        .iter()
        .map(|(id, r)| HostNotice::Report(*id, r.clone()));
    let skipped = report
        .skipped
        .iter()
        .map(|(id, reason)| HostNotice::EventSkipped {
            event: *id,
            key: MessageKey::from_static(reason.key),
            args: reason.args.clone(),
        });
    applied.chain(reports).chain(skipped)
}

/// Remonte une omission de `publish` : une notice par objet et par cause (pas à chaque image). `object` est `None` pour
/// l'échec total du repli. Aucune erreur n'est avalée en silence (règle projet).
///
/// La consignation `log::warn!` / `log::error!` demandée n'est pas câblée : `pandora-world` ne dépend pas de `log`
/// (`crates/world/Cargo.toml` et `Cargo.lock`, hors du périmètre de ce lot) ; la notice hôte est la trace.
fn report_publish_error(shared: &Shared, object: Option<ObjectId>, e: &WorldError) {
    let cause = e.message_key();
    let first = lock(&shared.reported).insert((object.map(|o| o.0), cause));
    if !first {
        return;
    }
    let mut args = e.message_args();
    args.insert(0, ("cause".to_owned(), cause.to_owned()));
    let key = match object {
        Some(o) => {
            args.insert(0, ("object".to_owned(), o.0.to_string()));
            NOTICE_PUBLISH_OBJECT_OMITTED
        }
        None => NOTICE_PUBLISH_FAILED,
    };
    push_shared(
        shared,
        HostNotice::Notice {
            key: MessageKey::from_static(key),
            args,
        },
    );
}

/// Ce que `sample` lit : le monde (sous son verrou) ou une vue de publication (sans verrou).
trait Publisher {
    fn time_tdb_s(&self) -> f64;
    fn publish_reporting(
        &self,
        t_tdb_s: f64,
        out: &mut FrameState,
    ) -> Result<Vec<(ObjectId, WorldError)>, WorldError>;
}

impl Publisher for World {
    fn time_tdb_s(&self) -> f64 {
        World::time_tdb_s(self)
    }
    fn publish_reporting(
        &self,
        t_tdb_s: f64,
        out: &mut FrameState,
    ) -> Result<Vec<(ObjectId, WorldError)>, WorldError> {
        World::publish_reporting(self, t_tdb_s, out)
    }
}

impl Publisher for PublishView {
    fn time_tdb_s(&self) -> f64 {
        PublishView::time_tdb_s(self)
    }
    fn publish_reporting(
        &self,
        t_tdb_s: f64,
        out: &mut FrameState,
    ) -> Result<Vec<(ObjectId, WorldError)>, WorldError> {
        PublishView::publish_reporting(self, t_tdb_s, out)
    }
}

/// Échantillonne `world` (le monde ou une vue) à `t_present_tdb_s` dans `out`. Rend vrai si l'image est à cet instant
/// exact ; sinon (instant pas encore produit, déjà élagué, non fini) l'image est celle de l'instant courant du monde.
/// Les objets omis et l'échec total sont remontés en notice (`report_publish_error`).
fn sample(
    shared: &Shared,
    world: &impl Publisher,
    t_present_tdb_s: f64,
    out: &mut FrameState,
) -> bool {
    if t_present_tdb_s.is_finite() && t_present_tdb_s <= world.time_tdb_s() {
        match world.publish_reporting(t_present_tdb_s, out) {
            Ok(omitted) => {
                for (id, e) in &omitted {
                    report_publish_error(shared, Some(*id), e);
                }
                return true;
            }
            Err(e) => report_publish_error(shared, None, &e),
        }
    }
    // `publish_reporting` n'échoue en entier que si l'instant est illisible pour tous les objets. Même alors `out` est
    // déjà remis à zéro (images vides) : on ne garde pas d'état ancien, mais l'échec est signalé.
    match world.publish_reporting(world.time_tdb_s(), out) {
        Ok(omitted) => {
            for (id, e) in &omitted {
                report_publish_error(shared, Some(*id), e);
            }
        }
        Err(e) => {
            out.objects.clear();
            out.test_mass_positions.clear();
            report_publish_error(shared, None, &e);
        }
    }
    false
}

pub fn spawn(world: World, root: DataRoot, ds: Arc<DataSet>) -> Result<HostHandle, WorldError> {
    let t0 = world.time_tdb_s();
    let mut frame = FrameState {
        t_tdb_s: t0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    };
    world.publish(t0, &mut frame)?;
    let events = world.events_view();
    let cache = Cache {
        frame,
        objects: world.objects().clone(),
        regions: world.regions().to_vec(),
        stats: world.snapshot_stats(),
    };
    let history_until = world.history_until();
    let view = world.publication_view();
    let shared = Arc::new(Shared {
        retired_now: AtomicUsize::new(0),
        retired_peak: AtomicUsize::new(0),
        view_bytes: AtomicUsize::new(0),
        view_shared_bytes: AtomicUsize::new(0),
        unreadable_publications: AtomicUsize::new(0),
        view: Mutex::new(view),
        sampler: sampler::Slot::new(),
        earliest_bits: AtomicU64::new(world.anchor_tdb_s().to_bits()),
        present_bits: AtomicU64::new(t0.to_bits()),
        world: Mutex::new(world),
        events: Mutex::new(events),
        cache: Mutex::new(cache),
        notices: Mutex::new(Vec::new()),
        reported: Mutex::new(BTreeSet::new()),
        stop: AtomicBool::new(false),
        advance: Mutex::new(None),
        clock: Mutex::new(SimClock::new(t0, 0.0)),
        started: Instant::now(),
        presenter_waiting: AtomicBool::new(false),
        scenario_config: Mutex::new(ScenarioConfig::default()),
        imported_view: Mutex::new(None),
        history_until: Mutex::new(history_until),
    });
    let (commands, receiver) = mpsc::channel();
    let worker = Worker {
        commands: receiver,
        deferred: VecDeque::new(),
        advance: None,
        shared: Arc::clone(&shared),
        root,
        ds,
        clock: SimClock::new(t0, 0.0),
        halted: false,
        pacer: pacing::Pacer::default(),
        retired: Vec::new(),
        last_refresh: Instant::now(),
        scratch: FrameState {
            t_tdb_s: t0,
            objects: Vec::new(),
            test_mass_positions: Vec::new(),
            fidelity_by_region: Vec::new(),
        },
    };
    let join = std::thread::Builder::new()
        .name("pandora-host".into())
        .spawn(move || worker.run())
        .map_err(|_| WorldError::Channel)?;
    let mut host = HostHandle {
        commands,
        shared,
        join: Some(join),
        sampler_join: None,
    };
    // Sur échec, `host` est abandonné : son `Drop` arrête et joint le fil de simulation.
    host.sampler_join = Some(sampler::spawn_sampler(&host.shared)?);
    Ok(host)
}

impl HostHandle {
    /// Envoie un ordre au fil de simulation (traité dans l'ordre d'envoi). Les refus reviennent par `notices`.
    pub fn send(&self, c: HostCommand) -> Result<(), WorldError> {
        self.commands.send(c).map_err(|_| WorldError::Channel)
    }

    /// Remplit `out` avec l'état du monde à `t_present_tdb_s` (tampon réutilisé d'une image à l'autre), sans jamais
    /// attendre le fil de simulation. Vrai si l'image est à cet instant exact ; faux si l'instant n'est pas encore
    /// produit, plus disponible, ou si le monde est occupé (retour arrière) : l'image est alors la dernière publiée ou
    /// celle de l'instant produit le plus récent.
    pub fn latest_into(&self, t_present_tdb_s: f64, out: &mut FrameState) -> bool {
        self.latest_into_with_view(t_present_tdb_s, out).0
    }

    /// Comme [`Self::latest_into`], et rend aussi la vue de publication sur laquelle l'image a été échantillonnée (`None` : image
    /// tirée du monde ou du cache).
    pub(crate) fn latest_into_with_view(
        &self,
        t_present_tdb_s: f64,
        out: &mut FrameState,
    ) -> (bool, Option<Arc<PublishView>>) {
        self.shared
            .present_bits
            .store(t_present_tdb_s.to_bits(), Ordering::Release);
        if let Some(view) = self.view() {
            // D94 : ni verrou du monde, ni attente, ni image de secours.
            let exact = sample(&self.shared, view.as_ref(), t_present_tdb_s, out);
            return (exact, Some(view));
        }
        if let Some(world) = try_lock(&self.shared.world) {
            return (sample(&self.shared, &*world, t_present_tdb_s, out), None);
        }
        // Le fil de simulation tient le verrou entre deux tranches (à 5 ans/s il produit sans relâche) : on le prévient
        // et on lui laisse au plus PRESENTER_PATIENCE pour finir sa tranche, sans jamais attendre davantage.
        self.shared.presenter_waiting.store(true, Ordering::Release);
        let begun = Instant::now();
        let mut locked = None;
        while locked.is_none() && begun.elapsed() < PRESENTER_PATIENCE {
            std::thread::yield_now();
            locked = try_lock(&self.shared.world);
        }
        self.shared
            .presenter_waiting
            .store(false, Ordering::Release);
        if let Some(world) = locked {
            return (sample(&self.shared, &*world, t_present_tdb_s, out), None);
        }
        out.clone_from(&lock(&self.shared.cache).frame);
        (false, None)
    }

    /// Dernière vue de publication (clone d'`Arc` sous un verrou bref) ; `None` : monde sans vue. L'interface y lit les états d'un aperçu
    /// (`PublishView::states_at`) : ne pas la garder d'une image à l'autre, sa mémoire ne serait pas rendue.
    pub fn view(&self) -> Option<Arc<PublishView>> {
        lock(&self.shared.view).clone()
    }

    /// Installe la configuration d'export et d'import (version, build, clés de message, générateurs), prise en compte à
    /// la commande suivante. Tant qu'elle n'est pas appelée, `ScenarioConfig::default` s'applique.
    pub fn set_scenario_config(&self, c: ScenarioConfig) {
        *lock(&self.shared.scenario_config) = c;
    }

    /// Vue (caméra, cible) du dernier import réussi, pour que l'interface la restaure ; `None` si aucun import n'a
    /// réussi ou si le fichier n'en portait pas.
    pub fn imported_view(&self) -> Option<ViewState> {
        *lock(&self.shared.imported_view)
    }

    /// Limite de l'historique (A-40, ADR-0027 point 10) : tout événement de clé <= est antérieur au dernier chargement de
    /// partie, visible mais non annulable. `None` : aucun. Remplit `EventStatusesView::history_until` côté application.
    pub fn history_until(&self) -> Option<EventKey> {
        *lock(&self.shared.history_until)
    }

    pub fn notices(&self) -> Vec<HostNotice> {
        std::mem::take(&mut *lock(&self.shared.notices))
    }

    /// Copie `Arc`, pour l'UI.
    pub fn objects(&self) -> ObjectStore {
        if let Some(view) = self.view() {
            return view.objects().clone();
        }
        match try_lock(&self.shared.world) {
            Some(world) => world.objects().clone(),
            None => lock(&self.shared.cache).objects.clone(),
        }
    }

    /// Vue du journal et des statuts des événements (A-23), sans jamais attendre le verrou du monde : `try_lock`, sinon
    /// la dernière vue publiée par le fil de simulation (après chaque commande et chaque tranche produite). Pendant un
    /// long rejeu ou une avance, c'est la vue d'avant : la date affichée est figée. `event_log` reste réservé au diagnostic.
    pub fn events(&self) -> EventsView {
        match try_lock(&self.shared.world) {
            // Avance lue sous le verrou du monde : aucune de ses tranches ne peut échapper au test.
            Some(world) if lock(&self.shared.advance).is_none() => world.events_view(),
            _ => lock(&self.shared.events).clone(),
        }
    }

    pub fn regions(&self) -> Vec<Region> {
        if let Some(view) = self.view() {
            return view.regions().to_vec();
        }
        match try_lock(&self.shared.world) {
            Some(world) => world.regions().to_vec(),
            None => lock(&self.shared.cache).regions.clone(),
        }
    }

    /// Instant de présentation voulu maintenant, lu dans l'horloge de l'hôte (EF-05 à EF-08), borné à la plage ; le
    /// booléen est vrai si l'instant a été borné.
    pub fn present_tdb_s(&self) -> (f64, bool) {
        let wall_s = self.shared.started.elapsed().as_secs_f64();
        lock(&self.shared.clock).bounded_target_tdb_s(wall_s)
    }

    /// Horloge de l'hôte (facteur de temps et pause en vigueur).
    pub fn clock(&self) -> SimClock {
        *lock(&self.shared.clock)
    }

    /// État de l'objet pour le panneau (EF-10) à la date présentée `t_present_tdb_s`, lu dans les mêmes polynômes que
    /// l'image. Le booléen est vrai si c'est bien cet instant ; faux si l'instant n'est plus disponible (repli sur
    /// l'instant courant du monde). `None` si l'objet est inconnu (ou, sans vue de publication, si le monde est occupé).
    pub fn state_of(&self, id: ObjectId, t_present_tdb_s: f64) -> Option<(SelectedState, bool)> {
        if let Some(view) = self.view() {
            return match view.state_at(id, t_present_tdb_s) {
                Some(state) => Some((state, true)),
                None => view.state_of(id).map(|state| (state, false)),
            };
        }
        let world = try_lock(&self.shared.world)?;
        match world.state_at(id, t_present_tdb_s) {
            Some(state) => Some((state, true)),
            None => world.state_of(id).map(|state| (state, false)),
        }
    }

    /// `run.json`, CA-30.
    pub fn snapshot_stats(&self) -> SnapshotStats {
        if let Some(view) = self.view() {
            return view.snapshot_stats();
        }
        match try_lock(&self.shared.world) {
            Some(world) => world.snapshot_stats(),
            None => lock(&self.shared.cache).stats,
        }
    }

    /// Mémoire des vues de publication retenues (ADR-0028 I5) : diagnostic et bancs.
    pub fn view_diagnostics(&self) -> ViewDiagnostics {
        ViewDiagnostics {
            retired_now: self.shared.retired_now.load(Ordering::Relaxed),
            retired_peak: self.shared.retired_peak.load(Ordering::Relaxed),
            view_bytes: self.shared.view_bytes.load(Ordering::Relaxed),
            view_shared_bytes: self.shared.view_shared_bytes.load(Ordering::Relaxed),
            unreadable_publications: self.shared.unreadable_publications.load(Ordering::Relaxed),
        }
    }

    /// Instant de l'ancre : le plus ancien instant où `Rewind` peut aller (T0 ou dernier saut accepté).
    pub fn earliest_tdb_s(&self) -> f64 {
        f64::from_bits(self.shared.earliest_bits.load(Ordering::Acquire))
    }

    /// Instant courant du monde (diagnostic, tests) ; attend le verrou.
    pub fn time_tdb_s(&self) -> f64 {
        lock(&self.shared.world).time_tdb_s()
    }

    /// Hachage D7 de l'état du monde (diagnostic, tests) ; attend le verrou.
    pub fn state_hash(&self) -> [u8; 32] {
        lock(&self.shared.world).state_hash()
    }

    /// Copie du journal d'événements du monde (diagnostic, tests) ; attend le verrou.
    pub fn event_log(&self) -> EventLog {
        lock(&self.shared.world).event_log().clone()
    }

    pub fn stop(mut self) -> Result<(), WorldError> {
        self.shutdown()
    }

    /// Arrête le fil de simulation sans consommer la poignée : un rejeu en cours rend la main entre deux tranches et le
    /// monde revient à l'état d'avant (ADR-0021 preuve 9). Le monde reste lisible ensuite (`state_hash`, `event_log`).
    /// Sans effet si le fil est déjà arrêté.
    pub fn shutdown(&mut self) -> Result<(), WorldError> {
        self.shared.stop.store(true, Ordering::Release);
        self.shared.sampler.stop();
        let _ = self.commands.send(HostCommand::Shutdown);
        let sampler = match self.sampler_join.take() {
            Some(join) => join.join().map_err(|_| WorldError::Channel),
            None => Ok(()),
        };
        let host = match self.join.take() {
            Some(join) => join.join().map_err(|_| WorldError::Channel),
            None => Ok(()),
        };
        host.and(sampler)
    }
}

impl Drop for HostHandle {
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}

enum Flow {
    Continue,
    Stop,
}

/// État du fil de simulation.
struct Worker {
    commands: Receiver<HostCommand>,
    /// Commandes reçues pendant un import, traitées après lui.
    deferred: VecDeque<HostCommand>,
    advance: Option<advance::Advance>,
    shared: Arc<Shared>,
    root: DataRoot,
    ds: Arc<DataSet>,
    clock: SimClock,
    /// Une avance a échoué : la production s'arrête jusqu'à un saut ou un retour accepté.
    halted: bool,
    pacer: pacing::Pacer,
    /// Vues de publication remplacées, gardées jusqu'à ce que plus aucun fil de rendu ne les tienne (`strong_count == 1`) :
    /// la libération (10⁴ désallocations possibles) se fait donc ICI, jamais sur le fil de rendu.
    retired: Vec<Arc<PublishView>>,
    last_refresh: Instant,
    /// Tampon d'échantillonnage de `refresh` (D93) : échangé avec l'image du cache, jamais lu par la présentation.
    scratch: FrameState,
}

fn notice_key(e: &WorldError) -> (MessageKey, Vec<(String, String)>) {
    (MessageKey(Cow::Borrowed(e.message_key())), e.message_args())
}

impl Worker {
    fn wall_s(&self) -> f64 {
        self.shared.started.elapsed().as_secs_f64()
    }

    /// Remplace l'horloge et la publie pour la présentation.
    fn set_clock(&mut self, clock: SimClock) {
        self.clock = clock;
        *lock(&self.shared.clock) = clock;
    }

    /// Publie la vue du journal pour `HostHandle::events`.
    fn publish_events(&self, world: &World) {
        *lock(&self.shared.events) = world.events_view();
        *lock(&self.shared.history_until) = world.history_until();
    }

    /// Publie la vue de publication du monde (D94), prise sous son verrou entre deux opérations complètes. Rend faux si
    /// le monde n'a pas de vue (le chemin de l'image de secours reste alors le seul).
    fn publish_view(&mut self, world: &World) -> bool {
        let view = world.publication_view();
        let published = view.is_some();
        if let Some(v) = &view {
            self.shared.view_bytes.store(v.bytes(), Ordering::Relaxed);
            self.shared
                .view_shared_bytes
                .store(v.shared_bytes(), Ordering::Relaxed);
            let (present_tdb_s, _) = self.clock.bounded_target_tdb_s(self.wall_s());
            if v.earliest_readable_tdb_s()
                .is_some_and(|earliest| present_tdb_s < earliest)
            {
                self.shared
                    .unreadable_publications
                    .fetch_add(1, Ordering::Relaxed);
            }
        }
        let old = std::mem::replace(&mut *lock(&self.shared.view), view);
        self.retired.extend(old);
        self.free_retired();
        let held = self.retired.len();
        self.shared.retired_now.store(held, Ordering::Relaxed);
        self.shared.retired_peak.fetch_max(held, Ordering::Relaxed);
        published
    }

    /// Libère les vues que plus personne ne tient. Une vue retirée n'est plus atteignable que par un clone déjà pris :
    /// son compte ne peut que baisser, donc `== 1` (le nôtre) veut dire que nous sommes seuls.
    fn free_retired(&mut self) {
        self.retired.retain(|v| Arc::strong_count(v) > 1);
    }

    fn push(&self, notice: HostNotice) {
        push_shared(&self.shared, notice);
    }

    fn reject(&self, e: &WorldError) {
        let (key, args) = notice_key(e);
        self.push(HostNotice::Rejected { key, args });
    }

    fn run(mut self) {
        // D6 : l'environnement flottant de CE fil doit être celui du contrat (FTZ / DAZ à 0).
        if let Err(e) = pandora_sim::fp_env::check() {
            let (key, args) = notice_key(&WorldError::Sim(e));
            self.push(HostNotice::Fatal { key, args });
            return;
        }
        // Plafond posé sur le monde construit : avant toute tranche, le temps présenté ne le dépasse pas.
        self.settle(pacing::Change::Other);
        loop {
            loop {
                let next = match self.deferred.pop_front() {
                    Some(command) => Ok(command),
                    None => self.commands.try_recv(),
                };
                match next {
                    Ok(command) => {
                        if matches!(self.handle(command), Flow::Stop) {
                            return;
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return,
                }
            }
            if self.shared.stop.load(Ordering::Acquire) {
                return;
            }
            self.free_retired();
            if self.advance.is_some() {
                self.advance_step();
                continue;
            }
            if self.produce() {
                if self.shared.presenter_waiting.load(Ordering::Acquire) {
                    std::thread::sleep(YIELD_TO_PRESENTER);
                }
                continue;
            }
            match self.waiting() {
                pacing::Wait::Nap(nap) => std::thread::sleep(nap),
                pacing::Wait::Command(timeout) => match self.commands.recv_timeout(timeout) {
                    Ok(command) => {
                        if matches!(self.handle(command), Flow::Stop) {
                            return;
                        }
                        continue;
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                },
            }
        }
    }

    /// Entre deux tranches d'un import : vrai s'il faut l'abandonner (`StopAdvance`, fermeture). Les autres commandes
    /// restent en file.
    fn stop_requested(&mut self) -> bool {
        let mut stop = false;
        while let Ok(command) = self.commands.try_recv() {
            stop |= matches!(command, HostCommand::StopAdvance | HostCommand::Shutdown);
            if command != HostCommand::StopAdvance {
                self.deferred.push_back(command);
            }
        }
        stop || self.shared.stop.load(Ordering::Acquire)
    }

    fn waiting(&mut self) -> pacing::Wait {
        let shared = Arc::clone(&self.shared);
        let mut world = lock(&shared.world);
        self.paced(&mut world, |pacer, live| pacer.wait(live))
    }

    /// Une tranche de production (`pacing::step`) sous le verrou du monde. Rend vrai si une tranche a été calculée.
    fn produce(&mut self) -> bool {
        if self.halted {
            return false;
        }
        let shared = Arc::clone(&self.shared);
        let mut world = lock(&shared.world);
        let (produced, viewed) =
            self.paced(&mut world, |pacer, live| (pacer.step(live), live.viewed));
        // Sans vue de publication, l'image de secours est rafraîchie à cadence bornée.
        if produced && !viewed && self.last_refresh.elapsed() >= CACHE_REFRESH {
            self.refresh(&world);
        }
        produced
    }

    /// Signale les événements appliqués, leur rapport et ceux devenus inapplicables.
    fn announce(&self, report: &AdvanceReport) {
        report_notices(report).for_each(|n| self.push(n));
    }

    /// Publie l'état du monde pour la présentation : la vue de publication s'il y en a une (D94 ; rien d'autre n'est
    /// alors échantillonné), sinon l'image de secours à l'instant demandé par la présentation.
    fn refresh(&mut self, world: &World) {
        if self.publish_view(world) {
            return;
        }
        self.last_refresh = Instant::now();
        let t_present = f64::from_bits(self.shared.present_bits.load(Ordering::Acquire));
        // D93 : l'échantillonnage (plusieurs ms avec le jeu complet) se fait HORS du verrou du cache, que la
        // présentation prend quand elle se replie : le cache change par un échange O(1), à contenu identique.
        sample(&self.shared, world, t_present, &mut self.scratch);
        let mut cache = lock(&self.shared.cache);
        std::mem::swap(&mut cache.frame, &mut self.scratch);
        cache.objects = world.objects().clone();
        cache.regions = world.regions().to_vec();
        cache.stats = world.snapshot_stats();
    }

    fn handle(&mut self, command: HostCommand) -> Flow {
        let wall_s = self.wall_s();
        if self.advance.is_some()
            && !matches!(command, HostCommand::StopAdvance | HostCommand::Shutdown)
        {
            self.reject(&WorldError::AdvanceInProgress);
            return Flow::Continue;
        }
        // Les commandes qui touchent le monde sans passer par `refresh` (ajout au journal, annulation) publient la vue
        // à leur fin ; saut, retour arrière, import et chargement l'ont déjà fait par `refresh`.
        let republish = matches!(
            command,
            HostCommand::Submit { .. } | HostCommand::SubmitNow { .. } | HostCommand::Cancel(_)
        );
        let change = match command {
            HostCommand::SetWarp(_) => pacing::Change::Warp,
            HostCommand::Jump(_)
            | HostCommand::JumpConfirmed(_)
            | HostCommand::Rewind(_)
            | HostCommand::Import(_)
            | HostCommand::LoadGame(_) => pacing::Change::Timeline,
            _ => pacing::Change::Other,
        };
        match command {
            HostCommand::Shutdown => return Flow::Stop,
            HostCommand::StopAdvance => {
                self.stop_advance();
                return Flow::Continue;
            }
            HostCommand::AdvanceTo {
                t_tdb_s,
                follow_moons,
            } => self.start_advance(t_tdb_s, follow_moons),
            HostCommand::SetWarp(w) => match self.clock.set_warp(wall_s, w) {
                Ok(clock) => self.set_clock(clock),
                Err(e) => self.reject(&WorldError::Time(e)),
            },
            HostCommand::Pause(paused) => self.set_clock(self.clock.paused(wall_s, paused)),
            HostCommand::Jump(t_tdb_s) => self.jump(t_tdb_s, false),
            HostCommand::JumpConfirmed(t_tdb_s) => self.jump(t_tdb_s, true),
            HostCommand::Rewind(t_tdb_s) => self.rewind(t_tdb_s),
            HostCommand::Submit {
                kind,
                epoch_tdb_s,
                payload,
            } => self.submit(kind, epoch_tdb_s, payload),
            HostCommand::SubmitNow { kind, payload } => self.submit_now(kind, payload),
            HostCommand::Cancel(id) => self.cancel(id),
            HostCommand::Export(path) => self.export(&path, None),
            HostCommand::ExportWithView { path, view } => self.export(&path, Some(view)),
            HostCommand::Import(path) => self.import(&path),
            HostCommand::SaveGame { path, view } => self.save_game(&path, view),
            HostCommand::LoadGame(path) => self.load_game(&path),
            HostCommand::SystemReport => self.system_report(),
        }
        // Journal et statuts après toute commande (ajout, annulation, retour arrière, saut, import, refus compris) : la
        // vue ne retarde jamais sur le monde, qui est libre ici.
        let shared = Arc::clone(&self.shared);
        let mut world = lock(&shared.world);
        self.publish_events(&world);
        if republish {
            // Comme `pacing::step` : l'horloge est relevée avant que la vue ne soit publiée.
            self.paced(&mut world, |pacer, live| pacer.catch_up_to_readable(live));
            self.publish_view(&world);
        }
        drop(world);
        self.settle(change);
        Flow::Continue
    }

    /// Vitesse tenue et plafond sur le monde publié (un saut, un facteur ou une pause les a remis à neuf).
    fn settle(&mut self, change: pacing::Change) {
        let shared = Arc::clone(&self.shared);
        let mut world = lock(&shared.world);
        self.paced(&mut world, |pacer, live| pacer.settle(live, change));
    }

    /// Appelle la cadence (`pacing`) sur ce fil et le monde verrouillé.
    fn paced<T>(
        &mut self,
        world: &mut World,
        run: impl FnOnce(&mut pacing::Pacer, &mut Live<'_>) -> T,
    ) -> T {
        let mut pacer = std::mem::take(&mut self.pacer);
        let out = run(
            &mut pacer,
            &mut Live {
                worker: self,
                world,
                report: None,
                viewed: false,
            },
        );
        self.pacer = pacer;
        out
    }

    /// EF-07. L'horloge repart de `t` à l'heure murale de la FIN du traitement : la durée du saut n'est pas rattrapée.
    /// Si le monde recrée ses masses-tests (dérivation des états de départ, longue avec le jeu complet), la
    /// progression est annoncée comme pour un retour arrière : 0,0 après la validation de la plage, les fractions
    /// intermédiaires, puis 1,0 toujours (saut réussi ou non).
    ///
    /// D57 : sans `confirmed`, un saut qui perdrait des événements ou des objets ajoutés est rejeté AVANT toute annonce
    /// (notice `world-jump-drops-runtime-objects` nommant la perte), le monde inchangé. Confirmé, il repart des données
    /// et une notice `world-jump-changes-dropped` dit ce qui a été perdu.
    fn jump(&mut self, t_tdb_s: f64, confirmed: bool) {
        let shared = Arc::clone(&self.shared);
        let mut world = lock(&shared.world);
        let t_tdb_s = match check_start_range_tdb_s(t_tdb_s) {
            Ok(t) => t,
            Err(e) => {
                self.reject(&e);
                return;
            }
        };
        let loss = world.jump_loss();
        if !confirmed && !loss.is_empty() {
            self.reject(&WorldError::JumpDropsChanges {
                loss,
                target_tdb_s: t_tdb_s,
            });
            return;
        }
        let announce = world.rebuilds_test_masses();
        if announce {
            self.push(HostNotice::Progress {
                replay_fraction: 0.0,
            });
        }
        let result = world
            .jump_to_confirmed_with_progress(&self.root, &self.ds, t_tdb_s, &mut |fraction| {
                // 0 et 1 sont annoncés par l'hôte, autour de la reconstruction entière.
                if announce && fraction > 0.0 && fraction < 1.0 {
                    self.push(HostNotice::Progress {
                        replay_fraction: fraction,
                    });
                }
            })
            .map(|dropped| (t_tdb_s, dropped));
        match result {
            Ok((t, dropped)) => {
                // Vue d'abord, horloge ensuite, notice en dernier : chacune ne doit décrire que ce qui est déjà publié.
                self.refresh(&world);
                let wall_s = self.wall_s();
                self.set_clock(self.clock.jumped_to(wall_s, t));
                self.halted = false;
                shared
                    .earliest_bits
                    .store(world.anchor_tdb_s().to_bits(), Ordering::Release);
                if !dropped.is_empty() {
                    // Clé propre à la notice (A-25) : le refus garde `world-jump-drops-runtime-objects`.
                    let args = WorldError::JumpDropsChanges {
                        loss: dropped,
                        target_tdb_s: t,
                    }
                    .message_args();
                    self.push(HostNotice::Notice {
                        key: MessageKey::from_static(NOTICE_JUMP_CHANGES_DROPPED),
                        args,
                    });
                }
            }
            Err(e) => {
                // Le monde a pu changer avant l'échec : la vue publiée doit le suivre.
                self.reject(&e);
                self.refresh(&world);
            }
        }
        if announce {
            self.push(HostNotice::Progress {
                replay_fraction: 1.0,
            });
        }
    }

    /// EF-08. Validé avant toute annonce : un refus n'émet pas de progression. Une ré-intégration annoncée est
    /// toujours close (`replay_fraction` 1,0), réussie ou non. L'horloge repart de `t` à l'heure murale de la fin.
    fn rewind(&mut self, t_tdb_s: f64) {
        let shared = Arc::clone(&self.shared);
        let mut world = lock(&shared.world);
        if let Err(e) = world.check_rewind(t_tdb_s) {
            self.reject(&e);
            return;
        }
        self.push(HostNotice::Progress {
            replay_fraction: 0.0,
        });
        let begun = Instant::now();
        let result = world.rewind_to(t_tdb_s);
        let replay_s = begun.elapsed().as_secs_f64();
        match result {
            Ok(()) => {
                world.record_replay_wall_s(replay_s);
                self.refresh(&world);
                let wall_s = self.wall_s();
                self.set_clock(self.clock.jumped_to(wall_s, t_tdb_s));
                self.halted = false;
                if let Some(until) = world.take_erased_advance() {
                    self.push(HostNotice::Notice {
                        key: MessageKey::from_static(advance::NOTICE_ADVANCE_ERASED),
                        args: vec![("t_tdb_s".to_owned(), format!("{until:e}"))],
                    });
                }
            }
            Err(e) => {
                // Le retour arrière raté ramène le monde en S, pas en W : la vue publiée doit le suivre.
                self.reject(&e);
                self.refresh(&world);
            }
        }
        self.push(HostNotice::Progress {
            replay_fraction: 1.0,
        });
    }
}

/// Le fil de simulation vu par `pacing::step` : le monde (verrou tenu), l'horloge et la publication.
struct Live<'a> {
    worker: &'a mut Worker,
    world: &'a mut World,
    report: Option<AdvanceReport>,
    viewed: bool,
}

impl pacing::PacedWorld for Live<'_> {
    fn wall_s(&self) -> f64 {
        self.worker.wall_s()
    }
    fn clock(&self) -> SimClock {
        self.worker.clock
    }
    fn set_clock(&mut self, clock: SimClock) {
        self.worker.set_clock(clock);
    }
    fn time_tdb_s(&self) -> f64 {
        self.world.time_tdb_s()
    }
    fn event_due(&self) -> bool {
        self.world.has_due_event()
    }
    fn earliest_readable_tdb_s(&self) -> Option<f64> {
        self.world.earliest_readable_tdb_s()
    }
    fn advance(&mut self, t_tdb_s: f64) -> bool {
        let begun = Instant::now();
        match self.world.advance_to(t_tdb_s) {
            Ok(report) => {
                self.world.account_compute(begun.elapsed().as_secs_f64());
                self.report = Some(report);
                true
            }
            Err(e) => {
                self.worker.halted = true;
                let (key, args) = notice_key(&e);
                self.worker.push(HostNotice::Fatal { key, args });
                false
            }
        }
    }
    fn sweep_window_s(&self) -> Option<f64> {
        self.world
            .engines
            .iter()
            .filter_map(|engine| engine.propagator.sweep_window_s())
            .reduce(f64::min)
    }
    fn publish(&mut self) {
        self.worker.publish_events(self.world);
        self.viewed = self.worker.publish_view(self.world);
    }
    fn announce(&mut self) {
        if let Some(report) = self.report.take() {
            self.worker.announce(&report);
        }
    }
    fn halted(&self) -> bool {
        self.worker.halted
    }
}

/// CA-138 : l'instant voulu ET le monde sont à la borne de la plage ; un monde en retard (voulu 12077, monde 12060) n'y est pas.
fn reached_range_end(wanted_tdb_s: f64, world_tdb_s: f64) -> bool {
    wanted_tdb_s >= SIM_MAX_TDB_S && world_tdb_s >= SIM_MAX_TDB_S
}

#[cfg(test)]
mod tests {
    use pandora_sim::runner::LEAD_S;

    use super::*;

    #[test]
    fn ca138_a_late_world_has_not_reached_the_end_of_the_range() {
        assert!(reached_range_end(SIM_MAX_TDB_S, SIM_MAX_TDB_S));
        assert!(!reached_range_end(SIM_MAX_TDB_S, SIM_MAX_TDB_S - 5.0e8));
        assert!(!reached_range_end(SIM_MAX_TDB_S - 1.0, SIM_MAX_TDB_S));
    }

    #[test]
    fn the_slice_is_the_test_mass_block_and_the_lead_is_the_runner_lead() {
        assert_eq!(SLICE_MAX_S, 32.0 * 86_400.0);
        assert_eq!(LEAD_S, 0.25);
    }

    #[test]
    fn rejections_carry_the_error_key_and_arguments() {
        let (key, args) = notice_key(&WorldError::OutOfRange(1.5));
        assert_eq!(key.0, "world-out-of-range");
        assert_eq!(args[0].0, "t_tdb_s");
    }
}
