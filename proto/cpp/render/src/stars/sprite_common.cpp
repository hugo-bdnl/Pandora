#include "stars/sprite_common.hpp"

#include <array>
#include <stdexcept>

namespace pandora::render::stars {

DeviceBuffer::DeviceBuffer(const RenderContext& context, vk::DeviceSize size,
                           const std::function<void(void*)>& fill)
    : allocator_(context.allocator), size_(size) {
    gpu::MappedBuffer staging(context.allocator, size, vk::BufferUsageFlagBits::eTransferSrc);
    fill(staging.data());
    staging.flush();

    const auto info = static_cast<VkBufferCreateInfo>(vk::BufferCreateInfo(
        {}, size, vk::BufferUsageFlagBits::eStorageBuffer | vk::BufferUsageFlagBits::eTransferDst));
    VmaAllocationCreateInfo alloc{};
    alloc.usage = VMA_MEMORY_USAGE_AUTO_PREFER_DEVICE;
    if (vmaCreateBuffer(allocator_, &info, &alloc, &buffer_, &allocation_, nullptr) != VK_SUCCESS) {
        throw std::runtime_error("DeviceBuffer : vmaCreateBuffer a echoue");
    }
    // Copie ponctuelle, attendue : le tampon est pret (et visible) avant la premiere frame.
    gpu::submit_and_wait(context, [&](vk::CommandBuffer cmd) {
        cmd.copyBuffer(staging.buffer(), buffer_, vk::BufferCopy(0, 0, size));
    });
}

DeviceBuffer::~DeviceBuffer() {
    vmaDestroyBuffer(allocator_, buffer_, allocation_);
}

vk::UniquePipeline make_sprite_pipeline(const RenderContext& context, vk::PipelineLayout layout,
                                        vk::ShaderModule vert, vk::ShaderModule frag) {
    const std::array stages = {
        vk::PipelineShaderStageCreateInfo({}, vk::ShaderStageFlagBits::eVertex, vert, "main"),
        vk::PipelineShaderStageCreateInfo({}, vk::ShaderStageFlagBits::eFragment, frag, "main")};
    const vk::PipelineVertexInputStateCreateInfo vertex_input;
    const vk::PipelineInputAssemblyStateCreateInfo assembly({},
                                                            vk::PrimitiveTopology::eTriangleStrip);
    const vk::PipelineViewportStateCreateInfo viewport({}, 1, nullptr, 1, nullptr);
    const vk::PipelineRasterizationStateCreateInfo raster(
        {}, VK_FALSE, VK_FALSE, vk::PolygonMode::eFill, vk::CullModeFlagBits::eNone,
        vk::FrontFace::eCounterClockwise, VK_FALSE, 0.0F, 0.0F, 0.0F, 1.0F);
    const vk::PipelineMultisampleStateCreateInfo multisample({}, vk::SampleCountFlagBits::e1);
    const vk::PipelineDepthStencilStateCreateInfo depth({}, VK_TRUE, VK_FALSE,
                                                        vk::CompareOp::eGreaterOrEqual);
    vk::PipelineColorBlendAttachmentState attachment(
        VK_TRUE, vk::BlendFactor::eOne, vk::BlendFactor::eOne, vk::BlendOp::eAdd,
        vk::BlendFactor::eZero, vk::BlendFactor::eOne, vk::BlendOp::eAdd);
    attachment.colorWriteMask = vk::ColorComponentFlagBits::eR | vk::ColorComponentFlagBits::eG |
                                vk::ColorComponentFlagBits::eB | vk::ColorComponentFlagBits::eA;
    const vk::PipelineColorBlendStateCreateInfo blend({}, VK_FALSE, vk::LogicOp::eCopy, attachment);
    const std::array dynamic_states = {vk::DynamicState::eViewport, vk::DynamicState::eScissor};
    const vk::PipelineDynamicStateCreateInfo dynamic({}, dynamic_states);
    const vk::PipelineRenderingCreateInfo rendering(0, context.hdr_format, context.depth_format);
    vk::GraphicsPipelineCreateInfo info({}, stages, &vertex_input, &assembly, nullptr, &viewport,
                                        &raster, &multisample, &depth, &blend, &dynamic, layout);
    info.pNext = &rendering;
    return std::move(context.device.createGraphicsPipelineUnique(nullptr, info).value);
}

void draw_sprites(FrameContext& frame, vk::Pipeline pipeline, vk::PipelineLayout layout,
                  vk::DescriptorSet set, std::uint32_t instances) {
    if (instances == 0) {
        return;
    }
    const vk::CommandBuffer cmd = frame.cmd;
    const vk::RenderingAttachmentInfo color(
        frame.hdr_view, vk::ImageLayout::eColorAttachmentOptimal, {}, {}, {},
        vk::AttachmentLoadOp::eLoad, vk::AttachmentStoreOp::eStore);
    const vk::RenderingAttachmentInfo depth(
        frame.depth_view, vk::ImageLayout::eDepthAttachmentOptimal, {}, {}, {},
        vk::AttachmentLoadOp::eLoad, vk::AttachmentStoreOp::eStore);
    cmd.beginRendering(
        vk::RenderingInfo({}, vk::Rect2D({0, 0}, frame.extent), 1, 0, color, &depth));
    cmd.bindPipeline(vk::PipelineBindPoint::eGraphics, pipeline);
    cmd.bindDescriptorSets(vk::PipelineBindPoint::eGraphics, layout, 0, set, {});
    cmd.setViewport(0, vk::Viewport(0.0F, 0.0F, static_cast<float>(frame.extent.width),
                                    static_cast<float>(frame.extent.height), 0.0F, 1.0F));
    cmd.setScissor(0, vk::Rect2D({0, 0}, frame.extent));
    cmd.draw(4, instances, 0, 0);
    cmd.endRendering();
}

}  // namespace pandora::render::stars
