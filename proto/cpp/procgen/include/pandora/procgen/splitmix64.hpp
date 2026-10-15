// SplitMix64 (spec 002, 2.3) : finaliseur et flux. Arithmetique u64 modulo 2^64, aucune
// transcendante. Source : G. L. Steele Jr., D. Lea, C. H. Flood, "Fast splittable pseudorandom
// number generators", OOPSLA 2014 ; constantes de l'implementation de reference de S. Vigna
// (domaine public).
#pragma once

#include <cstdint>

namespace pandora::procgen {

inline constexpr std::uint64_t kSplitMix64Gamma = 0x9E3779B97F4A7C15ULL;

constexpr std::uint64_t splitmix64_mix(std::uint64_t z) noexcept {
    z ^= z >> 30;
    z *= 0xBF58476D1CE4E5B9ULL;
    z ^= z >> 27;
    z *= 0x94D049BB133111EBULL;
    z ^= z >> 31;
    return z;
}

// Flux SplitMix64 : etat += gamma, sortie = mix(etat). Pilote le melange Fisher-Yates.
class SplitMix64Stream {
public:
    explicit constexpr SplitMix64Stream(std::uint64_t seed) noexcept : state_(seed) {}

    constexpr std::uint64_t next() noexcept {
        state_ += kSplitMix64Gamma;
        return splitmix64_mix(state_);
    }

private:
    std::uint64_t state_;
};

}  // namespace pandora::procgen
