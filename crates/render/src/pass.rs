//! Interface de passe du graphe de frame (porté du prototype) : les sous-dossiers de passe n'implémentent que ce
//! trait.
//!
//! Cycle de vie d'une passe :
//! 1. une fabrique (`create`) construit la passe : pipelines, textures statiques ;
//! 2. `resize(gpu, size, formats)` est appelé une fois juste après la création, puis à chaque changement de taille
//!    de fenêtre : (re)créer les ressources dépendant de la résolution ;
//! 3. à chaque frame : `prepare` (écritures `queue.write_buffer`, mises à jour CPU) pour **toutes** les passes, puis
//!    `record` dans l'ordre du graphe (`frame_graph::PASS_NAMES`) sur l'encodeur commun.
//!
//! Le graphe efface avant la première passe : `hdr` = noir, `depth` = 0,0 (reverse-Z, plan lointain infini),
//! `swapchain` = gris très sombre. Les passes **chargent** (`LoadOp::Load`) ces cibles, sauf `tonemap` qui écrit
//! `swapchain`. Les timestamps GPU sont écrits par le graphe autour de chaque `record` : une passe ne s'en occupe pas.
//!
//! Le rendu lit l'état de simulation, il ne le modifie jamais.

use std::fmt;

use glam::{Mat4, Vec3};
use pandora_coords::{CameraView, UniversePos};

use crate::depth::{NEAR_M, projection_reverse_z, view_matrix};
use crate::device::{GpuContext, RenderError};
use crate::frame::RenderFrame;

/// Erreur de construction ou d'exécution d'une passe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassError(pub String);

impl fmt::Display for PassError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "passe : {}", self.0)
    }
}

impl std::error::Error for PassError {}

impl From<PassError> for RenderError {
    fn from(e: PassError) -> Self {
        Self::Device(e.0)
    }
}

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
    /// Image de la swapchain. `None` pour les passes avant `tonemap` (acquisition tardive, D46) : elles n'écrivent que
    /// la cible HDR et la profondeur.
    pub swapchain_view: Option<&'a wgpu::TextureView>,
    /// Taille en pixels (largeur, hauteur) de toutes les cibles.
    pub size: [u32; 2],
    pub formats: TargetFormats,
}

/// Caméra de la frame, **relative** : la position universelle sert aux soustractions entières ; `view` est une
/// rotation pure et `proj` un reverse-Z à plan lointain infini.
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
    /// Compensation d'exposition de l'utilisateur (EV, `CameraView::exposure_bias_ev`) : lue par l'exposition et par le
    /// dimensionnement des sources ponctuelles (`photometry::effective_bias_ev`).
    pub exposure_bias_ev: f32,
}

impl CameraInput {
    /// Matrices d'une `CameraView` pour une image de rapport `aspect` (largeur / hauteur).
    pub fn from_view(camera: &CameraView, aspect: f32) -> Self {
        let view = view_matrix(camera.orientation);
        let fov_y_rad = camera.fov_y_rad as f32;
        let proj = projection_reverse_z(fov_y_rad, aspect, NEAR_M);
        Self {
            position: camera.position,
            view,
            proj,
            view_proj: proj * view,
            forward: camera.forward().as_vec3(),
            fov_y_rad,
            near_m: NEAR_M,
            exposure_bias_ev: camera.exposure_bias_ev as f32,
        }
    }
}

/// Données de la frame, immuables pour toutes les passes.
#[derive(Debug, Clone, Copy)]
pub struct FrameInputs<'a> {
    /// Numéro de frame présentée (à partir de 0).
    pub frame_index: u64,
    /// Temps mural depuis la première frame (s).
    pub wall_time_s: f64,
    pub camera: CameraInput,
    pub frame: &'a RenderFrame<'a>,
}

/// Une passe du graphe de frame.
pub trait RenderPass {
    /// Nom de l'emplacement (voir `frame_graph::PASS_NAMES`).
    fn name(&self) -> &'static str;

    /// Vrai pour une passe vide : le graphe peut alors substituer un comportement de secours (`tonemap`).
    fn is_placeholder(&self) -> bool {
        false
    }

    /// Vrai si la passe écrira des commandes dans la frame en cours (valable après `prepare`). Une passe qui n'a rien à
    /// dessiner renvoie faux : le graphe n'émet alors pas la barrière d'entrée qui ne servirait qu'à elle.
    fn will_record(&self) -> bool {
        !self.is_placeholder()
    }

    /// Création ou changement de taille des ressources dépendant de la résolution.
    fn resize(&mut self, _gpu: &GpuContext, _size: [u32; 2], _formats: &TargetFormats) {}

    /// Reçoit la couche de glyphes (RGBA8 prémultipliée, valeurs d'affichage) : `overlay` y dessine, `tonemap` la
    /// compose. Appelé après chaque création de la couche (démarrage, redimensionnement).
    fn set_glyph_layer(&mut self, _view: &wgpu::TextureView) {}

    /// Remplace le catalogue d'étoiles (passe `stars` seulement). `origin` : le point d'où le catalogue est vu
    /// (barycentre du système solaire), origine des distances `StarDraw::distance_pc`.
    fn set_stars(
        &mut self,
        _gpu: &GpuContext,
        _origin: pandora_coords::UniversePos,
        _stars: &[crate::frame::StarDraw],
    ) {
    }

    /// Enregistre un albédo et/ou des anneaux de substitution pour la clé `key` (passe `planets` seulement ; tests et
    /// bancs de mesure : matériaux uniformes de valeur connue).
    fn register_material(
        &mut self,
        _gpu: &GpuContext,
        _key: &str,
        _albedo: Option<&crate::planet::texture::TextureImage>,
        _rings: Option<(
            crate::rings::RingSpec,
            &crate::planet::texture::TextureImage,
        )>,
    ) {
    }

    /// Aperçu d'orbite des images suivantes (passe `overlay` seulement) ; `None` : aucun.
    fn set_preview(&mut self, _preview: Option<&crate::preview::PreviewDraw>) {}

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
    use glam::DVec3;

    #[test]
    fn noop_pass_keeps_its_name() {
        assert_eq!(NoopPass::new("stars").name(), "stars");
        assert!(NoopPass::new("stars").is_placeholder());
    }

    #[test]
    fn camera_input_looks_down_minus_z_in_view_space() {
        let view = CameraView::looking_along(
            UniversePos::ORIGIN,
            DVec3::new(1.0, 2.0, 3.0),
            DVec3::Z,
            1.0,
        );
        let input = CameraInput::from_view(&view, 16.0 / 9.0);
        let in_view = input.view.transform_vector3(input.forward);
        assert!((in_view - Vec3::NEG_Z).length() < 1.0e-6);
        assert!((input.forward - view.forward().as_vec3()).length() < 1.0e-6);
        assert_eq!(input.view_proj, input.proj * input.view);
    }

    #[test]
    fn the_camera_carries_the_users_exposure_bias_to_the_passes() {
        // `product.rs` écrit `CameraView::exposure_bias_ev` ; l'exposition et les sources ponctuelles le lisent ici.
        let mut view = CameraView::looking_along(UniversePos::ORIGIN, DVec3::X, DVec3::Z, 1.0);
        view.exposure_bias_ev = 1.5;
        assert_eq!(CameraInput::from_view(&view, 1.0).exposure_bias_ev, 1.5);
        view.exposure_bias_ev = 0.0;
        assert_eq!(CameraInput::from_view(&view, 1.0).exposure_bias_ev, 0.0);
    }
}
