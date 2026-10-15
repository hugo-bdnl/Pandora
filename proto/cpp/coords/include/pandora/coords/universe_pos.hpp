// Coordonnees hierarchiques (spec 2.1 F3, 4.1) : cellule i64^3 de cote 2^40 m + decalage f64^3
// normalise (|decalage| <= 2^39 m par axe). Le barycentre du systeme solaire est l'origine (cellule
// 0, decalage 0). Rendu relatif camera : soustraction entiere des cellules puis f64 sur CPU, envoi
// en f32.
#pragma once

#include <array>
#include <cstdint>
#include <glm/glm.hpp>

namespace pandora::coords {

inline constexpr double CELL_SIZE_M = 0x1p40;
inline constexpr double HALF_CELL_M = 0x1p39;

struct UniversePos {
    std::array<std::int64_t, 3> cell{};
    glm::dvec3 offset_m{0.0};

    // Position normalisee (|decalage| <= 2^39 m par axe) : this + delta_m.
    [[nodiscard]] UniversePos add(const glm::dvec3& delta_m) const;
    // Meme position avec |decalage| <= 2^39 m par axe (retenue vers la cellule, exacte).
    [[nodiscard]] UniversePos normalize() const;
    // Position relative a la camera : soustraction entiere des cellules puis f64, convertie en f32.
    [[nodiscard]] glm::vec3 to_camera_relative_f32(const UniversePos& camera) const;
};

// a - b en metres (f64) : soustraction entiere des cellules puis des decalages.
glm::dvec3 sub(const UniversePos& a, const UniversePos& b);

// Position universelle depuis des metres f64 (precision relative 2^-53 de la valeur : a utiliser
// pour des positions d'origine, puis deplacer par add()).
UniversePos from_meters(const glm::dvec3& meters_from_origin);

// Metres f64 depuis l'origine (perd la precision au-dela de 2^53 ulp : affichage et tests
// seulement).
glm::dvec3 to_meters(const UniversePos& pos);

}  // namespace pandora::coords
