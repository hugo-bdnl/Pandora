#include "stars/stars_pass.hpp"

#include <array>
#include <cmath>
#include <cstring>
#include <stdexcept>
#include <vector>

#include "atmosphere/atmosphere_resources.hpp"
#include "gpu_util.hpp"
#include "pandora/render/camera.hpp"
#include "stars/sprite_common.hpp"
#include "stars/star_catalog.hpp"

// Echelle de flux des etoiles (lot G4) : REGLAGE D'AFFICHAGE NON PHYSIQUE, au meme titre que les
// lumieres de ville du lot G3.
//
// Pourquoi : l'exposition du tonemap est fixe a 1,0 et les unites de la scene sont telles qu'un
// diffuseur blanc normal au Soleil a 1 UA rend 1,0 (le Soleil y est de magnitude -26,74). Au
// rapport de flux physique, une etoile de magnitude 6 rendrait ~1e-12 de ce niveau : invisible. Un
// oeil ou un capteur s'adaptent a l'obscurite ; ici l'echelle est donc fixee une fois pour toutes
// pour les etoiles : le flux integre sur l'image d'une etoile de magnitude 6 (limite de la vue)
// vaut 0,4 (somme des luminances de pixel, voir star_catalog.hpp). Avec le profil gaussien du
// sprite (sigma 0,85 px), la magnitude 6 donne un pic de 0,09 (~100/255 apres ACES et sRGB), la
// magnitude 9,5 (limite du sous-ensemble) un pic de 0,0035 (~2/255, a peine visible), Sirius
// (-1,44) un pic de ~80 (blanc sature, aureole de ~4 px). Le RAPPORT de flux entre etoiles est
// physique (10^(-0,4 m)) et la loi en 1/d^2 s'applique quand la camera s'eloigne ; seul le niveau
// absolu est un reglage.
//
// Le Soleil reste rendu par le pass des corps, a l'echelle physique : en prise 4 (1e13 m) c'est un
// point blanc de quelques pixels (luminance de plusieurs centaines), sans bloom.
namespace pandora::render::stars {

namespace {

constexpr double kAstronomicalUnitM = 149597870700.0;  // UAI 2012 B2 (valeur exacte)
constexpr std::uint32_t kLutBindings[] = {1, 2, 3};
constexpr std::uint32_t kStorageBinding = 4;

// Miroir de `Frame` dans stars.vert (std140).
struct FrameGpu {
    glm::mat4 view;
    glm::vec4 proj;
    glm::vec4 sun_rel;
    glm::vec4 up_r;
    glm::vec4 sun;
    glm::vec4 flags;
};

// Miroir de `Star` dans stars.vert (std430).
struct StarGpu {
    glm::vec4 pos;
    glm::vec4 color_flux;
};
static_assert(sizeof(StarGpu) == 32);

}  // namespace

struct StarsPass::Impl {
    RenderContext context;
    std::shared_ptr<atmosphere::AtmosphereResources> atmosphere;
    std::uint32_t star_count = 0;
    std::unique_ptr<DeviceBuffer> stars;
    vk::UniqueDescriptorSetLayout set_layout;
    vk::UniquePipelineLayout layout;
    vk::UniqueDescriptorPool pool;
    std::array<vk::DescriptorSet, kFramesInFlight> sets{};
    std::array<std::unique_ptr<gpu::MappedBuffer>, kFramesInFlight> ubos;
    vk::UniqueShaderModule vert;
    vk::UniqueShaderModule frag;
    vk::UniquePipeline pipeline;

    explicit Impl(const RenderContext& ctx) : context(ctx) {
        atmosphere = context.shared->get<atmosphere::AtmosphereResources>(
            atmosphere::kAtmosphereResourcesKey);
        if (!atmosphere) {
            throw std::runtime_error("StarsPass : ressources d'atmosphere absentes");
        }
        const std::vector<CatalogStar> catalog =
            load_catalog(context.shared_dir + "/assets/catalog/hyg-subset.csv");
        star_count = static_cast<std::uint32_t>(catalog.size());
        stars = std::make_unique<DeviceBuffer>(
            context, sizeof(StarGpu) * catalog.size(), [&](void* memory) {
                auto* out = static_cast<StarGpu*>(memory);
                for (const CatalogStar& star : catalog) {
                    // shortcut: position en f32 (erreur relative 6e-8, soit < 1e-3 px de direction
                    // a toute distance) ; a reprendre en deux flottants si une camera doit
                    // s'approcher d'une etoile a moins de ~1e9 m.
                    const glm::vec3 color = star_color_linear_rgb(star.color_index_bv);
                    *out++ = StarGpu{
                        glm::vec4(glm::vec3(star.position_m), 0.0F),
                        glm::vec4(color, static_cast<float>(flux_from_magnitude(star.magnitude)))};
                }
            });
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
        const auto stage = vk::ShaderStageFlagBits::eVertex;
        std::vector<vk::DescriptorSetLayoutBinding> bindings;
        bindings.emplace_back(0, vk::DescriptorType::eUniformBuffer, 1, stage);
        for (const std::uint32_t b : kLutBindings) {
            bindings.emplace_back(b, vk::DescriptorType::eCombinedImageSampler, 1, stage);
        }
        bindings.emplace_back(kStorageBinding, vk::DescriptorType::eStorageBuffer, 1, stage);
        set_layout = context.device.createDescriptorSetLayoutUnique(
            vk::DescriptorSetLayoutCreateInfo({}, bindings));
        layout = context.device.createPipelineLayoutUnique(
            vk::PipelineLayoutCreateInfo({}, *set_layout));
        const std::array sizes = {
            vk::DescriptorPoolSize(vk::DescriptorType::eUniformBuffer, kFramesInFlight),
            vk::DescriptorPoolSize(vk::DescriptorType::eCombinedImageSampler, 3 * kFramesInFlight),
            vk::DescriptorPoolSize(vk::DescriptorType::eStorageBuffer, kFramesInFlight)};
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
        const vk::DescriptorBufferInfo star_info(stars->buffer(), 0, stars->size());
        const vk::Sampler sampler = *atmosphere->linear;
        const std::array<vk::DescriptorImageInfo, 3> luts = {
            vk::DescriptorImageInfo(sampler, atmosphere->transmittance->view(),
                                    vk::ImageLayout::eGeneral),
            vk::DescriptorImageInfo(sampler, atmosphere->multiscatter->view(),
                                    vk::ImageLayout::eGeneral),
            vk::DescriptorImageInfo(sampler, atmosphere->sky_view->view(),
                                    vk::ImageLayout::eGeneral)};
        std::vector<vk::WriteDescriptorSet> writes;
        writes.emplace_back(sets[i], 0, 0, 1, vk::DescriptorType::eUniformBuffer, nullptr,
                            &ubo_info);
        for (std::size_t k = 0; k < luts.size(); ++k) {
            writes.emplace_back(sets[i], kLutBindings[k], 0, 1,
                                vk::DescriptorType::eCombinedImageSampler, &luts[k]);
        }
        writes.emplace_back(sets[i], kStorageBinding, 0, 1, vk::DescriptorType::eStorageBuffer,
                            nullptr, &star_info);
        context.device.updateDescriptorSets(writes, {});
    }

    void create_pipeline() {
        vert = gpu::load_shader(context.device, context.shader_dir, "stars/stars.vert");
        frag = gpu::load_shader(context.device, context.shader_dir, "stars/stars.frag");
        pipeline = make_sprite_pipeline(context, *layout, *vert, *frag);
    }
};

StarsPass::StarsPass(const RenderContext& context) : impl_(std::make_unique<Impl>(context)) {}
StarsPass::~StarsPass() = default;

void StarsPass::on_resize(const RenderContext& context) {
    impl_->context.extent = context.extent;
}

void StarsPass::prepare(FrameContext& frame) {
    Impl& s = *impl_;
    FrameGpu gpu_frame{};
    gpu_frame.view = frame.camera.view;
    gpu_frame.proj =
        glm::vec4(frame.camera.proj[0][0], frame.camera.proj[1][1],
                  static_cast<float>(frame.extent.width), static_cast<float>(frame.extent.height));
    gpu_frame.sun.w = 1.0F;
    const BodyState* sun = nullptr;
    const BodyState* earth = nullptr;
    for (const BodyState& body : frame.bodies) {
        if (body.kind == BodyKind::Sun) {
            sun = &body;
        } else if (body.kind == BodyKind::Earth) {
            earth = &body;
        }
    }
    // Les etoiles sont dans le repere du catalogue, dont l'origine est le Soleil.
    if (sun != nullptr) {
        gpu_frame.sun_rel = glm::vec4(sun->camera_relative_m, 0.0F);
    }
    // Atmosphere : meme definition que AtmospherePass (LUT sky-view valide dans l'atmosphere), et
    // seulement hors de la Terre (camera au centre : verticale indefinie).
    if (earth != nullptr) {
        const glm::dvec3 to_earth = coords::sub(earth->position, frame.camera.position);
        const double r_km = glm::length(to_earth) * 1.0e-3;
        if (r_km >= atmosphere::kBottomRadiusKm && r_km < atmosphere::kTopRadiusKm) {
            gpu_frame.up_r =
                glm::vec4(glm::vec3(-to_earth / (r_km * 1.0e3)), static_cast<float>(r_km));
            gpu_frame.flags.x = 1.0F;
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
            gpu_frame.sun = glm::vec4(glm::vec3(sun_dir), static_cast<float>(sun_scale));
        }
    }
    gpu::MappedBuffer& ubo = *s.ubos[frame.frame_index];
    std::memcpy(ubo.data(), &gpu_frame, sizeof(gpu_frame));
    ubo.flush();
}

void StarsPass::record(FrameContext& frame) {
    // shortcut: depuis l'espace, une etoile vue a travers le limbe n'est pas attenuee par
    // l'atmosphere (le pass atmosphere precede les etoiles : ses etoiles s'ajoutent a la lueur) ;
    // a reprendre avec la transmittance de la LUT le long du rayon si le limbe devient un cas
    // d'usage.
    Impl& s = *impl_;
    draw_sprites(frame, *s.pipeline, *s.layout, s.sets[frame.frame_index], s.star_count);
}

}  // namespace pandora::render::stars
