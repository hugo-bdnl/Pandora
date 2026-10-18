#include "atmosphere/atmosphere_pass.hpp"

#include <array>
#include <cmath>
#include <optional>
#include <stdexcept>

#include "atmosphere/atmosphere_resources.hpp"
#include "gpu_util.hpp"
#include "pandora/render/camera.hpp"
#include "sphere_bounds.hpp"

namespace pandora::render::atmosphere {

namespace {

constexpr double kAstronomicalUnitM = 149597870700.0;  // IAU 2012 B2 (valeur exacte)
constexpr double kMinAtmospherePx = 0.5;                // sous ce rayon apparent, pas de dessin
constexpr double kFroxelMarginFactor = 1.03;
constexpr double kFroxelMinKm = 1.0;
constexpr std::uint32_t kStaticDispatchGroups = 32;

// Miroir de `Frame` dans atmosphere_frame.glsl (std140).
struct FrameGpu {
    glm::mat4 view;
    glm::vec4 up_r;
    glm::vec4 sun;
    glm::vec4 proj;
    glm::vec4 info;
};

constexpr vk::ImageSubresourceRange kDepthRange(vk::ImageAspectFlagBits::eDepth, 0, 1, 0, 1);

}  // namespace

struct AtmospherePass::Impl {
    RenderContext context;
    std::shared_ptr<AtmosphereResources> res;
    vk::UniqueDescriptorSetLayout set_layout;
    vk::UniquePipelineLayout layout;
    vk::UniqueDescriptorPool pool;
    std::array<vk::DescriptorSet, kFramesInFlight> sets{};
    std::array<std::unique_ptr<gpu::MappedBuffer>, kFramesInFlight> ubos;
    vk::UniquePipeline transmittance_pipe;
    vk::UniquePipeline multiscatter_pipe;
    vk::UniquePipeline irradiance_pipe;
    vk::UniquePipeline sky_pipe;
    vk::UniquePipeline aerial_pipe;
    vk::UniquePipeline compose_pipe;
    vk::UniqueShaderModule fullscreen_vert;
    vk::UniqueShaderModule compose_frag;

    bool static_done = false;
    bool in_atmosphere = false;  // compute sky-view / aerial necessaire cette frame
    bool draw = false;           // composition necessaire cette frame
    vk::Rect2D scissor;
    vk::ImageView bound_depth;

    explicit Impl(const RenderContext& ctx) : context(ctx) {
        create_resources();
        create_descriptors();
        create_pipelines();
        initialize_layouts();
    }

    std::unique_ptr<gpu::Image> storage_image(vk::ImageType type, vk::Extent3D extent) const {
        gpu::ImageSpec spec;
        spec.type = type;
        spec.format = vk::Format::eR16G16B16A16Sfloat;
        spec.extent = extent;
        spec.usage = vk::ImageUsageFlagBits::eStorage | vk::ImageUsageFlagBits::eSampled;
        return std::make_unique<gpu::Image>(context, spec);
    }

    void create_resources() {
        res = std::make_shared<AtmosphereResources>();
        res->transmittance = storage_image(vk::ImageType::e2D, {256, 64, 1});
        res->multiscatter = storage_image(vk::ImageType::e2D, {32, 32, 1});
        res->sky_view = storage_image(vk::ImageType::e2D, {192, 108, 1});
        res->aerial_scatter = storage_image(vk::ImageType::e3D, {32, 32, 32});
        res->aerial_transmittance = storage_image(vk::ImageType::e3D, {32, 32, 32});
        res->irradiance = storage_image(vk::ImageType::e2D, {64, 1, 1});
        vk::SamplerCreateInfo linear({}, vk::Filter::eLinear, vk::Filter::eLinear,
                                     vk::SamplerMipmapMode::eNearest,
                                     vk::SamplerAddressMode::eClampToEdge,
                                     vk::SamplerAddressMode::eClampToEdge,
                                     vk::SamplerAddressMode::eClampToEdge);
        res->linear = context.device.createSamplerUnique(linear);
        vk::SamplerCreateInfo nearest = linear;
        nearest.magFilter = vk::Filter::eNearest;
        nearest.minFilter = vk::Filter::eNearest;
        res->nearest = context.device.createSamplerUnique(nearest);
        context.shared->put<AtmosphereResources>(kAtmosphereResourcesKey, res);
        for (auto& ubo : ubos) {
            ubo = std::make_unique<gpu::MappedBuffer>(context.allocator, sizeof(FrameGpu),
                                                      vk::BufferUsageFlagBits::eUniformBuffer);
        }
    }

    void create_descriptors() {
        const vk::ShaderStageFlags stages =
            vk::ShaderStageFlagBits::eCompute | vk::ShaderStageFlagBits::eFragment;
        std::vector<vk::DescriptorSetLayoutBinding> bindings;
        bindings.emplace_back(0, vk::DescriptorType::eUniformBuffer, 1, stages);
        for (std::uint32_t b = 1; b <= 7; ++b) {
            bindings.emplace_back(b, vk::DescriptorType::eCombinedImageSampler, 1, stages);
        }
        for (std::uint32_t b = 8; b <= 13; ++b) {
            bindings.emplace_back(b, vk::DescriptorType::eStorageImage, 1,
                                  vk::ShaderStageFlagBits::eCompute);
        }
        set_layout = context.device.createDescriptorSetLayoutUnique(
            vk::DescriptorSetLayoutCreateInfo({}, bindings));
        layout = context.device.createPipelineLayoutUnique(
            vk::PipelineLayoutCreateInfo({}, *set_layout));
        const std::array sizes = {
            vk::DescriptorPoolSize(vk::DescriptorType::eUniformBuffer, kFramesInFlight),
            vk::DescriptorPoolSize(vk::DescriptorType::eCombinedImageSampler, 7 * kFramesInFlight),
            vk::DescriptorPoolSize(vk::DescriptorType::eStorageImage, 6 * kFramesInFlight)};
        pool = context.device.createDescriptorPoolUnique(
            vk::DescriptorPoolCreateInfo({}, kFramesInFlight, sizes));
        const std::array<vk::DescriptorSetLayout, kFramesInFlight> layouts = {*set_layout,
                                                                              *set_layout};
        const auto allocated = context.device.allocateDescriptorSets(
            vk::DescriptorSetAllocateInfo(*pool, layouts));
        for (std::uint32_t i = 0; i < kFramesInFlight; ++i) {
            sets[i] = allocated[i];
            write_static_descriptors(i);
        }
    }

    void write_static_descriptors(std::uint32_t i) const {
        const vk::DescriptorBufferInfo ubo_info(ubos[i]->buffer(), 0, sizeof(FrameGpu));
        const vk::Sampler linear = *res->linear;
        const auto sampled = [&](const gpu::Image& image) {
            return vk::DescriptorImageInfo(linear, image.view(), vk::ImageLayout::eGeneral);
        };
        const auto storage = [&](const gpu::Image& image) {
            return vk::DescriptorImageInfo({}, image.view(), vk::ImageLayout::eGeneral);
        };
        const std::array<vk::DescriptorImageInfo, 6> sampled_infos = {
            sampled(*res->transmittance),   sampled(*res->multiscatter),
            sampled(*res->sky_view),        sampled(*res->aerial_scatter),
            sampled(*res->aerial_transmittance), sampled(*res->irradiance)};
        const std::array<std::uint32_t, 6> sampled_bindings = {1, 2, 3, 4, 5, 6};
        const std::array<vk::DescriptorImageInfo, 6> storage_infos = {
            storage(*res->transmittance),   storage(*res->multiscatter),
            storage(*res->sky_view),        storage(*res->aerial_scatter),
            storage(*res->aerial_transmittance), storage(*res->irradiance)};
        std::vector<vk::WriteDescriptorSet> writes;
        writes.emplace_back(sets[i], 0, 0, 1, vk::DescriptorType::eUniformBuffer, nullptr,
                            &ubo_info);
        for (std::size_t k = 0; k < sampled_infos.size(); ++k) {
            writes.emplace_back(sets[i], sampled_bindings[k], 0, 1,
                                vk::DescriptorType::eCombinedImageSampler, &sampled_infos[k]);
        }
        for (std::size_t k = 0; k < storage_infos.size(); ++k) {
            writes.emplace_back(sets[i], 8 + static_cast<std::uint32_t>(k), 0, 1,
                                vk::DescriptorType::eStorageImage, &storage_infos[k]);
        }
        context.device.updateDescriptorSets(writes, {});
    }

    vk::UniquePipeline compute_pipeline(const std::string& name) const {
        const vk::UniqueShaderModule module =
            gpu::load_shader(context.device, context.shader_dir, "atmosphere/" + name + ".comp");
        const vk::PipelineShaderStageCreateInfo stage({}, vk::ShaderStageFlagBits::eCompute,
                                                      *module, "main");
        auto result = context.device.createComputePipelineUnique(
            nullptr, vk::ComputePipelineCreateInfo({}, stage, *layout));
        return std::move(result.value);
    }

    void create_pipelines() {
        transmittance_pipe = compute_pipeline("transmittance");
        multiscatter_pipe = compute_pipeline("multiscatter");
        irradiance_pipe = compute_pipeline("irradiance");
        sky_pipe = compute_pipeline("skyview");
        aerial_pipe = compute_pipeline("aerial");

        fullscreen_vert = gpu::load_shader(context.device, context.shader_dir, "common/fullscreen.vert");
        compose_frag = gpu::load_shader(context.device, context.shader_dir, "atmosphere/compose.frag");
        const std::array stages = {
            vk::PipelineShaderStageCreateInfo({}, vk::ShaderStageFlagBits::eVertex, *fullscreen_vert,
                                              "main"),
            vk::PipelineShaderStageCreateInfo({}, vk::ShaderStageFlagBits::eFragment, *compose_frag,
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
        // Sortie a double source : dst' = L + T * dst (T par canal).
        vk::PipelineColorBlendAttachmentState attachment(
            VK_TRUE, vk::BlendFactor::eOne, vk::BlendFactor::eSrc1Color, vk::BlendOp::eAdd,
            vk::BlendFactor::eOne, vk::BlendFactor::eZero, vk::BlendOp::eAdd,
            vk::ColorComponentFlagBits::eR | vk::ColorComponentFlagBits::eG |
                vk::ColorComponentFlagBits::eB | vk::ColorComponentFlagBits::eA);
        const vk::PipelineColorBlendStateCreateInfo blend({}, VK_FALSE, vk::LogicOp::eCopy,
                                                          attachment);
        const std::array dynamic_states = {vk::DynamicState::eViewport, vk::DynamicState::eScissor};
        const vk::PipelineDynamicStateCreateInfo dynamic({}, dynamic_states);
        const vk::PipelineRenderingCreateInfo rendering(0, context.hdr_format);
        vk::GraphicsPipelineCreateInfo info({}, stages, &vertex_input, &assembly, nullptr,
                                            &viewport, &raster, &multisample, &no_depth, &blend,
                                            &dynamic, *layout);
        info.pNext = &rendering;
        auto result = context.device.createGraphicsPipelineUnique(nullptr, info);
        compose_pipe = std::move(result.value);
    }

    // Toutes les LUT passent en GENERAL une fois pour toutes.
    void initialize_layouts() const {
        gpu::submit_and_wait(context, [&](vk::CommandBuffer cmd) {
            const vk::ImageSubresourceRange range(vk::ImageAspectFlagBits::eColor, 0, 1, 0, 1);
            for (const gpu::Image* image :
                 {res->transmittance.get(), res->multiscatter.get(), res->sky_view.get(),
                  res->aerial_scatter.get(), res->aerial_transmittance.get(),
                  res->irradiance.get()}) {
                gpu::image_barrier(cmd, image->image(), range, vk::ImageLayout::eUndefined,
                                   vk::ImageLayout::eGeneral, vk::PipelineStageFlagBits2::eNone, {},
                                   vk::PipelineStageFlagBits2::eAllCommands,
                                   vk::AccessFlagBits2::eMemoryRead |
                                       vk::AccessFlagBits2::eMemoryWrite);
            }
        });
    }

    void bind_depth(vk::ImageView depth) {
        if (depth == bound_depth) {
            return;
        }
        // Le device est au repos a la recreation des cibles : aucun ensemble n'est en vol.
        const vk::DescriptorImageInfo info(*res->nearest, depth,
                                           vk::ImageLayout::eDepthStencilReadOnlyOptimal);
        for (const vk::DescriptorSet set : sets) {
            context.device.updateDescriptorSets(
                vk::WriteDescriptorSet(set, 7, 0, 1, vk::DescriptorType::eCombinedImageSampler,
                                       &info),
                {});
        }
        bound_depth = depth;
    }
};

AtmospherePass::AtmospherePass(const RenderContext& context)
    : impl_(std::make_unique<Impl>(context)) {}
AtmospherePass::~AtmospherePass() = default;

void AtmospherePass::on_resize(const RenderContext& context) {
    impl_->context.extent = context.extent;
    impl_->bound_depth = nullptr;  // la vue de profondeur a ete recreee
}

void AtmospherePass::prepare(FrameContext& frame) {
    Impl& s = *impl_;
    s.in_atmosphere = false;
    s.draw = false;
    s.context.extent = frame.extent;
    s.bind_depth(frame.depth_view);

    const BodyState* earth = nullptr;
    const BodyState* sun = nullptr;
    for (const BodyState& body : frame.bodies) {
        if (body.kind == BodyKind::Earth) {
            earth = &body;
        } else if (body.kind == BodyKind::Sun) {
            sun = &body;
        }
    }
    if (earth == nullptr) {
        return;
    }
    const glm::dvec3 to_earth = coords::sub(earth->position, frame.camera.position);
    const double distance_m = glm::length(to_earth);
    if (!(distance_m > 0.0)) {
        return;
    }
    glm::dvec3 sun_dir(frame.sun_direction);
    double sun_scale = 1.0;
    if (sun != nullptr) {
        const glm::dvec3 earth_to_sun = coords::sub(sun->position, earth->position);
        const double d = glm::length(earth_to_sun);
        if (d > 0.0) {
            sun_dir = earth_to_sun / d;
            sun_scale = (kAstronomicalUnitM / d) * (kAstronomicalUnitM / d);
        }
    }
    const double r_km = distance_m * 1.0e-3;
    const glm::dvec3 up = -to_earth / distance_m;
    const bool inside = r_km < kTopRadiusKm;
    double dmax_km = 1.0;
    if (inside) {
        const double horizon_km = std::sqrt(std::max(r_km * r_km - kBottomRadiusKm * kBottomRadiusKm, 0.0));
        dmax_km = std::max(kFroxelMarginFactor * horizon_km + 0.5, kFroxelMinKm);
        s.scissor = vk::Rect2D({0, 0}, frame.extent);
        s.draw = true;
    } else {
        const double px_per_rad = 0.5 * frame.extent.height / std::tan(kVerticalFovRad * 0.5);
        const double angular_px = std::asin(kTopRadiusKm / r_km) * px_per_rad;
        if (angular_px >= kMinAtmospherePx) {
            const auto rect = sphere_scissor(frame.camera.view, frame.camera.proj, to_earth,
                                             kTopRadiusKm * 1000.0, frame.extent);
            if (rect) {
                s.scissor = *rect;
                s.draw = true;
            }
        }
    }
    s.in_atmosphere = inside;

    FrameGpu gpu_frame{};
    gpu_frame.view = frame.camera.view;
    gpu_frame.up_r = glm::vec4(glm::vec3(up), static_cast<float>(r_km));
    gpu_frame.sun = glm::vec4(glm::vec3(sun_dir), static_cast<float>(sun_scale));
    gpu_frame.proj = glm::vec4(frame.camera.proj[0][0], frame.camera.proj[1][1],
                               static_cast<float>(kNearPlaneM), static_cast<float>(dmax_km));
    gpu_frame.info = glm::vec4(static_cast<float>(frame.extent.width),
                               static_cast<float>(frame.extent.height), inside ? 0.0F : 1.0F, 0.0F);
    gpu::MappedBuffer& ubo = *s.ubos[frame.frame_index];
    std::memcpy(ubo.data(), &gpu_frame, sizeof(gpu_frame));
    ubo.flush();
}

void AtmospherePass::record_lut(FrameContext& frame) {
    Impl& s = *impl_;
    const vk::CommandBuffer cmd = frame.cmd;
    // Les LUT sont reecrites a chaque frame : attendre la lecture de la frame precedente.
    gpu::memory_barrier(cmd, vk::PipelineStageFlagBits2::eAllCommands,
                        vk::AccessFlagBits2::eMemoryRead | vk::AccessFlagBits2::eMemoryWrite,
                        vk::PipelineStageFlagBits2::eComputeShader,
                        vk::AccessFlagBits2::eMemoryRead | vk::AccessFlagBits2::eMemoryWrite);
    cmd.bindDescriptorSets(vk::PipelineBindPoint::eCompute, *s.layout, 0, s.sets[frame.frame_index],
                           {});
    const auto compute_barrier = [&]() {
        gpu::memory_barrier(cmd, vk::PipelineStageFlagBits2::eComputeShader,
                            vk::AccessFlagBits2::eShaderWrite,
                            vk::PipelineStageFlagBits2::eComputeShader,
                            vk::AccessFlagBits2::eShaderRead);
    };
    if (!s.static_done) {
        cmd.bindPipeline(vk::PipelineBindPoint::eCompute, *s.transmittance_pipe);
        cmd.dispatch(kStaticDispatchGroups, 8, 1);
        compute_barrier();
        cmd.bindPipeline(vk::PipelineBindPoint::eCompute, *s.multiscatter_pipe);
        cmd.dispatch(32, 32, 1);
        compute_barrier();
        cmd.bindPipeline(vk::PipelineBindPoint::eCompute, *s.irradiance_pipe);
        cmd.dispatch(1, 1, 1);
        compute_barrier();
        s.static_done = true;
    }
    if (s.in_atmosphere) {
        cmd.bindPipeline(vk::PipelineBindPoint::eCompute, *s.sky_pipe);
        cmd.dispatch(24, 14, 1);
        cmd.bindPipeline(vk::PipelineBindPoint::eCompute, *s.aerial_pipe);
        cmd.dispatch(4, 4, 1);
    }
}

void AtmospherePass::record(FrameContext& frame) {
    Impl& s = *impl_;
    if (!s.draw) {
        return;
    }
    const vk::CommandBuffer cmd = frame.cmd;
    gpu::image_barrier(cmd, frame.depth_image, kDepthRange, vk::ImageLayout::eDepthAttachmentOptimal,
                       vk::ImageLayout::eDepthStencilReadOnlyOptimal,
                       vk::PipelineStageFlagBits2::eEarlyFragmentTests |
                           vk::PipelineStageFlagBits2::eLateFragmentTests,
                       vk::AccessFlagBits2::eDepthStencilAttachmentWrite,
                       vk::PipelineStageFlagBits2::eFragmentShader, vk::AccessFlagBits2::eShaderRead);
    const vk::RenderingAttachmentInfo color(
        frame.hdr_view, vk::ImageLayout::eColorAttachmentOptimal, {}, {}, {},
        vk::AttachmentLoadOp::eLoad, vk::AttachmentStoreOp::eStore);
    cmd.beginRendering(vk::RenderingInfo({}, vk::Rect2D({0, 0}, frame.extent), 1, 0, color));
    cmd.bindPipeline(vk::PipelineBindPoint::eGraphics, *s.compose_pipe);
    cmd.bindDescriptorSets(vk::PipelineBindPoint::eGraphics, *s.layout, 0,
                           s.sets[frame.frame_index], {});
    cmd.setViewport(0, vk::Viewport(0.0F, 0.0F, static_cast<float>(frame.extent.width),
                                    static_cast<float>(frame.extent.height), 0.0F, 1.0F));
    cmd.setScissor(0, s.scissor);
    cmd.draw(3, 1, 0, 0);
    cmd.endRendering();
    gpu::image_barrier(cmd, frame.depth_image, kDepthRange,
                       vk::ImageLayout::eDepthStencilReadOnlyOptimal,
                       vk::ImageLayout::eDepthAttachmentOptimal,
                       vk::PipelineStageFlagBits2::eFragmentShader, vk::AccessFlagBits2::eShaderRead,
                       vk::PipelineStageFlagBits2::eEarlyFragmentTests |
                           vk::PipelineStageFlagBits2::eLateFragmentTests,
                       vk::AccessFlagBits2::eDepthStencilAttachmentRead |
                           vk::AccessFlagBits2::eDepthStencilAttachmentWrite);
}

}  // namespace pandora::render::atmosphere
