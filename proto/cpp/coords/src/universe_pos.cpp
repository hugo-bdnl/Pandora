#include "pandora/coords/universe_pos.hpp"

#include <cmath>
#include <limits>
#include <stdexcept>

namespace pandora::coords {

namespace {

// Ramene `offset` dans [-2^39, 2^39) en deplacant des cellules entieres. Les soustractions de
// multiples de 2^40 sont exactes (resultat plus petit, meme grille de bits), la correction finale
// rattrape l'arrondi du quotient pour les valeurs enormes.
// Erreur explicite (jamais de comportement indefini) si le decalage n'est pas fini ou si l'indice
// de cellule sort de la plage i64.
std::int64_t checked_add(std::int64_t a, std::int64_t b) {
    if ((b > 0 && a > std::numeric_limits<std::int64_t>::max() - b) ||
        (b < 0 && a < std::numeric_limits<std::int64_t>::min() - b)) {
        throw std::overflow_error("coords : indice de cellule hors de la plage i64");
    }
    return a + b;
}

std::int64_t checked_sub(std::int64_t a, std::int64_t b) {
    if ((b < 0 && a > std::numeric_limits<std::int64_t>::max() + b) ||
        (b > 0 && a < std::numeric_limits<std::int64_t>::min() + b)) {
        throw std::overflow_error("coords : difference de cellules hors de la plage i64");
    }
    return a - b;
}

void normalize_axis(std::int64_t& cell, double& offset) {
    if (!std::isfinite(offset)) {
        throw std::domain_error("coords : decalage non fini");
    }
    const double shift = std::floor((offset + HALF_CELL_M) / CELL_SIZE_M);
    constexpr double kMaxShift = 9.0e18;  // < 2^63, converti sans depassement
    if (!(std::abs(shift) < kMaxShift)) {
        throw std::overflow_error("coords : decalage trop grand pour la plage i64 des cellules");
    }
    cell = checked_add(cell, static_cast<std::int64_t>(shift));
    offset -= shift * CELL_SIZE_M;
    while (offset >= HALF_CELL_M) {
        offset -= CELL_SIZE_M;
        cell = checked_add(cell, 1);
    }
    while (offset < -HALF_CELL_M) {
        offset += CELL_SIZE_M;
        cell = checked_add(cell, -1);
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
        if (!std::isfinite(a.offset_m[axis]) || !std::isfinite(b.offset_m[axis])) {
            throw std::domain_error("coords : decalage non fini");
        }
        const double cells = static_cast<double>(checked_sub(a.cell[i], b.cell[i]));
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
