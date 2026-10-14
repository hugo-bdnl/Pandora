#include "stars/stars_pass.hpp"

namespace pandora::render::stars {

struct StarsPass::Impl {};

StarsPass::StarsPass(const RenderContext&) : impl_(std::make_unique<Impl>()) {}
StarsPass::~StarsPass() = default;
void StarsPass::prepare(FrameContext&) {}
void StarsPass::on_resize(const RenderContext&) {}
void StarsPass::record(FrameContext&) {}

}  // namespace pandora::render::stars
