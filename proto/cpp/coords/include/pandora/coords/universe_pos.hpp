// Coordonnees hierarchiques (spec 2.1 F3, 4.1) : cellule i64^3 de cote 2^40 m + decalage f64^3
// normalise (|decalage| <= 2^39 m par axe). API vide au lot L0 : implementee par le lot G2.
#pragma once

#include <array>
#include <cstdint>
#include <glm/glm.hpp>

namespace pandora::coords {

inline constexpr double CELL_SIZE_M = 0x1p40;

struct UniversePos {
    std::array<std::int64_t, 3> cell;
    glm::dvec3 offset_m;

    // Renvoie une position normalisee : this + delta_m.
    [[nodiscard]] UniversePos add(const glm::dvec3& delta_m) const;
    // Renvoie la position avec |decalage| <= 2^39 m par axe (retenue vers la cellule).
    [[nodiscard]] UniversePos normalize() const;
    // Position relative a la camera, soustraction entiere des cellules puis f64, envoyee en f32.
    [[nodiscard]] glm::vec3 to_camera_relative_f32(const UniversePos& camera) const;
};

// a - b en metres (f64) : soustraction entiere des cellules puis des decalages.
glm::dvec3 sub(const UniversePos& a, const UniversePos& b);

}  // namespace pandora::coords
