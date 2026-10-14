#include "pandora/procgen/procgen.hpp"

#include <stdexcept>

namespace pandora::procgen {

GalaxyObject generate(std::uint64_t, std::uint64_t, std::uint64_t, std::uint32_t) {
    throw std::logic_error("procgen: non implemente (lot P1) : generate");
}

std::string params_hash(std::span<const GalaxyObject>) {
    throw std::logic_error("procgen: non implemente (lot P1) : params_hash");
}

}  // namespace pandora::procgen
