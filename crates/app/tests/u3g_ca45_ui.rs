//! U3g, protocole § 6.2 du plan U3 : CA-45 depuis l'interface. Même scène et mêmes classes que
//! `world/tests/p6f_ca45_latency.rs` (14 corps, jeu COMPLET de 10^4 masses-tests, 6 fils, 1 an/s, 3 s de chauffe,
//! présentation à 60 Hz, 20 essais masse-test et 20 essais massif), mais la commande vient de la FONCTION PURE du
//! formulaire d'`ui` (`spawn::commands`, `remove::commands`, « maintenant » selon D76 : pause, envoi, reprise), routée
//! par `dispatch` comme le produit.
//!
//! Chemin mesuré à chaque image : notices de l'hôte, `EventsCache::refreshed`, `present_tdb_s`, `latest_into`. La
//! commande est émise à l'image `k` (construction de la vue et du formulaire) et envoyée à l'hôte à l'image `k + 1`.
//!
//! Latence : de l'image où l'interface émet la commande jusqu'à la première image EXACTE dont l'instant est au moins
//! `t_e` (lu au journal après la fenêtre) et dont le nombre de corps (objets et masses-tests) a changé comme attendu
//! (corps créé : base + 1 ; corps retiré : base - 1). Critère CA-45 : médiane <= 0,5 s par classe.
//!
//! Date de départ : 1976-01-01 (`PANDORA_CA45_T0_YEAR` la remplace), comme `p6f` : 40 essais de ~2 s à 1 an/s
//! consomment ~80 ans simulés, la plage du monde s'arrête en 2076.
//!
//! Sorties : `measurements/u3/ca45-ui.csv` et `ca45-ui.md` (dossier surchargeable par `PANDORA_CA45_OUT_DIR`). Machine et
//! état de charge : `PANDORA_MACHINE` et `PANDORA_NOTE` ; sans eux le résumé est marqué « mesure non officielle ».
//!
//! `cargo nextest run -p pandora-app --release --locked --run-ignored ignored-only -E 'test(u3g_ca45)' --no-capture`
#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ce test chronomètre

mod support;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pandora_app::dispatch::{DispatchState, TimeContext, dispatch};
use pandora_app::product_events::EventsCache;
use pandora_data::calendar;
use pandora_data::testmasses::{TestMassSet, load_index_of};
use pandora_events::EventOrigin;
use pandora_i18n::{Catalog, Lang};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{EventId, ObjectId};
use pandora_sim::constants::{AU_M, DAY_S, GM_SUN_M3_PER_S2, JULIAN_YEAR_S};
use pandora_ui::panels::event_form::remove::{self, RemoveState};
use pandora_ui::panels::event_form::spawn::{self, SpawnState};
use pandora_ui::panels::event_form::when::PauseInfo;
use pandora_ui::{UiCommand, UiView};
use pandora_world::host::{HostHandle, HostNotice, spawn as spawn_host};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{FrameState, SolarBuild, World, WorldConfig};
use support::{Fixture, Scene};

const THREADS: usize = 6;
const TRIALS_PER_CLASS: usize = 20;
const WARP_S_PER_S: f64 = JULIAN_YEAR_S;
const WARMUP: Duration = Duration::from_secs(3);
const GAP: Duration = Duration::from_millis(1500);
const TICK: Duration = Duration::from_micros(16_667);
const T0_YEAR_DEFAULT: i32 = 1976;
const TRIAL_TIMEOUT: Duration = Duration::from_secs(10);
const AFTER_NOTICE_MAX: Duration = Duration::from_millis(300);
/// Le monde a au plus 32 j d'avance sur la date présentée ; la fenêtre se ferme au-delà de cette borne (cf. p6f).
const WINDOW_SIM_S: f64 = 64.0 * DAY_S;
const CRITERION_S: f64 = 0.5;
const METEOR_MASS_KG: f64 = 1.0e7;
const METEOR_RADIUS_M: f64 = 9.27;
const ASTEROID_MASS_KG: f64 = 1.0e17;
const ASTEROID_RADIUS_M: f64 = 30_000.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Class {
    TestMass,
    Massive,
}

impl Class {
    fn label(self) -> &'static str {
        match self {
            Self::TestMass => "MasseTest",
            Self::Massive => "Massif",
        }
    }
}

/// Une image présentée.
struct Sample {
    wall: Instant,
    t_present_tdb_s: f64,
    exact: bool,
    frame_tdb_s: f64,
    bodies: usize,
}

struct Presenter<'a> {
    fx: &'a Fixture,
    host: &'a HostHandle,
    cache: EventsCache,
    frame: FrameState,
    bounded: usize,
    next_tick: Instant,
    catalog: Catalog,
}

fn body_count(frame: &FrameState) -> usize {
    frame.objects.len() + frame.test_mass_positions.len()
}

fn refuse_failure(n: &HostNotice) {
    if let HostNotice::Rejected { .. }
    | HostNotice::Fatal { .. }
    | HostNotice::EventSkipped { .. } = n
    {
        panic!("notice d'échec : {n:?}");
    }
}

impl<'a> Presenter<'a> {
    fn new(fx: &'a Fixture, host: &'a HostHandle) -> Self {
        Self {
            fx,
            host,
            cache: EventsCache::ready(&fx.data),
            frame: FrameState {
                t_tdb_s: 0.0,
                objects: Vec::new(),
                test_mass_positions: Vec::new(),
                fidelity_by_region: Vec::new(),
            },
            bounded: 0,
            next_tick: Instant::now(),
            catalog: Catalog::new(Lang::En).expect("catalogue"),
        }
    }

    /// Une image du produit : attente active du tick (60 Hz), notices, vue des événements, présentation.
    fn tick(&mut self) -> (Instant, Vec<HostNotice>, Sample) {
        self.next_tick += TICK;
        while Instant::now() < self.next_tick {
            std::thread::yield_now();
        }
        let started = Instant::now();
        let notices = self.host.notices();
        self.cache = std::mem::take(&mut self.cache).refreshed(self.host, &self.fx.data, &notices);
        let (t_present_tdb_s, bounded) = self.host.present_tdb_s();
        self.bounded += usize::from(bounded);
        let exact = self.host.latest_into(t_present_tdb_s, &mut self.frame);
        let sample = Sample {
            wall: Instant::now(),
            t_present_tdb_s,
            exact,
            frame_tdb_s: self.frame.t_tdb_s,
            bodies: body_count(&self.frame),
        };
        (started, notices, sample)
    }

    fn run_for(&mut self, duration: Duration) {
        let end = Instant::now() + duration;
        while Instant::now() < end {
            for n in self.tick().1 {
                refuse_failure(&n);
            }
        }
        self.next_tick = Instant::now();
    }

    /// Route une commande d'interface comme `ProductSource::apply_commands`.
    fn route(&self, command: UiCommand) {
        let time = TimeContext {
            present_tdb_s: self.host.present_tdb_s().0,
            earliest_tdb_s: self.host.earliest_tdb_s(),
        };
        let done = dispatch(&DispatchState::default(), command, Path::new("user"), &time);
        assert!(done.notices.is_empty(), "refus local : {:?}", done.notices);
        for order in done.host {
            self.host.send(order).expect("ordre à l'hôte");
        }
    }

    /// Commandes de la fonction pure du formulaire, vue construite comme le produit (objets de l'hôte, limites de
    /// `EventsCache`).
    fn form_commands(
        &self,
        class: Class,
        trial: usize,
        remove_object: Option<ObjectId>,
    ) -> Vec<UiCommand> {
        let (t, _) = self.host.present_tdb_s();
        let mut scene = Scene::new(self.fx, self.host.objects(), self.host.regions(), t);
        scene.paused = false;
        let view: UiView<'_> = scene.view(None);
        let pause = PauseInfo {
            running: !self.host.clock().is_paused(),
            paused_by_form: false,
        };
        if let Some(object) = remove_object {
            return remove::commands(&RemoveState::new(object), &view, pause)
                .expect("le formulaire de suppression accepte");
        }
        let (kind, mass, radius) = match class {
            Class::TestMass => (
                pandora_ui::SpawnKindView::Meteor,
                METEOR_MASS_KG,
                METEOR_RADIUS_M,
            ),
            Class::Massive => (
                pandora_ui::SpawnKindView::Asteroid,
                ASTEROID_MASS_KG,
                ASTEROID_RADIUS_M,
            ),
        };
        let mut state = SpawnState::new(&view, None);
        state.set_kind(&view, &self.catalog, kind);
        state.mass = format!("{mass}");
        // Saisie dans les unités affichées : km pour un astéroïde, au et km/s pour l'état.
        let radius_unit = if kind == pandora_ui::SpawnKindView::Meteor {
            1.0
        } else {
            1_000.0
        };
        state.radius = format!("{}", radius / radius_unit);
        state.region = view.regions.first().map(|r| r.id);
        let (position, velocity) = orbit_state(0.3 + 0.7 * trial as f64);
        state.position = position.map(|v| format!("{}", v / AU_M));
        state.velocity = velocity.map(|v| format!("{}", v / 1_000.0));
        spawn::commands(&state, &view, pause).expect("le formulaire de création accepte")
    }
}

/// Position et vitesse circulaires à 3 au, au point de phase `phase_rad`.
fn orbit_state(phase_rad: f64) -> ([f64; 3], [f64; 3]) {
    let r = 3.0 * AU_M;
    let v = (GM_SUN_M3_PER_S2 / r).sqrt();
    let (s, c) = (
        pandora_sim::det_math::sin(phase_rad),
        pandora_sim::det_math::cos(phase_rad),
    );
    ([r * c, r * s, 0.4 * AU_M], [-v * s, v * c, 0.0])
}

struct Trial {
    index: usize,
    class: Class,
    operation: &'static str,
    t_e_tdb_s: f64,
    latency_exact_s: Option<f64>,
    latency_any_s: Option<f64>,
    apply_notice_s: f64,
}

/// Émet à l'image courante, envoie à l'image suivante, présente jusqu'à fermeture de la fenêtre.
fn measure(
    p: &mut Presenter<'_>,
    class: Class,
    trial: usize,
    remove_object: Option<ObjectId>,
) -> Trial {
    let _ = p.host.notices();
    // Image d'émission : la vue et le formulaire produisent la commande.
    let (t_emit, notices, emit_sample) = p.tick();
    for n in &notices {
        refuse_failure(n);
    }
    let base = emit_sample.bodies;
    let present_before = emit_sample.t_present_tdb_s;
    let commands = p.form_commands(class, trial, remove_object);
    let expected = if remove_object.is_some() {
        base - 1
    } else {
        base + 1
    };
    let mut samples = vec![emit_sample];
    let mut applied: Vec<(Instant, EventId)> = Vec::new();
    let mut sent = false;
    loop {
        let (_, notices, sample) = p.tick();
        // L'envoi à l'hôte se fait à l'image suivante (protocole § 6.2).
        if !sent {
            for command in commands.clone() {
                p.route(command);
            }
            sent = true;
        }
        let polled = sample.wall;
        for n in notices {
            refuse_failure(&n);
            if let HostNotice::EventApplied(id) = n {
                applied.push((polled, id));
            }
        }
        let closed = applied.first().is_some_and(|(at, _)| {
            (sample.exact && sample.t_present_tdb_s >= present_before + WINDOW_SIM_S)
                || sample.wall.duration_since(*at) >= AFTER_NOTICE_MAX
        });
        samples.push(sample);
        if closed || t_emit.elapsed() >= TRIAL_TIMEOUT {
            break;
        }
    }
    p.next_tick = Instant::now();
    let (id, t_e) = newest_user_event(p.host);
    let notice_at = applied.iter().find(|(_, a)| *a == id).map(|(at, _)| *at);
    let after = |pred: &dyn Fn(&Sample) -> bool| {
        let notice_at = notice_at?;
        samples
            .iter()
            .find(|s| s.wall >= notice_at && s.bodies == expected && pred(s))
            .map(|s| s.wall.duration_since(t_emit).as_secs_f64())
    };
    Trial {
        index: 0,
        class,
        operation: "",
        t_e_tdb_s: t_e,
        latency_exact_s: after(&|s| s.exact && s.t_present_tdb_s >= t_e),
        latency_any_s: after(&|s| s.frame_tdb_s >= t_e),
        apply_notice_s: notice_at.map_or(f64::NAN, |at| at.duration_since(t_emit).as_secs_f64()),
    }
}

fn newest_user_event(host: &HostHandle) -> (EventId, f64) {
    host.event_log()
        .iter()
        .filter(|e| e.origin == EventOrigin::User)
        .max_by_key(|e| e.id)
        .map(|e| (e.id, e.epoch_tdb_s))
        .expect("événement de l'utilisateur au journal")
}

fn last_spawned_object(host: &HostHandle) -> u64 {
    host.event_log()
        .iter()
        .filter(|e| e.kind.0 == "spawn-body")
        .max_by_key(|e| e.id)
        .and_then(|e| e.payload["object"].as_u64())
        .expect("spawn-body au journal")
}

fn build_world(fx: &Fixture, t0_tdb_s: f64) -> World {
    let index = load_index_of(&fx.root, &fx.data.sources, TestMassSet::Full)
        .expect("jeu complet data/testmasses/full/ requis : jamais de repli sur l'échantillon");
    assert_eq!(index.entries.len(), 10_000);
    let build = SolarBuild {
        root: &fx.root,
        ds: &fx.data,
        test_masses: Some(Arc::new(index)),
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads: THREADS,
        },
    };
    World::new_solar(Arc::clone(&fx.registries), &build, t0_tdb_s, &mut |_| {}).expect("monde")
}

fn run_trials(fx: &Fixture, host: &HostHandle) -> Vec<Trial> {
    let mut p = Presenter::new(fx, host);
    p.route(UiCommand::SetWarp(WARP_S_PER_S));
    p.run_for(WARMUP);
    let mut trials = Vec::new();
    let mut massive_object: Option<ObjectId> = None;
    for index in 0..2 * TRIALS_PER_CLASS {
        let class = if index % 2 == 0 {
            Class::TestMass
        } else {
            Class::Massive
        };
        let remove_object = match class {
            Class::Massive => massive_object,
            Class::TestMass => None,
        };
        let operation = if remove_object.is_some() {
            "remove-body"
        } else {
            "spawn-body"
        };
        p.run_for(GAP);
        let mut trial = measure(&mut p, class, index, remove_object);
        (trial.index, trial.operation) = (index, operation);
        if class == Class::Massive {
            massive_object = match remove_object {
                None => Some(ObjectId(last_spawned_object(host))),
                Some(_) => None,
            };
        }
        println!(
            "essai {index:2} {:9} {operation:11} exacte {} ; quelconque {} ; notice {:.4} s",
            class.label(),
            show(trial.latency_exact_s),
            show(trial.latency_any_s),
            trial.apply_notice_s,
        );
        trials.push(trial);
    }
    assert_eq!(
        p.bounded, 0,
        "l'horloge a été bornée : date de départ trop tardive"
    );
    trials
}

fn show(v: Option<f64>) -> String {
    v.map_or_else(|| "aucune".to_owned(), |v| format!("{v:.4} s"))
}

fn statistics(trials: &[Trial], class: Class, pick: fn(&Trial) -> Option<f64>) -> (f64, f64, f64) {
    let mut v: Vec<f64> = trials
        .iter()
        .filter(|t| t.class == class)
        .map(|t| pick(t).unwrap_or(f64::INFINITY))
        .collect();
    v.sort_by(f64::total_cmp);
    let median = 0.5 * (v[(v.len() - 1) / 2] + v[v.len() / 2]);
    (median, v[0], v[v.len() - 1])
}

fn exact(t: &Trial) -> Option<f64> {
    t.latency_exact_s
}

fn any(t: &Trial) -> Option<f64> {
    t.latency_any_s
}

fn t0_year() -> i32 {
    std::env::var("PANDORA_CA45_T0_YEAR")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(T0_YEAR_DEFAULT)
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn git(args: &[&str]) -> String {
    Command::new("git")
        .args(args)
        .current_dir(root())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default()
}

fn write_outputs(trials: &[Trial], t0_year: i32) {
    let dir = std::env::var("PANDORA_CA45_OUT_DIR")
        .map_or_else(|_| root().join("measurements/u3"), PathBuf::from);
    std::fs::create_dir_all(&dir).expect("création du dossier de sortie");
    let commit = git(&["rev-parse", "HEAD"]);
    let dirty = git(&["status", "--porcelain"]).lines().count();
    let mut csv = String::from(
        "essai,classe,operation,t_e_tdb_s,latence_exacte_s,latence_quelconque_s,notice_s,fils,commit\n",
    );
    let cell = |v: Option<f64>| v.map_or_else(String::new, |v| v.to_string());
    for t in trials {
        let _ = writeln!(
            csv,
            "{},{},{},{},{},{},{},{THREADS},{commit}",
            t.index,
            t.class.label(),
            t.operation,
            t.t_e_tdb_s,
            cell(t.latency_exact_s),
            cell(t.latency_any_s),
            t.apply_notice_s,
        );
    }
    std::fs::write(dir.join("ca45-ui.csv"), csv).expect("écriture du CSV");
    std::fs::write(
        dir.join("ca45-ui.md"),
        summary(trials, t0_year, &commit, dirty),
    )
    .expect("écriture du résumé");
}

fn summary(trials: &[Trial], t0_year: i32, commit: &str, dirty: usize) -> String {
    let machine = std::env::var("PANDORA_MACHINE").ok();
    let note = std::env::var("PANDORA_NOTE").unwrap_or_else(|_| "non renseigné".to_owned());
    let mut md =
        String::from("# CA-45 depuis l'interface : latence d'un événement immédiat à 1 an/s\n\n");
    match &machine {
        Some(m) => {
            let _ = writeln!(md, "- Machine : {m}.");
        }
        None => {
            md.push_str("- **Mesure non officielle** : `PANDORA_MACHINE` n'est pas renseignée.\n")
        }
    }
    let _ = writeln!(
        md,
        "- État de la machine : {note}.\n- Commit : `{commit}`, {dirty} fichier(s) modifié(s) ou non suivi(s) dans l'arbre.\n\
         - Commande : `PANDORA_CA45_T0_YEAR={t0_year} cargo nextest run -p pandora-app --release --locked --run-ignored ignored-only -E 'test(u3g_ca45)' --no-capture`.\n\
         - Scène : 14 corps massifs et jeu complet de 10 000 masses-tests, {THREADS} fils, départ au 1er janvier {t0_year}, `SetWarp({WARP_S_PER_S})`, 3 s de chauffe, présentation à 60 Hz, 1,5 s entre essais.\n\
         - Commandes : fonctions pures des formulaires d'`ui` (« Créer » météore et astéroïde, « Supprimer »), « maintenant » selon D76 (pause, envoi, reprise), routées par `dispatch` ; émission à l'image k, envoi à l'image k + 1.\n"
    );
    md.push_str("## Résultats (secondes ; un essai sans image compte comme infini)\n\n| Classe | Métrique | Médiane | Minimum | Maximum | Critère (médiane) |\n|---|---|---|---|---|---|\n");
    for class in [Class::TestMass, Class::Massive] {
        for (name, pick, criterion) in [
            (
                "image EXACTE (protocole § 6.2)",
                exact as fn(&Trial) -> Option<f64>,
                true,
            ),
            ("image quelconque", any, false),
        ] {
            let (median, min, max) = statistics(trials, class, pick);
            let verdict = match (criterion, median <= CRITERION_S) {
                (true, true) => format!("<= {CRITERION_S} : TENU"),
                (true, false) => format!("<= {CRITERION_S} : NON TENU"),
                (false, _) => "indicatif".to_owned(),
            };
            let _ = writeln!(
                md,
                "| {} | {name} | {median:.4} | {min:.4} | {max:.4} | {verdict} |",
                class.label()
            );
        }
    }
    md.push_str("\n## Les 40 essais\n\n| Essai | Classe | Opération | Exacte | Quelconque | Notice |\n|---|---|---|---|---|---|\n");
    for t in trials {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} | {} | {:.4} |",
            t.index,
            t.class.label(),
            t.operation,
            show(t.latency_exact_s),
            show(t.latency_any_s),
            t.apply_notice_s,
        );
    }
    md
}

#[test]
#[ignore = "mesure CA-45 : jeu complet hors git, machine au repos, voir l'en-tête du fichier"]
fn u3g_ca45_immediate_event_latency_from_the_ui() {
    let fx = Fixture::load();
    let t0_year = t0_year();
    let world = build_world(&fx, calendar::jan_1_tdb_s(t0_year));
    let host = spawn_host(world, fx.root.clone(), Arc::clone(&fx.data)).expect("hôte");
    let trials = run_trials(&fx, &host);
    host.stop().expect("arrêt");
    write_outputs(&trials, t0_year);
    for class in [Class::TestMass, Class::Massive] {
        let (median, min, max) = statistics(&trials, class, exact);
        println!(
            "CA-45 UI {} (image exacte) : médiane {median:.4} s, min {min:.4} s, max {max:.4} s (critère {CRITERION_S} s)",
            class.label()
        );
        assert!(
            median <= CRITERION_S,
            "CA-45 depuis l'interface, classe {} : médiane {median:.4} s > {CRITERION_S} s",
            class.label()
        );
    }
}
