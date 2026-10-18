#include "planet/texture.hpp"

#include <algorithm>
#include <array>
#include <bit>
#include <cmath>
#include <cstring>
#include <stdexcept>

#define STB_IMAGE_IMPLEMENTATION
#define STBI_ONLY_PNG
#include <stb_image.h>

namespace pandora::render::planet {

namespace {

double srgb_to_linear(double c) {
    return c <= 0.04045 ? c / 12.92 : std::pow((c + 0.055) / 1.055, 2.4);
}

double mean_luminance_of(const unsigned char* pixels, std::size_t count, bool srgb) {
    std::array<double, 256> lut{};
    for (std::size_t i = 0; i < lut.size(); ++i) {
        const double v = static_cast<double>(i) / 255.0;
        lut[i] = srgb ? srgb_to_linear(v) : v;
    }
    double sum = 0.0;
    for (std::size_t i = 0; i < count; ++i) {
        const unsigned char* p = pixels + i * 4;
        sum += 0.2126 * lut[p[0]] + 0.7152 * lut[p[1]] + 0.0722 * lut[p[2]];
    }
    return sum / static_cast<double>(count);
}

}  // namespace

Texture load_texture(const RenderContext& context, const std::string& path, bool srgb) {
    int width = 0;
    int height = 0;
    int channels = 0;
    unsigned char* raw = stbi_load(path.c_str(), &width, &height, &channels, 4);
    if (raw == nullptr || width <= 0 || height <= 0) {
        throw std::runtime_error("texture illisible : " + path + " (" +
                                 (stbi_failure_reason() != nullptr ? stbi_failure_reason() : "?") +
                                 ")");
    }
    const std::unique_ptr<unsigned char, decltype(&stbi_image_free)> pixels(raw, &stbi_image_free);
    const auto w = static_cast<std::uint32_t>(width);
    const auto h = static_cast<std::uint32_t>(height);
    const std::uint32_t mips = std::bit_width(std::max(w, h));
    const vk::DeviceSize bytes = static_cast<vk::DeviceSize>(w) * h * 4;

    Texture texture;
    texture.mean_luminance = mean_luminance_of(pixels.get(), static_cast<std::size_t>(w) * h, srgb);
    gpu::ImageSpec spec;
    spec.format = srgb ? vk::Format::eR8G8B8A8Srgb : vk::Format::eR8G8B8A8Unorm;
    spec.extent = vk::Extent3D(w, h, 1);
    spec.mip_levels = mips;
    spec.usage = vk::ImageUsageFlagBits::eSampled | vk::ImageUsageFlagBits::eTransferDst |
                 vk::ImageUsageFlagBits::eTransferSrc;
    texture.image = std::make_unique<gpu::Image>(context, spec);

    gpu::MappedBuffer staging(context.allocator, bytes, vk::BufferUsageFlagBits::eTransferSrc);
    std::memcpy(staging.data(), pixels.get(), static_cast<std::size_t>(bytes));
    staging.flush();

    const vk::Image image = texture.image->image();
    const auto range = [](std::uint32_t base, std::uint32_t count) {
        return vk::ImageSubresourceRange(vk::ImageAspectFlagBits::eColor, base, count, 0, 1);
    };
    gpu::submit_and_wait(context, [&](vk::CommandBuffer cmd) {
        gpu::image_barrier(cmd, image, range(0, mips), vk::ImageLayout::eUndefined,
                           vk::ImageLayout::eTransferDstOptimal,
                           vk::PipelineStageFlagBits2::eNone, {},
                           vk::PipelineStageFlagBits2::eAllTransfer,
                           vk::AccessFlagBits2::eTransferWrite);
        const vk::BufferImageCopy region(
            0, 0, 0, vk::ImageSubresourceLayers(vk::ImageAspectFlagBits::eColor, 0, 0, 1), {0, 0, 0},
            vk::Extent3D(w, h, 1));
        cmd.copyBufferToImage(staging.buffer(), image, vk::ImageLayout::eTransferDstOptimal, region);
        std::int32_t mw = width;
        std::int32_t mh = height;
        for (std::uint32_t level = 1; level < mips; ++level) {
            gpu::image_barrier(cmd, image, range(level - 1, 1), vk::ImageLayout::eTransferDstOptimal,
                               vk::ImageLayout::eTransferSrcOptimal,
                               vk::PipelineStageFlagBits2::eAllTransfer,
                               vk::AccessFlagBits2::eTransferWrite,
                               vk::PipelineStageFlagBits2::eAllTransfer,
                               vk::AccessFlagBits2::eTransferRead);
            const std::int32_t nw = std::max(mw / 2, 1);
            const std::int32_t nh = std::max(mh / 2, 1);
            const vk::ImageBlit blit(
                vk::ImageSubresourceLayers(vk::ImageAspectFlagBits::eColor, level - 1, 0, 1),
                {vk::Offset3D(0, 0, 0), vk::Offset3D(mw, mh, 1)},
                vk::ImageSubresourceLayers(vk::ImageAspectFlagBits::eColor, level, 0, 1),
                {vk::Offset3D(0, 0, 0), vk::Offset3D(nw, nh, 1)});
            cmd.blitImage(image, vk::ImageLayout::eTransferSrcOptimal, image,
                          vk::ImageLayout::eTransferDstOptimal, blit, vk::Filter::eLinear);
            mw = nw;
            mh = nh;
        }
        // Tous les niveaux sauf le dernier sont en TRANSFER_SRC, le dernier en TRANSFER_DST.
        if (mips > 1) {
            gpu::image_barrier(cmd, image, range(0, mips - 1), vk::ImageLayout::eTransferSrcOptimal,
                               vk::ImageLayout::eShaderReadOnlyOptimal,
                               vk::PipelineStageFlagBits2::eAllTransfer,
                               vk::AccessFlagBits2::eTransferRead,
                               vk::PipelineStageFlagBits2::eFragmentShader,
                               vk::AccessFlagBits2::eShaderRead);
        }
        gpu::image_barrier(cmd, image, range(mips - 1, 1), vk::ImageLayout::eTransferDstOptimal,
                           vk::ImageLayout::eShaderReadOnlyOptimal,
                           vk::PipelineStageFlagBits2::eAllTransfer,
                           vk::AccessFlagBits2::eTransferWrite,
                           vk::PipelineStageFlagBits2::eFragmentShader,
                           vk::AccessFlagBits2::eShaderRead);
    });
    return texture;
}

}  // namespace pandora::render::planet
