// Contextes passes aux passes de rendu (spec 3.1). FIGES au lot G1 : G3 et G4 ne font que les LIRE
// (les lots G2/G5 peuvent remplir `CameraData` et `t_tdb_s`, sans changer les types existants).
//
// Contrat du graphe de frame (render/src/frame_graph.cpp), dans l'ordre :
//   1. atmosphere_lut : AtmospherePass::record_lut, commande hors rendu (compute possible).
//   2. Le graphe efface `hdr_*` (noir) et `depth_*` (0.0, reverse-Z) puis termine son rendu.
//   3. planets, atmosphere, stars, galaxy : `prepare` puis `record`, chaque passe ouvre elle-meme
//   son
//      rendu dynamique (vkCmdBeginRendering, loadOp = LOAD) sur `hdr_view` + `depth_view`, lesquels
//      sont en COLOR_ATTACHMENT_OPTIMAL / DEPTH_ATTACHMENT_OPTIMAL a l'entree et doivent y rester a
//      la sortie.
//   4. tonemap : `hdr_view` est en SHADER_READ_ONLY_OPTIMAL, `swapchain_view` en
//   COLOR_ATTACHMENT_OPTIMAL
//      (deja effacee en noir) ; la passe ouvre son rendu (loadOp = LOAD) et ecrit l'image LDR. Le
//      format de la swapchain est UNORM : l'encodage sRGB est a faire dans le shader.
//      Le graphe y ajoute, apres votre passe, la surimpression de geometrie de test
//      (debug_geometry.hpp) et la capture RGBA8 mesuree ; leur cout est compte dans l'emplacement
//      tonemap.
//   5. ui : Dear ImGui, gere par le graphe.
// Entre deux emplacements le graphe insere une barriere memoire globale (ecritures ->
// lectures/ecritures). Les attachements HDR/profondeur sont uniques (pas par frame en vol) et une
// barriere totale separe deux frames : les ressources propres a une passe (UBO, tampons dynamiques)
// sont a indexer par `frame_index`. `RenderContext` a une adresse stable ; `extent` est mis a jour
// avant `on_resize`.
#pragma once

#include <vk_mem_alloc.h>

#include <cstdint>
#include <glm/glm.hpp>
#include <glm/gtc/quaternion.hpp>
#include <memory>
#include <span>
#include <string>
#include <vulkan/vulkan.hpp>

#include "pandora/coords/universe_pos.hpp"
#include "pandora/render/debug_geometry.hpp"
#include "pandora/render/shared_resources.hpp"

namespace pandora::render {

// Emplacements du graphe de frame (spec 3.1), dans l'ordre d'execution.
enum class PassSlot : std::uint8_t {
    AtmosphereLut,
    Planets,
    Atmosphere,
    Stars,
    Galaxy,
    Tonemap,
    Ui,
};
inline constexpr std::uint32_t kPassSlotCount = 7;
inline constexpr const char* kPassSlotNames[kPassSlotCount] = {
    "atmosphere_lut", "planets", "atmosphere", "stars", "galaxy", "tonemap", "ui"};

inline constexpr vk::Format kHdrFormat = vk::Format::eR16G16B16A16Sfloat;
inline constexpr vk::Format kDepthFormat = vk::Format::eD32Sfloat;
inline constexpr vk::Format kSwapchainFormat = vk::Format::eB8G8R8A8Unorm;
inline constexpr std::uint32_t kFramesInFlight = 2;

// Ressources vivant toute la duree de l'application (handles non proprietaires).
struct RenderContext {
    vk::Instance instance;
    vk::PhysicalDevice physical_device;
    vk::Device device;
    vk::Queue graphics_queue;
    std::uint32_t graphics_queue_family = 0;
    VmaAllocator allocator = nullptr;
    vk::Format hdr_format = kHdrFormat;
    vk::Format depth_format = kDepthFormat;
    vk::Format swapchain_format = kSwapchainFormat;
    vk::Extent2D extent;  // taille des cibles (swapchain, HDR, profondeur)
    std::uint32_t frames_in_flight = kFramesInFlight;
    std::string shader_dir;  // dossier des .spv (<sous-dossier>/<nom>.<stage>.spv)
    // Ressources partagees entre passes (voir shared_resources.hpp : ordre de construction
    // garanti).
    std::shared_ptr<SharedResources> shared = std::make_shared<SharedResources>();
    std::string shared_dir;  // proto/shared (assets, donnees) en lecture seule
};

// Camera de la frame, en reverse-Z a plan lointain infini (rempli par G2 ; identite au lot G1).
struct CameraData {
    coords::UniversePos position{};
    glm::mat4 view{1.0F};
    glm::mat4 proj{1.0F};
    glm::mat4 view_proj{1.0F};
};

// Nature d'un corps, pour que les passes choisissent leur rendu sans connaitre la scene.
enum class BodyKind : std::uint8_t { Sun, Earth, Moon, Other };

// Etat d'un corps a l'instant presente (fourni par l'application via BodySource ; le rendu ne le
// modifie pas).
struct BodyState {
    std::uint32_t index = 0;  // indice dans la scene (ordre de r1-massive.json)
    BodyKind kind = BodyKind::Other;
    double radius_m = 0.0;
    coords::UniversePos position;                // barycentrique ICRF, hierarchique
    glm::dquat orientation{1.0, 0.0, 0.0, 0.0};  // corps -> ICRF (identite si inconnue)
    glm::vec3 camera_relative_m{0.0F};           // position - camera, deja en f32
    // Albedo de Lambert des corps sans texture (Bond ou geometrique, source : lot G3) ; ignore
    // pour le Soleil, la Terre (texture) et la Lune (texture normalisee).
    float albedo = 0.3F;
};

// Etat d'une frame en cours d'enregistrement.
struct FrameContext {
    vk::CommandBuffer cmd;
    std::uint32_t frame_index = 0;   // emplacement parmi frames_in_flight
    std::uint64_t frame_number = 0;  // numero de frame rendue, depuis 0
    std::uint32_t swapchain_image_index = 0;
    vk::Extent2D extent;
    vk::Image hdr_image;
    vk::ImageView hdr_view;  // R16G16B16A16_SFLOAT
    vk::Image depth_image;
    vk::ImageView depth_view;  // D32_SFLOAT, reverse-Z (efface a 0.0)
    vk::Image swapchain_image;
    vk::ImageView swapchain_view;  // B8G8R8A8_UNORM
    double t_tdb_s = 0.0;          // temps TDB presente
    CameraData camera;
    // Etat des corps de la scene et direction du Soleil (unitaire, ICRF, vue depuis la camera).
    std::span<const BodyState> bodies;
    glm::vec3 sun_direction{1.0F, 0.0F, 0.0F};
    // Geometrie de test (jitter / zfight / free) et demande de capture RGBA8 de cette frame.
    std::span<const DebugInstance> debug_instances;
    bool capture_requested = false;
    // Copie de l'image finale (apres tonemap et surimpression, avant l'UI) pour les captures
    // `shots` ; rendue par take_captures() comme les autres captures.
    bool screenshot_requested = false;
};

}  // namespace pandora::render
