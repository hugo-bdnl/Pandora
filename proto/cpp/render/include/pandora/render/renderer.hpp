// Moteur de rendu Vulkan (spec 2.1 F1, F2, 3.1) : device, swapchain, graphe de frame a 7
// emplacements, UI de mesure, timestamps GPU par passe, compteur de validation. Le rendu lit l'etat
// de simulation, il ne le modifie jamais.
#pragma once

#include <array>
#include <cstdint>
#include <memory>
#include <string>
#include <vector>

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

struct FrameInputs {
    UiStats ui;
    double t_tdb_s = 0.0;
    CameraData camera;
};

// Temps GPU d'une frame terminee (requetes de timestamp).
struct GpuFrameTimes {
    std::uint64_t frame = 0;
    double total_ms = 0.0;
    std::array<double, kPassSlotCount> pass_ms{};
};

struct FrameResult {
    bool rendered = false;       // false : frame sautee (swapchain recreee)
    double cpu_submit_ms = 0.0;  // enregistrement + soumission (apres l'acquisition de l'image)
};

struct AdapterInfo {
    std::string name;
    std::string driver_name;
    std::string driver_info;
    std::string driver_version;
    std::string api_version;       // version Vulkan du device
    std::string instance_version;  // version Vulkan de l'instance
    std::string present_mode;
    std::uint32_t swapchain_width = 0;
    std::uint32_t swapchain_height = 0;
    std::uint32_t swapchain_images = 0;
    double timestamp_period_ns = 0.0;
};

class Renderer {
public:
    Renderer(Window& window, const RendererConfig& config);
    ~Renderer();
    Renderer(const Renderer&) = delete;
    Renderer& operator=(const Renderer&) = delete;

    FrameResult render_frame(const FrameInputs& inputs);
    // Temps GPU des frames terminees depuis le dernier appel.
    std::vector<GpuFrameTimes> take_gpu_times();
    // Attend la fin de tout le travail GPU et rend disponibles les derniers temps GPU.
    void finish();

    [[nodiscard]] const AdapterInfo& adapter() const;
    [[nodiscard]] const ValidationCounters& validation() const;
    [[nodiscard]] const RenderContext& context() const;
    [[nodiscard]] std::uint64_t frames_rendered() const;

private:
    struct Impl;
    std::unique_ptr<Impl> impl_;
};

}  // namespace pandora::render
