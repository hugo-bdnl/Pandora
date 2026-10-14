#include "galaxy/galaxy_pass.hpp"

namespace pandora::render::galaxy {

struct GalaxyPass::Impl {};

GalaxyPass::GalaxyPass(const RenderContext&) : impl_(std::make_unique<Impl>()) {}
GalaxyPass::~GalaxyPass() = default;
void GalaxyPass::prepare(FrameContext&) {}
void GalaxyPass::on_resize(const RenderContext&) {}
void GalaxyPass::record(FrameContext&) {}

}  // namespace pandora::render::galaxy
