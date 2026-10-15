// Graphe de frame : 7 emplacements (atmosphere_lut, planets, atmosphere, stars, galaxy, tonemap,
// ui), transitions de layout, effacements et timestamps GPU par emplacement. Contrat : voir
// pandora/render/frame_context.hpp. Proprietaire : render-dev principal (G1) ; G3/G4 ne le
// modifient pas.
#pragma once

#include <cstdint>

#include "atmosphere/atmosphere_pass.hpp"
#include "galaxy/galaxy_pass.hpp"
#include "pandora/render/frame_context.hpp"
#include "planet/planet_pass.hpp"
#include "stars/stars_pass.hpp"
#include "tonemap/tonemap_pass.hpp"
#include "ui_pass.hpp"

namespace pandora::render {

// kPassSlotCount emplacements => kPassSlotCount + 1 timestamps.
inline constexpr std::uint32_t kTimestampCount = kPassSlotCount + 1;

class FrameGraph {
public:
    FrameGraph(GLFWwindow* window, const RenderContext& context,
               std::uint32_t swapchain_image_count);

    void on_resize(const RenderContext& context);
    void build_ui(const UiPanelData& data);
    // Enregistre toute la frame dans frame.cmd (deja en etat d'enregistrement).
    void record(FrameContext& frame, vk::QueryPool timestamps);

private:
    planet::PlanetPass planet_;
    atmosphere::AtmospherePass atmosphere_;
    stars::StarsPass stars_;
    galaxy::GalaxyPass galaxy_;
    tonemap::TonemapPass tonemap_;
    UiPass ui_;
};

}  // namespace pandora::render
