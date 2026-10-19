#include "frame_graph.hpp"

#include <array>

namespace pandora::render {

namespace {

constexpr vk::ImageSubresourceRange kColorRange(vk::ImageAspectFlagBits::eColor, 0, 1, 0, 1);
constexpr vk::ImageSubresourceRange kDepthRange(vk::ImageAspectFlagBits::eDepth, 0, 1, 0, 1);

void image_barrier(vk::CommandBuffer cmd, vk::Image image, const vk::ImageSubresourceRange& range,
                   vk::ImageLayout from, vk::ImageLayout to, vk::PipelineStageFlags2 src_stage,
                   vk::AccessFlags2 src_access, vk::PipelineStageFlags2 dst_stage,
                   vk::AccessFlags2 dst_access) {
    const vk::ImageMemoryBarrier2 barrier(src_stage, src_access, dst_stage, dst_access, from, to,
                                          VK_QUEUE_FAMILY_IGNORED, VK_QUEUE_FAMILY_IGNORED, image,
                                          range);
    cmd.pipelineBarrier2(vk::DependencyInfo({}, {}, {}, barrier));
}

// Barriere memoire globale entre deux emplacements (ecritures -> lectures et ecritures).
void slot_barrier(vk::CommandBuffer cmd) {
    const vk::MemoryBarrier2 barrier(
        vk::PipelineStageFlagBits2::eAllCommands, vk::AccessFlagBits2::eMemoryWrite,
        vk::PipelineStageFlagBits2::eAllCommands,
        vk::AccessFlagBits2::eMemoryRead | vk::AccessFlagBits2::eMemoryWrite);
    cmd.pipelineBarrier2(vk::DependencyInfo({}, barrier));
}

void clear_hdr_and_depth(FrameContext& frame) {
    const vk::ClearValue color_clear(
        vk::ClearColorValue(std::array<float, 4>{0.0F, 0.0F, 0.0F, 1.0F}));
    const vk::ClearValue depth_clear(vk::ClearDepthStencilValue(0.0F, 0));  // reverse-Z
    const vk::RenderingAttachmentInfo color(
        frame.hdr_view, vk::ImageLayout::eColorAttachmentOptimal, {}, {}, {},
        vk::AttachmentLoadOp::eClear, vk::AttachmentStoreOp::eStore, color_clear);
    const vk::RenderingAttachmentInfo depth(
        frame.depth_view, vk::ImageLayout::eDepthAttachmentOptimal, {}, {}, {},
        vk::AttachmentLoadOp::eClear, vk::AttachmentStoreOp::eStore, depth_clear);
    vk::RenderingInfo info({}, vk::Rect2D({0, 0}, frame.extent), 1, 0, color, &depth);
    frame.cmd.beginRendering(info);
    frame.cmd.endRendering();
}

void clear_swapchain(FrameContext& frame) {
    const vk::ClearValue color_clear(
        vk::ClearColorValue(std::array<float, 4>{0.0F, 0.0F, 0.0F, 1.0F}));
    const vk::RenderingAttachmentInfo color(
        frame.swapchain_view, vk::ImageLayout::eColorAttachmentOptimal, {}, {}, {},
        vk::AttachmentLoadOp::eClear, vk::AttachmentStoreOp::eStore, color_clear);
    vk::RenderingInfo info({}, vk::Rect2D({0, 0}, frame.extent), 1, 0, color);
    frame.cmd.beginRendering(info);
    frame.cmd.endRendering();
}

}  // namespace

FrameGraph::FrameGraph(GLFWwindow* window, const RenderContext& context,
                       std::uint32_t swapchain_image_count)
    : atmosphere_(context),
      planet_(context),
      tonemap_(context),
      stars_(context),
      galaxy_(context),
      debug_(context),
      ui_(window, context, swapchain_image_count) {}

void FrameGraph::on_resize(const RenderContext& context) {
    planet_.on_resize(context);
    atmosphere_.on_resize(context);
    stars_.on_resize(context);
    galaxy_.on_resize(context);
    tonemap_.on_resize(context);
    debug_.on_resize(context);
}

bool FrameGraph::harvest_capture(std::uint32_t frame_index, CapturedFrame& out) {
    return debug_.harvest(frame_index, out);
}

void FrameGraph::build_ui(const UiPanelData& data) {
    ui_.build(data);
}

void FrameGraph::record(FrameContext& frame, vk::QueryPool timestamps) {
    const vk::CommandBuffer cmd = frame.cmd;
    const auto stamp = [&](std::uint32_t index) {
        cmd.writeTimestamp2(vk::PipelineStageFlagBits2::eAllCommands, timestamps, index);
    };
    cmd.resetQueryPool(timestamps, 0, kTimestampCount);

    // Debut de frame : barriere totale (aucune frame ne chevauche la precedente sur les
    // attachements).
    image_barrier(
        cmd, frame.hdr_image, kColorRange, vk::ImageLayout::eUndefined,
        vk::ImageLayout::eColorAttachmentOptimal, vk::PipelineStageFlagBits2::eAllCommands, {},
        vk::PipelineStageFlagBits2::eColorAttachmentOutput,
        vk::AccessFlagBits2::eColorAttachmentRead | vk::AccessFlagBits2::eColorAttachmentWrite);
    image_barrier(cmd, frame.depth_image, kDepthRange, vk::ImageLayout::eUndefined,
                  vk::ImageLayout::eDepthAttachmentOptimal,
                  vk::PipelineStageFlagBits2::eAllCommands, {},
                  vk::PipelineStageFlagBits2::eEarlyFragmentTests |
                      vk::PipelineStageFlagBits2::eLateFragmentTests,
                  vk::AccessFlagBits2::eDepthStencilAttachmentRead |
                      vk::AccessFlagBits2::eDepthStencilAttachmentWrite);
    stamp(0);

    // Toutes les passes preparent avant le premier enregistrement (les ressources partagees sont
    // alors toutes publiees, voir shared_resources.hpp), puis chaque emplacement enregistre.
    atmosphere_.prepare(frame);
    planet_.prepare(frame);
    tonemap_.prepare(frame);
    stars_.prepare(frame);
    galaxy_.prepare(frame);
    stamp(1);  // fin des prepare : leurs commandes GPU ne sont imputees a aucun emplacement
    atmosphere_.record_lut(frame);
    slot_barrier(cmd);
    stamp(2);  // apres la barriere : l'attente de fin de passe est imputee a la passe

    clear_hdr_and_depth(frame);
    planet_.record(frame);
    slot_barrier(cmd);
    stamp(3);  // apres la barriere : l'attente de fin de passe est imputee a la passe

    atmosphere_.record(frame);
    slot_barrier(cmd);
    stamp(4);  // apres la barriere : l'attente de fin de passe est imputee a la passe

    stars_.record(frame);
    slot_barrier(cmd);
    stamp(5);  // apres la barriere : l'attente de fin de passe est imputee a la passe

    galaxy_.record(frame);
    stamp(6);

    // Vers le tonemap : HDR en lecture, swapchain en ecriture (effacee en noir).
    image_barrier(cmd, frame.hdr_image, kColorRange, vk::ImageLayout::eColorAttachmentOptimal,
                  vk::ImageLayout::eShaderReadOnlyOptimal, vk::PipelineStageFlagBits2::eAllCommands,
                  vk::AccessFlagBits2::eMemoryWrite, vk::PipelineStageFlagBits2::eFragmentShader,
                  vk::AccessFlagBits2::eShaderRead);
    image_barrier(
        cmd, frame.swapchain_image, kColorRange, vk::ImageLayout::eUndefined,
        vk::ImageLayout::eColorAttachmentOptimal, vk::PipelineStageFlagBits2::eAllCommands, {},
        vk::PipelineStageFlagBits2::eColorAttachmentOutput,
        vk::AccessFlagBits2::eColorAttachmentRead | vk::AccessFlagBits2::eColorAttachmentWrite);
    clear_swapchain(frame);
    slot_barrier(cmd);
    tonemap_.record(frame);
    // Surimpression de la geometrie de test et capture mesuree (comptees dans l'emplacement
    // tonemap).
    debug_.record_overlay(frame);
    debug_.record_capture(frame);
    debug_.record_screenshot(frame);
    stamp(7);
    slot_barrier(cmd);

    ui_.record(frame);
    image_barrier(
        cmd, frame.swapchain_image, kColorRange, vk::ImageLayout::eColorAttachmentOptimal,
        vk::ImageLayout::ePresentSrcKHR, vk::PipelineStageFlagBits2::eColorAttachmentOutput,
        vk::AccessFlagBits2::eColorAttachmentWrite, vk::PipelineStageFlagBits2::eAllCommands, {});
    stamp(8);
}

}  // namespace pandora::render
