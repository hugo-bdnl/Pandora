//! Compteur de messages de validation (F1, CA-25) : couches Vulkan via `log::Log` (wgpu-hal n'émet ses messages
//! de validation que par `log`) et validation wgpu via le gestionnaire d'erreurs non capturées du device.
//!
//! Le logger est global ; installer **avant** la création de l'instance (le niveau maximal de `log` décide des
//! sévérités demandées à la couche Vulkan).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

static ERRORS: AtomicU64 = AtomicU64::new(0);
static WARNINGS: AtomicU64 = AtomicU64::new(0);
static MESSAGES: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Vrai pendant la sonde de démarrage : ses messages sont comptés puis retirés, et affichés comme tels.
static PROBING: AtomicBool = AtomicBool::new(false);
static LOGGER: ValidationLogger = ValidationLogger;
const MAX_KEPT_MESSAGES: usize = 32;

/// Photographie des compteurs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationSnapshot {
    pub errors: u64,
    pub warnings: u64,
    /// Premiers messages (au plus 32), pour diagnostic.
    pub first_messages: Vec<String>,
}

struct ValidationLogger;

fn counted_target(target: &str) -> bool {
    target.starts_with("wgpu") || target.starts_with("naga")
}

fn count(is_error: bool, message: String) {
    let counter = if is_error { &ERRORS } else { &WARNINGS };
    counter.fetch_add(1, Ordering::Relaxed);
    let label = if PROBING.load(Ordering::Relaxed) {
        "sonde (attendue, retirée du décompte)"
    } else if is_error {
        "ERREUR"
    } else {
        "avertissement"
    };
    eprintln!("[validation {label}] {message}");
    if let Ok(mut kept) = MESSAGES.lock()
        && kept.len() < MAX_KEPT_MESSAGES
    {
        kept.push(message);
    }
}

impl log::Log for ValidationLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::Level::Warn && counted_target(metadata.target())
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let body = record.args().to_string();
        // Les lignes de contexte d'un message Vulkan (files, tampons, objets) commencent par une tabulation.
        if body.starts_with('\t') {
            return;
        }
        count(
            record.level() == log::Level::Error,
            format!("{}: {body}", record.target()),
        );
    }

    fn flush(&self) {}
}

/// Installe le logger global (idempotent) et fixe le niveau maximal à `Warn`.
pub fn install() {
    // Un autre logger déjà installé n'est pas fatal ici : les compteurs resteraient à zéro, ce que les
    // tests de preuve détectent.
    let _ = log::set_logger(&LOGGER);
    log::set_max_level(log::LevelFilter::Warn);
}

/// Compte une erreur wgpu non capturée (validation, mémoire, interne).
pub fn record_wgpu_error(error: &wgpu::Error) {
    count(true, format!("wgpu: {error}"));
}

/// Gestionnaire à passer à `Device::on_uncaptured_error`.
pub fn uncaptured_error_handler() -> Arc<dyn wgpu::UncapturedErrorHandler> {
    Arc::new(|error: wgpu::Error| record_wgpu_error(&error))
}

/// Sonde de démarrage : exécute `provoke` (qui doit déclencher une VRAIE erreur de la couche de validation) et
/// vérifie qu'elle a été reçue par le compteur. Si oui, retire la sonde du décompte (erreurs, avertissements et
/// messages conservés) et retourne `true` ; sinon `false` : la chaîne de comptage ne voit pas les erreurs de la couche.
/// À appeler au démarrage, avant tout autre travail GPU : les compteurs sont globaux.
pub fn probe_received(provoke: impl FnOnce() -> bool) -> bool {
    let before = snapshot();
    PROBING.store(true, Ordering::Relaxed);
    let provoked = provoke();
    PROBING.store(false, Ordering::Relaxed);
    let after = snapshot();
    let errors = after.errors.saturating_sub(before.errors);
    if !provoked || errors == 0 {
        return false;
    }
    ERRORS.fetch_sub(errors, Ordering::Relaxed);
    WARNINGS.fetch_sub(
        after.warnings.saturating_sub(before.warnings),
        Ordering::Relaxed,
    );
    if let Ok(mut kept) = MESSAGES.lock() {
        kept.truncate(before.first_messages.len());
    }
    true
}

/// Valeurs courantes des compteurs.
pub fn snapshot() -> ValidationSnapshot {
    ValidationSnapshot {
        errors: ERRORS.load(Ordering::Relaxed),
        warnings: WARNINGS.load(Ordering::Relaxed),
        first_messages: MESSAGES.lock().map(|m| m.clone()).unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_is_declared() {}

    #[test]
    fn only_wgpu_and_naga_targets_are_counted() {
        assert!(counted_target("wgpu_hal::vulkan::instance"));
        assert!(counted_target("naga::valid"));
        assert!(!counted_target("winit::platform"));
    }
}
