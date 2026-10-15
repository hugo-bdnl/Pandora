#include "pandora/coords/universe_pos.hpp"

#include <cmath>

namespace pandora::coords {

namespace {

// Ramene `offset` dans [-2^39, 2^39) en deplacant des cellules entieres. Les soustractions de
// multiples de 2^40 sont exactes (resultat plus petit, meme grille de bits), la correction finale
// rattrape l'arrondi du quotient pour les valeurs enormes.
void normalize_axis(std::int64_t& cell, double& offset) {
    const double shift = std::floor((offset + HALF_CELL_M) / CELL_SIZE_M);
    cell += static_cast<std::int64_t>(shift);
    offset -= shift * CELL_SIZE_M;
    while (offset >= HALF_CELL_M) {
        offset -= CELL_SIZE_M;
        ++cell;
    }
    while (offset < -HALF_CELL_M) {
        offset += CELL_SIZE_M;
        --cell;
    }
}

}  // namespace

UniversePos UniversePos::normalize() const {
    UniversePos result = *this;
    for (int axis = 0; axis < 3; ++axis) {
        normalize_axis(result.cell[static_cast<std::size_t>(axis)], result.offset_m[axis]);
    }
    return result;
}

UniversePos UniversePos::add(const glm::dvec3& delta_m) const {
    UniversePos result = *this;
    result.offset_m += delta_m;
    return result.normalize();
}

glm::dvec3 sub(const UniversePos& a, const UniversePos& b) {
    glm::dvec3 result;
    for (int axis = 0; axis < 3; ++axis) {
        const auto i = static_cast<std::size_t>(axis);
        const double cells = static_cast<double>(a.cell[i] - b.cell[i]);
        result[axis] = cells * CELL_SIZE_M + (a.offset_m[axis] - b.offset_m[axis]);
    }
    return result;
}

glm::vec3 UniversePos::to_camera_relative_f32(const UniversePos& camera) const {
    return glm::vec3(sub(*this, camera));
}

UniversePos from_meters(const glm::dvec3& meters_from_origin) {
    UniversePos result;
    result.offset_m = meters_from_origin;
    return result.normalize();
}

glm::dvec3 to_meters(const UniversePos& pos) {
    return sub(pos, UniversePos{});
}

}  // namespace pandora::coords
