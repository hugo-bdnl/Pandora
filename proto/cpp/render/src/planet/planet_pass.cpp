#include "planet/planet_pass.hpp"

namespace pandora::render::planet {

struct PlanetPass::Impl {};

PlanetPass::PlanetPass(const RenderContext&) : impl_(std::make_unique<Impl>()) {}
PlanetPass::~PlanetPass() = default;
void PlanetPass::prepare(FrameContext&) {}
void PlanetPass::on_resize(const RenderContext&) {}
void PlanetPass::record(FrameContext&) {}

}  // namespace pandora::render::planet
