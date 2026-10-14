// Emplacement `galaxy` du graphe de frame (proprietaire : G4). 10^6 points proceduraux (procgen).
#pragma once

#include <memory>

#include "pandora/render/frame_context.hpp"

namespace pandora::render::galaxy {

class GalaxyPass {
public:
    explicit GalaxyPass(const RenderContext& context);
    ~GalaxyPass();
    GalaxyPass(const GalaxyPass&) = delete;
    GalaxyPass& operator=(const GalaxyPass&) = delete;

    void prepare(FrameContext& frame);             // avant l'enregistrement (mises a jour CPU/GPU)
    void on_resize(const RenderContext& context);  // swapchain / cibles recreees
    void record(FrameContext& frame);

private:
    struct Impl;
    std::unique_ptr<Impl> impl_;
};

}  // namespace pandora::render::galaxy
