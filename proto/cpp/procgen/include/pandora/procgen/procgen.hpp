// Generateur procedural deterministe (spec 2.3, 4.1). Algorithme SplitMix64 impose, entiers u64 et
// + - * / floor seulement (D3 : aucune transcendante).
#pragma once

#include <array>
#include <cstdint>
#include <span>
#include <string>

namespace pandora::procgen {

struct GalaxyObject {
    std::array<std::int64_t, 3> cell;
    std::array<double, 3> offset_m;
    double luminosity_rel;
    double color_u;
};

// generate(seed, region, index, version) : arithmetique u64 modulo 2^64, aucune transcendante.
GalaxyObject generate(std::uint64_t seed, std::uint64_t region, std::uint64_t index,
                      std::uint32_t version);

// SHA-256 (hexadecimal minuscule) des octets little-endian de (cell x3 i64, offset_m x3,
// luminosity_rel, color_u) de chaque objet, dans l'ordre fourni (ordre canonique : region
// croissante, puis index croissant).
std::string params_hash(std::span<const GalaxyObject> objects);

}  // namespace pandora::procgen
