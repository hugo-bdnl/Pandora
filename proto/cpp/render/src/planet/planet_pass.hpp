// Emplacement `planets` du graphe de frame (proprietaire : G3). Corps : Terre, Lune, Soleil,
// spheres.
#pragma once

#include <memory>

#include "pandora/render/frame_context.hpp"

namespace pandora::render::planet {

class PlanetPass {
public:
    explicit PlanetPass(const RenderContext& context);
    ~PlanetPass();
    PlanetPass(const PlanetPass&) = delete;
    PlanetPass& operator=(const PlanetPass&) = delete;

    void prepare(FrameContext& frame);             // avant l'enregistrement (mises a jour CPU/GPU)
    void on_resize(const RenderContext& context);  // swapchain / cibles recreees
    void record(FrameContext& frame);

private:
    struct Impl;
    std::unique_ptr<Impl> impl_;
};

}  // namespace pandora::render::planet
