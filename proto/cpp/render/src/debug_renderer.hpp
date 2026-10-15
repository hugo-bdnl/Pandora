// Rendu de la geometrie de test (cubes, quads) : surimpression sur la swapchain et capture RGBA8
// relue par le CPU (scenarios jitter / zfight / shots). Proprietaire : render-dev principal (G2).
#pragma once

#include <cstdint>
#include <memory>

#include "pandora/render/debug_geometry.hpp"
#include "pandora/render/frame_context.hpp"

namespace pandora::render {

class DebugRenderer {
public:
    explicit DebugRenderer(const RenderContext& context);
    ~DebugRenderer();
    DebugRenderer(const DebugRenderer&) = delete;
    DebugRenderer& operator=(const DebugRenderer&) = delete;

    void on_resize(const RenderContext& context);
    // Dessine frame.debug_instances sur la swapchain (apres le tonemap), avec le tampon de
    // profondeur.
    void record_overlay(FrameContext& frame);
    // Si frame.capture_requested : dessine dans l'image de capture (couleurs unies) et la copie
    // dans un tampon hote propre a frame.frame_index.
    void record_capture(FrameContext& frame);
    // A appeler quand la fence de l'emplacement `frame_index` est signalee : recupere la capture en
    // attente.
    bool harvest(std::uint32_t frame_index, CapturedFrame& out);

private:
    struct Impl;
    std::unique_ptr<Impl> impl_;
};

}  // namespace pandora::render
