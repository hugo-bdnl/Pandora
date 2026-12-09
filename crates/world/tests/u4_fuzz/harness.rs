//! Hôte réel, présentateur, chien de garde et vérification de l'état après chaque refus (U4f, plan U4 § 6.2).
//!
//! `Rig` démarre un hôte sur un monde échantillon portant un événement de l'utilisateur (la démo), enregistre puis
//! recharge sa partie de référence, et prend l'état observable de l'hôte comme base. `submit` écrit une entrée dans un
//! fichier, l'envoie (`Import` ou `LoadGame`), attend la notice de fin, puis contrôle :
//! - aucune notice `Fatal`, la clé de refus est une clé de l'interface (`crates/i18n/locales/fr/*.ftl`) ;
//! - le présentateur (un fil qui appelle `latest_into` à 60 Hz) n'a jamais attendu plus de 1 s ;
//! - après un refus, l'état observable égale la base ; après une acceptation, la partie de référence est rechargée et
//!   l'état égale la base.
//!
//! Un chien de garde (fil séparé) écrit l'entrée en cours dans `PANDORA_FUZZ_OUT_DIR` et abandonne le processus au-delà
//! de 10 s (vrai blocage).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pandora_world::FrameState;
use pandora_world::host::{HostCommand, HostHandle, HostNotice, ScenarioConfig, spawn};

use crate::p8b_common::{Env, demo_path, load_script, play};

/// Clés de refus que le catalogue de l'interface n'a pas encore : le lot 1g livre le motif typé (`save-pre-moons`,
/// `scenario-pre-moons`), les textes FR et EN sont du lot 3f (ui-dev). À retirer de cette liste quand 3f les ajoute.
const KEYS_PENDING_LOT_3F: [&str; 2] = ["save-pre-moons", "scenario-pre-moons"];

pub const SLOW_LIMIT: Duration = Duration::from_secs(1);
/// Chien de garde : 15 s. Le refus d'un `eps` massif à 1e-60 (budget de rejeu de 25 M d'unités, ADR-0027) dure 9,7 à 10,2 s sur le
/// poste de test du 2026-12-09 (3 mesures, `b1`, hôte complet ; n2 à 2 corps : 8,0 et 8,4 s contre 5,5 s documentés à poste peu
/// chargé) : la borne de 10 s du produit (EF-31b) se mesure à poste peu chargé, ce garde-fou ne doit pas tuer le processus sur une
/// lenteur du poste. Un vrai blocage ne se termine jamais : 15 s le détecte aussi bien. Le parent de `fd0e542` (`0f0a0ba`) abandonnait
/// à 10 s dans les mêmes conditions (2 essais sur 2).
const HANG_LIMIT: Duration = Duration::from_secs(15);
const BUILD: &str = "fuzz-build";
const PRESENTER_PERIOD: Duration = Duration::from_micros(16_667);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Scenario,
    Game,
}

impl Format {
    pub fn label(self) -> &'static str {
        match self {
            Self::Scenario => "scenario",
            Self::Game => "game",
        }
    }

    fn extension(self) -> &'static str {
        match self {
            Self::Scenario => "pandora.json",
            Self::Game => "pandora-save",
        }
    }
}

/// Dossier de sortie des échecs et des résumés : `PANDORA_FUZZ_OUT_DIR`, sinon un dossier du dossier temporaire.
pub fn out_dir() -> PathBuf {
    std::env::var_os("PANDORA_FUZZ_OUT_DIR").map_or_else(
        || std::env::temp_dir().join("pandora-u4-fuzz"),
        PathBuf::from,
    )
}

/// Identifiants de messages des catalogues français de l'interface (`ui` reçoit `i18n::keys::ALL`, qui est la même
/// liste) ; `world` ne dépend pas de `i18n`.
pub fn interface_keys() -> BTreeSet<String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../i18n/locales/fr");
    let mut keys = BTreeSet::new();
    for entry in std::fs::read_dir(&dir).expect("catalogues français") {
        let path = entry.expect("entrée").path();
        if path.extension().is_none_or(|e| e != "ftl") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("catalogue");
        for line in text.lines() {
            let id = line.split_once(" =").map(|(id, _)| id);
            if let Some(id) = id.filter(|id| {
                id.starts_with(|c: char| c.is_ascii_lowercase())
                    && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            }) {
                keys.insert(id.to_owned());
            }
        }
    }
    keys
}

// ------------------------------------------------------------------------------------------------ État observable

/// Ce qu'un refus ne doit pas changer.
#[derive(Debug, Clone, PartialEq)]
pub struct Observed {
    pub state_hash: [u8; 32],
    pub world_time_bits: u64,
    pub present_bits: u64,
    pub paused: bool,
    pub warp_bits: u64,
    pub journal: String,
    pub imported_view: String,
    pub history_until: String,
}

pub fn observe(host: &HostHandle) -> Observed {
    let clock = host.clock();
    Observed {
        state_hash: host.state_hash(),
        world_time_bits: host.time_tdb_s().to_bits(),
        present_bits: host.present_tdb_s().0.to_bits(),
        paused: clock.is_paused(),
        warp_bits: clock.warp_s_per_s().to_bits(),
        journal: format!("{:?}", host.event_log().iter().collect::<Vec<_>>()),
        imported_view: format!("{:?}", host.imported_view()),
        history_until: format!("{:?}", host.history_until()),
    }
}

// ------------------------------------------------------------------------------------------------ Présentateur

struct Presenter {
    stop: Arc<AtomicBool>,
    max_ns: Arc<AtomicU64>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Presenter {
    fn start(host: Arc<HostHandle>) -> Self {
        let (stop, max_ns) = (
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicU64::new(0)),
        );
        let (s, m) = (Arc::clone(&stop), Arc::clone(&max_ns));
        let thread = std::thread::spawn(move || {
            let mut frame = FrameState {
                t_tdb_s: 0.0,
                objects: Vec::new(),
                test_mass_positions: Vec::new(),
                fidelity_by_region: Vec::new(),
            };
            while !s.load(Ordering::Relaxed) {
                let begin = Instant::now();
                let present = host.present_tdb_s().0;
                host.latest_into(present, &mut frame);
                m.fetch_max(begin.elapsed().as_nanos() as u64, Ordering::Relaxed);
                std::thread::sleep(PRESENTER_PERIOD);
            }
        });
        Self {
            stop,
            max_ns,
            thread: Some(thread),
        }
    }

    /// Attente maximale depuis le dernier appel, puis remise à zéro.
    fn take_max(&self) -> Duration {
        Duration::from_nanos(self.max_ns.swap(0, Ordering::Relaxed))
    }

    fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            t.join().expect("présentateur");
        }
    }
}

// ------------------------------------------------------------------------------------------------ Chien de garde

struct Watch {
    started_ms: AtomicU64,
    label: Mutex<String>,
    input: Mutex<Vec<u8>>,
    stop: AtomicBool,
}

pub fn write_failure(label: &str, input: &[u8]) -> PathBuf {
    let path = out_dir().join(format!("fuzz-failure-{label}.bin"));
    let _ = std::fs::create_dir_all(out_dir());
    std::fs::write(&path, input).expect("écriture de l'entrée fautive");
    path
}

fn spawn_watchdog(watch: Arc<Watch>, clock: Instant) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        while !watch.stop.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(100));
            let started = watch.started_ms.load(Ordering::Acquire);
            let now = clock.elapsed().as_millis() as u64;
            if started != 0 && now.saturating_sub(started - 1) > HANG_LIMIT.as_millis() as u64 {
                let label = watch.label.lock().map(|g| g.clone()).unwrap_or_default();
                let input = watch.input.lock().map(|g| g.clone()).unwrap_or_default();
                let path = write_failure(&format!("{label}-hang"), &input);
                eprintln!("BLOCAGE > 15 s : entrée écrite dans {}", path.display());
                std::process::abort();
            }
        }
    })
}

// ------------------------------------------------------------------------------------------------ Banc

/// Issue d'une entrée : acceptée ou refusée (clé), durée de l'envoi à la notice de fin.
#[derive(Debug, Clone)]
pub struct Outcome {
    pub accepted: bool,
    pub key: String,
    pub took: Duration,
    pub presenter_max: Duration,
}

pub struct Rig {
    pub host: Arc<HostHandle>,
    pub reference: PathBuf,
    pub reference_bytes: Vec<u8>,
    /// Export réel (EF-31) du monde de la base : graine du générateur de scénarios sémantique.
    pub scenario_bytes: Vec<u8>,
    pub baseline: Observed,
    keys: BTreeSet<String>,
    presenter: Presenter,
    watch: Arc<Watch>,
    dog: Option<std::thread::JoinHandle<()>>,
    clock: Instant,
    dir: PathBuf,
}

fn unique_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pandora-u4f-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dossier temporaire");
    dir
}

impl Rig {
    /// Hôte sur la démo de l'échantillon (un événement de l'utilisateur, un impact), partie de référence enregistrée
    /// puis rechargée : la base est l'état d'un hôte qui vient de charger.
    pub fn new(name: &str) -> Self {
        let env = Env::load();
        let mut world = env.world(2);
        play(&mut world, &load_script(&demo_path()), 0.1);
        let keys = interface_keys();
        let host = Arc::new(spawn(world, env.root, Arc::new(env.ds)).expect("hôte"));
        let leaked: &'static [&'static str] = Box::leak(
            keys.iter()
                .map(|k| &*Box::leak(k.clone().into_boxed_str()))
                .collect::<Vec<&'static str>>()
                .into_boxed_slice(),
        );
        host.set_scenario_config(ScenarioConfig {
            app_version: "0.0.0-fuzz".to_owned(),
            build_id: BUILD.to_owned(),
            known_message_keys: leaked,
            known_generators: Vec::new(),
        });
        let dir = unique_dir(name);
        let reference = dir.join("reference.pandora-save");
        host.send(HostCommand::Pause(true)).expect("pause");
        let mut rig = Self::assemble(host, reference.clone(), keys, dir);
        rig.settle();
        rig.expect(
            HostCommand::SaveGame {
                path: reference.clone(),
                view: None,
            },
            "enregistrement de la référence",
        );
        rig.reference_bytes = std::fs::read(&reference).expect("référence");
        rig.restore();
        rig.baseline = observe(&rig.host);
        let export = rig.dir.join("export.pandora.json");
        let notice = rig.send_and_wait(HostCommand::Export(export.clone()));
        assert!(
            matches!(notice, HostNotice::Exported(_)),
            "export : {notice:?}"
        );
        rig.scenario_bytes = std::fs::read(&export).expect("export");
        rig
    }

    fn assemble(
        host: Arc<HostHandle>,
        reference: PathBuf,
        keys: BTreeSet<String>,
        dir: PathBuf,
    ) -> Self {
        let clock = Instant::now();
        let watch = Arc::new(Watch {
            started_ms: AtomicU64::new(0),
            label: Mutex::new(String::new()),
            input: Mutex::new(Vec::new()),
            stop: AtomicBool::new(false),
        });
        let dog = spawn_watchdog(Arc::clone(&watch), clock);
        let presenter = Presenter::start(Arc::clone(&host));
        Self {
            baseline: observe(&host),
            host,
            reference,
            reference_bytes: Vec::new(),
            scenario_bytes: Vec::new(),
            keys,
            presenter,
            watch,
            dog: Some(dog),
            clock,
            dir,
        }
    }

    /// Attend que l'hôte soit en pause et que sa date ne bouge plus.
    pub fn settle(&self) {
        let (begun, mut last) = (Instant::now(), f64::NAN);
        loop {
            assert!(
                begun.elapsed() < Duration::from_secs(60),
                "l'hôte ne se stabilise pas"
            );
            std::thread::sleep(Duration::from_millis(30));
            let time = self.host.time_tdb_s();
            if self.host.clock().is_paused() && time == last {
                return;
            }
            last = time;
        }
    }

    /// Envoie la commande et rend la première notice de fin (`Imported`, `GameLoaded`, `GameSaved`, `Rejected`, `Fatal`).
    pub fn send_and_wait(&self, command: HostCommand) -> HostNotice {
        let _ = self.host.notices();
        self.host.send(command).expect("envoi");
        loop {
            for notice in self.host.notices() {
                if matches!(
                    notice,
                    HostNotice::Imported(_)
                        | HostNotice::GameLoaded(_)
                        | HostNotice::GameSaved(_)
                        | HostNotice::Exported(_)
                        | HostNotice::Rejected { .. }
                        | HostNotice::Fatal { .. }
                ) {
                    return notice;
                }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn expect(&self, command: HostCommand, what: &str) {
        let notice = self.send_and_wait(command);
        assert!(
            matches!(notice, HostNotice::GameSaved(_) | HostNotice::GameLoaded(_)),
            "{what} : {notice:?}"
        );
    }

    /// Recharge la partie de référence, puis attend la stabilité.
    pub fn restore(&self) {
        self.expect(
            HostCommand::LoadGame(self.reference.clone()),
            "rechargement de la référence",
        );
        self.settle();
    }

    fn arm(&self, label: &str, input: &[u8]) {
        *self.watch.label.lock().expect("verrou") = label.to_owned();
        *self.watch.input.lock().expect("verrou") = input.to_vec();
        self.watch.started_ms.store(
            self.clock.elapsed().as_millis() as u64 + 1,
            Ordering::Release,
        );
    }

    /// Envoie une entrée et la contrôle. `Err` : violation d'un critère (l'entrée est écrite dans `out_dir`).
    pub fn submit(&self, format: Format, input: &[u8], label: &str) -> Result<Outcome, String> {
        let label = format!("{}-{label}", format.label());
        let path = self.dir.join(format!("input.{}", format.extension()));
        std::fs::write(&path, input).map_err(|e| format!("écriture de l'entrée : {e}"))?;
        self.arm(&label, input);
        let _ = self.presenter.take_max();
        let begin = Instant::now();
        let command = match format {
            Format::Scenario => HostCommand::Import(path.clone()),
            Format::Game => HostCommand::LoadGame(path.clone()),
        };
        let notice = self.send_and_wait(command);
        let took = begin.elapsed();
        let presenter_max = self.presenter.take_max();
        self.watch.started_ms.store(0, Ordering::Release);
        let result = self.check(format, notice, took, presenter_max);
        if let Err(why) = &result {
            let path = write_failure(&label, input);
            return Err(format!("{why} ; entrée écrite dans {}", path.display()));
        }
        result
    }

    fn check(
        &self,
        format: Format,
        notice: HostNotice,
        took: Duration,
        presenter_max: Duration,
    ) -> Result<Outcome, String> {
        if presenter_max > SLOW_LIMIT {
            return Err(format!("le présentateur a attendu {presenter_max:?} > 1 s"));
        }
        let (accepted, key) = match (format, notice) {
            (Format::Scenario, HostNotice::Imported(_))
            | (Format::Game, HostNotice::GameLoaded(_)) => (true, "ok".to_owned()),
            (_, HostNotice::Rejected { key, .. }) => {
                if !self.keys.contains(&*key.0) && !KEYS_PENDING_LOT_3F.contains(&&*key.0) {
                    return Err(format!("clé de refus hors de l'interface : {key:?}"));
                }
                (false, key.0.to_string())
            }
            (_, other) => return Err(format!("notice inattendue : {other:?}")),
        };
        if accepted {
            self.restore();
        }
        let now = observe(&self.host);
        if now != self.baseline {
            return Err(format!(
                "état modifié après {} ({key}) :\n  avant {:?}\n  après {now:?}",
                if accepted {
                    "acceptation puis rechargement"
                } else {
                    "refus"
                },
                self.baseline
            ));
        }
        Ok(Outcome {
            accepted,
            key,
            took,
            presenter_max,
        })
    }

    /// Arrête le présentateur, le chien de garde puis l'hôte.
    pub fn finish(mut self) {
        self.presenter.stop();
        self.watch.stop.store(true, Ordering::Relaxed);
        if let Some(dog) = self.dog.take() {
            dog.join().expect("chien de garde");
        }
        let _ = std::fs::remove_dir_all(&self.dir);
        let host =
            Arc::try_unwrap(self.host).unwrap_or_else(|_| panic!("l'hôte est encore partagé"));
        host.stop().expect("arrêt de l'hôte");
    }
}
