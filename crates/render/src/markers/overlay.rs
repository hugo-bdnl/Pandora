//! Emplacement `overlay` du graphe (lot R1) : masses-tests en points puis marqueurs EF-11, dans leur propre passe de
//! rendu, après `planets`. Sorti de `planets` pour que le coût de cette passe reste celui des seuls corps (CA-10 : ~0,005
//! ms hors champ) ; la passe n'est ouverte que s'il y a au moins un point ou un marqueur à dessiner.
//!
//! La profondeur est attachée en lecture seule : les points sont masqués par les planètes, les marqueurs l'ignorent.
//! Limite : dessinés dans la cible HDR avant `tonemap`, leur luminosité dépend de l'exposition tant que R2 n'a pas
//! livré le tonemapping (à déplacer après lui à ce moment).

use crate::device::GpuContext;
use crate::markers::MarkersRenderer;
use crate::pass::{
    FrameInputs, FrameTargets, PassResult, RenderPass, TargetFormats, with_validation_scope,
};
use crate::points::PointsRenderer;
use crate::profiling::{Zone, zone};

pub struct OverlayPass {
    points: PointsRenderer,
    markers: MarkersRenderer,
    size_px: [u32; 2],
    passes_opened: u64,
}

impl OverlayPass {
    pub fn new(gpu: &GpuContext, formats: &TargetFormats) -> PassResult<Self> {
        let points = PointsRenderer::new(gpu, formats)?;
        let markers = MarkersRenderer::new(gpu, formats)?;
        with_validation_scope(&gpu.device, || ())?;
        Ok(Self {
            points,
            markers,
            size_px: [1, 1],
            passes_opened: 0,
        })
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
        self.visible_count() > 0
    }

    fn resize(&mut self, _gpu: &GpuContext, size: [u32; 2], _formats: &TargetFormats) {
        self.size_px = size;
    }

    fn prepare(&mut self, gpu: &GpuContext, frame: &FrameInputs<'_>) {
        let _ours = zone(Zone::Ours);
        self.points.prepare(gpu, frame, self.size_px);
        self.markers.prepare(gpu, frame, self.size_px);
    }

    fn record(
        &mut self,
        _gpu: &GpuContext,
        _frame: &FrameInputs<'_>,
        targets: &FrameTargets<'_>,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        if self.visible_count() == 0 {
            return;
        }
        self.passes_opened += 1;
        let _wgpu = zone(Zone::Wgpu);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("overlay"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: targets.hdr_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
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
        self.points.draw(&mut pass);
        self.markers.draw(&mut pass);
    }
}
