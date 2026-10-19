#include "tonemap/tonemap_pass.hpp"

#include <array>

#include "gpu_util.hpp"

namespace pandora::render::tonemap {

namespace {

// Exposition fixe (pas d'adaptation automatique : le rendu doit etre reproductible entre les deux
// variantes). Unites de la scene : un diffuseur blanc normal au Soleil a 1 UA rend 1.0.
constexpr float kExposure = 1.0F;

struct Push {
    float exposure;
    std::uint32_t frame;
};

}  // namespace

struct TonemapPass::Impl {
    vk::Device device;
    vk::Format swapchain_format;
    std::string shader_dir;
    vk::UniqueSampler sampler;
    vk::UniqueDescriptorSetLayout set_layout;
    vk::UniquePipelineLayout layout;
    vk::UniqueDescriptorPool pool;
    vk::DescriptorSet set;
    vk::UniqueShaderModule vert;
    vk::UniqueShaderModule frag;
    vk::UniquePipeline pipeline;
    vk::ImageView bound_hdr;

    explicit Impl(const RenderContext& ctx)
        : device(ctx.device), swapchain_format(ctx.swapchain_format), shader_dir(ctx.shader_dir) {
        sampler = device.createSamplerUnique(vk::SamplerCreateInfo(
            {}, vk::Filter::eNearest, vk::Filter::eNearest, vk::SamplerMipmapMode::eNearest,
            vk::SamplerAddressMode::eClampToEdge, vk::SamplerAddressMode::eClampToEdge,
            vk::SamplerAddressMode::eClampToEdge));
        const vk::DescriptorSetLayoutBinding binding(0, vk::DescriptorType::eCombinedImageSampler,
                                                     1, vk::ShaderStageFlagBits::eFragment);
        set_layout =
            device.createDescriptorSetLayoutUnique(vk::DescriptorSetLayoutCreateInfo({}, binding));
        const vk::PushConstantRange range(vk::ShaderStageFlagBits::eFragment, 0, sizeof(Push));
        layout =
            device.createPipelineLayoutUnique(vk::PipelineLayoutCreateInfo({}, *set_layout, range));
        const vk::DescriptorPoolSize size(vk::DescriptorType::eCombinedImageSampler, 1);
        pool = device.createDescriptorPoolUnique(vk::DescriptorPoolCreateInfo({}, 1, size));
        set = device.allocateDescriptorSets(vk::DescriptorSetAllocateInfo(*pool, *set_layout))
                  .front();

        vert = gpu::load_shader(device, shader_dir, "common/fullscreen.vert");
        frag = gpu::load_shader(device, shader_dir, "tonemap/tonemap.frag");
        const std::array stages = {
            vk::PipelineShaderStageCreateInfo({}, vk::ShaderStageFlagBits::eVertex, *vert, "main"),
            vk::PipelineShaderStageCreateInfo({}, vk::ShaderStageFlagBits::eFragment, *frag,
                                              "main")};
        const vk::PipelineVertexInputStateCreateInfo vertex_input;
        const vk::PipelineInputAssemblyStateCreateInfo assembly(
            {}, vk::PrimitiveTopology::eTriangleList);
        const vk::PipelineViewportStateCreateInfo viewport({}, 1, nullptr, 1, nullptr);
        const vk::PipelineRasterizationStateCreateInfo raster(
            {}, VK_FALSE, VK_FALSE, vk::PolygonMode::eFill, vk::CullModeFlagBits::eNone,
            vk::FrontFace::eCounterClockwise, VK_FALSE, 0.0F, 0.0F, 0.0F, 1.0F);
        const vk::PipelineMultisampleStateCreateInfo multisample({}, vk::SampleCountFlagBits::e1);
        const vk::PipelineDepthStencilStateCreateInfo no_depth;
        vk::PipelineColorBlendAttachmentState attachment;
        attachment.colorWriteMask = vk::ColorComponentFlagBits::eR |
                                    vk::ColorComponentFlagBits::eG |
                                    vk::ColorComponentFlagBits::eB | vk::ColorComponentFlagBits::eA;
        const vk::PipelineColorBlendStateCreateInfo blend({}, VK_FALSE, vk::LogicOp::eCopy,
                                                          attachment);
        const std::array dynamic_states = {vk::DynamicState::eViewport, vk::DynamicState::eScissor};
        const vk::PipelineDynamicStateCreateInfo dynamic({}, dynamic_states);
        const vk::PipelineRenderingCreateInfo rendering(0, swapchain_format);
        vk::GraphicsPipelineCreateInfo info({}, stages, &vertex_input, &assembly, nullptr,
                                            &viewport, &raster, &multisample, &no_depth, &blend,
                                            &dynamic, *layout);
        info.pNext = &rendering;
        pipeline = std::move(device.createGraphicsPipelineUnique(nullptr, info).value);
    }

    // Appele hors vol : la vue HDR n'change qu'apres une recreation des cibles (device au repos).
    void bind_hdr(vk::ImageView hdr) {
        if (hdr == bound_hdr) {
            return;
        }
        const vk::DescriptorImageInfo info(*sampler, hdr, vk::ImageLayout::eShaderReadOnlyOptimal);
        device.updateDescriptorSets(
            vk::WriteDescriptorSet(set, 0, 0, 1, vk::DescriptorType::eCombinedImageSampler, &info),
            {});
        bound_hdr = hdr;
    }
};

TonemapPass::TonemapPass(const RenderContext& context) : impl_(std::make_unique<Impl>(context)) {}
TonemapPass::~TonemapPass() = default;

void TonemapPass::prepare(FrameContext& frame) {
    impl_->bind_hdr(frame.hdr_view);
}

void TonemapPass::on_resize(const RenderContext&) {
    impl_->bound_hdr = nullptr;
}

void TonemapPass::record(FrameContext& frame) {
    Impl& s = *impl_;
    const vk::CommandBuffer cmd = frame.cmd;
    const vk::RenderingAttachmentInfo color(
        frame.swapchain_view, vk::ImageLayout::eColorAttachmentOptimal, {}, {}, {},
        vk::AttachmentLoadOp::eLoad, vk::AttachmentStoreOp::eStore);
    cmd.beginRendering(vk::RenderingInfo({}, vk::Rect2D({0, 0}, frame.extent), 1, 0, color));
    cmd.bindPipeline(vk::PipelineBindPoint::eGraphics, *s.pipeline);
    cmd.bindDescriptorSets(vk::PipelineBindPoint::eGraphics, *s.layout, 0, s.set, {});
    cmd.setViewport(0, vk::Viewport(0.0F, 0.0F, static_cast<float>(frame.extent.width),
                                    static_cast<float>(frame.extent.height), 0.0F, 1.0F));
    cmd.setScissor(0, vk::Rect2D({0, 0}, frame.extent));
    const Push push{kExposure, static_cast<std::uint32_t>(frame.frame_number)};
    cmd.pushConstants<Push>(*s.layout, vk::ShaderStageFlagBits::eFragment, 0, push);
    cmd.draw(3, 1, 0, 0);
    cmd.endRendering();
}

}  // namespace pandora::render::tonemap
