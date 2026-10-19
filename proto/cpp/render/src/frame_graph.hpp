// Graphe de frame : 7 emplacements (atmosphere_lut, planets, atmosphere, stars, galaxy, tonemap,
// ui), transitions de layout, effacements et timestamps GPU par emplacement. Contrat : voir
// pandora/render/frame_context.hpp. Proprietaire : render-dev principal (G1) ; G3/G4 ne le
// modifient pas.
#pragma once

#include <cstdint>

#include "atmosphere/atmosphere_pass.hpp"
#include "debug_renderer.hpp"
#include "galaxy/galaxy_pass.hpp"
#include "pandora/render/frame_context.hpp"
#include "planet/planet_pass.hpp"
#include "stars/stars_pass.hpp"
#include "tonemap/tonemap_pass.hpp"
#include "ui_pass.hpp"

namespace pandora::render {

// Timestamps : 0 = debut de frame, 1 = fin des `prepare` (ts[1]-ts[0] = prepare_ms, hors colonnes
// par passe), puis un par emplacement : kPassSlotCount + 2 requetes. gpu_total_ms = dernier -
// premier.
inline constexpr std::uint32_t kTimestampCount = kPassSlotCount + 2;

class FrameGraph {
public:
    FrameGraph(GLFWwindow* window, const RenderContext& context,
               std::uint32_t swapchain_image_count);

    void on_resize(const RenderContext& context);
    void build_ui(const UiPanelData& data);
    // Enregistre toute la frame dans frame.cmd (deja en etat d'enregistrement).
    void record(FrameContext& frame, vk::QueryPool timestamps);

    // Capture RGBA8 en attente pour cet emplacement (fence signalee) ; false si aucune.
    bool harvest_capture(std::uint32_t frame_index, CapturedFrame& out);

private:
    // L'ORDRE DE DECLARATION EST L'ORDRE DE CONSTRUCTION des passes (contrat de
    // shared_resources.hpp) : atmosphere, planets, tonemap, stars, galaxy. La destruction suit
    // l'ordre inverse.
    atmosphere::AtmospherePass atmosphere_;
    planet::PlanetPass planet_;
    tonemap::TonemapPass tonemap_;
    stars::StarsPass stars_;
    galaxy::GalaxyPass galaxy_;
    DebugRenderer debug_;
    UiPass ui_;
};

}  // namespace pandora::render
