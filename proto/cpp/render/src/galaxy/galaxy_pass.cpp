#include "galaxy/galaxy_pass.hpp"

#include <algorithm>
#include <array>
#include <cmath>
#include <cstring>
#include <numbers>

#include "gpu_util.hpp"
#include "pandora/procgen/procgen.hpp"
#include "pandora/render/camera.hpp"
#include "stars/sprite_common.hpp"

// Galaxie factice (F8) : 1000 regions x 1000 objets produits par `procgen::generate` (spec 2.3),
// converties en UniversePos normalisees (|decalage| <= 2^39 m, spec 4.4) puis en metres f32 depuis
// l'origine de l'univers.
//
// Echelle de flux (lot G4) : REGLAGE D'AFFICHAGE NON PHYSIQUE, la galaxie est factice (aucune loi
// physique a respecter). Choix : le flux d'un point est INDEPENDANT DE LA DISTANCE. Pourquoi : la
// galaxie mesure ~1e21 m ; a 1e26 m elle sous-tend 1e-5 rad, soit moins d'un pixel (champ de 60
// degres, 1080p). Avec une loi en 1/d^2 elle y serait 1e10 fois plus faible qu'a 1e21 m, donc
// invisible a exposition fixe (le tonemap est fixe a 1,0), alors qu'a 1e21 m elle est deja au
// maximum de ce qui reste lisible. A flux constant, la galaxie est visible aux deux distances : a
// 1e21 m, 1000 amas (une region = 1000 points dans ~2 px) ; a 1e26 m, un point unique dont le flux
// est la somme des 10^6 points. Une luminosite de point de 0,008 x u3 (u3 dans [0 ; 1)) donne a
// 1e21 m un pic d'amas de ~0,5 a 1 et a 1e26 m un point blanc de pic ~900 (aureole gaussienne de ~4
// px, sans bord de quad visible).
//
// Fondu a l'interieur : a flux constant, les regions voisines (a ~1e20 m) apparaitraient depuis le
// systeme solaire comme des carres gris de ~9 px dans le ciel (mesure en prise 4, v1 de ce lot) :
// la galaxie n'a de sens que vue de l'exterieur. Elle est donc eteinte quand la camera est a moins
// de 0,3 rayon englobant de l'origine et pleinement visible a partir d'un rayon englobant (fondu
// lisse entre les deux). Cela laisse intacts le ciel au sol (prises 1 a 3) et les etoiles (prise
// 4), et economise les 10^6 sprites dans le cas courant.
//
// Niveau de detail : voir plan_lod (densite par region, flux conserve, quads dimensionnes sur le
// flux agrege). Le tampon est range par indice puis par region : les n premiers points de chaque
// region forment un sous-echantillon uniforme.
namespace pandora::render::galaxy {

namespace {

constexpr std::uint64_t kSeed = 0x50414E444F5241ULL;  // "PANDORA"
constexpr std::uint64_t kRegions = 1000;
constexpr std::uint64_t kPerRegion = 1000;
constexpr std::uint32_t kVersion = 1;
constexpr std::uint32_t kTotalPoints = static_cast<std::uint32_t>(kRegions * kPerRegion);

// Rayon englobant : centres de region a |x|, |y| <= 5e20 et |z| <= 2,5e19 m (spec 2.3), objets a
// +-1e18 m par axe : sqrt(2) x 5e20 + sqrt(3) x 1e18 < 7,5e20 m.
constexpr double kBoundingRadiusM = 7.5e20;
constexpr double kFadeStartRadii = 0.3;  // en rayons englobants : eteinte en dessous
constexpr double kFadeEndRadii = 1.0;    // pleine visibilite au-dela
constexpr double kFluxPerLuminosity = 0.008;
// Doivent rester identiques a sprite_common.glsl.
constexpr double kSigmaPx = 0.85;
constexpr double kPeakCutoff = 0.0015;
constexpr double kMinSpriteRadiusPx = 1.9;  // 2,2 sigma
constexpr double kMaxSpriteRadiusPx = 24.0;
constexpr double kRegionSizeM = 2.0e18;   // cote d'une region (objets a +-1e18 m par axe)
constexpr double kSpritesPerPixel = 4.0;  // densite visee par region
constexpr double kMeanLuminosity = 0.5;   // moyenne de u3

constexpr std::uint32_t kUboBinding = 0;
constexpr std::uint32_t kStorageBinding = 4;

// Miroir de `Frame` dans galaxy.vert (std140).
struct FrameGpu {
    glm::mat4 view;
    glm::vec4 proj;
    glm::vec4 camera;
    glm::vec4 params;
};

// Miroir de `Point` dans galaxy.vert (std430) : position (m), puis luminosite et couleur en
// unorm16 x 2 dans le dernier mot de 32 bits.
struct PointGpu {
    float x;
    float y;
    float z;
    std::uint32_t packed;
};
static_assert(sizeof(PointGpu) == 16);

std::uint32_t pack_unorm16(double value) {
    return static_cast<std::uint32_t>(std::lround(std::clamp(value, 0.0, 1.0) * 65535.0));
}

PointGpu make_point(const procgen::GalaxyObject& object) {
    coords::UniversePos pos;
    pos.cell = object.cell;
    pos.offset_m = glm::dvec3(object.offset_m[0], object.offset_m[1], object.offset_m[2]);
    const glm::dvec3 meters = coords::to_meters(pos.normalize());
    return PointGpu{static_cast<float>(meters.x), static_cast<float>(meters.y),
                    static_cast<float>(meters.z),
                    pack_unorm16(object.luminosity_rel) | (pack_unorm16(object.color_u) << 16U)};
}

struct LodPlan {
    std::uint32_t drawn = 0;  // multiple de kRegions : n points par region
    float radius_px = 0.0F;   // demi-cote des quads
};

// Niveau de detail par DENSITE de region : une region de cote L vue a la distance d couvre
// (L / d x px_par_rad)^2 pixels ; on y dessine n points pour ~kSpritesPerPixel sprites par pixel
// (n entre 1 et 1000), flux total conserve (poids 1000 / n dans le shader). Le demi-cote des quads
// vient du flux AGREGE : on cherche le rayon ou le profil gaussien de la somme empilee (pic = flux
// de region / aire occupee, ou flux total / aire du disque de la galaxie si les regions se
// recouvrent) tombe sous le seuil de visibilite, comme pour les etoiles ; le bord du quad est donc
// invisible.
LodPlan plan_lod(double camera_distance_m, double px_per_rad, double fade) {
    const double region_px = kRegionSizeM / std::max(camera_distance_m, 1.0) * px_per_rad;
    const double per_region = std::clamp(std::ceil(kSpritesPerPixel * region_px * region_px), 1.0,
                                         static_cast<double>(kPerRegion));
    const double disc_radius_px =
        std::asin(std::min(kBoundingRadiusM / std::max(camera_distance_m, 1.0), 1.0)) * px_per_rad;
    const double footprint = 2.0 * std::numbers::pi * kSigmaPx * kSigmaPx;
    const double region_flux = kFluxPerLuminosity * fade * kMeanLuminosity * kPerRegion;
    const double peak = std::max(
        region_flux / (region_px * region_px + footprint),
        region_flux * kRegions / (std::numbers::pi * disc_radius_px * disc_radius_px + footprint));
    double radius = kMinSpriteRadiusPx;
    if (peak > kPeakCutoff) {
        radius = std::clamp(kSigmaPx * std::sqrt(2.0 * std::log(peak / kPeakCutoff)),
                            kMinSpriteRadiusPx, kMaxSpriteRadiusPx);
    }
    return {static_cast<std::uint32_t>(per_region) * static_cast<std::uint32_t>(kRegions),
            static_cast<float>(radius)};
}

}  // namespace

struct GalaxyPass::Impl {
    RenderContext context;
    std::unique_ptr<stars::DeviceBuffer> points;
    vk::UniqueDescriptorSetLayout set_layout;
    vk::UniquePipelineLayout layout;
    vk::UniqueDescriptorPool pool;
    std::array<vk::DescriptorSet, kFramesInFlight> sets{};
    std::array<std::unique_ptr<gpu::MappedBuffer>, kFramesInFlight> ubos;
    vk::UniqueShaderModule vert;
    vk::UniqueShaderModule frag;
    vk::UniquePipeline pipeline;
    std::uint32_t drawn = 0;

    explicit Impl(const RenderContext& ctx) : context(ctx) {
        points = std::make_unique<stars::DeviceBuffer>(
            context, sizeof(PointGpu) * kTotalPoints, [](void* memory) {
                auto* out = static_cast<PointGpu*>(memory);
                for (std::uint64_t region = 0; region < kRegions; ++region) {
                    for (std::uint64_t index = 0; index < kPerRegion; ++index) {
                        out[index * kRegions + region] =
                            make_point(procgen::generate(kSeed, region, index, kVersion));
                    }
                }
            });
        create_descriptors();
        vert = gpu::load_shader(context.device, context.shader_dir, "galaxy/galaxy.vert");
        frag = gpu::load_shader(context.device, context.shader_dir, "stars/stars.frag");
        pipeline = stars::make_sprite_pipeline(context, *layout, *vert, *frag);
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
        const std::array bindings = {
            vk::DescriptorSetLayoutBinding(kUboBinding, vk::DescriptorType::eUniformBuffer, 1,
                                           stage),
            vk::DescriptorSetLayoutBinding(kStorageBinding, vk::DescriptorType::eStorageBuffer, 1,
                                           stage)};
        set_layout = context.device.createDescriptorSetLayoutUnique(
            vk::DescriptorSetLayoutCreateInfo({}, bindings));
        layout = context.device.createPipelineLayoutUnique(
            vk::PipelineLayoutCreateInfo({}, *set_layout));
        const std::array sizes = {
            vk::DescriptorPoolSize(vk::DescriptorType::eUniformBuffer, kFramesInFlight),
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
        const vk::DescriptorBufferInfo point_info(points->buffer(), 0, points->size());
        const std::array writes = {
            vk::WriteDescriptorSet(sets[i], kUboBinding, 0, 1, vk::DescriptorType::eUniformBuffer,
                                   nullptr, &ubo_info),
            vk::WriteDescriptorSet(sets[i], kStorageBinding, 0, 1,
                                   vk::DescriptorType::eStorageBuffer, nullptr, &point_info)};
        context.device.updateDescriptorSets(writes, {});
    }
};

GalaxyPass::GalaxyPass(const RenderContext& context) : impl_(std::make_unique<Impl>(context)) {}
GalaxyPass::~GalaxyPass() = default;

void GalaxyPass::on_resize(const RenderContext& context) {
    impl_->context.extent = context.extent;
}

void GalaxyPass::prepare(FrameContext& frame) {
    Impl& s = *impl_;
    // shortcut: la camera est envoyee en f32 depuis l'origine (erreur relative 6e-8 de sa distance
    // : < 1e-4 px pour des points a 1e18 m et plus, mais inutilisable a moins de ~1e12 m d'un
    // point) ; a reprendre en position relative camera f64 par region si la galaxie devient
    // navigable.
    const glm::dvec3 camera_m = coords::to_meters(frame.camera.position);
    const double px_per_rad = 0.5 * frame.extent.height / std::tan(kVerticalFovRad * 0.5);
    const double distance_m = glm::length(camera_m);
    const double t = std::clamp(
        (distance_m / kBoundingRadiusM - kFadeStartRadii) / (kFadeEndRadii - kFadeStartRadii), 0.0,
        1.0);
    const double fade = t * t * (3.0 - 2.0 * t);  // smoothstep
    const LodPlan plan = fade > 0.0 ? plan_lod(distance_m, px_per_rad, fade) : LodPlan{};
    s.drawn = plan.drawn;

    FrameGpu gpu_frame{};
    gpu_frame.view = frame.camera.view;
    gpu_frame.proj =
        glm::vec4(frame.camera.proj[0][0], frame.camera.proj[1][1],
                  static_cast<float>(frame.extent.width), static_cast<float>(frame.extent.height));
    gpu_frame.camera = glm::vec4(glm::vec3(camera_m), 0.0F);
    gpu_frame.params =
        glm::vec4(static_cast<float>(kTotalPoints) / static_cast<float>(std::max(s.drawn, 1U)),
                  static_cast<float>(kFluxPerLuminosity * fade), plan.radius_px, 0.0F);
    gpu::MappedBuffer& ubo = *s.ubos[frame.frame_index];
    std::memcpy(ubo.data(), &gpu_frame, sizeof(gpu_frame));
    ubo.flush();
}

void GalaxyPass::record(FrameContext& frame) {
    Impl& s = *impl_;
    stars::draw_sprites(frame, *s.pipeline, *s.layout, s.sets[frame.frame_index], s.drawn);
}

}  // namespace pandora::render::galaxy
