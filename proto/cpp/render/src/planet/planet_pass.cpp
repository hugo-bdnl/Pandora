#include "planet/planet_pass.hpp"

#include <algorithm>
#include <array>
#include <cmath>
#include <cstring>
#include <numbers>
#include <optional>
#include <stdexcept>
#include <vector>

#include "atmosphere/atmosphere_resources.hpp"
#include "gpu_util.hpp"
#include "pandora/render/camera.hpp"
#include "planet/disc_shading.hpp"
#include "planet/phase.hpp"
#include "planet/texture.hpp"
#include "sphere_bounds.hpp"

namespace pandora::render::planet {

namespace {

constexpr std::size_t kMaxBodies = 16;
constexpr double kAstronomicalUnitM = 149597870700.0;  // IAU 2012 B2 (valeur exacte)
// Un corps de rayon apparent inferieur a kDiskMaxRadiusPx est dessine comme un disque de couverture
// analytique par pixel (rampe lineaire, voir planet.frag), de luminance uniforme egale au flux du
// disque a la phase courante : le flux integre est ainsi continu avec celui des corps resolus au
// seuil, et ne depend pas de la position sous le pixel. Mesure (planet_flux_test) : un disque
// resolu de rayon 3,6 a 4 px, echantillonne aux centres de pixels, s'ecarte de 12 a 13 % du flux
// attendu en croissant ; d'ou le seuil a 6 px (mesure : 10,2 % a 5,1 px au croissant). Sous
// kMinApparentRadiusPx le disque est elargi a ce rayon et la luminance multipliee par le rapport
// des surfaces. La rampe de couverture integre l'aire pi (R^2 + 1/12) au lieu de pi R^2 (R : rayon
// du disque dessine, en px) : la luminance est divisee par 1 + 1 / (12 R^2) (1,037 pour R = 1,5 px,
// verifie par simulation de 4000 positions sous-pixel). Approximation signalee : disque uniforme,
// sans PSF.
constexpr double kMinApparentRadiusPx = 1.5;
constexpr double kDiskMaxRadiusPx = 6.0;
// Albedo geometrique visuel de la Lune, fiche NSSDC (https://nssdc.gsfc.nasa.gov/planetary/
// factsheet/moonfact.html, consultee 2026-10-18) : 0,12. La texture est normalisee pour que sa
// moyenne lineaire soit egale a cette valeur.
constexpr float kMoonTargetAlbedo = 0.12F;

enum Material : std::uint8_t { kEarth = 0, kMoon = 1, kSun = 2, kUniform = 3 };

// Miroir de `Body` dans planet.frag (std140).
struct BodyGpu {
    glm::mat4 body_from_world;
    glm::vec4 dir_h;
    glm::vec4 geom;
    glm::vec4 sun;
    glm::vec4 shade;
    glm::vec4 extra;
};
struct FrameGpu {
    glm::mat4 view;
    glm::vec4 proj;
    glm::vec4 up_r;
    glm::vec4 flags;
    std::array<BodyGpu, kMaxBodies> bodies;
};
static_assert(sizeof(BodyGpu) == 144);

struct Draw {
    std::uint32_t body;
    vk::Rect2D scissor;
    bool enlarged;
};

constexpr std::uint32_t kLutBindings[] = {1, 2, 3, 6};
constexpr std::uint32_t kTextureBindings[] = {8, 9, 10, 11, 12, 13};

}  // namespace

struct PlanetPass::Impl {
    RenderContext context;
    std::shared_ptr<atmosphere::AtmosphereResources> atmosphere;
    Texture day;
    Texture night;
    Texture normal;
    Texture specular;
    Texture moon;
    Texture sun;
    vk::UniqueSampler texture_sampler;
    vk::UniqueDescriptorSetLayout set_layout;
    vk::UniquePipelineLayout layout;
    vk::UniqueDescriptorPool pool;
    std::array<vk::DescriptorSet, kFramesInFlight> sets{};
    std::array<std::unique_ptr<gpu::MappedBuffer>, kFramesInFlight> ubos;
    vk::UniqueShaderModule vert;
    vk::UniqueShaderModule frag;
    vk::UniquePipeline pipeline;           // corps resolus : opaque, ecriture de profondeur
    vk::UniquePipeline pipeline_enlarged;  // corps elargis : additif, sans ecriture de profondeur
    std::vector<Draw> draws;

    explicit Impl(const RenderContext& ctx) : context(ctx) {
        atmosphere = context.shared->get<atmosphere::AtmosphereResources>(
            atmosphere::kAtmosphereResourcesKey);
        if (!atmosphere) {
            throw std::runtime_error("PlanetPass : ressources d'atmosphere absentes");
        }
        const std::string dir = context.shared_dir + "/assets/textures/";
        day = load_texture(context, dir + "earth_day_4k.png", true);
        night = load_texture(context, dir + "earth_night_4k.png", true);
        normal = load_texture(context, dir + "earth_normal_2k.png", false);
        specular = load_texture(context, dir + "earth_specular_2k.png", false);
        moon = load_texture(context, dir + "moon_4k.png", true);
        sun = load_texture(context, dir + "sun_2k.png", true);

        vk::SamplerCreateInfo sampler(
            {}, vk::Filter::eLinear, vk::Filter::eLinear, vk::SamplerMipmapMode::eLinear,
            vk::SamplerAddressMode::eRepeat, vk::SamplerAddressMode::eClampToEdge,
            vk::SamplerAddressMode::eClampToEdge);
        sampler.anisotropyEnable = VK_TRUE;
        sampler.maxAnisotropy = 16.0F;
        sampler.maxLod = VK_LOD_CLAMP_NONE;
        texture_sampler = context.device.createSamplerUnique(sampler);

        create_descriptors();
        create_pipeline();
        for (auto& ubo : ubos) {
            ubo = std::make_unique<gpu::MappedBuffer>(context.allocator, sizeof(FrameGpu),
                                                      vk::BufferUsageFlagBits::eUniformBuffer);
        }
        for (std::uint32_t i = 0; i < kFramesInFlight; ++i) {
            write_descriptors(i);
        }
    }

    void create_descriptors() {
        const auto stage = vk::ShaderStageFlagBits::eFragment;
        std::vector<vk::DescriptorSetLayoutBinding> bindings;
        bindings.emplace_back(0, vk::DescriptorType::eUniformBuffer, 1, stage);
        for (const std::uint32_t b : kLutBindings) {
            bindings.emplace_back(b, vk::DescriptorType::eCombinedImageSampler, 1, stage);
        }
        for (const std::uint32_t b : kTextureBindings) {
            bindings.emplace_back(b, vk::DescriptorType::eCombinedImageSampler, 1, stage);
        }
        set_layout = context.device.createDescriptorSetLayoutUnique(
            vk::DescriptorSetLayoutCreateInfo({}, bindings));
        const vk::PushConstantRange range(stage, 0, sizeof(std::uint32_t));
        layout = context.device.createPipelineLayoutUnique(
            vk::PipelineLayoutCreateInfo({}, *set_layout, range));
        const std::array sizes = {
            vk::DescriptorPoolSize(vk::DescriptorType::eUniformBuffer, kFramesInFlight),
            vk::DescriptorPoolSize(vk::DescriptorType::eCombinedImageSampler,
                                   10 * kFramesInFlight)};
        pool = context.device.createDescriptorPoolUnique(
            vk::DescriptorPoolCreateInfo({}, kFramesInFlight, sizes));
        const std::array<vk::DescriptorSetLayout, kFramesInFlight> layouts = {*set_layout,
                                                                              *set_layout};
        const auto allocated =
            context.device.allocateDescriptorSets(vk::DescriptorSetAllocateInfo(*pool, layouts));
        for (std::uint32_t i = 0; i < kFramesInFlight; ++i) {
            sets[i] = allocated[i];
        }
    }

    void write_descriptors(std::uint32_t i) const {
        const vk::DescriptorBufferInfo ubo_info(ubos[i]->buffer(), 0, sizeof(FrameGpu));
        const vk::Sampler lut_sampler = *atmosphere->linear;
        const std::array<vk::DescriptorImageInfo, 4> luts = {
            vk::DescriptorImageInfo(lut_sampler, atmosphere->transmittance->view(),
                                    vk::ImageLayout::eGeneral),
            vk::DescriptorImageInfo(lut_sampler, atmosphere->multiscatter->view(),
                                    vk::ImageLayout::eGeneral),
            vk::DescriptorImageInfo(lut_sampler, atmosphere->sky_view->view(),
                                    vk::ImageLayout::eGeneral),
            vk::DescriptorImageInfo(lut_sampler, atmosphere->irradiance->view(),
                                    vk::ImageLayout::eGeneral)};
        const auto tex = [&](const Texture& t) {
            return vk::DescriptorImageInfo(*texture_sampler, t.image->view(),
                                           vk::ImageLayout::eShaderReadOnlyOptimal);
        };
        const std::array<vk::DescriptorImageInfo, 6> textures = {
            tex(day), tex(night), tex(normal), tex(specular), tex(moon), tex(sun)};
        std::vector<vk::WriteDescriptorSet> writes;
        writes.emplace_back(sets[i], 0, 0, 1, vk::DescriptorType::eUniformBuffer, nullptr,
                            &ubo_info);
        for (std::size_t k = 0; k < luts.size(); ++k) {
            writes.emplace_back(sets[i], kLutBindings[k], 0, 1,
                                vk::DescriptorType::eCombinedImageSampler, &luts[k]);
        }
        for (std::size_t k = 0; k < textures.size(); ++k) {
            writes.emplace_back(sets[i], kTextureBindings[k], 0, 1,
                                vk::DescriptorType::eCombinedImageSampler, &textures[k]);
        }
        context.device.updateDescriptorSets(writes, {});
    }

    void create_pipeline() {
        pipeline = make_pipeline(false);
        pipeline_enlarged = make_pipeline(true);
    }

    vk::UniquePipeline make_pipeline(bool enlarged) {
        vert = gpu::load_shader(context.device, context.shader_dir, "common/fullscreen.vert");
        frag = gpu::load_shader(context.device, context.shader_dir, "planet/planet.frag");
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
        // Corps elargis : test de profondeur, pas d'ecriture (un disque elargi n'en occulte pas un
        // autre) ; melange additif, alpha 0 (le flux s'ajoute, voir planet.frag).
        const vk::PipelineDepthStencilStateCreateInfo depth(
            {}, VK_TRUE, enlarged ? VK_FALSE : VK_TRUE, vk::CompareOp::eGreater);  // reverse-Z
        vk::PipelineColorBlendAttachmentState attachment;
        if (enlarged) {
            attachment = vk::PipelineColorBlendAttachmentState(
                VK_TRUE, vk::BlendFactor::eOne, vk::BlendFactor::eOne, vk::BlendOp::eAdd,
                vk::BlendFactor::eZero, vk::BlendFactor::eOne, vk::BlendOp::eAdd);
        }
        attachment.colorWriteMask = vk::ColorComponentFlagBits::eR |
                                    vk::ColorComponentFlagBits::eG |
                                    vk::ColorComponentFlagBits::eB | vk::ColorComponentFlagBits::eA;
        const vk::PipelineColorBlendStateCreateInfo blend({}, VK_FALSE, vk::LogicOp::eCopy,
                                                          attachment);
        const std::array dynamic_states = {vk::DynamicState::eViewport, vk::DynamicState::eScissor};
        const vk::PipelineDynamicStateCreateInfo dynamic({}, dynamic_states);
        const vk::PipelineRenderingCreateInfo rendering(0, context.hdr_format,
                                                        context.depth_format);
        vk::GraphicsPipelineCreateInfo info({}, stages, &vertex_input, &assembly, nullptr,
                                            &viewport, &raster, &multisample, &depth, &blend,
                                            &dynamic, *layout);
        info.pNext = &rendering;
        return std::move(context.device.createGraphicsPipelineUnique(nullptr, info).value);
    }

    [[nodiscard]] static int material_of(BodyKind kind) {
        switch (kind) {
            case BodyKind::Earth:
                return kEarth;
            case BodyKind::Moon:
                return kMoon;
            case BodyKind::Sun:
                return kSun;
            case BodyKind::Other:
                break;
        }
        return kUniform;
    }
};

PlanetPass::PlanetPass(const RenderContext& context) : impl_(std::make_unique<Impl>(context)) {}
PlanetPass::~PlanetPass() = default;

void PlanetPass::on_resize(const RenderContext& context) {
    impl_->context.extent = context.extent;
}

void PlanetPass::prepare(FrameContext& frame) {
    Impl& s = *impl_;
    s.draws.clear();
    const BodyState* sun = nullptr;
    for (const BodyState& body : frame.bodies) {
        if (body.kind == BodyKind::Sun) {
            sun = &body;
        }
    }
    const double px_per_rad = 0.5 * frame.extent.height / std::tan(kVerticalFovRad * 0.5);

    FrameGpu gpu_frame{};
    gpu_frame.view = frame.camera.view;
    gpu_frame.proj = glm::vec4(frame.camera.proj[0][0], frame.camera.proj[1][1],
                               static_cast<float>(kNearPlaneM), 0.0F);
    for (const BodyState& body : frame.bodies) {
        if (body.kind != BodyKind::Earth) {
            continue;
        }
        // Ciel visible dans les reflets : seulement si la camera est dans l'atmosphere (la LUT
        // sky-view n'est calculee que dans ce cas, voir AtmospherePass).
        const glm::dvec3 to_earth = coords::sub(body.position, frame.camera.position);
        const double r_km = glm::length(to_earth) * 1.0e-3;
        if (r_km > 0.0) {
            gpu_frame.up_r =
                glm::vec4(glm::vec3(-to_earth / (r_km * 1.0e3)), static_cast<float>(r_km));
            gpu_frame.flags.x = r_km < atmosphere::kTopRadiusKm ? 1.0F : 0.0F;
        }
    }
    const std::size_t count = std::min(frame.bodies.size(), kMaxBodies);
    for (std::size_t i = 0; i < count; ++i) {
        const BodyState& body = frame.bodies[i];
        const glm::dvec3 center = coords::sub(body.position, frame.camera.position);
        const double distance = glm::length(center);
        if (!(body.radius_m > 0.0) || !(distance > body.radius_m)) {
            continue;  // camera dans le corps (ou rayon nul) : pas d'impostor
        }
        double radius = body.radius_m;
        double flux = 1.0;
        bool enlarged = false;
        const double apparent_px = std::asin(radius / distance) * px_per_rad;
        // shortcut: le rayon en pixels est mesure sur l'axe optique ; hors axe un pixel couvre
        // moins d'angle solide (cos^3 theta) et le flux du disque est sous-estime d'autant, a
        // reprendre avec le facteur de projection si un grand champ devient un cas d'usage.
        double disk_px = apparent_px;
        if (apparent_px < kDiskMaxRadiusPx) {
            disk_px = std::max(apparent_px, kMinApparentRadiusPx);
            radius = distance * std::sin(disk_px / px_per_rad);
            flux = (body.radius_m / radius) * (body.radius_m / radius) /
                   (1.0 + 1.0 / (12.0 * disk_px * disk_px));
            enlarged = true;
        }
        std::optional<vk::Rect2D> scissor;
        glm::vec2 center_px(0.0F);
        if (enlarged) {
            // Disque elargi : centre projete, rectangle = disque + marge de 2 px ; hors champ
            // (derriere le plan de la camera ou hors ecran) : rien.
            const glm::dvec3 view_center = glm::dmat3(frame.camera.view) * center;
            if (view_center.z >= 0.0) {
                continue;
            }
            const double nx = view_center.x / -view_center.z * frame.camera.proj[0][0];
            const double ny = view_center.y / -view_center.z * frame.camera.proj[1][1];
            const double cx = (nx * 0.5 + 0.5) * frame.extent.width;
            const double cy = (ny * 0.5 + 0.5) * frame.extent.height;
            const double half = disk_px + 2.0;
            const double x0 = std::max(std::floor(cx - half), 0.0);
            const double y0 = std::max(std::floor(cy - half), 0.0);
            const double x1 =
                std::min(std::ceil(cx + half), static_cast<double>(frame.extent.width));
            const double y1 =
                std::min(std::ceil(cy + half), static_cast<double>(frame.extent.height));
            if (x1 <= x0 || y1 <= y0) {
                continue;
            }
            scissor = vk::Rect2D(
                {static_cast<std::int32_t>(x0), static_cast<std::int32_t>(y0)},
                {static_cast<std::uint32_t>(x1 - x0), static_cast<std::uint32_t>(y1 - y0)});
            center_px = glm::vec2(static_cast<float>(cx), static_cast<float>(cy));
        } else {
            scissor =
                sphere_scissor(frame.camera.view, frame.camera.proj, center, radius, frame.extent);
        }
        if (!scissor) {
            continue;
        }
        const double hn = (distance - radius) / radius;
        BodyGpu& out = gpu_frame.bodies[i];
        out.body_from_world =
            glm::mat4(glm::mat3(glm::mat3_cast(glm::conjugate(body.orientation))));
        out.dir_h = glm::vec4(glm::vec3(center / distance), static_cast<float>(hn));
        const int material = Impl::material_of(body.kind);
        out.geom = glm::vec4(static_cast<float>(radius), static_cast<float>(hn * (2.0 + hn)),
                             static_cast<float>(material), static_cast<float>(flux));
        glm::dvec3 to_sun(frame.sun_direction);
        double sun_scale = 1.0;
        if (sun != nullptr && sun != &body) {
            const glm::dvec3 d = coords::sub(sun->position, body.position);
            const double dl = glm::length(d);
            if (dl > 0.0) {
                to_sun = d / dl;
                sun_scale = (kAstronomicalUnitM / dl) * (kAstronomicalUnitM / dl);
            }
        }
        out.sun = glm::vec4(glm::vec3(to_sun), static_cast<float>(sun_scale));
        float albedo = body.albedo;
        if (material == kMoon) {
            albedo = kMoonTargetAlbedo / static_cast<float>(s.moon.mean_luminance);
        } else if (material == kSun) {
            albedo = 1.0F / static_cast<float>(s.sun.mean_luminance);  // texture de moyenne 1
        }
        out.shade = glm::vec4(albedo, 0.0F, 0.0F, 0.0F);
        // Flux de phase du disque (corps elargis) : angle Soleil - corps - camera.
        const double alpha = std::acos(std::clamp(glm::dot(to_sun, -center / distance), -1.0, 1.0));
        const double phase =
            material == kMoon ? lommel_seeliger_phase(alpha) : lambert_phase(alpha);
        out.extra = glm::vec4(0.0F);
        if (enlarged) {
            // Luminance moyenne du disque : Lambert (2/3) Phi, Lommel-Seeliger Phi.
            const double mean_lit = material == kMoon ? phase : (2.0 / 3.0) * phase;
            out.extra = glm::vec4(static_cast<float>(mean_lit), center_px.x, center_px.y,
                                  static_cast<float>(disk_px));
            if (material != kSun) {
                // Eclairement par pixel (terminateur conserve) : gain k tel que la somme sur la
                // grille reelle du disque (meme decalage sous-pixel) egale le flux de phase
                // pi R_vrai^2 x luminance moyenne. Repli sur le disque uniforme si la somme est
                // quasi nulle (croissant tres fin).
                const glm::dvec3 sun_view = glm::dmat3(frame.camera.view) * to_sun;
                const DiscSums sums =
                    disc_sums(glm::dvec2(center_px), disk_px, sun_view, material == kMoon);
                const double target =
                    mean_lit * std::numbers::pi * (disk_px * disk_px + 1.0 / 12.0) * flux;
                if (sums.lit > 0.1 * mean_lit * sums.coverage) {
                    out.extra.x = -1.0F;
                    out.geom.w = static_cast<float>(target / sums.lit);
                }
            }
        }
        s.draws.push_back(Draw{static_cast<std::uint32_t>(i), *scissor, enlarged});
    }
    gpu::MappedBuffer& ubo = *s.ubos[frame.frame_index];
    std::memcpy(ubo.data(), &gpu_frame, sizeof(gpu_frame));
    ubo.flush();
}

void PlanetPass::record(FrameContext& frame) {
    Impl& s = *impl_;
    if (s.draws.empty()) {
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
    cmd.bindDescriptorSets(vk::PipelineBindPoint::eGraphics, *s.layout, 0,
                           s.sets[frame.frame_index], {});
    cmd.setViewport(0, vk::Viewport(0.0F, 0.0F, static_cast<float>(frame.extent.width),
                                    static_cast<float>(frame.extent.height), 0.0F, 1.0F));
    // Corps resolus d'abord (ils ecrivent la profondeur), puis les corps elargis (additifs).
    for (const bool enlarged : {false, true}) {
        cmd.bindPipeline(vk::PipelineBindPoint::eGraphics,
                         enlarged ? *s.pipeline_enlarged : *s.pipeline);
        for (const Draw& draw : s.draws) {
            if (draw.enlarged != enlarged) {
                continue;
            }
            cmd.setScissor(0, draw.scissor);
            cmd.pushConstants<std::uint32_t>(*s.layout, vk::ShaderStageFlagBits::eFragment, 0,
                                             draw.body);
            cmd.draw(3, 1, 0, 0);
        }
    }
    cmd.endRendering();
}

}  // namespace pandora::render::planet
