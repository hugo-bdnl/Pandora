// Emplacement `stars` du graphe de frame (proprietaire : G4). Catalogue HYG en sprites.
#pragma once

#include <memory>

#include "pandora/render/frame_context.hpp"

namespace pandora::render::stars {

class StarsPass {
public:
    explicit StarsPass(const RenderContext& context);
    ~StarsPass();
    StarsPass(const StarsPass&) = delete;
    StarsPass& operator=(const StarsPass&) = delete;

    void record(FrameContext& frame);

private:
    struct Impl;
    std::unique_ptr<Impl> impl_;
};

}  // namespace pandora::render::stars
