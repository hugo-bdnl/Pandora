#include "tonemap/tonemap_pass.hpp"

namespace pandora::render::tonemap {

struct TonemapPass::Impl {};

TonemapPass::TonemapPass(const RenderContext&) : impl_(std::make_unique<Impl>()) {}
TonemapPass::~TonemapPass() = default;
void TonemapPass::prepare(FrameContext&) {}
void TonemapPass::on_resize(const RenderContext&) {}
void TonemapPass::record(FrameContext&) {}

}  // namespace pandora::render::tonemap
