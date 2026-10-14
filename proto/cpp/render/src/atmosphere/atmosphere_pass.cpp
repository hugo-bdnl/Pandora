#include "atmosphere/atmosphere_pass.hpp"

namespace pandora::render::atmosphere {

struct AtmospherePass::Impl {};

AtmospherePass::AtmospherePass(const RenderContext&) : impl_(std::make_unique<Impl>()) {}
AtmospherePass::~AtmospherePass() = default;
void AtmospherePass::record_lut(FrameContext&) {}
void AtmospherePass::prepare(FrameContext&) {}
void AtmospherePass::on_resize(const RenderContext&) {}
void AtmospherePass::record(FrameContext&) {}

}  // namespace pandora::render::atmosphere
