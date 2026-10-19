// Moteur de rendu Vulkan (spec 2.1 F1, F2, 3.1) : device, swapchain, graphe de frame a 7
// emplacements, UI de mesure, timestamps GPU par passe, compteur de validation. Le rendu lit l'etat
// de simulation, il ne le modifie jamais.
#pragma once

#include <array>
#include <cstdint>
#include <memory>
#include <string>
#include <vector>

#include "pandora/render/debug_geometry.hpp"
#include "pandora/render/frame_context.hpp"
#include "pandora/render/validation.hpp"
#include "pandora/render/window.hpp"

namespace pandora::render {

enum class PresentMode : std::uint8_t { Immediate, Fifo };

struct RendererConfig {
    PresentMode present_mode;
    bool validation;
    std::string shader_dir;
    std::string shared_dir;
};

// Valeurs affichees par le panneau de mesure F2 (calculees par l'application).
struct UiStats {
    double fps = 0.0;
    double cpu_frame_ms = 0.0;
    double sim_t_tdb_s = 0.0;
    double camera_distance_m = 0.0;
    std::uint64_t clamp_count = 0;
};

// Entrees d'une frame ; les vecteurs sont lus pendant render_frame seulement (l'appelant les
// reutilise).
struct FrameInputs {
    UiStats ui;
    double t_tdb_s = 0.0;
    CameraData camera;
    std::vector<BodyState> bodies;
    glm::vec3 sun_direction{1.0F, 0.0F, 0.0F};
    std::vector<DebugInstance> debug_instances;
    bool screenshot = false;  // copie de l'image finale (sans UI), renvoyee par take_captures()
    bool capture = false;     // capturer cette frame en RGBA8 (relue plus tard, voir take_captures)
};

// Temps GPU d'une frame terminee (requetes de timestamp).
struct GpuFrameTimes {
    std::uint64_t frame = 0;
    double total_ms = 0.0;    // debut de frame -> fin de frame, prepare compris
    double prepare_ms = 0.0;  // commandes GPU des `prepare` (hors pass_ms)
    std::array<double, kPassSlotCount> pass_ms{};
};

struct FrameResult {
    bool rendered =
        false;  // false : frame sautee (swapchain recreee, fenetre reduite, delai depasse)
    // De l'enregistrement de la premiere commande de la frame au retour de submit ; construction
    // des widgets UI exclue, enregistrement GPU de l'UI inclus (definition commune aux deux
    // variantes).
    double cpu_submit_ms = 0.0;
};

struct AdapterInfo {
    std::string name;
    std::string driver_name;
    std::string driver_info;
    std::string driver_version;
    std::string api_version;       // version Vulkan du device
    std::string instance_version;  // version Vulkan de l'instance
    std::string present_mode;
    bool validation_requested = false;
    bool validation_layer_active = false;  // VK_LAYER_KHRONOS_validation reellement chargee
    std::uint32_t swapchain_width = 0;
    std::uint32_t swapchain_height = 0;
    std::uint32_t swapchain_images = 0;
    double timestamp_period_ns = 0.0;
};

class Renderer {
public:
    // `counters` doit survivre au Renderer : les messages emis pendant la destruction y sont
    // comptes.
    Renderer(Window& window, const RendererConfig& config, ValidationCounters& counters);
    ~Renderer();
    Renderer(const Renderer&) = delete;
    Renderer& operator=(const Renderer&) = delete;

    FrameResult render_frame(const FrameInputs& inputs);
    // Temps GPU des frames terminees depuis le dernier appel.
    std::vector<GpuFrameTimes> take_gpu_times();
    // Captures RGBA8 des frames terminees (FrameInputs::capture) depuis le dernier appel.
    std::vector<CapturedFrame> take_captures();
    // Attend la fin de tout le travail GPU et rend disponibles les derniers temps GPU et captures.
    void finish();
    // Detruit toutes les ressources GPU (passes, ImGui, swapchain, VMA, device, instance). A
    // appeler avant d'ecrire run.json : les messages de validation emis a la destruction sont alors
    // comptes.
    void shutdown();

    [[nodiscard]] const AdapterInfo& adapter() const;  // valide aussi apres shutdown()
    [[nodiscard]] const RenderContext& context() const;
    [[nodiscard]] std::uint64_t frames_rendered() const;

private:
    struct Impl;
    std::unique_ptr<Impl> impl_;
    AdapterInfo final_adapter_;
    std::uint64_t final_frames_ = 0;
};

}  // namespace pandora::render
