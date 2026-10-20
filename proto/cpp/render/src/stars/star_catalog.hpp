// Catalogue HYG (sous-ensemble S2) et photometrie des etoiles (spec 002, F7). Pur CPU, sans Vulkan
// : partage par StarsPass et par le scenario `stars` de l'application (meme lecture, memes
// conversions).
#pragma once

#include <cstddef>
#include <cstdint>
#include <filesystem>
#include <glm/glm.hpp>
#include <istream>
#include <span>
#include <vector>

namespace pandora::render::stars {

// 1 pc = 648000 / pi ua, 1 ua = 149597870700 m exactement (UAI 2015, resolution B2).
inline constexpr double kParsecM = 3.0856775814913673e16;

// Echelle de flux d'AFFICHAGE (non physique, voir stars_pass.cpp) : flux integre sur l'image
// (somme des luminances de pixel, unites de la scene) d'une etoile de magnitude 6.
inline constexpr double kReferenceMagnitude = 6.0;
inline constexpr double kFluxAtReferenceMagnitude = 0.4;

// Indice B-V utilise quand le catalogue n'en donne pas (colonne `ci` vide) : le Soleil (0,65).
inline constexpr double kDefaultColorIndexBv = 0.65;

struct CatalogStar {
    std::uint32_t id = 0;
    glm::dvec3 position_m{0.0};  // repere equatorial J2000 du catalogue, origine au Soleil
    double magnitude = 0.0;      // magnitude apparente visuelle depuis le Soleil
    double color_index_bv = kDefaultColorIndexBv;
    bool has_color_index = false;
};

// Lit le CSV `id,x_pc,y_pc,z_pc,mag,ci,proper`. Leve std::runtime_error (numero de ligne) si
// l'en-tete ou une ligne est invalide ; ignore le Soleil (position nulle) : il est rendu par le
// pass des corps.
std::vector<CatalogStar> parse_catalog(std::istream& in);
std::vector<CatalogStar> load_catalog(const std::filesystem::path& path);

// Flux integre F(m) = F(6) x 10^(-0,4 (m - 6)).
double flux_from_magnitude(double magnitude);

// Temperature de corps noir (K) depuis B-V : Ballesteros 2012 (EPL 97, 34008). Borne B-V a
// [-0,4 ; 2,0] (domaine de validite de la couleur du catalogue).
double temperature_from_bv(double bv);

// Couleur lineaire sRGB (primaires Rec. 709) du corps noir de temperature `kelvin`, normalisee a
// une luminance Y = 1 ; composantes hors gamut ramenees a 0 puis renormalisees.
glm::vec3 blackbody_linear_rgb(double kelvin);

inline glm::vec3 star_color_linear_rgb(double bv) {
    return blackbody_linear_rgb(temperature_from_bv(bv));
}

// Indices des `count` etoiles les plus brillantes (magnitude croissante, puis id croissant).
std::vector<std::size_t> brightest(std::span<const CatalogStar> stars, std::size_t count);

}  // namespace pandora::render::stars
