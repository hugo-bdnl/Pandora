// Emplacement `ui` du graphe de frame : panneau de mesure F2 (Dear ImGui, backends GLFW + Vulkan en
// rendu dynamique). Proprietaire : render-dev principal (G1).
#pragma once

#include <array>
#include <cstdint>

#include "pandora/render/frame_context.hpp"
#include "pandora/render/renderer.hpp"

struct GLFWwindow;

namespace pandora::render {

// Donnees du panneau : valeurs de l'application + derniers temps GPU connus + validation.
struct UiPanelData {
    UiStats stats;
    GpuFrameTimes gpu;
    std::uint64_t validation_errors = 0;
    std::uint64_t validation_warnings = 0;
};

class UiPass {
public:
    UiPass(GLFWwindow* window, const RenderContext& context, std::uint32_t swapchain_image_count);
    ~UiPass();
    UiPass(const UiPass&) = delete;
    UiPass& operator=(const UiPass&) = delete;

    // Construit les widgets de la frame (avant l'enregistrement de la commande).
    void build(const UiPanelData& data);
    void record(FrameContext& frame);
};

}  // namespace pandora::render
