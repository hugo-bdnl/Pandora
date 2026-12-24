//! Journal de phase (CA-13, T-E3) : un arrêt silencieux (processus tué de l'extérieur, blocage du pilote) ne laisse ni
//! `stderr` ni `run.json`. L'application note donc sa dernière phase atteinte en mémoire (`last`, `watchdog_snapshot`) ET dans un
//! fichier `phase.log` du dossier de sortie (`--metrics` / `--out`), écrit ligne par ligne sans tampon : il survit à un
//! processus tué.
//!
//! Lignes : `<t_s> <événement> phase=<phase> frame=<n|-> render=<étape> in_phase_s=<s>`.
//! - `phase` : transition de phase (`startup`, `adapter`, `event_loop`, `window`, `renderer`, `source`, `frame`,
//!   `finish.*`, `exit`) ; la première frame est journalisée, les suivantes seulement par `heartbeat` ;
//! - `heartbeat` : une ligne par seconde tant que le chien de garde tourne (numéro de frame, étape du rendu) ;
//! - `watchdog` : échéance murale dépassée, juste avant l'arrêt du processus.
//!
//! Lecture d'un arrêt : la dernière ligne dit où le processus s'est arrêté (`phase=frame render=acquire` : bloqué dans
//! l'acquisition de la swapchain ; `phase=exit` : le processus a fini sa boucle et s'est bloqué à la sortie normale,
//! qui n'est pas bornée).
//!
//! État : une instance `PhaseLog` porte tout l'état ; la production n'utilise que l'instance globale (fonctions libres
//! du module). Les tests créent leur propre instance et ne partagent rien avec les tests de `shell`.

use std::fs::File;
use std::io::Write as _;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock, TryLockError};
use std::time::Instant;

use pandora_render::submit::stage;

/// Nom du fichier journal dans le dossier de sortie.
pub const JOURNAL_FILE: &str = "phase.log";
/// Phase de la boucle de rendu.
const FRAME_PHASE: &str = "frame";
/// Pas de frame « aucune » dans le compteur atomique (le numéro 0 est valide).
const NO_FRAME: u64 = u64::MAX;

struct Current {
    phase: &'static str,
    since: Instant,
}

/// Où en est le processus à cet instant.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub t_s: f64,
    pub phase: &'static str,
    pub frame: Option<u64>,
    pub render_stage: &'static str,
    pub in_phase_s: f64,
}

impl Snapshot {
    /// `phase=frame frame=1234 render=present in_phase_s=0.002`.
    pub fn fields(&self) -> String {
        let frame = self.frame.map_or_else(|| "-".to_owned(), |n| n.to_string());
        format!(
            "phase={} frame={frame} render={} in_phase_s={:.3}",
            self.phase, self.render_stage, self.in_phase_s
        )
    }

    /// Ligne de journal pour `event`.
    pub fn line(&self, event: &str) -> String {
        format!("{:9.3} {event} {}", self.t_s, self.fields())
    }
}

/// Phase, frame et journal d'un processus (ou d'un test).
pub struct PhaseLog {
    epoch: OnceLock<Instant>,
    current: Mutex<Option<Current>>,
    frame: AtomicU64,
    journal: Mutex<Option<File>>,
}

impl PhaseLog {
    pub const fn new() -> Self {
        Self {
            epoch: OnceLock::new(),
            current: Mutex::new(None),
            frame: AtomicU64::new(NO_FRAME),
            journal: Mutex::new(None),
        }
    }

    fn epoch(&self) -> Instant {
        *self.epoch.get_or_init(Instant::now)
    }

    /// Instantané. `blocking = false` (chien de garde) : ne bloque jamais sur le verrou de phase (phase `unknown` si
    /// un autre fil le tient à cet instant).
    pub fn snapshot(&self, blocking: bool) -> Snapshot {
        let now = Instant::now();
        let guard = if blocking {
            self.current.lock().ok()
        } else {
            match self.current.try_lock() {
                Ok(g) => Some(g),
                Err(TryLockError::Poisoned(p)) => Some(p.into_inner()),
                Err(TryLockError::WouldBlock) => None,
            }
        };
        let (phase, in_phase_s) = guard
            .and_then(|c| {
                c.as_ref()
                    .map(|c| (c.phase, now.duration_since(c.since).as_secs_f64()))
            })
            .unwrap_or(("unknown", 0.0));
        let frame = self.frame.load(Ordering::Relaxed);
        Snapshot {
            t_s: now.duration_since(self.epoch()).as_secs_f64(),
            phase,
            frame: (frame != NO_FRAME).then_some(frame),
            render_stage: stage::current().name(),
            in_phase_s,
        }
    }

    /// Ouvre `dir/phase.log` (dossier créé au besoin) ; les lignes suivantes y sont ajoutées. L'échec est rendu à
    /// l'appelant : le journal est un outil de diagnostic, son absence ne doit pas empêcher le run.
    pub fn open_journal(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let file = File::create(dir.join(JOURNAL_FILE))?;
        if let Ok(mut journal) = self.journal.lock() {
            *journal = Some(file);
        }
        Ok(())
    }

    fn write_line(file: &mut File, line: &str) {
        // Pas de tampon : chaque ligne part vers le système tout de suite. Une erreur d'écriture est ignorée (disque
        // plein) : le journal ne doit jamais faire échouer le run.
        let _ = writeln!(file, "{line}");
    }

    fn write_journal(&self, line: &str) {
        if let Ok(mut journal) = self.journal.lock()
            && let Some(file) = journal.as_mut()
        {
            Self::write_line(file, line);
        }
    }

    fn set_phase(&self, phase: &'static str) -> bool {
        let Ok(mut current) = self.current.lock() else {
            return false;
        };
        let changed = current.as_ref().is_none_or(|c| c.phase != phase);
        if changed {
            *current = Some(Current {
                phase,
                since: Instant::now(),
            });
        }
        changed
    }

    /// Annonce une transition de phase : mémoire et journal.
    pub fn enter(&self, phase: &'static str) {
        let _ = self.epoch();
        if self.set_phase(phase) {
            self.write_journal(&self.snapshot(true).line("phase"));
        }
    }

    /// Annonce la frame `index` : mémoire seulement, sauf à l'entrée dans la boucle (première frame journalisée).
    pub fn frame(&self, index: u64) {
        self.frame.store(index, Ordering::Relaxed);
        if self.set_phase(FRAME_PHASE) {
            self.write_journal(&self.snapshot(true).line("phase"));
        }
    }

    /// Ligne périodique du chien de garde. Appelée depuis son fil : `try_lock` partout, un battement sauté vaut mieux
    /// qu'un chien de garde bloqué qui n'atteindrait jamais son échéance.
    pub fn heartbeat(&self) {
        let line = self.snapshot(false).line("heartbeat");
        if let Ok(mut journal) = self.journal.try_lock()
            && let Some(file) = journal.as_mut()
        {
            Self::write_line(file, &line);
        }
    }

    /// Chemin du chien de garde à l'échéance : retourne le texte pour `stderr` SANS toucher au journal ; l'appelant
    /// écrit `stderr`, puis appelle `journal_watchdog`. Aucun verrou bloquant.
    pub fn watchdog_snapshot(&self) -> Snapshot {
        self.snapshot(false)
    }

    /// Dernière ligne du journal, après `stderr` : `try_lock`, jamais bloquant (un fil de rendu mort ou bloqué pourrait
    /// tenir le verrou).
    pub fn journal_watchdog(&self, snap: &Snapshot) {
        if let Ok(mut journal) = self.journal.try_lock()
            && let Some(file) = journal.as_mut()
        {
            Self::write_line(file, &snap.line("watchdog"));
        }
    }

    /// Incident sur une ligne : erreur qui arrête le programme (la boîte de dialogue ne laisse aucune trace), surface
    /// recréée.
    pub fn journal_incident(&self, event: &str, text: &str) {
        if let Ok(mut journal) = self.journal.try_lock()
            && let Some(file) = journal.as_mut()
        {
            Self::write_line(
                file,
                &format!("{} detail={text:?}", self.watchdog_snapshot().line(event)),
            );
        }
    }

    /// Dernière phase annoncée (champ `lastPhase` de `run.json`).
    pub fn last(&self) -> &'static str {
        self.snapshot(true).phase
    }
}

impl Default for PhaseLog {
    fn default() -> Self {
        Self::new()
    }
}

static GLOBAL: PhaseLog = PhaseLog::new();

/// Voir `PhaseLog::open_journal` (instance du processus).
pub fn open_journal(dir: &Path) -> std::io::Result<()> {
    GLOBAL.open_journal(dir)
}

/// Voir `PhaseLog::enter`.
pub fn enter(phase: &'static str) {
    GLOBAL.enter(phase);
}

/// Voir `PhaseLog::frame`.
pub fn frame(index: u64) {
    GLOBAL.frame(index);
}

/// Voir `PhaseLog::heartbeat`.
pub fn heartbeat() {
    GLOBAL.heartbeat();
}

/// Voir `PhaseLog::watchdog_snapshot`.
pub fn watchdog_snapshot() -> Snapshot {
    GLOBAL.watchdog_snapshot()
}

/// Voir `PhaseLog::journal_watchdog`.
pub fn journal_watchdog(snap: &Snapshot) {
    GLOBAL.journal_watchdog(snap);
}

/// Voir `PhaseLog::journal_incident`.
pub fn journal_incident(event: &str, text: &str) {
    GLOBAL.journal_incident(event, text);
}

/// Dernière phase annoncée (champ `lastPhase` de `run.json`).
pub fn last() -> &'static str {
    GLOBAL.last()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_snapshot_line_names_phase_frame_and_render_stage() {
        let snap = Snapshot {
            t_s: 12.5,
            phase: "frame",
            frame: Some(1234),
            render_stage: "present",
            in_phase_s: 0.25,
        };
        assert_eq!(
            snap.line("heartbeat"),
            "   12.500 heartbeat phase=frame frame=1234 render=present in_phase_s=0.250"
        );
        let none = Snapshot {
            frame: None,
            ..snap
        };
        assert!(none.fields().contains("frame=-"));
    }

    /// Instance locale : indépendante de l'état global que les tests de `shell` modifient en parallèle. Le journal est
    /// écrit ligne par ligne, sans tampon : relu pendant que le fichier est encore ouvert (comme après un processus
    /// tué), il contient déjà les transitions, la première frame et le battement.
    #[test]
    fn the_journal_survives_without_a_flush() {
        let dir = std::env::temp_dir().join(format!("pandora-phase-log-{}", std::process::id()));
        let log = PhaseLog::new();
        log.open_journal(&dir).expect("journal");
        log.enter("startup");
        log.enter("window");
        log.frame(0);
        log.frame(1);
        log.frame(2);
        log.heartbeat();
        let snap = log.watchdog_snapshot();
        assert_eq!((snap.phase, snap.frame), ("frame", Some(2)));
        log.journal_watchdog(&snap);
        log.journal_incident("error", "surface\nperdue");
        let text = std::fs::read_to_string(dir.join(JOURNAL_FILE)).expect("lecture");
        let lines: Vec<&str> = text.lines().collect();
        let last = lines.last().expect("incident");
        assert!(last.contains(" error phase=frame"), "{last}");
        assert!(last.ends_with(r#"detail="surface\nperdue""#), "{last}");
        let events = |e: &str| {
            lines
                .iter()
                .filter(|l| l.contains(&format!(" {e} ")))
                .count()
        };
        assert_eq!(
            events("phase"),
            3,
            "startup, window, frame (une seule fois) : {text}"
        );
        assert_eq!(events("heartbeat"), 1);
        assert_eq!(events("watchdog"), 1);
        assert!(
            lines[lines.len() - 3].contains("heartbeat phase=frame frame=2 render="),
            "{text}"
        );
        assert!(
            lines[lines.len() - 2].contains("watchdog phase=frame frame=2"),
            "{text}"
        );
        assert_eq!(log.last(), "frame");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Le chemin du chien de garde ne bloque pas si un autre fil tient les verrous.
    #[test]
    fn the_watchdog_path_never_blocks_on_held_locks() {
        let log = PhaseLog::new();
        log.enter("frame");
        let _phase_guard = log.current.lock().expect("verrou");
        let _journal_guard = log.journal.lock().expect("verrou");
        let snap = log.watchdog_snapshot();
        assert_eq!(snap.phase, "unknown");
        log.journal_watchdog(&snap);
    }
}
