// Corps en disque (rayon apparent < seuil) : somme, sur la grille de pixels reelle, de la
// couverture et de l'eclairement face-on, pour calculer le gain qui conserve le flux de phase (voir
// PlanetPass et planet.frag, qui calcule le meme eclairement par pixel).
#pragma once

#include <algorithm>
#include <cmath>
#include <glm/glm.hpp>

namespace pandora::render::planet {

struct DiscSums {
    double coverage = 0.0;  // somme des couvertures
    double lit = 0.0;       // somme de couverture x eclairement
};

// `center_px`, `radius_px` : disque (px, repere de fragment : y vers le bas) ; `sun_view` :
// direction du Soleil en repere de vue (y vers le haut) ; `lommel_seeliger` : loi 2 mu0 / (mu0 +
// mu) sinon Lambert mu0. Doit rester identique a planet.frag.
inline DiscSums disc_sums(const glm::dvec2& center_px, double radius_px, const glm::dvec3& sun_view,
                          bool lommel_seeliger) {
    DiscSums sums;
    const int x0 = static_cast<int>(std::floor(center_px.x - radius_px - 1.0));
    const int x1 = static_cast<int>(std::ceil(center_px.x + radius_px + 1.0));
    const int y0 = static_cast<int>(std::floor(center_px.y - radius_px - 1.0));
    const int y1 = static_cast<int>(std::ceil(center_px.y + radius_px + 1.0));
    for (int iy = y0; iy <= y1; ++iy) {
        for (int ix = x0; ix <= x1; ++ix) {
            const glm::dvec2 p(ix + 0.5 - center_px.x, iy + 0.5 - center_px.y);
            const double cover = std::clamp(radius_px + 0.5 - glm::length(p), 0.0, 1.0);
            if (cover <= 0.0) {
                continue;
            }
            glm::dvec2 o(p.x / radius_px, -p.y / radius_px);
            const double l = glm::length(o);
            o = l > 1.0 ? o / l : o;
            const glm::dvec3 n(o, std::sqrt(std::max(1.0 - glm::dot(o, o), 0.0)));
            const double mu0 = std::max(glm::dot(n, sun_view), 0.0);
            const double lit = lommel_seeliger ? 2.0 * mu0 / std::max(mu0 + n.z, 0.05) : mu0;
            sums.coverage += cover;
            sums.lit += cover * lit;
        }
    }
    return sums;
}

}  // namespace pandora::render::planet
