// Banc de test GPU sans fenetre (device Vulkan avec couches de validation, cibles HDR + profondeur)
// : rendu reel des passes dans les tests de rendu.
#pragma once

#include <array>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <functional>
#include <memory>
#include <vector>

#include "../src/device.hpp"
#include "../src/gpu_util.hpp"
#include "pandora/render/frame_context.hpp"

namespace pandora::render::test {

inline constexpr std::uint32_t kSize = 512;

inline float half_to_float(std::uint16_t h) {
    const std::uint32_t sign = (h >> 15U) & 1U;
    const std::uint32_t exponent = (h >> 10U) & 0x1FU;
    const std::uint32_t mantissa = h & 0x3FFU;
    float value = 0.0F;
    if (exponent == 0) {
        value = std::ldexp(static_cast<float>(mantissa), -24);
    } else if (exponent != 31) {
        value = std::ldexp(static_cast<float>(mantissa | 0x400U), static_cast<int>(exponent) - 25);
    }
    return sign != 0 ? -value : value;
}

class GpuHarness {
public:
    GpuHarness()
        : vulkan_(nullptr, true, counters_),
          hdr_(make_context(), hdr_spec()),
          depth_(context_, depth_spec()) {}

    [[nodiscard]] const RenderContext& context() const { return context_; }
    [[nodiscard]] gpu::Image& hdr() { return hdr_; }
    [[nodiscard]] gpu::Image& depth() { return depth_; }
    [[nodiscard]] std::uint64_t validation_errors() const { return counters_.errors(); }

    // FrameContext prete pour les passes (cibles, etendue) ; la camera et les corps sont a remplir.
    [[nodiscard]] FrameContext frame() {
        FrameContext f;
        f.extent = context_.extent;
        f.hdr_image = hdr_.image();
        f.hdr_view = hdr_.view();
        f.depth_image = depth_.image();
        f.depth_view = depth_.view();
        return f;
    }

    // Place HDR et profondeur en etat d'attachement et les efface (noir, profondeur 0 : reverse-Z).
    void clear_targets(vk::CommandBuffer cmd) {
        const vk::ImageSubresourceRange color(vk::ImageAspectFlagBits::eColor, 0, 1, 0, 1);
        const vk::ImageSubresourceRange depth_range(vk::ImageAspectFlagBits::eDepth, 0, 1, 0, 1);
        gpu::image_barrier(cmd, hdr_.image(), color, vk::ImageLayout::eUndefined,
                           vk::ImageLayout::eColorAttachmentOptimal,
                           vk::PipelineStageFlagBits2::eNone, {},
                           vk::PipelineStageFlagBits2::eColorAttachmentOutput,
                           vk::AccessFlagBits2::eColorAttachmentWrite);
        gpu::image_barrier(cmd, depth_.image(), depth_range, vk::ImageLayout::eUndefined,
                           vk::ImageLayout::eDepthAttachmentOptimal,
                           vk::PipelineStageFlagBits2::eNone, {},
                           vk::PipelineStageFlagBits2::eEarlyFragmentTests |
                               vk::PipelineStageFlagBits2::eLateFragmentTests,
                           vk::AccessFlagBits2::eDepthStencilAttachmentRead |
                               vk::AccessFlagBits2::eDepthStencilAttachmentWrite);
        const vk::RenderingAttachmentInfo color_attachment(
            hdr_.view(), vk::ImageLayout::eColorAttachmentOptimal, {}, {}, {},
            vk::AttachmentLoadOp::eClear, vk::AttachmentStoreOp::eStore,
            vk::ClearValue(vk::ClearColorValue(std::array<float, 4>{0.0F, 0.0F, 0.0F, 1.0F})));
        const vk::RenderingAttachmentInfo depth_attachment(
            depth_.view(), vk::ImageLayout::eDepthAttachmentOptimal, {}, {}, {},
            vk::AttachmentLoadOp::eClear, vk::AttachmentStoreOp::eStore,
            vk::ClearValue(vk::ClearDepthStencilValue(0.0F, 0)));
        cmd.beginRendering(vk::RenderingInfo({}, vk::Rect2D({0, 0}, context_.extent), 1, 0,
                                             color_attachment, &depth_attachment));
        cmd.endRendering();
    }

    // Copie l'image HDR (attachement couleur) vers `buffer` (kSize x kSize RGBA16F).
    void copy_hdr(vk::CommandBuffer cmd, vk::Buffer buffer) {
        const vk::ImageSubresourceRange color(vk::ImageAspectFlagBits::eColor, 0, 1, 0, 1);
        gpu::image_barrier(cmd, hdr_.image(), color, vk::ImageLayout::eColorAttachmentOptimal,
                           vk::ImageLayout::eTransferSrcOptimal,
                           vk::PipelineStageFlagBits2::eColorAttachmentOutput,
                           vk::AccessFlagBits2::eColorAttachmentWrite,
                           vk::PipelineStageFlagBits2::eCopy, vk::AccessFlagBits2::eTransferRead);
        const vk::BufferImageCopy region(
            0, 0, 0, vk::ImageSubresourceLayers(vk::ImageAspectFlagBits::eColor, 0, 0, 1),
            {0, 0, 0}, vk::Extent3D(context_.extent, 1));
        cmd.copyImageToBuffer(hdr_.image(), vk::ImageLayout::eTransferSrcOptimal, buffer, region);
    }

private:
    const RenderContext& make_context() {
        context_.instance = *vulkan_.instance;
        context_.physical_device = *vulkan_.physical;
        context_.device = *vulkan_.device;
        context_.graphics_queue = *vulkan_.queue;
        context_.graphics_queue_family = vulkan_.queue_family;
        context_.allocator = vulkan_.allocator->get();
        context_.extent = vk::Extent2D(kSize, kSize);
        context_.shader_dir = PANDORA_SHADER_DIR;
        context_.shared_dir = PANDORA_TEST_SHARED_DIR;
        return context_;
    }
    static gpu::ImageSpec hdr_spec() {
        gpu::ImageSpec spec;
        spec.format = kHdrFormat;
        spec.extent = vk::Extent3D(kSize, kSize, 1);
        spec.usage = vk::ImageUsageFlagBits::eColorAttachment | vk::ImageUsageFlagBits::eSampled |
                     vk::ImageUsageFlagBits::eTransferSrc;
        return spec;
    }
    static gpu::ImageSpec depth_spec() {
        gpu::ImageSpec spec;
        spec.format = kDepthFormat;
        spec.extent = vk::Extent3D(kSize, kSize, 1);
        spec.usage =
            vk::ImageUsageFlagBits::eDepthStencilAttachment | vk::ImageUsageFlagBits::eSampled;
        spec.aspect = vk::ImageAspectFlagBits::eDepth;
        return spec;
    }

    ValidationCounters counters_;
    detail::VulkanDevice vulkan_;
    RenderContext context_;
    gpu::Image hdr_;
    gpu::Image depth_;
};

}  // namespace pandora::render::test
