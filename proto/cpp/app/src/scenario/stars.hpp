// Scenario `stars` (spec 4.3) et prises 4 a 6 de `shots` : lot G4. Les fonctions pures (projection,
// visee, mesure du centroide) sont exposees pour les tests.
#pragma once

#include <cstdint>
#include <glm/glm.hpp>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "pandora/coords/universe_pos.hpp"
#include "pandora/render/camera.hpp"
#include "pandora/render/debug_geometry.hpp"

namespace pandora::app::stars_scenario {

struct PixelPos {
    double x =
        0.0;  // px, origine en haut a gauche, le centre du pixel (i, j) est (i + 0,5 ; j + 0,5)
    double y = 0.0;
};

// Projette une direction monde (non nulle) avec les conventions du GPU (champ vertical
// render::kVerticalFovRad, Y de l'image vers le bas). nullopt si la direction est derriere la
// camera.
std::optional<PixelPos> project_direction(const glm::dvec3& direction,
                                          const render::CameraPose& pose, std::uint32_t width,
                                          std::uint32_t height);

// `star_direction` (unitaire) tournee de `angle_rad` autour de l'axe perpendiculaire d'azimut
// `azimuth_rad` : direction de visee a `angle_rad` de l'etoile.
glm::dvec3 offset_aim(const glm::dvec3& star_direction, double angle_rad, double azimuth_rad);

// Centroide d'une etoile dans l'image RGBA8 : maximum de luminosite a moins de `search_px` de
// `expected`, puis barycentre (somme RGB moins le fond de la fenetre) sur +-`window_px` autour.
// nullopt si aucun contraste (< 24 sur la somme RGB).
std::optional<PixelPos> measure_centroid(const render::CapturedFrame& image, PixelPos expected,
                                         int search_px, int window_px);

// Prises 4 a 6 de `shots` : numero, position de la Terre, vecteur Terre -> Soleil (m).
struct DeepSkyShot {
    render::CameraPose camera;
    double altitude_m = 0.0;
    std::vector<std::pair<std::string, double>> details;
};
DeepSkyShot deep_sky_shot(int number, const coords::UniversePos& earth,
                          const glm::dvec3& sun_from_earth_m);

}  // namespace pandora::app::stars_scenario
