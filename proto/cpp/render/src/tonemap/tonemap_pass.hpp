// Emplacement `tonemap` du graphe de frame (proprietaire : G3). HDR RGBA16F + ACES (Narkowicz
// 2015).
#pragma once

#include <memory>

#include "pandora/render/frame_context.hpp"

namespace pandora::render::tonemap {

class TonemapPass {
public:
    explicit TonemapPass(const RenderContext& context);
    ~TonemapPass();
    TonemapPass(const TonemapPass&) = delete;
    TonemapPass& operator=(const TonemapPass&) = delete;

    void prepare(FrameContext& frame);             // avant l'enregistrement (mises a jour CPU/GPU)
    void on_resize(const RenderContext& context);  // swapchain / cibles recreees
    void record(FrameContext& frame);

private:
    struct Impl;
    std::unique_ptr<Impl> impl_;
};

}  // namespace pandora::render::tonemap
