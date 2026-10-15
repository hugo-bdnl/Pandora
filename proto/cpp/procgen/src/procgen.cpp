#include "pandora/procgen/procgen.hpp"

#include <picosha2.h>

#include <array>
#include <bit>
#include <cmath>
#include <cstddef>

#include "pandora/procgen/splitmix64.hpp"

namespace pandora::procgen {

namespace {

constexpr double kCellSizeM = 1099511627776.0;  // 2^40 m (spec 002, F3)
constexpr double kTwoPowMinus53 = 0x1p-53;      // 2^-53, exact
constexpr double kRegionSpanXyM = 5.0e20;       // exact en binary64
constexpr double kRegionSpanZM = 2.5e19;        // exact en binary64
constexpr double kObjectSpanM = 1.0e18;         // exact en binary64

// Uniforme n° j de la cle k : (mix(k + (j + 1) * gamma) >> 11) * 2^-53, dans [0 ; 1).
double uniform(std::uint64_t key, std::uint64_t j) noexcept {
    const std::uint64_t bits = splitmix64_mix(key + (j + 1) * kSplitMix64Gamma);
    return static_cast<double>(bits >> 11) * kTwoPowMinus53;
}

// 2u - 1, dans [-1 ; 1).
double symmetric(std::uint64_t key, std::uint64_t j) noexcept {
    return 2.0 * uniform(key, j) - 1.0;
}

struct CellOffset {
    std::int64_t cell;
    double offset_m;
};

// cellule = floor(x / 2^40) ; decalage = x - cellule * 2^40 (division et produit exacts : puissance
// de deux).
CellOffset to_cell_offset(double x_m) noexcept {
    const double cell = std::floor(x_m / kCellSizeM);
    return {static_cast<std::int64_t>(cell), x_m - cell * kCellSizeM};
}

void put_u64_le(std::uint8_t* out, std::uint64_t v) noexcept {
    for (int i = 0; i < 8; ++i) {
        out[i] = static_cast<std::uint8_t>(v >> (8 * i));
    }
}

}  // namespace

GalaxyObject generate(std::uint64_t seed, std::uint64_t region, std::uint64_t index,
                      std::uint32_t version) {
    const std::uint64_t seed_mix = splitmix64_mix(seed);
    const std::uint64_t ver = version;

    // Centre de region : cle mix(mix(mix(seed) ^ region) ^ version).
    const std::uint64_t region_key = splitmix64_mix(splitmix64_mix(seed_mix ^ region) ^ ver);
    const std::array<double, 3> centre_m = {symmetric(region_key, 0) * kRegionSpanXyM,
                                            symmetric(region_key, 1) * kRegionSpanXyM,
                                            symmetric(region_key, 2) * kRegionSpanZM};

    // Cle d'objet : mix(mix(mix(mix(seed) ^ region) ^ index) ^ version).
    const std::uint64_t key =
        splitmix64_mix(splitmix64_mix(splitmix64_mix(seed_mix ^ region) ^ index) ^ ver);

    GalaxyObject obj{};
    for (std::size_t axis = 0; axis < 3; ++axis) {
        const double x_m = centre_m[axis] + symmetric(key, axis) * kObjectSpanM;
        const CellOffset co = to_cell_offset(x_m);
        obj.cell[axis] = co.cell;
        obj.offset_m[axis] = co.offset_m;
    }
    obj.luminosity_rel = uniform(key, 3);
    obj.color_u = uniform(key, 4);
    return obj;
}

std::string params_hash(std::span<const GalaxyObject> objects) {
    picosha2::hash256_one_by_one hasher;
    std::array<std::uint8_t, 64> record{};  // 3 i64 + 3 f64 + 2 f64, little-endian
    for (const GalaxyObject& obj : objects) {
        std::uint8_t* p = record.data();
        for (const std::int64_t c : obj.cell) {
            put_u64_le(p, static_cast<std::uint64_t>(c));
            p += 8;
        }
        for (const double o : obj.offset_m) {
            put_u64_le(p, std::bit_cast<std::uint64_t>(o));
            p += 8;
        }
        put_u64_le(p, std::bit_cast<std::uint64_t>(obj.luminosity_rel));
        p += 8;
        put_u64_le(p, std::bit_cast<std::uint64_t>(obj.color_u));
        hasher.process(record.begin(), record.end());
    }
    hasher.finish();
    return picosha2::get_hash_hex_string(hasher);
}

}  // namespace pandora::procgen
