//! Interface de passe FIGÉE (lot G1) : G3 et G4 n'implémentent que ce trait, dans leurs sous-dossiers.
//!
//! Cycle de vie d'une passe :
//! 1. `create(gpu, formats)` (fonction publique du sous-dossier) construit la passe : pipelines, textures statiques.
//! 2. `resize(gpu, size, formats)` est appelé une fois juste après la création, puis à chaque changement de taille
//!    de fenêtre : (re)créer les ressources dépendant de la résolution.
//! 3. À chaque frame : `prepare` (écritures `queue.write_buffer`, mises à jour CPU) pour **toutes** les passes,
//!    puis `record` dans l'ordre du graphe (`frame_graph::PASS_NAMES`) sur l'encodeur commun.
//!
//! Le graphe efface avant la première passe : `hdr` = noir, `depth` = 0,0 (reverse-Z, plan lointain infini),
//! `swapchain` = gris très sombre. Les passes **chargent** (`LoadOp::Load`) ces cibles, sauf `tonemap` qui écrit
//! `swapchain`. Les timestamps GPU sont écrits par le graphe autour de chaque `record` : une passe ne s'en occupe pas.
//!
//! Les fabriques retournent un `Result` (asset manquant, shader invalide...) : l'application échoue proprement
//! (code 1). Les passes qui partagent des ressources (LUT d'atmosphère lues par `planets`) sont construites
//! ENSEMBLE par une fabrique unique (`G3Passes`), sans état global.
//!
//! Le rendu lit l'état de simulation, il ne le modifie jamais.

use glam::{DQuat, Mat4, Vec3};
use pandora_coords::UniversePos;

use std::fmt;

use crate::device::GpuContext;
use crate::geometry::TestObject;

/// Erreur de construction ou d'exécution d'une passe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassError(pub String);

impl fmt::Display for PassError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "passe : {}", self.0)
    }
}

impl std::error::Error for PassError {}

/// Résultat des fabriques de passes.
pub type PassResult<T> = Result<T, PassError>;

/// Exécute `build` dans une portée d'erreurs de validation wgpu : un shader invalide, un pipeline incompatible ou
/// un layout erroné deviennent un `PassError` retourné (et NON un message non capturé qui fausserait le compteur ni
/// une panique). À utiliser dans toutes les fabriques de passes.
pub fn with_validation_scope<T>(device: &wgpu::Device, build: impl FnOnce() -> T) -> PassResult<T> {
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let value = build();
    match pollster::block_on(scope.pop()) {
        None => Ok(value),
        Some(error) => Err(PassError(format!("validation : {error}"))),
    }
}

/// Passes du lot G3, construites ensemble pour partager leurs ressources (LUT, textures).
pub struct G3Passes {
    pub atmosphere_lut: Box<dyn RenderPass>,
    pub planets: Box<dyn RenderPass>,
    pub atmosphere: Box<dyn RenderPass>,
    pub tonemap: Box<dyn RenderPass>,
}

/// Formats des cibles du graphe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TargetFormats {
    /// Cible HDR (RGBA16F), entrée du tonemapping.
    pub hdr: wgpu::TextureFormat,
    /// Profondeur D32 flottant, reverse-Z (comparaison `Greater`, effacement à 0,0).
    pub depth: wgpu::TextureFormat,
    /// Format de la swapchain : NON sRGB (`Bgra8Unorm`). Le tonemapping applique lui-même l'OETF sRGB.
    pub swapchain: wgpu::TextureFormat,
}

/// Vues des cibles pour la frame en cours.
pub struct FrameTargets<'a> {
    /// Texture HDR (usages `COPY_SRC` et `TEXTURE_BINDING` : copie pour la composition de l'atmosphère).
    pub hdr_texture: &'a wgpu::Texture,
    pub hdr_view: &'a wgpu::TextureView,
    pub depth_view: &'a wgpu::TextureView,
    pub swapchain_view: &'a wgpu::TextureView,
    /// Taille en pixels (largeur, hauteur) de toutes les cibles.
    pub size: [u32; 2],
    pub formats: TargetFormats,
}

/// Caméra de la frame, **relative** : la position universelle sert aux soustractions entières ; `view` est une
/// rotation pure et `proj` un reverse-Z à plan lointain infini (construits par le lot G2).
#[derive(Debug, Clone, Copy)]
pub struct CameraInput {
    pub position: UniversePos,
    pub view: Mat4,
    pub proj: Mat4,
    pub view_proj: Mat4,
    /// Direction de visée en repère monde (vecteur unitaire).
    pub forward: Vec3,
    pub fov_y_rad: f32,
    pub near_m: f32,
}

impl CameraInput {
    /// Construit une caméra en calculant `view_proj`.
    pub fn new(
        position: UniversePos,
        view: Mat4,
        proj: Mat4,
        forward: Vec3,
        fov_y_rad: f32,
        near_m: f32,
    ) -> Self {
        Self {
            position,
            view,
            proj,
            view_proj: proj * view,
            forward,
            fov_y_rad,
            near_m,
        }
    }
}

/// Corps célestes à dessiner, tels que fournis par `BodySource` (positions déjà en coordonnées hiérarchiques).
#[derive(Debug, Clone, Copy)]
pub struct BodyInput<'a> {
    /// Identifiant de la scène (`sun`, `earth`, `moon`, …).
    pub id: &'a str,
    pub position: UniversePos,
    pub radius_m: f64,
    /// Orientation IAU (corps fixe vers repère monde).
    pub orientation: DQuat,
}

/// Données de la frame, immuables pour toutes les passes.
#[derive(Debug, Clone, Copy)]
pub struct FrameInputs<'a> {
    /// Numéro de frame présentée (à partir de 0).
    pub frame_index: u64,
    /// Temps mural depuis la première frame (s).
    pub wall_time_s: f64,
    /// Temps TDB simulé présenté (s).
    pub t_tdb_s: f64,
    pub camera: CameraInput,
    pub bodies: &'a [BodyInput<'a>],
    /// Objets de test (cubes, quads) des scénarios, dessinés par le graphe dans la cible HDR.
    pub objects: &'a [TestObject],
}

/// Une passe du graphe de frame.
pub trait RenderPass {
    /// Nom de l'emplacement (voir `frame_graph::PASS_NAMES`).
    fn name(&self) -> &'static str;

    /// Vrai pour une passe vide : le graphe peut alors substituer un comportement de secours (`tonemap`).
    fn is_placeholder(&self) -> bool {
        false
    }

    /// Création ou changement de taille des ressources dépendant de la résolution.
    fn resize(&mut self, _gpu: &GpuContext, _size: [u32; 2], _formats: &TargetFormats) {}

    /// Préparation CPU de la frame (mises à jour de tampons).
    fn prepare(&mut self, _gpu: &GpuContext, _frame: &FrameInputs<'_>) {}

    /// Enregistrement des commandes GPU de la frame.
    fn record(
        &mut self,
        gpu: &GpuContext,
        frame: &FrameInputs<'_>,
        targets: &FrameTargets<'_>,
        encoder: &mut wgpu::CommandEncoder,
    );
}

/// Passe vide, utilisée par les emplacements non encore remplis.
#[derive(Debug, Clone, Copy)]
pub struct NoopPass {
    name: &'static str,
}

impl NoopPass {
    pub const fn new(name: &'static str) -> Self {
        Self { name }
    }
}

impl RenderPass for NoopPass {
    fn name(&self) -> &'static str {
        self.name
    }

    fn is_placeholder(&self) -> bool {
        true
    }

    fn record(
        &mut self,
        _gpu: &GpuContext,
        _frame: &FrameInputs<'_>,
        _targets: &FrameTargets<'_>,
        _encoder: &mut wgpu::CommandEncoder,
    ) {
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_is_declared() {}

    #[test]
    fn noop_pass_keeps_its_name() {
        assert_eq!(NoopPass::new("stars").name(), "stars");
    }
}
