//! Boîtes de fichier natives du produit (D85, A-31) : `rfd` asynchrone, rattachée à la fenêtre parente. Le futur est
//! sondé une fois par image avec un réveil nul, sans exécuteur : sous Windows, `rfd` fait tourner la boîte sur un fil
//! à lui, le rendu et la simulation continuent pendant le choix.
//!
//! Ce module ne décide de rien : il ouvre la boîte et rend le chemin choisi. Suffixe, chemin protégé et confirmation
//! d'écrasement sont des fonctions pures, testées ici ; l'enchaînement est dans `product_file::FileFlow`.

use std::future::Future;
use std::path::{Component, Path, PathBuf};
use std::pin::Pin;
use std::task::{Context, Poll, Waker};

use winit::window::Window;

/// Dossiers de l'application où un enregistrement est refusé (`workspace-e1.1.md` § 5), sous la racine.
const PROTECTED_FOLDERS: [&str; 2] = ["data", "assets"];
/// Suffixes que la normalisation remplace plutôt que d'empiler, du plus long au plus court.
const KNOWN_SUFFIXES: [&str; 3] = [".pandora.json", ".pandora-save", ".json"];

/// Type de fichier : il fixe le suffixe et le filtre de la boîte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FileKind {
    /// Partie instantanée (`*.pandora-save`, EF-31b).
    Game,
    /// Scénario rejouable (`*.pandora.json`, EF-31).
    Scenario,
}

impl FileKind {
    /// Suffixe forcé à l'enregistrement, point compris.
    pub const fn suffix(self) -> &'static str {
        match self {
            Self::Game => ".pandora-save",
            Self::Scenario => ".pandora.json",
        }
    }

    /// Extension du filtre de la boîte (`rfd` y ajoute `*.`).
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Game => "pandora-save",
            Self::Scenario => "pandora.json",
        }
    }
}

/// Ce que la boîte demande.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialogKind {
    /// « Enregistrer sous » ; `suggested` : nom proposé, sans suffixe.
    Save { kind: FileKind, suggested: String },
    /// « Ouvrir ».
    Open { kind: FileKind },
}

impl DialogKind {
    pub fn kind(&self) -> FileKind {
        match self {
            Self::Save { kind, .. } | Self::Open { kind } => *kind,
        }
    }

    pub fn is_save(&self) -> bool {
        matches!(self, Self::Save { .. })
    }
}

type Answer<T> = Pin<Box<dyn Future<Output = T>>>;

/// Sonde un futur une fois, sans réveil : `Err` rend le futur à l'appelant pour l'image suivante.
fn poll_once<T>(mut future: Answer<T>) -> Result<T, Answer<T>> {
    let mut cx = Context::from_waker(Waker::noop());
    match future.as_mut().poll(&mut cx) {
        Poll::Ready(value) => Ok(value),
        Poll::Pending => Err(future),
    }
}

/// Boîte de choix de fichier ouverte, réponse pas encore connue.
pub struct PendingDialog {
    kind: DialogKind,
    future: Answer<Option<PathBuf>>,
}

impl PendingDialog {
    pub fn new(kind: DialogKind, future: impl Future<Output = Option<PathBuf>> + 'static) -> Self {
        Self {
            kind,
            future: Box::pin(future),
        }
    }

    /// Boîte déjà répondue (tests, sans fenêtre) : `None` est une annulation.
    pub fn answered(kind: DialogKind, answer: Option<PathBuf>) -> Self {
        Self::new(kind, std::future::ready(answer))
    }

    pub fn kind(&self) -> &DialogKind {
        &self.kind
    }

    /// `Ok(None)` : annulée ; `Ok(Some(chemin))` : validée ; `Err(self)` : toujours ouverte.
    pub fn poll(self) -> Result<Option<PathBuf>, PendingDialog> {
        let Self { kind, future } = self;
        poll_once(future).map_err(|future| Self { kind, future })
    }
}

impl std::fmt::Debug for PendingDialog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PendingDialog")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

/// Question « oui ou non » ouverte (confirmation d'écrasement).
pub struct PendingConfirm {
    future: Answer<bool>,
}

impl PendingConfirm {
    pub fn new(future: impl Future<Output = bool> + 'static) -> Self {
        Self {
            future: Box::pin(future),
        }
    }

    /// Question déjà répondue (tests).
    pub fn answered(yes: bool) -> Self {
        Self::new(std::future::ready(yes))
    }

    /// `Ok(true)` : oui ; `Ok(false)` : non ; `Err(self)` : sans réponse.
    pub fn poll(self) -> Result<bool, PendingConfirm> {
        poll_once(self.future).map_err(|future| Self { future })
    }
}

impl std::fmt::Debug for PendingConfirm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PendingConfirm").finish_non_exhaustive()
    }
}

/// Ouvre la boîte, rattachée à `window`. `title` et `filter` sont déjà traduits.
pub fn open(
    kind: DialogKind,
    start_dir: &Path,
    window: &Window,
    title: &str,
    filter: &str,
) -> PendingDialog {
    let dialog = rfd::AsyncFileDialog::new()
        .set_parent(window)
        .set_title(title)
        .set_directory(start_dir)
        .add_filter(filter, &[kind.kind().extension()]);
    let future: Answer<Option<rfd::FileHandle>> = match &kind {
        DialogKind::Save { suggested, .. } => Box::pin(
            dialog
                .set_file_name(format!("{suggested}{}", kind.kind().suffix()))
                .save_file(),
        ),
        DialogKind::Open { .. } => Box::pin(dialog.pick_file()),
    };
    PendingDialog::new(kind, async move {
        future.await.map(|handle| handle.path().to_path_buf())
    })
}

/// Question native « oui ou non », rattachée à `window`.
pub fn confirm(window: &Window, title: &str, text: &str) -> PendingConfirm {
    let future = rfd::AsyncMessageDialog::new()
        .set_parent(window)
        .set_level(rfd::MessageLevel::Warning)
        .set_title(title)
        .set_description(text)
        .set_buttons(rfd::MessageButtons::YesNo)
        .show();
    PendingConfirm::new(async move { future.await == rfd::MessageDialogResult::Yes })
}

/// Chemin avec le suffixe de `kind` : `a` et `a.json` donnent `a.pandora-save` (partie) ou `a.pandora.json`
/// (scénario) ; un suffixe de l'application est remplacé, jamais empilé ; une autre extension est conservée
/// (`a.txt` donne `a.txt.pandora-save`). Sans nom de fichier, le chemin est rendu tel quel.
pub fn normalized_save_path(p: &Path, kind: FileKind) -> PathBuf {
    let Some(name) = p.file_name().map(|n| n.to_string_lossy().into_owned()) else {
        return p.to_path_buf();
    };
    let lower = name.to_lowercase();
    if lower.ends_with(kind.suffix()) {
        return p.to_path_buf();
    }
    let stem = KNOWN_SUFFIXES
        .iter()
        .find(|s| lower.ends_with(**s))
        .map_or(name.as_str(), |s| &name[..name.len() - s.len()]);
    p.with_file_name(format!("{stem}{}", kind.suffix()))
}

/// Chemin absolu sans `.` ni `..`, les liens et la casse résolus pour la partie qui existe. Sert à comparer : le
/// résultat n'est pas forcément ouvrable.
fn resolved(p: &Path) -> PathBuf {
    let absolute = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    let mut flat = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::ParentDir => {
                flat.pop();
            }
            Component::CurDir => {}
            other => flat.push(other),
        }
    }
    let mut rest = Vec::new();
    let mut head = flat.as_path();
    while !head.exists() {
        let (Some(parent), Some(name)) = (head.parent(), head.file_name()) else {
            return flat;
        };
        rest.push(name.to_owned());
        head = parent;
    }
    let mut base = head.canonicalize().unwrap_or_else(|_| head.to_path_buf());
    base.extend(rest.iter().rev());
    base
}

fn same_component(a: &std::ffi::OsStr, b: &std::ffi::OsStr) -> bool {
    if cfg!(windows) {
        a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
    } else {
        a == b
    }
}

/// Dossier protégé (`data` ou `assets`) qui contient `p`, sous `root`.
pub fn protected_folder(p: &Path, root: &Path) -> Option<&'static str> {
    let (p, root) = (resolved(p), resolved(root));
    let below: Vec<_> = p.strip_prefix(&root).ok()?.components().collect();
    let first = below.first()?.as_os_str();
    // Un fichier posé à la racine est permis : le dossier doit contenir `p`, pas être `p`.
    (below.len() > 1)
        .then(|| {
            PROTECTED_FOLDERS
                .into_iter()
                .find(|folder| same_component(first, std::ffi::OsStr::new(folder)))
        })
        .flatten()
}

/// Un enregistrement sous `<root>/data/` ou `<root>/assets/` est refusé.
pub fn is_protected(p: &Path, root: &Path) -> bool {
    protected_folder(p, root).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("pandora-dialog-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("data").join("saves")).expect("dossiers");
        std::fs::create_dir_all(dir.join("assets")).expect("assets");
        std::fs::create_dir_all(dir.join("user")).expect("user");
        dir
    }

    #[test]
    fn c4_save_paths_get_the_suffix_of_their_kind() {
        let dir = Path::new("dossier");
        for (typed, game, scenario) in [
            ("a", "a.pandora-save", "a.pandora.json"),
            ("a.json", "a.pandora-save", "a.pandora.json"),
            ("a.pandora-save", "a.pandora-save", "a.pandora.json"),
            ("a.pandora.json", "a.pandora-save", "a.pandora.json"),
            ("A.PANDORA-SAVE", "A.PANDORA-SAVE", "A.pandora.json"),
            ("a.txt", "a.txt.pandora-save", "a.txt.pandora.json"),
            ("v1.2", "v1.2.pandora-save", "v1.2.pandora.json"),
        ] {
            assert_eq!(
                normalized_save_path(&dir.join(typed), FileKind::Game),
                dir.join(game),
                "{typed}"
            );
            assert_eq!(
                normalized_save_path(&dir.join(typed), FileKind::Scenario),
                dir.join(scenario),
                "{typed}"
            );
        }
        assert_eq!(
            normalized_save_path(Path::new(""), FileKind::Game),
            PathBuf::new()
        );
    }

    #[test]
    fn c3_data_and_assets_are_protected_under_the_root_only() {
        let root = scratch("protected");
        for inside in [
            root.join("data").join("x.pandora-save"),
            root.join("data").join("saves").join("x.pandora-save"),
            root.join("assets").join("x.pandora.json"),
            // Chemin qui remonte avant de redescendre : toujours dans `data/`.
            root.join("user")
                .join("..")
                .join("data")
                .join("x.pandora-save"),
            // Dossier qui n'existe pas encore, sous `data/`.
            root.join("data").join("nouveau").join("x.pandora-save"),
        ] {
            assert!(is_protected(&inside, &root), "{}", inside.display());
        }
        assert_eq!(
            protected_folder(&root.join("assets").join("a.pandora-save"), &root),
            Some("assets")
        );
        for outside in [
            root.join("user").join("saves").join("x.pandora-save"),
            root.join("x.pandora-save"),
            // Même préfixe de nom, autre dossier.
            root.join("data-copie").join("x.pandora-save"),
            std::env::temp_dir().join("data").join("x.pandora-save"),
        ] {
            assert!(!is_protected(&outside, &root), "{}", outside.display());
        }
        if cfg!(windows) {
            assert!(is_protected(
                &root.join("DATA").join("x.pandora-save"),
                &root
            ));
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_pending_dialog_reports_its_answer_once_ready() {
        let kind = DialogKind::Open {
            kind: FileKind::Game,
        };
        let chosen = PendingDialog::answered(kind.clone(), Some(PathBuf::from("a")));
        assert_eq!(chosen.kind(), &kind);
        assert_eq!(chosen.poll().ok(), Some(Some(PathBuf::from("a"))));
        assert_eq!(
            PendingDialog::answered(kind.clone(), None).poll().ok(),
            Some(None)
        );
        let never = PendingDialog::new(kind, std::future::pending());
        let back = never.poll().expect_err("toujours ouverte");
        assert!(back.poll().is_err());
        assert_eq!(PendingConfirm::answered(true).poll().ok(), Some(true));
        assert!(PendingConfirm::new(std::future::pending()).poll().is_err());
    }
}
