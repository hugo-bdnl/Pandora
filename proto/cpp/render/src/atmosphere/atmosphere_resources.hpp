// Ressources de l'atmosphere publiees dans RenderContext::shared sous kAtmosphereResourcesKey :
// lues par PlanetPass (eclairage du sol : transmittance du Soleil, eclairement du ciel) et
// utilisables par G4 pour attenuer les etoiles (LUT de transmittance, voir
// shaders/atmosphere/atmosphere_common.glsl pour la parametrisation). Toutes les images restent en
// VK_IMAGE_LAYOUT_GENERAL (ecriture compute et echantillonnage).
#pragma once

#include <memory>

#include "gpu_util.hpp"

namespace pandora::render::atmosphere {

inline constexpr const char* kAtmosphereResourcesKey = "atmosphere.resources";

// Geometrie (km) : doit rester identique a atmosphere_common.glsl.
inline constexpr double kBottomRadiusKm = 6371.0084;
inline constexpr double kThicknessKm = 100.0;
inline constexpr double kTopRadiusKm = kBottomRadiusKm + kThicknessKm;

struct AtmosphereResources {
    std::unique_ptr<gpu::Image> transmittance;         // 256 x 64, RGBA16F
    std::unique_ptr<gpu::Image> multiscatter;          // 32 x 32
    std::unique_ptr<gpu::Image> sky_view;              // 192 x 108
    std::unique_ptr<gpu::Image> aerial_scatter;        // 32^3
    std::unique_ptr<gpu::Image> aerial_transmittance;  // 32^3
    std::unique_ptr<gpu::Image> irradiance;  // 64 x 1 : eclairement du ciel sur sol horizontal
    vk::UniqueSampler linear;                // bilineaire, bords clampes
    vk::UniqueSampler nearest;
};

}  // namespace pandora::render::atmosphere
