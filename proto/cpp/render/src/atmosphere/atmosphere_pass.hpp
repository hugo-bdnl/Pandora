// Emplacements `atmosphere_lut` (record_lut) et `atmosphere` (record) du graphe de frame
// (proprietaire : G3). Methode de Hillaire 2020.
#pragma once

#include <memory>

#include "pandora/render/frame_context.hpp"

namespace pandora::render::atmosphere {

class AtmospherePass {
public:
    explicit AtmospherePass(const RenderContext& context);
    ~AtmospherePass();
    AtmospherePass(const AtmospherePass&) = delete;
    AtmospherePass& operator=(const AtmospherePass&) = delete;

    void record_lut(FrameContext& frame);
    void prepare(FrameContext& frame);             // avant l'enregistrement (mises a jour CPU/GPU)
    void on_resize(const RenderContext& context);  // swapchain / cibles recreees
    void record(FrameContext& frame);

private:
    struct Impl;
    std::unique_ptr<Impl> impl_;
};

}  // namespace pandora::render::atmosphere
