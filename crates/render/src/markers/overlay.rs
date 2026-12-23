//! Emplacement `overlay` du graphe (lot R1) : masses-tests en points puis marqueurs EF-11, dans leur propre passe de
//! rendu, après `planets`. Sorti de `planets` pour que le coût de cette passe reste celui des seuls corps (CA-10 : ~0,005
//! ms hors champ) ; la passe n'est ouverte que s'il y a au moins un point ou un marqueur à dessiner.
//!
//! L'aperçu d'orbite (`preview`) est dessiné en premier, sous les points et les marqueurs.
//!
//! La profondeur est attachée en lecture seule : les points sont masqués par les planètes, les marqueurs l'ignorent.
//!
//! R2 : points et marqueurs sont des glyphes d'interface, pas des objets lumineux (aucune photométrie, CA-62 d). Dans le
//! graphe, ils sont dessinés dans une COUCHE DE GLYPHES en valeurs d'affichage (RGBA8 prémultipliée, `set_layer`) que
//! `tonemap` compose APRÈS l'exposition : leur aspect ne dépend pas de l'exposition. Sans couche (tests de R1), ils
//! sont dessinés dans la cible partagée comme avant.

use crate::device::GpuContext;
use crate::markers::MarkersRenderer;
use crate::pass::{
    FrameInputs, FrameTargets, PassResult, RenderPass, TargetFormats, with_validation_scope,
};
use crate::points::PointsRenderer;
use crate::preview::PreviewDraw;
use crate::preview::renderer::PreviewRenderer;
use crate::profiling::{Zone, zone};

pub struct OverlayPass {
    points: PointsRenderer,
    markers: MarkersRenderer,
    preview: PreviewRenderer,
    size_px: [u32; 2],
    passes_opened: u64,
    /// Couche de glyphes (cible propre) ; `None` : cible partagée de la frame.
    layer: Option<wgpu::TextureView>,
    /// Vrai si la couche contient des glyphes de la frame précédente (elle doit être effacée).
    layer_dirty: bool,
}

impl OverlayPass {
    pub fn new(gpu: &GpuContext, formats: &TargetFormats) -> PassResult<Self> {
        let points = PointsRenderer::new(gpu, formats)?;
        let markers = MarkersRenderer::new(gpu, formats)?;
        let preview = PreviewRenderer::new(gpu, formats)?;
        with_validation_scope(&gpu.device, || ())?;
        Ok(Self {
            points,
            markers,
            preview,
            size_px: [1, 1],
            passes_opened: 0,
            layer: None,
            layer_dirty: false,
        })
    }

    /// Dessine désormais dans `view` (RGBA8 prémultipliée, valeurs d'affichage) au lieu de la cible HDR. Les pipelines
    /// doivent avoir été construits avec ce format (`TargetFormats::hdr`).
    pub fn set_layer(&mut self, view: wgpu::TextureView) {
        self.layer = Some(view);
        self.layer_dirty = true;
    }

    /// Points et marqueurs retenus cette frame.
    pub fn visible_count(&self) -> usize {
        self.points.visible_count() + self.markers.visible_count()
    }

    pub fn point_count(&self) -> usize {
        self.points.visible_count()
    }

    pub fn marker_count(&self) -> usize {
        self.markers.visible_count()
    }

    /// Primitives de l'aperçu d'orbite de cette frame.
    pub fn preview_count(&self) -> usize {
        self.preview.instance_count()
    }

    /// Écritures du tampon de l'aperçu depuis la création (aucune tant que ni l'aperçu ni la vue ne changent).
    pub fn preview_uploads(&self) -> u64 {
        self.preview.uploads()
    }

    fn drawing(&self) -> bool {
        self.visible_count() > 0 || self.preview_count() > 0
    }

    /// Passes de rendu ouvertes depuis la création.
    pub fn render_passes_opened(&self) -> u64 {
        self.passes_opened
    }
}

impl RenderPass for OverlayPass {
    fn name(&self) -> &'static str {
        "overlay"
    }

    fn will_record(&self) -> bool {
        self.drawing() || (self.layer.is_some() && self.layer_dirty)
    }

    fn set_glyph_layer(&mut self, view: &wgpu::TextureView) {
        self.set_layer(view.clone());
    }

    fn resize(&mut self, _gpu: &GpuContext, size: [u32; 2], _formats: &TargetFormats) {
        self.size_px = size;
    }

    fn set_preview(&mut self, preview: Option<&PreviewDraw>) {
        self.preview.set(preview);
    }

    fn prepare(&mut self, gpu: &GpuContext, frame: &FrameInputs<'_>) {
        let _ours = zone(Zone::Ours);
        self.points.prepare(gpu, frame, self.size_px);
        self.markers.prepare(gpu, frame, self.size_px);
        self.preview.prepare(gpu, frame, self.size_px);
    }

    fn record(
        &mut self,
        _gpu: &GpuContext,
        _frame: &FrameInputs<'_>,
        targets: &FrameTargets<'_>,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        if !self.will_record() {
            return;
        }
        let drawing = self.drawing();
        // Couche propre : effacée à chaque ouverture ; cible partagée : chargée.
        let (view, load) = match &self.layer {
            Some(layer) => (layer, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)),
            None => (targets.hdr_view, wgpu::LoadOp::Load),
        };
        self.layer_dirty = drawing && self.layer.is_some();
        self.passes_opened += 1;
        let _wgpu = zone(Zone::Wgpu);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("overlay"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: targets.depth_view,
                depth_ops: None,
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.preview.draw(&mut pass);
        self.points.draw(&mut pass);
        self.markers.draw(&mut pass);
    }
}
