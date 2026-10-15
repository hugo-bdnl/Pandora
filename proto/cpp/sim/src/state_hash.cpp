#include <picosha2.h>

#include <array>
#include <bit>
#include <cstdint>
#include <vector>

#include "pandora/sim/state.hpp"

namespace pandora::sim {

namespace {

void append_f64_le(std::vector<std::uint8_t>& bytes, double value) {
    const auto bits = std::bit_cast<std::uint64_t>(value);
    for (int i = 0; i < 8; ++i) {
        bytes.push_back(static_cast<std::uint8_t>(bits >> (8 * i)));
    }
}

}  // namespace

std::string state_hash(const State& state) {
    std::vector<std::uint8_t> bytes;
    bytes.reserve(8 * (1 + 7 * state.gm_m3_per_s2.size()));
    append_f64_le(bytes, state.t_tdb_s);
    for (std::size_t i = 0; i < state.gm_m3_per_s2.size(); ++i) {
        for (glm::length_t c = 0; c < 3; ++c) {
            append_f64_le(bytes, state.position_m[i][c]);
        }
        for (glm::length_t c = 0; c < 3; ++c) {
            append_f64_le(bytes, state.velocity_m_per_s[i][c]);
        }
        append_f64_le(bytes, state.gm_m3_per_s2[i]);
    }
    return picosha2::hash256_hex_string(bytes);
}

}  // namespace pandora::sim
